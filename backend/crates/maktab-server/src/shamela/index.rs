//! Pengindeksan koleksi Syamilah ke indeks MAKTAB (profil ramping).
//!
//! - Membaca tabel `pages` berurutan menurut `rowid` (pemindaian berurutan,
//!   paling hemat I/O) dalam batch.
//! - Commit berkala; titik lanjut (`last_rowid`) disimpan sebagai payload
//!   commit Tantivy sehingga atomik dengan isi indeks. Setelah server mati,
//!   jeda, atau batal, pengindeksan dilanjutkan dari commit terakhir.
//! - Kitab yang sudah ter-commit langsung dapat dicari.

use super::{PAGE_COLS, PageRow, Shamela, split_page};
use crate::jobs::JobCtl;
use crate::state::AppState;
use maktab_search::{SearchEngine, SegmentDoc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const BATCH: i64 = 2000;
const COMMIT_EVERY_PAGES: u64 = 300_000;
const COMMIT_EVERY: Duration = Duration::from_secs(300);
const BRIDGE_WORDS: usize = 12;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Progress {
    #[serde(default)]
    pub last_rowid: i64,
    #[serde(default)]
    pub pages: u64,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub max_rowid: i64,
}

pub fn read_progress(engine: &SearchEngine) -> Progress {
    engine
        .commit_payload()
        .ok()
        .flatten()
        .and_then(|p| serde_json::from_str(&p).ok())
        .unwrap_or_default()
}

/// Judul bab per halaman untuk satu kitab: seq → judul-judul.
fn book_titles(c: &rusqlite::Connection, book: i64) -> rusqlite::Result<HashMap<i64, Vec<String>>> {
    let mut st = c.prepare_cached("SELECT id, tit FROM titles WHERE book_id = ?1")?;
    let mut m: HashMap<i64, Vec<String>> = HashMap::new();
    let rows = st.query_map([book], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)))?;
    for row in rows {
        let (id, t) = row?;
        if let Some(t) = t {
            m.entry(id).or_default().push(t);
        }
    }
    Ok(m)
}

struct Builder<'a> {
    src: &'a Shamela,
    titles_book: i64,
    titles: HashMap<i64, Vec<String>>,
}

impl Builder<'_> {
    fn doc(&mut self, c: &rusqlite::Connection, p: &PageRow, next: Option<&PageRow>) -> rusqlite::Result<SegmentDoc> {
        if self.titles_book != p.book_id {
            self.titles = book_titles(c, p.book_id)?;
            self.titles_book = p.book_id;
        }
        let cat = &self.src.catalog;
        let book = cat.book(p.book_id);
        let author = book.and_then(|b| cat.author(b.author));
        let death = author.and_then(|a| a.death_h).unwrap_or(0).max(0) as u64;
        let text = split_page(&p.nass);
        let bridge = match next.filter(|n| n.book_id == p.book_id && n.seq > p.seq) {
            Some(n) => {
                let nt = split_page(&n.nass);
                format!(
                    "{} {}",
                    crate::indexer::edge_words(&text.body, BRIDGE_WORDS, true),
                    crate::indexer::edge_words(&nt.body, BRIDGE_WORDS, false)
                )
            }
            None => String::new(),
        };
        let title = book.map(|b| b.title.clone()).unwrap_or_default();
        let author_name = author.map(|a| a.name.clone()).unwrap_or_default();
        Ok(SegmentDoc {
            seg_id: (p.rowid as u64) * 4,
            page_id: p.rowid as u64,
            edition_id: p.book_id as u64,
            book_id: p.book_id as u64,
            volume_id: (p.book_id as u64) * 10_000 + p.part.clamp(0, 9_999) as u64,
            volume_no: p.part.max(0) as u64,
            page_seq: p.seq.max(0) as u64,
            author_ids: book.map(|b| vec![b.author.max(0) as u64]).unwrap_or_default(),
            category_ids: book.map(|b| vec![b.category.max(0) as u64]).unwrap_or_default(),
            death_h: death,
            century_h: crate::indexer::century_of(death),
            access: 0,
            layer: 0,
            added_at: p.book_id as u64,
            title_sort: book.map(|b| b.label.clone()).unwrap_or_default(),
            author_sort: author.map(|a| a.label.clone()).unwrap_or_default(),
            foot: text.foot_joined(),
            body: text.body,
            headings: self.titles.get(&p.seq).map(|v| v.join(" \n ")).unwrap_or_default(),
            title_text: format!("{title} {author_name}"),
            bridge,
            ..Default::default()
        })
    }
}

/// Muat atau bangun kamus kata terbalik (pencarian akhiran cepat).
pub async fn refresh_rev_terms(state: &AppState) {
    let Some(src) = state.shamela.clone() else { return };
    let path = src.index_dir.with_file_name("rev_terms.fst");
    let engine = state.engine();
    let t = Instant::now();
    match tokio::task::spawn_blocking(move || engine.ensure_rev_terms(&path)).await {
        Ok(Ok(n)) => {
            tracing::info!(terms = n, ms = t.elapsed().as_millis() as u64, "kamus kata terbalik siap");
            state.caches.search.invalidate_all();
        }
        Ok(Err(e)) => tracing::error!(error = %e, "gagal membangun kamus kata terbalik"),
        Err(e) => tracing::error!(error = %e, "gagal membangun kamus kata terbalik"),
    }
}

/// Pemanasan setelah start: muat bagian indeks yang sering disentuh ke page
/// cache, lalu jalankan beberapa pencarian kata umum (tanpa menyimpan log).
pub async fn warm_up(state: &AppState) {
    let engine = state.engine();
    let t = Instant::now();
    let res = tokio::task::spawn_blocking(move || {
        let bytes = engine.warm_files()?;
        let opts = maktab_search::SearchOptions::default();
        for q in ["الله", "قال", "الصلاة", "رسول الله", "\"إنما الأعمال بالنيات\"", "*ات"] {
            let Ok(node) = maktab_search::query::parse(q) else { continue };
            let req = maktab_search::SearchRequest {
                query: node,
                within: vec![],
                options: opts.clone(),
                filters: Default::default(),
                access: vec![0],
                sort: maktab_search::SortBy::Relevance,
                order: maktab_search::SortOrder::Asc,
                offset: 0,
                limit: 20,
                facets: true,
                snippet_words: 18,
            };
            let _ = engine.search(&req);
        }
        anyhow::Ok(bytes)
    })
    .await;
    match res {
        Ok(Ok(b)) => tracing::info!(mb = b / 1_000_000, ms = t.elapsed().as_millis() as u64, "pemanasan indeks selesai"),
        Ok(Err(e)) => tracing::warn!(error = %e, "pemanasan indeks gagal"),
        Err(e) => tracing::warn!(error = %e, "pemanasan indeks gagal"),
    }
}

/// Jalankan/lanjutkan pengindeksan. `reset`: hapus indeks dan mulai dari awal.
pub async fn run(state: &AppState, ctl: &JobCtl, reset: bool) -> anyhow::Result<Value> {
    let src = state.shamela.clone().ok_or_else(|| anyhow::anyhow!("SHAMELA_DB tidak dikonfigurasi"))?;
    let engine = state.engine();
    if reset {
        let e = engine.clone();
        tokio::task::spawn_blocking(move || {
            e.delete_all()?;
            e.commit_with_payload(&serde_json::to_string(&Progress::default())?)?;
            anyhow::Ok(())
        })
        .await??;
        state.bump_generation();
    }
    let mut prog = read_progress(&engine);
    let s2 = src.clone();
    let max_rowid: i64 = s2.run(|c| c.query_row("SELECT COALESCE(max(rowid), 0) FROM pages", [], |r| r.get(0))).await?;
    prog.max_rowid = max_rowid;
    if prog.done && prog.last_rowid >= max_rowid {
        return Ok(json!({"status": "sudah lengkap", "pages": prog.pages}));
    }
    prog.done = false;
    tracing::info!(from_rowid = prog.last_rowid, max_rowid, pages = prog.pages, "pengindeksan Syamilah dimulai/dilanjutkan");
    let started = Instant::now();
    let mut since_commit = 0u64;
    let mut last_commit = Instant::now();
    let mut carry: Option<PageRow> = None;
    let mut builder_state = (0i64, HashMap::new());
    let mut cursor = prog.last_rowid;
    // Hanya untuk uji/benchmark: berhenti setelah N halaman (kemajuan tersimpan).
    let max_pages: Option<u64> = std::env::var("SHAMELA_INDEX_MAX_PAGES").ok().and_then(|v| v.parse().ok());

    let commit = |engine: Arc<SearchEngine>, p: Progress| async move {
        let payload = serde_json::to_string(&p)?;
        tokio::task::spawn_blocking(move || engine.commit_with_payload(&payload)).await??;
        anyhow::Ok(())
    };

    loop {
        let rate = prog.pages as f64 / started.elapsed().as_secs_f64().max(1.0);
        let text = format!(
            "Halaman terindeks: {} — rowid {}/{} ({:.0} hlm/detik)",
            prog.pages, prog.last_rowid, max_rowid, rate
        );
        if let Err(e) = ctl.checkpoint((prog.last_rowid as f64 / max_rowid.max(1) as f64) as f32, &text).await {
            // Jeda → batal/mati: simpan kemajuan yang sudah ada.
            commit(engine.clone(), prog.clone()).await?;
            state.bump_generation();
            return Err(e);
        }
        let s = src.clone();
        let e = engine.clone();
        let from = cursor;
        let held = carry.take();
        let (bt, titles) = std::mem::take(&mut builder_state);
        let res = tokio::task::spawn_blocking(move || {
            s.pool.with(|c| {
                let mut st = c.prepare_cached(&format!("SELECT {PAGE_COLS} FROM pages WHERE rowid > ?1 ORDER BY rowid LIMIT ?2"))?;
                let rows: Vec<PageRow> = st.query_map([from, BATCH], PageRow::from_row)?.collect::<rusqlite::Result<_>>()?;
                let read_to = rows.last().map(|r| r.rowid);
                let mut all: Vec<PageRow> = held.into_iter().chain(rows).collect();
                let at_end = read_to.is_none();
                // Halaman terakhir ditahan sampai halaman berikutnya terbaca (jembatan lintas halaman).
                let keep = if at_end { None } else { all.pop() };
                let mut b = Builder { src: &s, titles_book: bt, titles };
                let mut docs = Vec::with_capacity(all.len());
                for i in 0..all.len() {
                    let next = all.get(i + 1).or(keep.as_ref());
                    docs.push(b.doc(c, &all[i], next)?);
                }
                let last_added = all.last().map(|p| p.rowid);
                Ok((docs, keep, read_to, last_added, (b.titles_book, b.titles)))
            })
            .and_then(|(docs, keep, read_to, last_added, bst)| {
                e.add(&docs)?;
                Ok((docs.len() as u64, keep, read_to, last_added, bst))
            })
        })
        .await??;
        let (n, keep, read_to, last_added, bst) = res;
        builder_state = bst;
        carry = keep;
        prog.pages += n;
        since_commit += n;
        if let Some(r) = last_added {
            prog.last_rowid = r;
        }
        let finished = read_to.is_none();
        if let Some(r) = read_to {
            cursor = r;
        }
        let limit_hit = max_pages.is_some_and(|m| prog.pages >= m);
        if limit_hit && !finished {
            commit(engine.clone(), prog.clone()).await?;
            state.bump_generation();
            tracing::info!(pages = prog.pages, "batas SHAMELA_INDEX_MAX_PAGES tercapai (mode uji)");
            break;
        }
        if finished {
            prog.done = true;
            commit(engine.clone(), prog.clone()).await?;
            state.bump_generation();
            break;
        }
        if since_commit >= COMMIT_EVERY_PAGES || last_commit.elapsed() >= COMMIT_EVERY {
            commit(engine.clone(), prog.clone()).await?;
            state.bump_generation();
            tracing::info!(pages = prog.pages, rowid = prog.last_rowid, "commit indeks Syamilah");
            since_commit = 0;
            last_commit = Instant::now();
        }
    }
    refresh_rev_terms(state).await;
    let secs = started.elapsed().as_secs_f64();
    Ok(json!({
        "pages": prog.pages,
        "seconds": secs.round(),
        "pages_per_sec": (prog.pages as f64 / secs.max(1.0)).round(),
        "index_bytes": engine.disk_bytes(),
    }))
}
