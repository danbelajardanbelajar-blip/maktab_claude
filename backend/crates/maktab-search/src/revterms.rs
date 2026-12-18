//! Kamus kata terbalik untuk pencarian akhiran (`*كلمة`) pada indeks yang tidak
//! memiliki field kata terbalik (profil ramping).
//!
//! Semua term unik dari field teks dibaca sekali, dibalik per karakter, lalu
//! disimpan sebagai FST (term terbalik → jumlah dokumen). Akhiran menjadi
//! awalan pada kamus ini, sehingga pencariannya cepat (automaton berprefiks)
//! dan hasilnya diperluas ke term asli untuk `TermSetQuery`.
//!
//! Kamus terikat pada `opstamp` commit indeks; bila indeks berubah, kamus
//! dianggap usang dan pencarian akhiran kembali ke regex atas kamus term.

use std::path::Path;
use tantivy::Searcher;
use tantivy::schema::Field;
use tantivy_fst::{IntoStreamer, Map, MapBuilder, Regex, Streamer};

pub struct RevTerms {
    map: Map<Vec<u8>>,
    pub opstamp: u64,
}

fn reverse_str(s: &str) -> String {
    s.chars().rev().collect()
}

/// Gabungkan dua daftar terurut (kunci unik) sambil menjumlahkan nilai.
fn merge_sorted(a: Vec<(Box<[u8]>, u64)>, b: Vec<(Box<[u8]>, u64)>) -> Vec<(Box<[u8]>, u64)> {
    let mut out = Vec::with_capacity(a.len().max(b.len()));
    let (mut ia, mut ib) = (a.into_iter().peekable(), b.into_iter().peekable());
    loop {
        match (ia.peek(), ib.peek()) {
            (Some(x), Some(y)) => match x.0.cmp(&y.0) {
                std::cmp::Ordering::Less => out.push(ia.next().expect("peeked")),
                std::cmp::Ordering::Greater => out.push(ib.next().expect("peeked")),
                std::cmp::Ordering::Equal => {
                    let (k, v1) = ia.next().expect("peeked");
                    let (_, v2) = ib.next().expect("peeked");
                    out.push((k, v1 + v2));
                }
            },
            (Some(_), None) => out.extend(ia.by_ref()),
            (None, Some(_)) => out.extend(ib.by_ref()),
            (None, None) => break,
        }
    }
    out
}

impl RevTerms {
    /// Bangun dari seluruh segmen. Puncak memori ≈ term unik + satu segmen.
    pub fn build(searcher: &Searcher, fields: &[Field], opstamp: u64) -> tantivy::Result<Self> {
        let mut acc: Vec<(Box<[u8]>, u64)> = Vec::new();
        for seg in searcher.segment_readers() {
            let mut cur: Vec<(Box<[u8]>, u64)> = Vec::new();
            for f in fields {
                let inv = seg.inverted_index(*f)?;
                let mut stream = inv.terms().stream()?;
                while stream.advance() {
                    if let Ok(t) = std::str::from_utf8(stream.key()) {
                        cur.push((reverse_str(t).into_bytes().into_boxed_slice(), stream.value().doc_freq as u64));
                    }
                }
            }
            cur.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            cur.dedup_by(|b, a| {
                if a.0 == b.0 {
                    a.1 += b.1;
                    true
                } else {
                    false
                }
            });
            acc = merge_sorted(acc, cur);
        }
        let mut b = MapBuilder::memory();
        for (k, v) in &acc {
            b.insert(k, *v).map_err(|e| tantivy::TantivyError::InternalError(e.to_string()))?;
        }
        let bytes = b.into_inner().map_err(|e| tantivy::TantivyError::InternalError(e.to_string()))?;
        let map = Map::from_bytes(bytes).map_err(|e| tantivy::TantivyError::InternalError(e.to_string()))?;
        Ok(Self { map, opstamp })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        let mut data = self.opstamp.to_le_bytes().to_vec();
        data.extend_from_slice(&self.map.as_fst().to_vec());
        std::fs::write(&tmp, data)?;
        std::fs::rename(tmp, path)
    }

    pub fn load(path: &Path) -> Option<Self> {
        let data = std::fs::read(path).ok()?;
        if data.len() < 8 {
            return None;
        }
        let opstamp = u64::from_le_bytes(data[..8].try_into().ok()?);
        let map = Map::from_bytes(data[8..].to_vec()).ok()?;
        Some(Self { map, opstamp })
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Term asli yang berakhiran sesuai `reversed_pattern` (regex atas kunci
    /// terbalik, mis. `نيتال.*`). `Err(n)` bila lebih dari `cap` term cocok.
    pub fn expand(&self, reversed_pattern: &str, cap: usize) -> Result<Vec<String>, usize> {
        let Ok(re) = Regex::new(reversed_pattern) else { return Ok(vec![]) };
        let mut stream = self.map.search(re).into_stream();
        let mut out = Vec::new();
        while let Some((k, _)) = stream.next() {
            if out.len() >= cap {
                return Err(out.len());
            }
            if let Ok(s) = std::str::from_utf8(k) {
                out.push(reverse_str(s));
            }
        }
        Ok(out)
    }
}
