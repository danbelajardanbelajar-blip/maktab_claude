//! Pembangunan indeks dari PostgreSQL.
//!
//! - `edition_docs`: bangun dokumen segmen untuk satu edisi.
//! - `process_outbox`: pembaruan inkremental (transactional outbox).
//! - `rebuild_all`: reindex penuh ke direktori versi baru lalu tukar secara
//!   atomik (zero-downtime). Pencarian tetap melayani indeks lama selama
//!   pembangunan berlangsung.

use crate::auth::ACCESS_UNPUBLISHED;
use crate::state::AppState;
use anyhow::Context;
use maktab_search::{SearchEngine, SegmentDoc};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Jumlah kata di ujung/awal halaman untuk jembatan lintas halaman.
const BRIDGE_WORDS: usize = 12;

#[derive(FromRow)]
struct EditionMeta {
    edition_id: i64,
    book_id: i64,
    title: String,
    alt_titles: Vec<String>,
    popular_name: Option<String>,
    status: String,
    access_level: i16,
    verification: String,
    language_id: Option<i16>,
    madhhab_id: Option<i16>,
    publisher_id: Option<i64>,
    year_ce: Option<i32>,
    has_layers: bool,
    added_at: chrono::DateTime<chrono::Utc>,
    author_ids: Vec<i64>,
    author_names: Vec<String>,
    death_h: Option<i32>,
    category_ids: Vec<i64>,
    collection_ids: Vec<i64>,
    muhaqqiq_ids: Vec<i64>,
}

#[derive(FromRow)]
struct PageRow {
    id: i64,
    volume_id: i64,
    volume_no: i32,
    seq: i32,
    chapter_id: Option<i64>,
    text: String,
    footnotes: String,
}

#[derive(FromRow)]
struct ChapterRow {
    id: i64,
    title: String,
    path: Vec<i64>,
}

#[derive(FromRow)]
struct SegRow {
    page_id: i64,
    layer: i16,
    text: String,
}

fn verification_code(v: &str) -> u64 {
    match v {
        "verified" => 3,
        "in_review" => 2,
        "ocr_unverified" => 4,
        _ => 1,
    }
}

pub fn century_of(death_h: u64) -> u64 {
    if death_h == 0 { 0 } else { (death_h - 1) / 100 + 1 }
}

pub fn edge_words(text: &str, n: usize, tail: bool) -> String {
    let toks = maktab_text::tokenize(text);
    if toks.is_empty() {
        return String::new();
    }
    let slice = if tail { &toks[toks.len().saturating_sub(n)..] } else { &toks[..n.min(toks.len())] };
    slice.iter().map(|t| &text[t.start..t.end]).collect::<Vec<_>>().join(" ")
}

/// Bangun semua dokumen segmen untuk satu edisi. Mengembalikan `None` jika
/// edisi sudah tidak ada (dihapus).
pub async fn edition_docs(db: &PgPool, edition_id: i64) -> anyhow::Result<Option<(Vec<SegmentDoc>, String)>> {
    let meta: Option<EditionMeta> = sqlx::query_as(
        r#"
        SELECT e.id AS edition_id, b.id AS book_id, b.title, b.alt_titles, b.popular_name, b.status,
               b.access_level, e.verification, b.language_id, b.madhhab_id, e.publisher_id, e.year_ce,
               e.has_layers, b.created_at AS added_at,
               COALESCE(ARRAY(SELECT ba.person_id FROM book_authors ba WHERE ba.book_id = b.id ORDER BY ba.ord), '{}') AS author_ids,
               COALESCE(ARRAY(SELECT p.name FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = b.id ORDER BY ba.ord), '{}') AS author_names,
               (SELECT p.death_h FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = b.id ORDER BY ba.ord LIMIT 1) AS death_h,
               COALESCE(ARRAY(
                   WITH RECURSIVE up AS (
                       SELECT c.id, c.parent_id FROM categories c JOIN book_categories bc ON bc.category_id = c.id WHERE bc.book_id = b.id
                       UNION SELECT c.id, c.parent_id FROM categories c JOIN up ON c.id = up.parent_id
                   ) SELECT DISTINCT id FROM up), '{}') AS category_ids,
               COALESCE(ARRAY(SELECT cb.collection_id FROM collection_books cb JOIN collections co ON co.id = cb.collection_id
                              WHERE cb.book_id = b.id AND cb.source = 0 AND co.owner_id IS NULL), '{}') AS collection_ids,
               COALESCE(ARRAY(SELECT ec.person_id FROM edition_contributors ec WHERE ec.edition_id = e.id AND ec.role = 'muhaqqiq'), '{}') AS muhaqqiq_ids
        FROM editions e JOIN books b ON b.id = e.book_id
        WHERE e.id = $1
        "#,
    )
    .bind(edition_id)
    .fetch_optional(db)
    .await
    .context("edition meta")?;
    let Some(m) = meta else { return Ok(None) };

    let pages: Vec<PageRow> = sqlx::query_as(
        r#"
        SELECT p.id, p.volume_id, v.number AS volume_no, p.seq, p.chapter_id, p.text,
               COALESCE((SELECT string_agg(COALESCE(f.marker || ' ', '') || f.text, E'\n' ORDER BY f.ord)
                         FROM footnotes f WHERE f.page_id = p.id), '') AS footnotes
        FROM pages p JOIN volumes v ON v.id = p.volume_id
        WHERE p.edition_id = $1 ORDER BY p.seq
        "#,
    )
    .bind(edition_id)
    .fetch_all(db)
    .await
    .context("pages")?;

    let chapters: Vec<ChapterRow> = sqlx::query_as("SELECT id, title, path FROM chapters WHERE edition_id = $1")
        .bind(edition_id)
        .fetch_all(db)
        .await?;
    let ch_title: HashMap<i64, &str> = chapters.iter().map(|c| (c.id, c.title.as_str())).collect();
    let ch_path: HashMap<i64, &Vec<i64>> = chapters.iter().map(|c| (c.id, &c.path)).collect();

    let mut layered: HashMap<i64, Vec<SegRow>> = HashMap::new();
    if m.has_layers {
        let segs: Vec<SegRow> =
            sqlx::query_as("SELECT s.page_id, s.layer, s.text FROM text_segments s JOIN pages p ON p.id = s.page_id WHERE p.edition_id = $1 ORDER BY s.page_id, s.ord")
                .bind(edition_id)
                .fetch_all(db)
                .await?;
        for s in segs {
            layered.entry(s.page_id).or_default().push(s);
        }
    }

    let access = if m.status == "published" { m.access_level.max(0) as u64 } else { ACCESS_UNPUBLISHED };
    let death_h = m.death_h.unwrap_or(0).max(0) as u64;
    let mut title_text = m.title.clone();
    for t in m.alt_titles.iter().chain(m.popular_name.iter()).chain(m.author_names.iter()) {
        title_text.push(' ');
        title_text.push_str(t);
    }
    let title_sort = maktab_text::normalize::normalize_label(&m.title);
    let author_sort = m.author_names.first().map(|a| maktab_text::normalize::normalize_label(a)).unwrap_or_default();
    let u = |v: i64| v.max(0) as u64;

    let mut hasher = Sha256::new();
    hasher.update(format!("{}|{}|{}|{}|{:?}", m.title, m.status, m.access_level, m.verification, m.author_ids));
    let mut docs = Vec::with_capacity(pages.len());
    for (i, p) in pages.iter().enumerate() {
        hasher.update(p.text.as_bytes());
        hasher.update(p.footnotes.as_bytes());
        let (chapter_ids, headings) = match p.chapter_id {
            Some(cid) => {
                let mut ids: Vec<u64> = ch_path.get(&cid).map(|v| v.iter().map(|x| u(*x)).collect()).unwrap_or_default();
                ids.push(u(cid));
                let heads = ids.iter().filter_map(|id| ch_title.get(&(*id as i64)).copied()).collect::<Vec<_>>().join(" — ");
                (ids, heads)
            }
            None => (vec![], String::new()),
        };
        let bridge = match pages.get(i + 1) {
            Some(next) => format!("{} {}", edge_words(&p.text, BRIDGE_WORDS, true), edge_words(&next.text, BRIDGE_WORDS, false)),
            None => String::new(),
        };
        let base = SegmentDoc {
            seg_id: u(p.id) * 4,
            page_id: u(p.id),
            edition_id: u(m.edition_id),
            book_id: u(m.book_id),
            volume_id: u(p.volume_id),
            volume_no: p.volume_no.max(0) as u64,
            page_seq: p.seq.max(0) as u64,
            chapter_ids,
            author_ids: m.author_ids.iter().map(|x| u(*x)).collect(),
            category_ids: m.category_ids.iter().map(|x| u(*x)).collect(),
            collection_ids: m.collection_ids.iter().map(|x| u(*x)).collect(),
            muhaqqiq_ids: m.muhaqqiq_ids.iter().map(|x| u(*x)).collect(),
            language_id: m.language_id.unwrap_or(0).max(0) as u64,
            madhhab_id: m.madhhab_id.unwrap_or(0).max(0) as u64,
            publisher_id: m.publisher_id.map(u).unwrap_or(0),
            death_h,
            century_h: century_of(death_h),
            pub_year: m.year_ce.unwrap_or(0).max(0) as u64,
            verified: verification_code(&m.verification),
            access,
            layer: 0,
            added_at: m.added_at.timestamp().max(0) as u64,
            title_sort: title_sort.clone(),
            author_sort: author_sort.clone(),
            body: p.text.clone(),
            foot: p.footnotes.clone(),
            headings,
            title_text: title_text.clone(),
            bridge,
        };
        match layered.get(&p.id) {
            Some(segs) if !segs.is_empty() => {
                // Gabungkan teks per lapisan; catatan kaki ikut lapisan pertama.
                let mut by_layer: Vec<(i16, String)> = Vec::new();
                for s in segs {
                    match by_layer.iter_mut().find(|(l, _)| *l == s.layer) {
                        Some((_, t)) => {
                            t.push('\n');
                            t.push_str(&s.text);
                        }
                        None => by_layer.push((s.layer, s.text.clone())),
                    }
                }
                for (k, (layer, text)) in by_layer.into_iter().enumerate() {
                    let mut d = base.clone();
                    d.seg_id = u(p.id) * 4 + layer.clamp(1, 3) as u64;
                    d.layer = layer.clamp(1, 3) as u64;
                    d.body = text;
                    if k > 0 {
                        d.foot.clear();
                    }
                    docs.push(d);
                }
            }
            _ => docs.push(base),
        }
    }
    Ok(Some((docs, hex::encode(hasher.finalize()))))
}

async fn record_state(db: &PgPool, edition_id: i64, version: i64, count: usize, hash: &str) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO edition_index_state (edition_id, index_version, segment_count, content_hash, indexed_at)
         VALUES ($1,$2,$3,$4, now())
         ON CONFLICT (edition_id) DO UPDATE SET index_version = $2, segment_count = $3, content_hash = $4, indexed_at = now()",
    )
    .bind(edition_id)
    .bind(version as i32)
    .bind(count as i32)
    .bind(hash)
    .execute(db)
    .await?;
    Ok(())
}

/// Indeks ulang satu edisi pada engine tertentu (tanpa commit).
pub async fn index_edition_into(db: &PgPool, engine: &SearchEngine, edition_id: i64) -> anyhow::Result<Option<(usize, String)>> {
    let built = edition_docs(db, edition_id).await?;
    engine.delete_edition(edition_id as u64)?;
    match built {
        Some((docs, hash)) => {
            let n = docs.len();
            engine.add(&docs)?;
            Ok(Some((n, hash)))
        }
        None => Ok(None),
    }
}

/// Proses outbox: ambil sekumpulan perubahan, indeks ulang edisi terkait,
/// commit sekali, lalu hapus baris outbox yang sudah diproses.
/// Idempoten: memproses edisi yang sama dua kali menghasilkan indeks sama.
pub async fn process_outbox(state: &AppState, max_editions: i64) -> anyhow::Result<usize> {
    let rows: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT edition_id, max(id) FROM index_outbox GROUP BY edition_id ORDER BY min(id) LIMIT $1",
    )
    .bind(max_editions)
    .fetch_all(&state.db)
    .await?;
    if rows.is_empty() {
        return Ok(0);
    }
    let engine = state.engine();
    let version = state.active_index_version.load(Ordering::SeqCst) as i64;
    let building = BUILDING.lock().await.clone();
    let mut states = Vec::new();
    for (edition_id, _) in &rows {
        let r = index_edition_into(&state.db, &engine, *edition_id).await?;
        if let Some(b) = &building {
            // Reindex penuh sedang berjalan: terapkan juga ke indeks baru agar
            // perubahan tidak hilang saat pertukaran.
            index_edition_into(&state.db, b, *edition_id).await?;
        }
        states.push((*edition_id, r));
    }
    let eng = engine.clone();
    tokio::task::spawn_blocking(move || eng.commit()).await??;
    for (edition_id, max_id) in &rows {
        sqlx::query("DELETE FROM index_outbox WHERE edition_id = $1 AND id <= $2")
            .bind(edition_id)
            .bind(max_id)
            .execute(&state.db)
            .await?;
    }
    for (edition_id, r) in states {
        match r {
            Some((n, hash)) => record_state(&state.db, edition_id, version, n, &hash).await?,
            None => {
                sqlx::query("DELETE FROM edition_index_state WHERE edition_id = $1").bind(edition_id).execute(&state.db).await?;
            }
        }
    }
    state.bump_generation();
    Ok(rows.len())
}

/// Indeks yang sedang dibangun (reindex penuh), bila ada.
pub static BUILDING: tokio::sync::Mutex<Option<Arc<SearchEngine>>> = tokio::sync::Mutex::const_new(None);

pub fn version_dir(state: &AppState, version: i64) -> std::path::PathBuf {
    state.cfg.index_root().join(format!("v{version}"))
}

/// Reindex penuh ke versi baru lalu aktifkan.
pub async fn rebuild_all(state: &AppState, ctl: &crate::jobs::JobCtl) -> anyhow::Result<serde_json::Value> {
    let new_version: i64 = sqlx::query_scalar("SELECT COALESCE(max(version), 0) + 1 FROM index_versions").fetch_one(&state.db).await?;
    sqlx::query("INSERT INTO index_versions (version, schema_version, status) VALUES ($1, $2, 'building')")
        .bind(new_version as i32)
        .bind(maktab_search::schema::SCHEMA_VERSION as i32)
        .execute(&state.db)
        .await?;
    let dir = version_dir(state, new_version);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).ok();
    }
    let heap = state.cfg.index_writer_heap_mb * 1024 * 1024;
    let engine = Arc::new(SearchEngine::open(&dir, heap)?);
    *BUILDING.lock().await = Some(engine.clone());

    let result = async {
        let editions: Vec<i64> = sqlx::query_scalar("SELECT id FROM editions ORDER BY id").fetch_all(&state.db).await?;
        let total = editions.len().max(1);
        let mut segs = 0usize;
        let mut pending = 0usize;
        let mut states = Vec::new();
        for (i, eid) in editions.iter().enumerate() {
            ctl.checkpoint(i as f32 / total as f32, &format!("Edisi {}/{}", i + 1, total)).await?;
            if let Some((n, hash)) = index_edition_into(&state.db, &engine, *eid).await? {
                segs += n;
                pending += n;
                states.push((*eid, n, hash));
            }
            if pending >= state.cfg.index_batch_size * 10 {
                let e = engine.clone();
                tokio::task::spawn_blocking(move || e.commit()).await??;
                pending = 0;
            }
        }
        let e = engine.clone();
        tokio::task::spawn_blocking(move || e.commit()).await??;
        ctl.checkpoint(0.97, "Menggabungkan segmen indeks").await?;
        let e = engine.clone();
        tokio::task::spawn_blocking(move || e.optimize(1_000_000)).await??;
        anyhow::Ok((editions.len(), segs, states))
    }
    .await;

    *BUILDING.lock().await = None;
    let (editions, segs, states) = match result {
        Ok(r) => r,
        Err(e) => {
            let _ = engine.rollback();
            drop(engine);
            sqlx::query("UPDATE index_versions SET status = 'failed' WHERE version = $1").bind(new_version as i32).execute(&state.db).await?;
            std::fs::remove_dir_all(&dir).ok();
            return Err(e);
        }
    };

    // Aktivasi atomik.
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE index_versions SET status = 'retired' WHERE status = 'active'").execute(&mut *tx).await?;
    sqlx::query("UPDATE index_versions SET status = 'active', activated_at = now(), doc_count = $2 WHERE version = $1")
        .bind(new_version as i32)
        .bind(segs as i64)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let old = state.search.swap(engine);
    let old_version = state.active_index_version.swap(new_version as u64, Ordering::SeqCst);
    for (eid, n, hash) in states {
        record_state(&state.db, eid, new_version, n, &hash).await?;
    }
    state.bump_generation();
    // Direktori lama dihapus setelah semua pembaca lama selesai.
    let old_dir = old.path.clone();
    drop(old);
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        if old_version > 0 && old_dir.exists() {
            if let Err(e) = std::fs::remove_dir_all(&old_dir) {
                tracing::warn!(error = %e, dir = %old_dir.display(), "direktori indeks lama belum dapat dihapus");
            }
        }
    });
    Ok(serde_json::json!({ "version": new_version, "editions": editions, "segments": segs }))
}

/// Periksa integritas: bandingkan jumlah segmen per edisi di indeks dengan
/// catatan, dan hash konten dengan database. Edisi yang tidak cocok
/// dijadwalkan ulang (repair) lewat outbox.
pub async fn integrity_check(state: &AppState, repair: bool) -> anyhow::Result<serde_json::Value> {
    let engine = state.engine();
    let editions: Vec<i64> = sqlx::query_scalar("SELECT id FROM editions ORDER BY id").fetch_all(&state.db).await?;
    let recorded: HashMap<i64, (i32, String)> =
        sqlx::query_as::<_, (i64, i32, String)>("SELECT edition_id, segment_count, content_hash FROM edition_index_state")
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .map(|(e, c, h)| (e, (c, h)))
            .collect();
    let mut mismatched = Vec::new();
    for eid in &editions {
        let in_index = engine.count_edition(*eid as u64)?;
        let built = edition_docs(&state.db, *eid).await?;
        let (expected, hash) = built.map(|(d, h)| (d.len(), h)).unwrap_or((0, String::new()));
        let rec_ok = recorded.get(eid).is_some_and(|(c, h)| *c as usize == expected && *h == hash);
        if in_index != expected || !rec_ok {
            mismatched.push(serde_json::json!({ "edition_id": eid, "in_index": in_index, "expected": expected, "state_ok": rec_ok }));
            if repair {
                sqlx::query("INSERT INTO index_outbox (edition_id, op) VALUES ($1, 'upsert')").bind(eid).execute(&state.db).await?;
            }
        }
    }
    Ok(serde_json::json!({
        "editions_checked": editions.len(),
        "mismatched": mismatched.len(),
        "details": mismatched.into_iter().take(200).collect::<Vec<_>>(),
        "repair_scheduled": repair,
        "index_docs": engine.num_docs(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn century() {
        assert_eq!(century_of(676), 7);
        assert_eq!(century_of(700), 7);
        assert_eq!(century_of(701), 8);
        assert_eq!(century_of(0), 0);
    }

    #[test]
    fn edges() {
        assert_eq!(edge_words("a b c d", 2, true), "c d");
        assert_eq!(edge_words("a b c d", 2, false), "a b");
    }
}
