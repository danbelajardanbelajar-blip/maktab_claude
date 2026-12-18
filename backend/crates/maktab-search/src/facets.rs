//! Kolektor faset: menghitung jumlah segmen per nilai untuk beberapa field
//! fast u64 dalam satu kali lintasan, beserta jumlah halaman dan buku unik.
//!
//! Optimasi (lihat BENCHMARK_RESULTS.md): penghitung memakai array padat yang
//! diindeks langsung oleh nilai (ID database bernilai kecil & rapat) dan hanya
//! jatuh ke HashMap bila nilai maksimum kolom terlalu besar. Halaman unik
//! dihitung langsung untuk segmen tanpa lapisan (1 segmen = 1 halaman); HashSet
//! hanya dipakai untuk segmen berlapis (matan/syarah/hasyiah).
//!
//! Semua field faset adalah metadata tingkat edisi (buku, pengarang, kategori,
//! bahasa, …): nilainya sama untuk setiap segmen satu edisi, dan segmen satu
//! edisi tersimpan berurutan dalam satu segmen indeks. Karena itu kolektor
//! hanya membaca `edition_id` per dokumen dan menghitung *rangkaian* dokumen
//! berurutan dengan edisi yang sama; kesepuluh kolom faset dibaca sekali per
//! rangkaian (dari dokumen pertamanya) lalu ditambah sepanjang rangkaian.
//! Hasilnya persis sama dengan membaca semua kolom per dokumen, tetapi untuk
//! kata umum (jutaan kecocokan) jauh lebih cepat.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use tantivy::collector::{Collector, SegmentCollector};
use tantivy::columnar::Column;
use tantivy::{DocId, Score, SegmentOrdinal, SegmentReader};

/// Field faset (nama fast field).
pub const FACET_FIELDS: [&str; 10] = [
    "book_id",
    "author_ids",
    "category_ids",
    "language_id",
    "madhhab_id",
    "century_h",
    "publisher_id",
    "muhaqqiq_ids",
    "collection_ids",
    "verified",
];

/// Batas nilai untuk penghitung array padat (4 MB per field per segmen maksimum).
const DENSE_LIMIT: u64 = 1 << 20;
/// Batas jumlah halaman unik berlapis yang dihitung persis.
const MAX_DISTINCT_PAGES: usize = 2_000_000;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Facets {
    /// field → daftar (nilai, jumlah segmen) terurut menurun.
    pub counts: HashMap<String, Vec<(u64, u64)>>,
    pub distinct_books: usize,
    pub distinct_authors: usize,
    pub distinct_pages: usize,
    /// `true` bila `distinct_pages` dibatasi (estimasi bawah).
    pub pages_is_estimate: bool,
}

pub struct FacetCollector {
    enabled: bool,
}

impl FacetCollector {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }
}

enum Counter {
    Dense(Vec<u32>),
    Sparse(HashMap<u64, u64>),
}

impl Counter {
    fn for_max(max: u64) -> Counter {
        if max < DENSE_LIMIT { Counter::Dense(vec![0; max as usize + 1]) } else { Counter::Sparse(HashMap::new()) }
    }
    #[inline]
    fn add_n(&mut self, v: u64, n: u64) {
        match self {
            Counter::Dense(a) => {
                if let Some(x) = a.get_mut(v as usize) {
                    *x += n as u32;
                }
            }
            Counter::Sparse(m) => *m.entry(v).or_default() += n,
        }
    }
    fn into_pairs(self) -> Vec<(u64, u64)> {
        match self {
            Counter::Dense(a) => a.into_iter().enumerate().filter(|(i, c)| *c > 0 && *i > 0).map(|(i, c)| (i as u64, c as u64)).collect(),
            Counter::Sparse(m) => m.into_iter().filter(|(k, _)| *k != 0).collect(),
        }
    }
}

pub struct FacetSegment {
    enabled: bool,
    cols: Vec<Option<(Column<u64>, Counter)>>,
    edition: Option<Column<u64>>,
    /// Rangkaian aktif: (edition_id, dokumen pertama, jumlah dokumen).
    run: Option<(u64, DocId, u64)>,
    page: Option<Column<u64>>,
    layer: Option<Column<u64>>,
    plain_pages: usize,
    layered_pages: HashSet<u64>,
    capped: bool,
}

pub struct FacetFruit {
    counts: Vec<Vec<(u64, u64)>>,
    plain_pages: usize,
    layered_pages: HashSet<u64>,
    capped: bool,
}

impl Collector for FacetCollector {
    type Fruit = Option<Facets>;
    type Child = FacetSegment;

    fn for_segment(&self, _ord: SegmentOrdinal, reader: &SegmentReader) -> tantivy::Result<FacetSegment> {
        if !self.enabled {
            return Ok(FacetSegment {
                enabled: false,
                cols: vec![],
                edition: None,
                run: None,
                page: None,
                layer: None,
                plain_pages: 0,
                layered_pages: HashSet::new(),
                capped: false,
            });
        }
        let ff = reader.fast_fields();
        let cols = FACET_FIELDS
            .iter()
            .map(|f| {
                // Kolom tanpa nilai sama sekali (mis. bahasa/mazhab pada koleksi
                // yang tidak memilikinya) dilewati: menghemat baca per dokumen.
                ff.u64(f).ok().filter(|c| c.max_value() > 0).map(|c| {
                    let max = c.max_value();
                    (c, Counter::for_max(max))
                })
            })
            .collect();
        Ok(FacetSegment {
            enabled: true,
            cols,
            edition: ff.u64("edition_id").ok(),
            run: None,
            page: ff.u64("page_id").ok(),
            // Koleksi tanpa lapisan sama sekali (mis. Syamilah): kolom tidak perlu dibaca.
            layer: ff.u64("layer").ok().filter(|c| c.max_value() > 0),
            plain_pages: 0,
            layered_pages: HashSet::new(),
            capped: false,
        })
    }

    fn requires_scoring(&self) -> bool {
        false
    }

    fn merge_fruits(&self, fruits: Vec<Option<FacetFruit>>) -> tantivy::Result<Option<Facets>> {
        if !self.enabled {
            return Ok(None);
        }
        let mut counts: Vec<HashMap<u64, u64>> = vec![HashMap::new(); FACET_FIELDS.len()];
        let mut plain = 0usize;
        let mut layered: HashSet<u64> = HashSet::new();
        let mut capped = false;
        for fr in fruits.into_iter().flatten() {
            for (i, pairs) in fr.counts.into_iter().enumerate() {
                for (k, v) in pairs {
                    *counts[i].entry(k).or_default() += v;
                }
            }
            plain += fr.plain_pages;
            capped |= fr.capped;
            if layered.len() < MAX_DISTINCT_PAGES {
                layered.extend(fr.layered_pages);
            } else {
                capped = true;
            }
        }
        let mut out = Facets::default();
        for (i, name) in FACET_FIELDS.iter().enumerate() {
            let mut v: Vec<(u64, u64)> = counts[i].iter().map(|(k, c)| (*k, *c)).collect();
            if *name == "book_id" {
                out.distinct_books = v.len();
            }
            if *name == "author_ids" {
                out.distinct_authors = v.len();
            }
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            v.truncate(if *name == "book_id" { 200 } else { 50 });
            out.counts.insert((*name).to_owned(), v);
        }
        out.distinct_pages = plain + layered.len();
        out.pages_is_estimate = capped;
        Ok(Some(out))
    }
}

impl SegmentCollector for FacetSegment {
    type Fruit = Option<FacetFruit>;

    #[inline]
    fn collect(&mut self, doc: DocId, _score: Score) {
        if !self.enabled {
            return;
        }
        match self.edition.as_ref().and_then(|c| c.first(doc)) {
            Some(ed) => match &mut self.run {
                Some((cur, _, n)) if *cur == ed => *n += 1,
                _ => {
                    self.flush_run();
                    self.run = Some((ed, doc, 1));
                }
            },
            // Tanpa kolom edisi: baca semua kolom per dokumen.
            None => self.add_doc(doc, 1),
        }
        let layer = self.layer.as_ref().and_then(|l| l.first(doc)).unwrap_or(0);
        if layer == 0 {
            // Segmen tanpa lapisan = tepat satu halaman.
            self.plain_pages += 1;
        } else if let Some(p) = self.page.as_ref().and_then(|p| p.first(doc)) {
            if self.layered_pages.len() < MAX_DISTINCT_PAGES {
                self.layered_pages.insert(p);
            } else {
                self.capped = true;
            }
        }
    }

    fn harvest(mut self) -> Option<FacetFruit> {
        if !self.enabled {
            return None;
        }
        self.flush_run();
        let counts = self.cols.into_iter().map(|c| c.map(|(_, counter)| counter.into_pairs()).unwrap_or_default()).collect();
        Some(FacetFruit { counts, plain_pages: self.plain_pages, layered_pages: self.layered_pages, capped: self.capped })
    }
}

impl FacetSegment {
    /// Tambahkan nilai faset dokumen `doc`, dikalikan `n` (panjang rangkaian).
    #[inline]
    fn add_doc(&mut self, doc: DocId, n: u64) {
        for (col, counter) in self.cols.iter_mut().flatten() {
            for v in col.values_for_doc(doc) {
                counter.add_n(v, n);
            }
        }
    }

    fn flush_run(&mut self) {
        if let Some((_, first, n)) = self.run.take() {
            self.add_doc(first, n);
        }
    }
}
