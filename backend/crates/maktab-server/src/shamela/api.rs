//! Endpoint perpustakaan untuk sumber Syamilah. Bentuk JSON sama dengan
//! endpoint berbasis PostgreSQL (lihat `routes::library`) agar frontend tidak
//! perlu membedakan sumber.

use super::{Book, PageRow, Shamela, card_field, split_page};
use crate::auth::User;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

pub const EDITION_SLUG: &str = "syamilah";
pub const EDITION_LABEL: &str = "Edisi Maktabah Syamilah";
/// Kode sumber pada tabel data pengguna (bookmark, catatan, dsb.).
pub const SOURCE_CODE: i16 = 1;

pub fn author_json(src: &Shamela, id: i64) -> Option<Value> {
    let a = src.catalog.author(id)?;
    Some(json!({"id": a.id, "slug": a.id.to_string(), "name": a.name, "death_h": a.death_h, "death_ce": a.death_ce, "name_ar": Value::Null}))
}

pub fn book_card(src: &Shamela, b: &Book) -> Value {
    json!({
        "id": b.id,
        "slug": b.id.to_string(),
        "title": b.title,
        "short_title": Value::Null,
        "authors": author_json(src, b.author).map(|a| vec![a]).unwrap_or_default(),
        "language": "Arab",
        "page_count": src.page_count(b.id),
        "volume_count": src.volume_count(b.id),
        "status": "published",
        "verification": "unverified",
        "created_at": src.catalog.source_time,
    })
}

fn edition_json(src: &Shamela, b: &Book, volume_count: Option<usize>) -> Value {
    json!({
        "id": b.id,
        "slug": EDITION_SLUG,
        "label": EDITION_LABEL,
        "publisher": card_field(&b.card, &["الناشر", "دار النشر"]),
        "place": Value::Null,
        "year_h": Value::Null,
        "year_ce": Value::Null,
        "printing": card_field(&b.card, &["الطبعة"]),
        "edition_no": Value::Null,
        "isbn": Value::Null,
        "volume_count": volume_count,
        "page_count": src.page_count(b.id),
        "is_default": true,
        "has_layers": false,
        "verification": "unverified",
        "notes": (!b.card.is_empty()).then(|| b.card.clone()),
        "pdf_file_id": Value::Null,
        "contributors": card_field(&b.card, &["المحقق", "تحقيق"]).map(|n| vec![json!({"id": 0, "slug": "", "name": n, "role": "muhaqqiq"})]),
    })
}

fn book_or_404(src: &Shamela, slug: &str) -> ApiResult<Book> {
    let id: i64 = slug.trim().parse().map_err(|_| ApiError::NotFound)?;
    src.catalog.book(id).cloned().ok_or(ApiError::NotFound)
}

pub async fn home(state: &AppState, src: &Arc<Shamela>, user: Option<&User>) -> ApiResult<Value> {
    let key = "home|shamela".to_string();
    let mut v = if let Some(v) = state.caches.meta.get(&key).await {
        (*v).clone()
    } else {
        let cat = &src.catalog;
        let popular: Vec<(String, i64)> = sqlx::query_as(
            "SELECT min(query), count(*) FROM search_log WHERE results > 0 AND created_at > now() - interval '30 days'
             GROUP BY query_norm HAVING count(*) >= 2 ORDER BY count(*) DESC LIMIT 10",
        )
        .fetch_all(&state.db)
        .await?;
        let latest: Vec<Value> = cat.books.iter().rev().take(8).map(|b| book_card(src, b)).collect();
        let v = json!({
            "stats": {
                "books": cat.books.len(),
                "editions": cat.books.len(),
                "authors": cat.authors.values().filter(|a| !a.books.is_empty()).count(),
                "volumes": src.total_volumes(),
                "pages": src.total_pages(),
                "categories": cat.categories.len(),
            },
            "categories": cat.categories.iter().filter(|c| c.books > 0).map(|c| json!({"id": c.id, "slug": c.id.to_string(), "name": c.name, "name_ar": Value::Null, "books": c.books})).collect::<Vec<_>>(),
            "latest": latest,
            "popular": popular.into_iter().map(|(q, n)| json!({"query": q, "count": n})).collect::<Vec<_>>(),
            "collections": [],
            "source": {"name": "Maktabah Syamilah", "read_only": true},
        });
        // Jangan cache statistik yang belum lengkap (jumlah halaman masih dihitung).
        if src.total_pages().is_some() && src.total_volumes().is_some() {
            state.caches.meta.insert(key, Arc::new(v.clone())).await;
        }
        v
    };
    if let Some(u) = user {
        let rows: Vec<(i64, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "SELECT page_id, updated_at FROM reading_history WHERE user_id = $1 AND source = $2 ORDER BY updated_at DESC LIMIT 6",
        )
        .bind(u.id)
        .bind(SOURCE_CODE)
        .fetch_all(&state.db)
        .await?;
        let refs = page_refs(src, rows.iter().map(|r| r.0).collect()).await?;
        v["recent_reading"] = json!(rows
            .iter()
            .filter_map(|(pid, at)| {
                let r = refs.get(pid)?;
                Some(json!({"slug": r["book_slug"], "title": r["book_title"], "page_id": pid, "seq": r["seq"], "label": r["label"], "volume": r["volume"], "at": at}))
            })
            .collect::<Vec<_>>());
        let searches: Vec<String> = sqlx::query_scalar(
            "SELECT query FROM (SELECT DISTINCT ON (query_norm) query, created_at FROM search_log WHERE user_id = $1 ORDER BY query_norm, created_at DESC) t
             ORDER BY created_at DESC LIMIT 8",
        )
        .bind(u.id)
        .fetch_all(&state.db)
        .await?;
        v["recent_searches"] = json!(searches);
    }
    Ok(v)
}

pub fn list_books(src: &Shamela, q: Option<&str>, category: Option<i64>, author: Option<i64>, sort: Option<&str>, page: i64, size: i64) -> Value {
    let cat = &src.catalog;
    let label = q.map(maktab_text::normalize::normalize_label).filter(|s| !s.is_empty());
    let mut items: Vec<&Book> = cat
        .books
        .iter()
        .filter(|b| category.is_none_or(|c| b.category == c))
        .filter(|b| author.is_none_or(|a| b.author == a))
        .filter(|b| label.as_deref().is_none_or(|l| b.label.contains(l) || b.card_label.contains(l)))
        .collect();
    match sort {
        Some("newest") => items.sort_by(|a, b| b.id.cmp(&a.id)),
        Some("death") => items.sort_by_key(|b| (cat.author(b.author).and_then(|a| a.death_h).unwrap_or(i64::MAX), b.label.clone())),
        _ => {
            if let Some(l) = &label {
                // Urutan: judul diawali kata kunci, judul memuat kata kunci, lalu
                // cocok hanya di kartu kitab (penerbit, tahqiq, keterangan).
                items.sort_by_key(|b| (!b.label.starts_with(l.as_str()), !b.label.contains(l.as_str()), b.label.clone()));
            } else {
                items.sort_by(|a, b| a.label.cmp(&b.label));
            }
        }
    }
    let total = items.len();
    let start = ((page - 1) * size) as usize;
    let page_items: Vec<Value> = items.into_iter().skip(start).take(size as usize).map(|b| book_card(src, b)).collect();
    json!({"total": total, "page": page, "size": size, "items": page_items})
}

/// (nomor jilid, seq pertama, jumlah halaman) per jilid.
async fn volumes(state: &AppState, src: &Arc<Shamela>, book: i64) -> ApiResult<Vec<(i64, i64, i64)>> {
    let key = format!("shamela_vols|{book}");
    if let Some(v) = state.caches.meta.get(&key).await {
        return Ok(serde_json::from_value((*v).clone()).unwrap_or_default());
    }
    let rows: Vec<(i64, i64, i64)> = src
        .run(move |c| {
            let mut st = c.prepare_cached("SELECT part, min(id), count(*) FROM pages WHERE book_id = ?1 GROUP BY part ORDER BY part")?;
            let r = st.query_map([book], |r| Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get(1)?, r.get(2)?)))?;
            r.collect()
        })
        .await?;
    state.caches.meta.insert(key, Arc::new(json!(rows))).await;
    Ok(rows)
}

pub async fn book_detail(state: &AppState, src: &Arc<Shamela>, slug: &str) -> ApiResult<Value> {
    let b = book_or_404(src, slug)?;
    let vols = volumes(state, src, b.id).await?;
    let cat = src.catalog.category(b.category);
    Ok(json!({
        "id": b.id, "slug": b.id.to_string(), "title": b.title, "alt_titles": [], "short_title": Value::Null,
        "transliteration": Value::Null, "popular_name": Value::Null,
        "description": (!b.info.is_empty()).then(|| b.info.clone()),
        "field": cat.map(|c| c.name.clone()),
        "language": "Arab", "language_code": "ar", "direction": "rtl", "madhhab": Value::Null,
        "status": "published", "verification": "unverified", "access_level": 0, "rights": Value::Null,
        "digital_source": "Maktabah Syamilah", "cover_file_id": Value::Null,
        "created_at": src.catalog.source_time, "updated_at": src.catalog.source_time,
        "authors": author_json(src, b.author).map(|a| vec![a]).unwrap_or_default(),
        "categories": cat.map(|c| vec![json!({"id": c.id, "slug": c.id.to_string(), "name": c.name})]).unwrap_or_default(),
        "tags": [],
        "editions": [edition_json(src, &b, Some(vols.len()))],
        "card": b.card,
    }))
}

pub async fn edition_detail(state: &AppState, src: &Arc<Shamela>, slug: &str, ed: &str) -> ApiResult<Value> {
    let b = book_or_404(src, slug)?;
    if ed != EDITION_SLUG && ed != b.id.to_string() {
        return Err(ApiError::NotFound);
    }
    let vols = volumes(state, src, b.id).await?;
    Ok(json!({
        "book": {"id": b.id, "slug": b.id.to_string(), "title": b.title, "direction": "rtl"},
        "edition": edition_json(src, &b, Some(vols.len())),
        "volumes": vols.iter().map(|(part, first, n)| json!({
            "id": b.id * 10_000 + part, "number": part, "label": Value::Null, "title": Value::Null,
            "page_count": n, "pdf_file_id": Value::Null, "first_seq": first,
        })).collect::<Vec<_>>(),
    }))
}

pub async fn edition_toc(state: &AppState, src: &Arc<Shamela>, book: i64) -> ApiResult<Value> {
    src.catalog.book(book).ok_or(ApiError::NotFound)?;
    let key = format!("shamela_toc|{book}");
    if let Some(v) = state.caches.meta.get(&key).await {
        return Ok((*v).clone());
    }
    let rows: Vec<(i64, i64, String, Option<i64>, Option<i64>, Option<i64>)> = src
        .run(move |c| {
            let mut st = c.prepare_cached(
                "SELECT t.id, t.lvl, t.tit, p.rowid, p.part, p.page FROM titles t
                 LEFT JOIN pages p ON p.book_id = t.book_id AND p.id = t.id
                 WHERE t.book_id = ?1 ORDER BY t.id",
            )?;
            let r = st.query_map([book], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, Option<i64>>(1)?.unwrap_or(1),
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?;
            r.collect()
        })
        .await?;
    // Induk bab dari urutan tingkat (tumpukan).
    let mut stack: Vec<(i64, i64)> = Vec::new();
    let mut out = Vec::with_capacity(rows.len());
    for (ord, (id, lvl, title, rowid, part, page)) in rows.into_iter().enumerate() {
        while stack.last().is_some_and(|(_, l)| *l >= lvl) {
            stack.pop();
        }
        let parent = stack.last().map(|(i, _)| *i);
        stack.push((id, lvl));
        out.push(json!({
            "id": id, "parent_id": parent, "title": title.trim(), "level": lvl, "ord": ord,
            "page_id": rowid, "seq": id, "label": page.map(|p| p.to_string()), "volume": part,
        }));
    }
    let v = json!(out);
    state.caches.meta.insert(key, Arc::new(v.clone())).await;
    Ok(v)
}

/// Cari halaman: `seq` (nomor urut di kitab) atau nomor halaman cetak + jilid.
pub async fn page_lookup(src: &Arc<Shamela>, book: i64, seq: Option<i64>, volume: Option<i64>, label: Option<String>) -> ApiResult<Vec<i64>> {
    src.catalog.book(book).ok_or(ApiError::NotFound)?;
    let ids: Vec<i64> = src
        .run(move |c| {
            if let Some(seq) = seq {
                let r: Option<i64> = c
                    .query_row("SELECT rowid FROM pages WHERE book_id = ?1 AND id >= ?2 ORDER BY id LIMIT 1", [book, seq], |r| r.get(0))
                    .optional()?;
                return Ok(r.into_iter().collect());
            }
            if let Some(label) = label {
                let folded: String = label.chars().map(|ch| maktab_text::arabic::fold_digit(ch).unwrap_or(ch)).collect();
                let n: i64 = folded.trim().parse().unwrap_or(-1);
                let mut st = c.prepare_cached(
                    "SELECT rowid FROM pages WHERE book_id = ?1 AND page = ?2 AND (?3 IS NULL OR part = ?3) ORDER BY id LIMIT 20",
                )?;
                let r = st.query_map(rusqlite::params![book, n, volume], |r| r.get(0))?;
                return r.collect();
            }
            let r: Option<i64> =
                c.query_row("SELECT rowid FROM pages WHERE book_id = ?1 ORDER BY id LIMIT 1", [book], |r| r.get(0)).optional()?;
            Ok(r.into_iter().collect())
        })
        .await?;
    Ok(ids)
}

struct PageCtx {
    row: PageRow,
    prev: Option<i64>,
    next: Option<i64>,
    total: i64,
    first_seq: Option<i64>,
    last_seq: Option<i64>,
    breadcrumb: Vec<(i64, String)>,
}

pub async fn page_payload(
    state: &AppState,
    src: &Arc<Shamela>,
    user: Option<&User>,
    rowid: i64,
    sp: &crate::routes::search::SearchParams,
) -> ApiResult<Value> {
    let known_total = None::<i64>;
    let ctx = src
        .run(move |c| {
            let Some(row) = Shamela::page_by_rowid(c, rowid)? else { return Ok(None) };
            let prev = c
                .query_row("SELECT rowid FROM pages WHERE book_id = ?1 AND id < ?2 ORDER BY id DESC LIMIT 1", [row.book_id, row.seq], |r| r.get(0))
                .optional()?;
            let next = c
                .query_row("SELECT rowid FROM pages WHERE book_id = ?1 AND id > ?2 ORDER BY id LIMIT 1", [row.book_id, row.seq], |r| r.get(0))
                .optional()?;
            let total = match known_total {
                Some(t) => t,
                None => c.query_row("SELECT count(*) FROM pages WHERE book_id = ?1", [row.book_id], |r| r.get(0))?,
            };
            // Rentang nomor urut (id) halaman kitab, untuk penggeser halaman di pembaca.
            let (first_seq, last_seq): (Option<i64>, Option<i64>) =
                c.query_row("SELECT min(id), max(id) FROM pages WHERE book_id = ?1", [row.book_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            // Rantai bab: judul terdekat ke belakang dengan tingkat yang menurun.
            let mut st = c.prepare_cached("SELECT id, lvl, tit FROM titles WHERE book_id = ?1 AND id <= ?2 ORDER BY id DESC LIMIT 400")?;
            let mut chain: Vec<(i64, String)> = Vec::new();
            let mut cur_lvl = i64::MAX;
            let rows = st.query_map([row.book_id, row.seq], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(1), r.get::<_, Option<String>>(2)?.unwrap_or_default()))
            })?;
            for r in rows {
                let (id, lvl, tit) = r?;
                if lvl < cur_lvl {
                    chain.push((id, tit.trim().to_owned()));
                    cur_lvl = lvl;
                    if lvl <= 1 {
                        break;
                    }
                }
            }
            chain.reverse();
            Ok(Some(PageCtx { row, prev, next, total, first_seq, last_seq, breadcrumb: chain }))
        })
        .await?
        .ok_or(ApiError::NotFound)?;
    let b = src.catalog.book(ctx.row.book_id).cloned().ok_or(ApiError::NotFound)?;
    let text = split_page(&ctx.row.nass);
    let related = related_pages(src, ctx.row.book_id, ctx.row.seq).await?;

    let mut highlighted: Option<Value> = None;
    if !sp.q.trim().is_empty() {
        if let Ok(node) = maktab_search::query::parse(&sp.q) {
            let opts = crate::routes::search::options_from(sp);
            let engine = state.engine();
            let body = text.body.clone();
            let notes: Vec<String> = text.footnotes.iter().map(|f| f.text.clone()).collect();
            let (frags, count, foot_frags) = tokio::task::spawn_blocking(move || {
                let h = engine.highlighter(&node, &opts);
                let (f, c) = h.full(&body);
                let ff: Vec<_> = notes.iter().map(|n| h.full(n)).collect();
                (f, c, ff)
            })
            .await
            .map_err(|e| ApiError::Other(e.into()))?;
            let foot_count: usize = foot_frags.iter().map(|x| x.1).sum();
            highlighted = Some(json!({
                "fragments": frags, "count": count,
                "footnotes": foot_frags.into_iter().map(|x| x.0).collect::<Vec<_>>(),
                "footnote_count": foot_count,
            }));
        }
    }
    let user_data = match user {
        Some(u) => {
            let bm: Option<i64> = sqlx::query_scalar("SELECT id FROM bookmarks WHERE user_id = $1 AND page_id = $2 AND source = $3")
                .bind(u.id)
                .bind(rowid)
                .bind(SOURCE_CODE)
                .fetch_optional(&state.db)
                .await?;
            let hl: Vec<(i64, String, i32, i32, String)> = sqlx::query_as(
                "SELECT id, quote, start_cp, end_cp, color FROM highlights WHERE user_id = $1 AND page_id = $2 AND source = $3 ORDER BY start_cp",
            )
            .bind(u.id)
            .bind(rowid)
            .bind(SOURCE_CODE)
            .fetch_all(&state.db)
            .await?;
            let notes: Vec<(i64, Option<String>, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
                "SELECT id, quote, body, updated_at FROM notes WHERE user_id = $1 AND page_id = $2 AND source = $3 ORDER BY created_at",
            )
            .bind(u.id)
            .bind(rowid)
            .bind(SOURCE_CODE)
            .fetch_all(&state.db)
            .await?;
            json!({
                "bookmark_id": bm,
                "highlights": hl.into_iter().map(|(id, q, s, e, c)| json!({"id": id, "quote": q, "start": s, "end": e, "color": c})).collect::<Vec<_>>(),
                "notes": notes.into_iter().map(|(id, q, b, at)| json!({"id": id, "quote": q, "body": b, "updated_at": at})).collect::<Vec<_>>(),
            })
        }
        None => Value::Null,
    };
    let r = &ctx.row;
    let a = src.catalog.author(b.author);
    let chapter = ctx.breadcrumb.last().cloned();
    Ok(json!({
        "id": r.rowid, "seq": r.seq, "printed_no": r.page, "label": r.page.to_string(), "pdf_page": Value::Null, "kind": "text",
        "text": text.body, "revision": 1, "updated_at": src.catalog.source_time,
        "footnotes": text.footnotes,
        "layers": [],
        "volume": {"id": b.id * 10_000 + r.part, "number": r.part, "label": Value::Null, "pdf_file_id": Value::Null},
        "chapter": chapter.map(|(id, t)| json!({"id": id, "title": t})),
        "breadcrumb": ctx.breadcrumb.into_iter().map(|(id, t)| json!({"id": id, "title": t})).collect::<Vec<_>>(),
        "nav": {"prev": ctx.prev, "next": ctx.next, "total": ctx.total, "first_seq": ctx.first_seq, "last_seq": ctx.last_seq},
        "book": {"id": b.id, "slug": b.id.to_string(), "title": b.title, "direction": "rtl", "language_code": "ar"},
        "edition": {
            "id": b.id, "slug": EDITION_SLUG, "label": EDITION_LABEL,
            "publisher": card_field(&b.card, &["الناشر", "دار النشر"]), "year_ce": Value::Null, "year_h": Value::Null,
            "place": Value::Null, "printing": card_field(&b.card, &["الطبعة"]), "pdf_file_id": Value::Null, "verification": "unverified",
        },
        "authors": a.map(|a| vec![json!({"id": a.id, "slug": a.id.to_string(), "name": a.name, "death_h": a.death_h, "full_name": Value::Null})]).unwrap_or_default(),
        "contributors": card_field(&b.card, &["المحقق", "تحقيق"]).map(|n| vec![json!({"role": "muhaqqiq", "name": n})]).unwrap_or_default(),
        "highlight": highlighted,
        "user": user_data,
        "related": related,
    }))
}

/// Halaman terkait lewat pemetaan matan ↔ syarah: syarah dari halaman matan
/// ini, atau matan dari halaman syarah ini. Kitab di luar katalog dilewati.
async fn related_pages(src: &Arc<Shamela>, book: i64, seq: i64) -> ApiResult<Vec<Value>> {
    let ms = &src.matn_sharh;
    let mut targets: Vec<(&'static str, i64, i64)> = Vec::new();
    for (b, s) in ms.to_sharh.get(&(book, seq)).into_iter().flatten() {
        targets.push(("sharh", *b, *s));
    }
    for (b, s) in ms.to_matn.get(&(book, seq)).into_iter().flatten() {
        targets.push(("matn", *b, *s));
    }
    targets.retain(|(_, b, _)| src.catalog.book(*b).is_some());
    targets.dedup();
    targets.truncate(12);
    if targets.is_empty() {
        return Ok(vec![]);
    }
    let lookups = targets.clone();
    let found: Vec<Option<(i64, i64, i64)>> = src
        .run(move |c| {
            let mut st = c.prepare_cached("SELECT rowid, part, page FROM pages WHERE book_id = ?1 AND id = ?2")?;
            lookups
                .iter()
                .map(|(_, b, s)| st.query_row([*b, *s], |r| Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0), r.get::<_, Option<i64>>(2)?.unwrap_or(0)))).optional())
                .collect()
        })
        .await?;
    Ok(targets
        .into_iter()
        .zip(found)
        .filter_map(|((rel, b, s), f)| {
            let (rowid, part, page) = f?;
            let book = src.catalog.book(b)?;
            Some(json!({"relation": rel, "book": {"id": b, "slug": b.to_string(), "title": book.title}, "page_id": rowid, "seq": s, "volume": part, "label": page.to_string()}))
        })
        .collect())
}

/// Referensi halaman ringkas untuk daftar bookmark/catatan/riwayat.
pub async fn page_refs(src: &Arc<Shamela>, rowids: Vec<i64>) -> ApiResult<HashMap<i64, Value>> {
    if rowids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, i64, i64, i64, i64)> = src
        .run(move |c| {
            let list = rowids.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(",");
            let mut st = c.prepare(&format!("SELECT rowid, book_id, id, part, page FROM pages WHERE rowid IN ({list})"))?;
            let r = st.query_map([], |r| {
                Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0), r.get::<_, Option<i64>>(2)?.unwrap_or(0), r.get::<_, Option<i64>>(3)?.unwrap_or(0), r.get::<_, Option<i64>>(4)?.unwrap_or(0)))
            })?;
            r.collect()
        })
        .await?;
    Ok(rows
        .into_iter()
        .map(|(rowid, book, seq, part, page)| {
            let title = src.catalog.book(book).map(|b| b.title.clone()).unwrap_or_default();
            (
                rowid,
                json!({"page_id": rowid, "seq": seq, "label": page.to_string(), "volume": part, "book_slug": book.to_string(), "book_title": title, "edition_id": book, "edition_label": EDITION_LABEL}),
            )
        })
        .collect())
}

pub fn list_authors(src: &Shamela, q: Option<&str>, sort: Option<&str>, page: i64, size: i64) -> Value {
    let label = q.map(maktab_text::normalize::normalize_label).filter(|s| !s.is_empty());
    let mut items: Vec<&super::Author> = src
        .catalog
        .authors
        .values()
        .filter(|a| !a.books.is_empty() && src.catalog.author(a.id).is_some())
        .filter(|a| label.as_deref().is_none_or(|l| a.label.contains(l) || a.bio_label.contains(l)))
        .collect();
    if sort == Some("death") {
        items.sort_by_key(|a| (a.death_h.unwrap_or(i64::MAX), a.label.clone()));
    } else if let Some(l) = &label {
        // Nama yang cocok lebih dulu, lalu yang hanya cocok di biografi.
        items.sort_by_key(|a| (!a.label.contains(l.as_str()), a.label.clone()));
    } else {
        items.sort_by(|a, b| a.label.cmp(&b.label));
    }
    let total = items.len();
    let out: Vec<Value> = items
        .into_iter()
        .skip(((page - 1) * size) as usize)
        .take(size as usize)
        .map(|a| json!({"id": a.id, "slug": a.id.to_string(), "name": a.name, "name_ar": Value::Null, "death_h": a.death_h, "death_ce": a.death_ce, "books": a.books.len()}))
        .collect();
    json!({"total": total, "page": page, "size": size, "items": out})
}

pub fn author_detail(src: &Shamela, slug: &str) -> ApiResult<Value> {
    let id: i64 = slug.parse().map_err(|_| ApiError::NotFound)?;
    let a = src.catalog.authors.get(&id).ok_or(ApiError::NotFound)?;
    let mut books: Vec<&Book> = a.books.iter().filter_map(|b| src.catalog.book(*b)).collect();
    books.sort_by(|x, y| x.label.cmp(&y.label));
    Ok(json!({
        "id": a.id, "slug": a.id.to_string(), "name": a.name, "full_name": Value::Null, "name_ar": Value::Null, "transliteration": Value::Null,
        "birth_h": Value::Null, "death_h": a.death_h, "birth_ce": Value::Null, "death_ce": a.death_ce, "madhhab": Value::Null,
        "bio": (!a.bio.trim().is_empty()).then(|| a.bio.trim().to_owned()),
        "books": books.into_iter().map(|b| book_card(src, b)).collect::<Vec<_>>(),
        "contributions": [],
    }))
}

pub fn list_categories(src: &Shamela) -> Value {
    // Kategori tanpa kitab (61 di maktabah.db) tidak ditampilkan.
    json!(src
        .catalog
        .categories
        .iter()
        .filter(|c| c.books > 0)
        .map(|c| json!({"id": c.id, "parent_id": Value::Null, "slug": c.id.to_string(), "name": c.name, "name_ar": Value::Null, "description": Value::Null, "books": c.books}))
        .collect::<Vec<_>>())
}

pub fn category_detail(src: &Shamela, slug: &str) -> ApiResult<Value> {
    let id: i64 = slug.parse().map_err(|_| ApiError::NotFound)?;
    let c = src.catalog.category(id).ok_or(ApiError::NotFound)?;
    Ok(json!({"id": c.id, "parent_id": Value::Null, "slug": c.id.to_string(), "name": c.name, "name_ar": Value::Null, "description": Value::Null, "children": [], "parents": []}))
}

pub fn sitemap(src: &Shamela) -> Value {
    let t = src.catalog.source_time;
    json!({
        "books": src.catalog.books.iter().map(|b| json!({"slug": b.id.to_string(), "updated_at": t})).collect::<Vec<_>>(),
        "authors": src.catalog.authors.values().filter(|a| !a.books.is_empty()).map(|a| json!({"slug": a.id.to_string(), "updated_at": t})).collect::<Vec<_>>(),
        "categories": src.catalog.categories.iter().filter(|c| c.books > 0).map(|c| json!({"slug": c.id.to_string(), "updated_at": t})).collect::<Vec<_>>(),
        "quran": src.extra.surahs.iter().map(|s| s.id).collect::<Vec<_>>(),
        "narrators": src.extra.narrators.iter().map(|n| n.id).collect::<Vec<_>>(),
    })
}

/// Saran judul & pengarang dari katalog di memori.
pub fn suggest_catalog(src: &Shamela, label: &str) -> (Vec<Value>, Vec<Value>) {
    let cat = &src.catalog;
    let mut books: Vec<&Book> = cat.books.iter().filter(|b| b.label.contains(label)).collect();
    books.sort_by_key(|b| (!b.label.starts_with(label), b.label.len()));
    let mut authors: Vec<&super::Author> = cat.authors.values().filter(|a| !a.books.is_empty() && a.label.contains(label)).collect();
    authors.sort_by_key(|a| (!a.label.starts_with(label), a.label.len()));
    (
        books
            .into_iter()
            .take(6)
            .map(|b| json!({"slug": b.id.to_string(), "title": b.title, "author": cat.author(b.author).map(|a| a.name.clone())}))
            .collect(),
        authors.into_iter().take(5).map(|a| json!({"slug": a.id.to_string(), "name": a.name, "death_h": a.death_h})).collect(),
    )
}

/// Kitab yang judulnya cocok dengan query kata biasa (tanpa operator), untuk
/// ditampilkan di atas hasil isi. Urutan: judul diawali query, lalu judul terpendek.
pub fn title_matches(src: &Shamela, q: &str, limit: usize) -> Vec<Value> {
    let plain = !q.contains(['"', '*', '~', '(', ')']) && !q.split_whitespace().any(|w| matches!(w, "AND" | "OR" | "NOT") || w.starts_with("NEAR") || w.starts_with("ONEAR") || w.starts_with('-'));
    if !plain {
        return vec![];
    }
    let label = maktab_text::normalize::normalize_label(q);
    if label.chars().count() < 3 {
        return vec![];
    }
    let cat = &src.catalog;
    let mut books: Vec<&Book> = cat.books.iter().filter(|b| b.label.contains(label.as_str())).collect();
    books.sort_by_key(|b| (!b.label.starts_with(label.as_str()), b.label.len()));
    books
        .into_iter()
        .take(limit)
        .map(|b| json!({"id": b.id, "slug": b.id.to_string(), "title": b.title, "author": cat.author(b.author).map(|a| a.name.clone()), "pages": src.page_count(b.id)}))
        .collect()
}

/// Label faset dari katalog di memori.
pub fn facet_labels(src: &Shamela, facets: &maktab_search::facets::Facets) -> Value {
    let cat = &src.catalog;
    let get = |k: &str| facets.counts.get(k).cloned().unwrap_or_default();
    let books: Vec<Value> = get("book_id")
        .into_iter()
        .filter_map(|(id, n)| cat.book(id as i64).map(|b| json!({"id": id, "label": b.title, "count": n})))
        .collect();
    let authors: Vec<Value> = get("author_ids")
        .into_iter()
        .filter_map(|(id, n)| cat.author(id as i64).map(|a| json!({"id": id, "label": a.name, "count": n})))
        .collect();
    let cats: Vec<Value> = get("category_ids")
        .into_iter()
        .filter_map(|(id, n)| cat.category(id as i64).map(|c| json!({"id": id, "label": c.name, "count": n})))
        .collect();
    let centuries: Vec<Value> =
        get("century_h").into_iter().filter(|(c, _)| *c > 0).map(|(c, n)| json!({"id": c, "label": format!("Abad ke-{c} H"), "count": n})).collect();
    json!({
        "books": books, "authors": authors, "categories": cats, "centuries": centuries,
        "languages": [], "madhhabs": [], "publishers": [], "muhaqqiqs": [], "collections": [], "verified": [],
    })
}

/// Metadata & teks hasil pencarian: rowid → (halaman, judul bab).
pub async fn hit_pages(src: &Arc<Shamela>, rowids: Vec<i64>) -> ApiResult<HashMap<i64, (PageRow, Option<String>)>> {
    if rowids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(src
        .run(move |c| {
            let rows = Shamela::pages_by_rowids(c, &rowids)?;
            let mut out = HashMap::with_capacity(rows.len());
            for r in rows {
                let ch = Shamela::chapter_at(c, r.book_id, r.seq)?.map(|x| x.2.trim().to_owned());
                out.insert(r.rowid, (r, ch));
            }
            Ok(out)
        })
        .await?)
}

/// Pastikan halaman ada; kembalikan book_id (= edition_id).
pub async fn page_book(src: &Arc<Shamela>, rowid: i64) -> ApiResult<i64> {
    src.run(move |c| c.query_row("SELECT book_id FROM pages WHERE rowid = ?1", [rowid], |r| r.get::<_, i64>(0)).optional())
        .await?
        .ok_or(ApiError::NotFound)
}

/// Teks halaman siap tampil (untuk highlight pribadi).
pub async fn page_text(src: &Arc<Shamela>, rowid: i64) -> ApiResult<String> {
    let row = src.run(move |c| Shamela::page_by_rowid(c, rowid)).await?.ok_or(ApiError::NotFound)?;
    Ok(split_page(&row.nass).body)
}
