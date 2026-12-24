//! Mesin pencarian: pengelolaan indeks, penulisan dokumen, dan eksekusi query.

use crate::analyzer::{Analysis, analyze_word, register_tokenizers};
use crate::build::{Builder, filter_clauses};
use crate::facets::{FacetCollector, Facets};
use crate::highlight::{Highlighter, Snippet};
use crate::options::{Filters, SearchOptions, SortBy, SortOrder};
use crate::query::{Node, Wildcard, positive_terms};
use crate::schema::{Fields, Layer, SCHEMA_VERSION, build_schema};
use serde::Serialize;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use tantivy::collector::{Count, TopDocs};
use tantivy::directory::MmapDirectory;
use tantivy::query::{BooleanQuery, FuzzyTermQuery, Occur, Query, TermQuery};
use tantivy::schema::{IndexRecordOption, Value};
use tantivy::{DocAddress, Index, IndexReader, IndexWriter, Order, ReloadPolicy, TantivyDocument, Term};

pub const MAX_OFFSET: usize = 1000;
pub const MAX_LIMIT: usize = 100;
/// Batas pengambilan berlebih saat indeks memuat salinan segmen.
const MAX_DUP_FACTOR: usize = 16;
/// Lihat [`SearchEngine::proximity_affordable`].
pub const PROXIMITY_MAX_DF: u64 = 200_000;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Tantivy(#[from] tantivy::TantivyError),
    #[error(transparent)]
    Build(#[from] crate::build::BuildError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, EngineError>;

/// Dokumen yang akan diindeks (satu segmen teks).
#[derive(Debug, Clone, Default)]
pub struct SegmentDoc {
    pub seg_id: u64,
    pub page_id: u64,
    pub edition_id: u64,
    pub book_id: u64,
    pub volume_id: u64,
    pub volume_no: u64,
    pub page_seq: u64,
    pub chapter_ids: Vec<u64>,
    pub author_ids: Vec<u64>,
    pub category_ids: Vec<u64>,
    pub collection_ids: Vec<u64>,
    pub muhaqqiq_ids: Vec<u64>,
    pub language_id: u64,
    pub madhhab_id: u64,
    pub publisher_id: u64,
    pub death_h: u64,
    pub century_h: u64,
    pub pub_year: u64,
    pub verified: u64,
    pub access: u64,
    pub layer: u64,
    pub added_at: u64,
    pub title_sort: String,
    pub author_sort: String,
    pub body: String,
    pub foot: String,
    pub headings: String,
    pub title_text: String,
    /// Ekor halaman ini + kepala halaman berikutnya (frasa lintas halaman).
    pub bridge: String,
}

#[derive(Debug, Clone)]
pub struct SearchRequest {
    pub query: Node,
    /// Pencarian di dalam hasil: query sebelumnya digabung dengan AND.
    pub within: Vec<Node>,
    pub options: SearchOptions,
    pub filters: Filters,
    /// Tingkat akses yang diizinkan untuk pengguna saat ini.
    pub access: Vec<u64>,
    pub sort: SortBy,
    pub order: SortOrder,
    pub offset: usize,
    pub limit: usize,
    pub facets: bool,
    pub snippet_words: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub seg_id: u64,
    pub page_id: u64,
    pub edition_id: u64,
    pub book_id: u64,
    pub volume_no: u64,
    pub page_seq: u64,
    pub layer: Layer,
    pub score: f32,
    pub snippet: Option<Snippet>,
    pub foot_snippet: Option<Snippet>,
    /// Jumlah kemunculan pada segmen ini (dihitung dari teks asli).
    pub occurrences: usize,
    /// Cocok hanya lewat jembatan lintas halaman.
    pub cross_page: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResponse {
    /// Jumlah segmen (halaman × lapisan) yang cocok — eksak.
    pub total_segments: usize,
    pub hits: Vec<Hit>,
    pub facets: Option<Facets>,
    pub engine_ms: f64,
    pub highlight_ms: f64,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TermSuggestion {
    pub term: String,
    pub doc_freq: u64,
}

pub struct SearchEngine {
    pub index: Index,
    pub reader: IndexReader,
    pub fields: Fields,
    writer: Mutex<Option<IndexWriter>>,
    writer_heap: usize,
    /// Jumlah thread pengindeks (0 = bawaan Tantivy).
    writer_threads: usize,
    pub path: PathBuf,
    /// Kamus kata terbalik (opsional; lihat [`crate::revterms`]).
    rev: std::sync::RwLock<Option<std::sync::Arc<crate::revterms::RevTerms>>>,
    /// Faktor pengambilan yang dibutuhkan karena salinan segmen (1 = indeks sehat).
    dup_factor: AtomicUsize,
}

/// Kunci isi indeks saat ini (hash id segmen) untuk memvalidasi kamus terbalik.
pub fn segments_key(searcher: &tantivy::Searcher) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut ids: Vec<String> = searcher
        .segment_readers()
        .iter()
        .map(|s| format!("{}:{}", s.segment_id().uuid_string(), s.num_deleted_docs()))
        .collect();
    ids.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ids.hash(&mut h);
    h.finish()
}

impl SearchEngine {
    /// Buka indeks pada direktori (dibuat bila belum ada).
    pub fn open(path: &Path, writer_heap: usize) -> Result<Self> {
        Self::open_with(path, writer_heap, 0, false)
    }

    /// Profil yang tercatat di direktori indeks ("full", "lean", "lean-ext").
    pub fn read_profile(path: &Path) -> Option<String> {
        std::fs::read_to_string(path.join("MAKTAB_PROFILE")).ok().map(|s| s.trim().to_owned())
    }

    /// Buka indeks ramping; `extended` = juga memuat field harakat/stem/akar.
    pub fn open_lean(path: &Path, writer_heap: usize, writer_threads: usize, extended: bool) -> Result<Self> {
        let mut e = Self::open_profile(path, writer_heap, writer_threads, if extended { "lean-ext" } else { "lean" })?;
        e.fields.lean = true;
        e.fields.extended = extended;
        Ok(e)
    }

    /// Buka indeks dengan profil tertentu. `lean = true`: indeks ramping
    /// (lihat [`Fields::lean`]); profil disimpan di direktori indeks dan
    /// tidak boleh dicampur.
    pub fn open_with(path: &Path, writer_heap: usize, writer_threads: usize, lean: bool) -> Result<Self> {
        let mut e = Self::open_profile(path, writer_heap, writer_threads, if lean { "lean" } else { "full" })?;
        e.fields.lean = lean;
        Ok(e)
    }

    fn open_profile(path: &Path, writer_heap: usize, writer_threads: usize, profile: &str) -> Result<Self> {
        std::fs::create_dir_all(path)?;
        let marker = path.join("MAKTAB_PROFILE");
        if let Ok(existing) = std::fs::read_to_string(&marker) {
            if existing.trim() != profile {
                return Err(EngineError::Invalid(format!(
                    "indeks di {} berprofil '{}', bukan '{profile}'",
                    path.display(),
                    existing.trim()
                )));
            }
        }
        let (schema, fields) = build_schema();
        let dir = MmapDirectory::open(path).map_err(|e| EngineError::Invalid(e.to_string()))?;
        let index = Index::open_or_create(dir, schema)?;
        register_tokenizers(&index);
        let reader = index.reader_builder().reload_policy(ReloadPolicy::Manual).try_into()?;
        std::fs::write(path.join("MAKTAB_SCHEMA_VERSION"), SCHEMA_VERSION.to_string())?;
        std::fs::write(&marker, profile)?;
        Ok(Self { index, reader, fields, writer: Mutex::new(None), writer_heap, writer_threads, path: path.to_owned(), rev: Default::default(), dup_factor: AtomicUsize::new(1) })
    }

    /// Indeks di memori (untuk pengujian).
    pub fn in_memory() -> Result<Self> {
        let (schema, fields) = build_schema();
        let index = Index::create_in_ram(schema);
        register_tokenizers(&index);
        let reader = index.reader_builder().reload_policy(ReloadPolicy::Manual).try_into()?;
        Ok(Self { index, reader, fields, writer: Mutex::new(None), writer_heap: 50_000_000, writer_threads: 0, path: PathBuf::new(), rev: Default::default(), dup_factor: AtomicUsize::new(1) })
    }

    /// Indeks ramping di memori (untuk pengujian).
    pub fn in_memory_lean() -> Result<Self> {
        let mut e = Self::in_memory()?;
        e.fields.lean = true;
        Ok(e)
    }

    /// Indeks ramping-diperluas di memori (untuk pengujian).
    pub fn in_memory_lean_ext() -> Result<Self> {
        let mut e = Self::in_memory_lean()?;
        e.fields.extended = true;
        Ok(e)
    }

    pub fn is_extended(&self) -> bool {
        self.fields.extended
    }

    /// Muat kamus terbalik dari `path` bila masih cocok dengan isi indeks;
    /// bila tidak, bangun ulang dan simpan. Mengembalikan jumlah term.
    pub fn ensure_rev_terms(&self, path: &Path) -> Result<usize> {
        let searcher = self.reader.searcher();
        let key = segments_key(&searcher);
        let rev = match crate::revterms::RevTerms::load(path).filter(|r| r.opstamp == key) {
            Some(r) => r,
            None => {
                let r = crate::revterms::RevTerms::build(&searcher, &[self.fields.body_norm, self.fields.foot_norm], key)?;
                r.save(path)?;
                r
            }
        };
        let n = rev.len();
        *self.rev.write().expect("rev lock") = Some(std::sync::Arc::new(rev));
        Ok(n)
    }

    /// Pemanasan: baca berkas kamus term, fast field, dan fieldnorm ke page
    /// cache OS (bagian indeks yang disentuh setiap query, ±0,7 GB pada koleksi
    /// Syamilah) agar query pertama setelah start tidak menunggu disk.
    /// Mengembalikan jumlah byte yang dibaca.
    pub fn warm_files(&self) -> Result<u64> {
        use std::io::Read;
        let mut total = 0u64;
        let mut buf = vec![0u8; 8 << 20];
        for e in std::fs::read_dir(&self.path)?.flatten() {
            let p = e.path();
            let hot = matches!(p.extension().and_then(|x| x.to_str()), Some("term" | "fast" | "fieldnorm"));
            if !hot {
                continue;
            }
            let mut f = std::fs::File::open(&p)?;
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                total += n as u64;
            }
        }
        Ok(total)
    }

    pub fn has_rev_terms(&self) -> bool {
        let key = segments_key(&self.reader.searcher());
        self.rev.read().expect("rev lock").as_ref().is_some_and(|r| r.opstamp == key)
    }

    pub fn is_lean(&self) -> bool {
        self.fields.lean
    }

    fn with_writer<T>(&self, f: impl FnOnce(&mut IndexWriter) -> Result<T>) -> Result<T> {
        let mut guard = self.writer.lock().expect("writer lock poisoned");
        if guard.is_none() {
            *guard = Some(if self.writer_threads > 0 {
                self.index.writer_with_num_threads(self.writer_threads, self.writer_heap)?
            } else {
                self.index.writer(self.writer_heap)?
            });
        }
        f(guard.as_mut().expect("writer"))
    }

    pub fn to_document(&self, d: &SegmentDoc) -> TantivyDocument {
        let f = &self.fields;
        let mut doc = TantivyDocument::default();
        for (field, v) in [
            (f.seg_id, d.seg_id),
            (f.page_id, d.page_id),
            (f.edition_id, d.edition_id),
            (f.book_id, d.book_id),
            (f.volume_id, d.volume_id),
            (f.volume_no, d.volume_no),
            (f.page_seq, d.page_seq),
            (f.language_id, d.language_id),
            (f.madhhab_id, d.madhhab_id),
            (f.publisher_id, d.publisher_id),
            (f.death_h, d.death_h),
            (f.century_h, d.century_h),
            (f.pub_year, d.pub_year),
            (f.verified, d.verified),
            (f.access, d.access),
            (f.layer, d.layer),
            (f.added_at, d.added_at),
        ] {
            doc.add_u64(field, v);
        }
        for (field, vals) in [
            (f.chapter_ids, &d.chapter_ids),
            (f.author_ids, &d.author_ids),
            (f.category_ids, &d.category_ids),
            (f.collection_ids, &d.collection_ids),
            (f.muhaqqiq_ids, &d.muhaqqiq_ids),
        ] {
            for v in vals {
                doc.add_u64(field, *v);
            }
        }
        doc.add_text(f.title_sort, &d.title_sort);
        doc.add_text(f.author_sort, &d.author_sort);
        if f.lean {
            doc.add_text(f.body_norm, &d.body);
            if f.extended {
                for field in [f.body_exact, f.body_stem, f.body_root] {
                    doc.add_text(field, &d.body);
                }
            }
            if !d.foot.is_empty() {
                doc.add_text(f.foot_norm, &d.foot);
                if f.extended {
                    doc.add_text(f.foot_exact, &d.foot);
                }
            }
            if !d.headings.is_empty() {
                doc.add_text(f.head_norm, &d.headings);
            }
            doc.add_text(f.title_norm, &d.title_text);
            if !d.bridge.is_empty() {
                doc.add_text(f.bridge_norm, &d.bridge);
            }
            return doc;
        }
        for field in [f.body_exact, f.body_norm, f.body_rev, f.body_stem, f.body_root, f.body] {
            doc.add_text(field, &d.body);
        }
        if !d.foot.is_empty() {
            for field in [f.foot_exact, f.foot_norm, f.foot] {
                doc.add_text(field, &d.foot);
            }
        }
        if !d.headings.is_empty() {
            doc.add_text(f.head_norm, &d.headings);
        }
        doc.add_text(f.title_norm, &d.title_text);
        if !d.bridge.is_empty() {
            doc.add_text(f.bridge_norm, &d.bridge);
        }
        doc
    }

    /// Tambah dokumen (belum terlihat sampai `commit`).
    pub fn add(&self, docs: &[SegmentDoc]) -> Result<()> {
        self.with_writer(|w| {
            for d in docs {
                w.add_document(self.to_document(d))?;
            }
            Ok(())
        })
    }

    /// Hapus seluruh segmen milik sebuah edisi.
    pub fn delete_edition(&self, edition_id: u64) -> Result<()> {
        self.with_writer(|w| {
            w.delete_term(Term::from_field_u64(self.fields.edition_id, edition_id));
            Ok(())
        })
    }

    pub fn delete_all(&self) -> Result<()> {
        self.with_writer(|w| {
            w.delete_all_documents()?;
            Ok(())
        })
    }

    /// Commit lalu muat ulang reader sehingga perubahan terlihat. Payload commit
    /// sebelumnya dipertahankan: Tantivy menghapusnya bila tidak diisi ulang, dan
    /// tanpa titik lanjut itu seluruh koleksi akan diindeks lagi dari awal.
    pub fn commit(&self) -> Result<()> {
        self.with_writer(|w| {
            let payload = self.index.load_metas()?.payload;
            let mut pc = w.prepare_commit()?;
            if let Some(p) = &payload {
                pc.set_payload(p);
            }
            pc.commit()?;
            Ok(())
        })?;
        self.reader.reload()?;
        Ok(())
    }

    /// Commit dengan payload (mis. titik lanjut pengindeksan) yang tersimpan
    /// atomik bersama commit Tantivy.
    pub fn commit_with_payload(&self, payload: &str) -> Result<()> {
        self.with_writer(|w| {
            let mut pc = w.prepare_commit()?;
            pc.set_payload(payload);
            pc.commit()?;
            Ok(())
        })?;
        self.reader.reload()?;
        Ok(())
    }

    /// Payload commit terakhir.
    pub fn commit_payload(&self) -> Result<Option<String>> {
        Ok(self.index.load_metas()?.payload)
    }

    /// Gabungkan segmen kecil menjadi kelompok berukuran hingga
    /// `max_docs_per_segment` dokumen lalu bersihkan berkas usang.
    /// Mengembalikan (jumlah segmen sebelum, sesudah).
    pub fn optimize(&self, max_docs_per_segment: u32) -> Result<(usize, usize)> {
        let metas = self.index.searchable_segment_metas()?;
        let before = metas.len();
        let mut groups: Vec<Vec<tantivy::index::SegmentId>> = Vec::new();
        let mut cur: Vec<tantivy::index::SegmentId> = Vec::new();
        let mut cur_docs = 0u32;
        let mut sorted = metas;
        sorted.sort_by_key(|m| m.num_docs());
        for m in sorted {
            if m.num_docs() >= max_docs_per_segment {
                continue;
            }
            if cur_docs + m.num_docs() > max_docs_per_segment && !cur.is_empty() {
                groups.push(std::mem::take(&mut cur));
                cur_docs = 0;
            }
            cur_docs += m.num_docs();
            cur.push(m.id());
        }
        if cur.len() > 1 {
            groups.push(cur);
        }
        self.with_writer(|w| {
            for g in groups.iter().filter(|g| g.len() > 1) {
                w.merge(g).wait()?;
            }
            w.garbage_collect_files().wait()?;
            Ok(())
        })?;
        self.reader.reload()?;
        Ok((before, self.index.searchable_segment_metas()?.len()))
    }

    /// Tunggu thread merge selesai (untuk proses CLI berumur pendek).
    pub fn finish_merges(&self) -> Result<()> {
        let mut guard = self.writer.lock().expect("writer lock poisoned");
        if let Some(w) = guard.take() {
            w.wait_merging_threads()?;
        }
        Ok(())
    }

    pub fn segment_count(&self) -> usize {
        self.reader.searcher().segment_readers().len()
    }

    pub fn rollback(&self) -> Result<()> {
        self.with_writer(|w| {
            w.rollback()?;
            Ok(())
        })
    }

    /// Buang dokumen yang sudah ditambahkan tetapi belum di-commit (sisa
    /// percobaan yang gagal). Tidak membuka writer bila belum ada.
    pub fn discard_uncommitted(&self) -> Result<()> {
        if let Some(w) = self.writer.lock().expect("writer lock poisoned").as_mut() {
            w.rollback()?;
        }
        Ok(())
    }

    /// `page_id` terbesar yang sudah ter-commit di indeks.
    pub fn max_page_id(&self) -> Result<Option<u64>> {
        let mut max = None;
        for seg in self.reader.searcher().segment_readers() {
            if seg.num_docs() > 0 {
                max = max.max(Some(seg.fast_fields().u64("page_id")?.max_value()));
            }
        }
        Ok(max)
    }

    /// Buang salinan segmen (seg_id sama), pertahankan urutan.
    fn unique_segments(&self, searcher: &tantivy::Searcher, docs: Vec<(f32, DocAddress)>) -> Result<Vec<(f32, DocAddress)>> {
        let mut cols = HashMap::new();
        let mut seen = HashSet::with_capacity(docs.len());
        let mut out = Vec::with_capacity(docs.len());
        for (score, addr) in docs {
            let col = match cols.entry(addr.segment_ord) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(searcher.segment_reader(addr.segment_ord).fast_fields().u64("seg_id")?),
            };
            if col.first(addr.doc_id).is_none_or(|id| seen.insert(id)) {
                out.push((score, addr));
            }
        }
        Ok(out)
    }

    pub fn num_docs(&self) -> u64 {
        self.reader.searcher().num_docs()
    }

    pub fn disk_bytes(&self) -> u64 {
        dir_size(&self.path)
    }

    /// Jumlah segmen per edisi di indeks (untuk pemeriksaan integritas).
    pub fn count_edition(&self, edition_id: u64) -> Result<usize> {
        let q = TermQuery::new(Term::from_field_u64(self.fields.edition_id, edition_id), IndexRecordOption::Basic);
        Ok(self.reader.searcher().search(&q, &Count)?)
    }

    pub fn build_query(&self, req: &SearchRequest) -> Result<Box<dyn Query>> {
        let rev_guard = self.rev.read().expect("rev lock").clone();
        let key = segments_key(&self.reader.searcher());
        let rev = rev_guard.as_deref().filter(|r| r.opstamp == key);
        let searcher = self.reader.searcher();
        let b = Builder { fields: &self.fields, opts: &req.options, rev, searcher: Some(&searcher) };
        b.check_supported()?;
        let mut must: Vec<(Occur, Box<dyn Query>)> = vec![(Occur::Must, b.node(&req.query)?)];
        for w in &req.within {
            must.push((Occur::Must, b.node(w)?));
        }
        let mut clauses = filter_clauses(&self.fields, &req.filters, &req.options.layers, &req.access);
        if req.access.contains(&0) && self.all_public() {
            // Klausa terakhir = filter hak akses. Bila seluruh dokumen berakses
            // publik (0) dan pengguna boleh melihat publik, filter itu tidak
            // mengubah hasil; dilewati agar tidak memotong daftar posting yang
            // berisi semua dokumen (mahal pada koleksi besar).
            clauses.pop();
        }
        for q in clauses {
            must.push((Occur::Must, q));
        }
        if req.sort == SortBy::Relevance {
            for q in b.boosts(&req.query, self.proximity_affordable(&req.query)) {
                must.push((Occur::Should, q));
            }
        }
        Ok(Box::new(BooleanQuery::new(must)))
    }

    /// Semua dokumen di indeks berakses publik (nilai maksimum kolom `access` = 0).
    fn all_public(&self) -> bool {
        self.reader.searcher().segment_readers().iter().all(|seg| {
            seg.fast_fields().u64("access").map(|c| c.max_value() == 0).unwrap_or(false)
        })
    }

    /// Peningkat skor kedekatan kata (frasa ber-slop) membaca posisi untuk
    /// setiap dokumen yang cocok. Untuk kata-kata yang semuanya sangat umum
    /// (koleksi besar) biayanya ratusan ms; dilewati bila kata paling jarang
    /// pun muncul di lebih dari `PROXIMITY_MAX_DF` dokumen.
    fn proximity_affordable(&self, node: &Node) -> bool {
        let mut terms = Vec::new();
        positive_terms(node, &mut terms);
        let searcher = self.reader.searcher();
        let min_df = terms
            .iter()
            .filter(|t| t.wildcard == Wildcard::None)
            .flat_map(|t| analyze_word(&t.text, Analysis::Norm))
            .map(|w| searcher.doc_freq(&Term::from_field_text(self.fields.body_norm, &w)).unwrap_or(0))
            .min()
            .unwrap_or(0);
        min_df <= PROXIMITY_MAX_DF
    }

    pub fn search(&self, req: &SearchRequest) -> Result<SearchResponse> {
        let t0 = Instant::now();
        let offset = req.offset.min(MAX_OFFSET);
        let limit = req.limit.clamp(1, MAX_LIMIT);
        let query = self.build_query(req)?;
        let searcher = self.reader.searcher();
        let desc = req.order == SortOrder::Desc;
        let ord = if desc { Order::Desc } else { Order::Asc };
        let run = |fetch: usize, facets: bool| -> Result<(Vec<(f32, DocAddress)>, usize, Option<Facets>)> {
            let top = TopDocs::with_limit(fetch);
            let facet_c = FacetCollector::new(facets);
            Ok(match req.sort {
                SortBy::Relevance => searcher.search(&query, &(top.order_by_score(), Count, facet_c))?,
                SortBy::Title | SortBy::Author => {
                    let field = if req.sort == SortBy::Title { "title_sort" } else { "author_sort" };
                    let (d, c, f) = searcher.search(&query, &(top.order_by_string_fast_field(field, ord), Count, facet_c))?;
                    (d.into_iter().map(|(_, a)| (0.0, a)).collect(), c, f)
                }
                other => {
                    let (field, ord) = match other {
                        SortBy::DeathYear => ("death_h", ord),
                        SortBy::PubYear => ("pub_year", ord),
                        SortBy::Position => ("page_seq", ord),
                        _ => ("added_at", if desc { Order::Asc } else { Order::Desc }),
                    };
                    let (d, c, f) = searcher.search(&query, &(top.order_by_u64_field(field, ord), Count, facet_c))?;
                    (d.into_iter().map(|(_, a)| (0.0, a)).collect(), c, f)
                }
            })
        };

        // Satu segmen hanya boleh tampil sekali walaupun indeks memuat salinannya.
        // Halaman hasil dihitung dari daftar unik sejak awal, sehingga segmen tidak
        // terulang di halaman berikutnya. Indeks sehat selesai dalam satu putaran;
        // indeks berisi salinan mengambil lebih banyak dan faktornya diingat.
        let need = offset + limit;
        let mut factor = self.dup_factor.load(Ordering::Relaxed).max(1);
        let (raw, mut total, mut facets) = run(need * factor, req.facets)?;
        let mut fetched = raw.len();
        let mut docs = self.unique_segments(&searcher, raw)?;
        while docs.len() < need && fetched == need * factor && factor < MAX_DUP_FACTOR {
            factor *= 2;
            self.dup_factor.fetch_max(factor, Ordering::Relaxed);
            let (raw, _, _) = run(need * factor, false)?;
            fetched = raw.len();
            docs = self.unique_segments(&searcher, raw)?;
        }
        if fetched == total && docs.len() < total {
            // Semua kecocokan sudah terbaca: jumlah unik diketahui persis.
            total = docs.len();
            if let Some(f) = &mut facets {
                f.distinct_pages = f.distinct_pages.min(total);
            }
        }
        let docs: Vec<_> = docs.into_iter().skip(offset).take(limit).collect();
        let engine_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t1 = Instant::now();
        let hl = Highlighter::new(&req.query, &req.options, &self.fields);
        let mut hits = Vec::with_capacity(docs.len());
        for (score, addr) in docs {
            let doc: TantivyDocument = searcher.doc(addr)?;
            let u = |f| doc.get_first(f).and_then(|v| v.as_u64()).unwrap_or(0);
            let mut hit = Hit {
                seg_id: u(self.fields.seg_id),
                page_id: u(self.fields.page_id),
                edition_id: u(self.fields.edition_id),
                book_id: u(self.fields.book_id),
                volume_no: u(self.fields.volume_no),
                page_seq: u(self.fields.page_seq),
                layer: Layer::from_u64(u(self.fields.layer)),
                score,
                snippet: None,
                foot_snippet: None,
                occurrences: 0,
                cross_page: false,
            };
            if !self.fields.lean {
                let s = |f| doc.get_first(f).and_then(|v| v.as_str()).unwrap_or("").to_owned();
                fill_hit(&hl, req, &mut hit, &s(self.fields.body), &s(self.fields.foot));
            }
            hits.push(hit);
        }
        Ok(SearchResponse {
            total_segments: total,
            hits,
            facets,
            engine_ms,
            highlight_ms: t1.elapsed().as_secs_f64() * 1000.0,
            offset,
            limit,
        })
    }

    /// "Did you mean": untuk setiap kata biasa, cari term terdekat (jarak
    /// edit 1–2) dengan frekuensi dokumen tertinggi. Mengembalikan `None`
    /// jika tidak ada perbaikan yang lebih baik.
    pub fn did_you_mean(&self, node: &Node) -> Result<Option<Vec<(String, String)>>> {
        let mut terms = Vec::new();
        positive_terms(node, &mut terms);
        let searcher = self.reader.searcher();
        let field = self.fields.body_norm;
        let mut changes = Vec::new();
        for t in terms.iter().filter(|t| t.wildcard == Wildcard::None).take(8) {
            let Some(norm) = analyze_word(&t.text, Analysis::Norm).into_iter().next() else { continue };
            let len = norm.chars().count();
            if len < 3 {
                continue;
            }
            let own = searcher.doc_freq(&Term::from_field_text(field, &norm))?;
            let distance = if len <= 5 { 1 } else { 2 };
            let fq = FuzzyTermQuery::new(Term::from_field_text(field, &norm), distance, true);
            let automaton = fq.automaton()?;
            let mut freq: HashMap<Vec<u8>, u64> = HashMap::new();
            for seg in searcher.segment_readers() {
                let inv = seg.inverted_index(field)?;
                let mut stream = inv.terms().search(&automaton).into_stream()?;
                let mut n = 0;
                while stream.advance() && n < 2000 {
                    *freq.entry(stream.key().to_vec()).or_default() += stream.value().doc_freq as u64;
                    n += 1;
                }
            }
            let best = freq
                .into_iter()
                .filter(|(k, _)| k.as_slice() != norm.as_bytes())
                .max_by_key(|(_, v)| *v);
            if let Some((k, df)) = best {
                // Sarankan hanya jika jauh lebih umum daripada kata yang diketik.
                if df > own.saturating_mul(3) && df >= 2 {
                    if let Ok(s) = String::from_utf8(k) {
                        changes.push((t.text.clone(), s));
                    }
                }
            }
        }
        Ok((!changes.is_empty()).then_some(changes))
    }

    /// Kata dalam indeks yang diawali `prefix` (setelah normalisasi),
    /// diurutkan menurut frekuensi dokumen.
    pub fn term_completions(&self, prefix: &str, limit: usize) -> Result<Vec<TermSuggestion>> {
        let Some(norm) = analyze_word(prefix, Analysis::Norm).into_iter().last() else { return Ok(vec![]) };
        if norm.is_empty() {
            return Ok(vec![]);
        }
        let mut upper = norm.as_bytes().to_vec();
        upper.push(0xFF);
        let searcher = self.reader.searcher();
        let mut freq: HashMap<Vec<u8>, u64> = HashMap::new();
        for seg in searcher.segment_readers() {
            let inv = seg.inverted_index(self.fields.body_norm)?;
            let mut stream = inv.terms().range().ge(norm.as_bytes()).lt(&upper).into_stream()?;
            let mut n = 0;
            while stream.advance() && n < 5000 {
                *freq.entry(stream.key().to_vec()).or_default() += stream.value().doc_freq as u64;
                n += 1;
            }
        }
        let mut v: Vec<TermSuggestion> = freq
            .into_iter()
            .filter_map(|(k, d)| String::from_utf8(k).ok().map(|term| TermSuggestion { term, doc_freq: d }))
            .collect();
        v.sort_by(|a, b| b.doc_freq.cmp(&a.doc_freq).then(a.term.cmp(&b.term)));
        v.truncate(limit);
        Ok(v)
    }

    /// Isi cuplikan hasil dari teks sumber (indeks ramping tidak menyimpan
    /// teks). `texts`: page_id → (badan teks, catatan kaki).
    pub fn fill_snippets(&self, req: &SearchRequest, hits: &mut [Hit], texts: &HashMap<u64, (String, String)>) {
        let hl = Highlighter::new(&req.query, &req.options, &self.fields);
        for h in hits.iter_mut() {
            if let Some((body, foot)) = texts.get(&h.page_id) {
                fill_hit(&hl, req, h, body, foot);
            }
        }
    }

    /// Highlight seluruh teks halaman untuk tampilan pembaca.
    pub fn highlighter(&self, node: &Node, opts: &SearchOptions) -> Highlighter {
        Highlighter::new(node, opts, &self.fields)
    }
}

fn fill_hit(hl: &Highlighter, req: &SearchRequest, hit: &mut Hit, body: &str, foot: &str) {
    let words = req.snippet_words.clamp(4, 80);
    let body_sn = if req.options.in_body || req.options.in_headings { hl.snippet(body, words) } else { None };
    let foot_sn = if req.options.in_footnotes && !foot.is_empty() { hl.snippet(foot, words) } else { None };
    let occurrences = body_sn.as_ref().map_or(0, |x| x.1) + foot_sn.as_ref().map_or(0, |x| x.1);
    hit.cross_page = req.options.cross_page && occurrences == 0;
    hit.occurrences = occurrences;
    hit.snippet = body_sn.map(|x| x.0).or_else(|| {
        // Tanpa kecocokan pada badan teks (mis. cocok di judul bab atau
        // lintas halaman): tampilkan awal halaman.
        let toks = maktab_text::tokenize(body);
        let end = toks.get(words * 2).map_or(body.len(), |t| t.end);
        (!body.is_empty()).then(|| Snippet {
            fragments: vec![crate::highlight::Fragment { text: body[..end].to_owned(), hl: false }],
            truncated_start: false,
            truncated_end: end < body.len(),
        })
    });
    hit.foot_snippet = foot_sn.map(|x| x.0);
}

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| match e.metadata() {
                    Ok(m) if m.is_dir() => dir_size(&e.path()),
                    Ok(m) => m.len(),
                    Err(_) => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}
