//! Endpoint publik perpustakaan: beranda, buku, edisi, halaman, pengarang,
//! kategori, koleksi, sitemap, berkas.

use crate::auth::{ACCESS_UNPUBLISHED, MaybeUser, User, access_levels, access_scope_key};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum_extra::extract::Query;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use std::sync::Arc;

/// Parameter akses untuk SQL: (tingkat akses terbit yang diizinkan, boleh lihat draf).
pub fn access_sql(user: Option<&User>) -> (Vec<i16>, bool) {
    let l = access_levels(user);
    (l.iter().filter(|x| **x < 3).map(|x| *x as i16).collect(), l.contains(&ACCESS_UNPUBLISHED))
}

const BOOK_VISIBLE: &str = "((b.status = 'published' AND b.access_level = ANY($1)) OR $2)";

async fn cached<F, Fut>(state: &AppState, key: String, f: F) -> ApiResult<Value>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = ApiResult<Value>>,
{
    if let Some(v) = state.caches.meta.get(&key).await {
        return Ok((*v).clone());
    }
    let v = f().await?;
    state.caches.meta.insert(key, Arc::new(v.clone())).await;
    Ok(v)
}

pub async fn public_settings(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let v = cached(&state, "settings_public".into(), || async {
        let rows: Vec<(String, Value)> = sqlx::query_as("SELECT key, value FROM app_settings WHERE key IN ('site','search','registration')")
            .fetch_all(&state.db)
            .await?;
        let mut out = json!({});
        for (k, v) in rows {
            out[k] = v;
        }
        out["auth"] = json!({"google": state.cfg.google_client_id.is_some(), "registration": out["registration"]["open"], "passkey": state.passkeys.is_some()});
        out["source"] = match &state.shamela {
            Some(_) => {
                let modes: &[&str] = if state.engine().is_extended() { &["exact", "normalized", "stem", "root"] } else { &["normalized"] };
                json!({"kind": "shamela", "name": "Maktabah Syamilah", "read_only": true, "modes": modes})
            }
            None => json!({"kind": "postgres", "read_only": false, "modes": ["exact", "normalized", "stem", "root"]}),
        };
        Ok(out)
    })
    .await?;
    Ok(Json(v))
}

#[derive(FromRow, serde::Serialize)]
pub struct BookCard {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub short_title: Option<String>,
    pub authors: Option<Value>,
    pub language: Option<String>,
    pub page_count: Option<i64>,
    pub volume_count: Option<i64>,
    pub status: String,
    pub verification: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

const BOOK_CARD_SELECT: &str = r#"
    SELECT b.id, b.slug, b.title, b.short_title,
           (SELECT json_agg(json_build_object('id', p.id, 'slug', p.slug, 'name', p.name, 'death_h', p.death_h) ORDER BY ba.ord)
              FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = b.id) AS authors,
           l.name AS language,
           (SELECT sum(page_count)::bigint FROM editions e WHERE e.book_id = b.id AND e.is_default) AS page_count,
           (SELECT sum(volume_count)::bigint FROM editions e WHERE e.book_id = b.id AND e.is_default) AS volume_count,
           b.status, b.verification, b.created_at
    FROM books b LEFT JOIN languages l ON l.id = b.language_id
"#;

pub async fn home(State(state): State<AppState>, MaybeUser(user): MaybeUser) -> ApiResult<Json<Value>> {
    if let Some(src) = state.shamela.clone() {
        return Ok(Json(crate::shamela::api::home(&state, &src, user.as_ref()).await?));
    }
    let (lv, unpub) = access_sql(user.as_ref());
    let key = format!("home|{}", access_scope_key(&access_levels(user.as_ref())));
    let mut v = cached(&state, key, || async {
        let stats: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(&format!(
            "SELECT
               (SELECT count(*) FROM books b WHERE {BOOK_VISIBLE}),
               (SELECT count(*) FROM editions e JOIN books b ON b.id = e.book_id WHERE {BOOK_VISIBLE}),
               (SELECT count(DISTINCT ba.person_id) FROM book_authors ba JOIN books b ON b.id = ba.book_id WHERE {BOOK_VISIBLE}),
               (SELECT count(*) FROM volumes v JOIN editions e ON e.id = v.edition_id JOIN books b ON b.id = e.book_id WHERE {BOOK_VISIBLE}),
               (SELECT COALESCE(sum(e.page_count), 0)::bigint FROM editions e JOIN books b ON b.id = e.book_id WHERE {BOOK_VISIBLE}),
               (SELECT count(*) FROM categories)"
        ))
        .bind(&lv)
        .bind(unpub)
        .fetch_one(&state.db)
        .await?;
        let categories: Vec<(i64, String, String, Option<String>, i64)> = sqlx::query_as(&format!(
            "SELECT c.id, c.slug, c.name, c.name_ar,
                    (SELECT count(DISTINCT b.id) FROM book_categories bc JOIN books b ON b.id = bc.book_id
                      WHERE bc.category_id IN (WITH RECURSIVE d AS (SELECT c.id AS id UNION SELECT x.id FROM categories x JOIN d ON x.parent_id = d.id) SELECT id FROM d)
                        AND {BOOK_VISIBLE}) AS n
             FROM categories c WHERE c.parent_id IS NULL ORDER BY c.sort_order, c.name"
        ))
        .bind(&lv)
        .bind(unpub)
        .fetch_all(&state.db)
        .await?;
        let latest: Vec<BookCard> = sqlx::query_as(&format!("{BOOK_CARD_SELECT} WHERE {BOOK_VISIBLE} ORDER BY b.created_at DESC LIMIT 8"))
            .bind(&lv)
            .bind(unpub)
            .fetch_all(&state.db)
            .await?;
        let popular: Vec<(String, i64)> = sqlx::query_as(
            "SELECT min(query), count(*) FROM search_log WHERE results > 0 AND created_at > now() - interval '30 days'
             GROUP BY query_norm HAVING count(*) >= 2 ORDER BY count(*) DESC LIMIT 10",
        )
        .fetch_all(&state.db)
        .await?;
        let collections: Vec<(i64, String, String, Option<String>)> =
            sqlx::query_as("SELECT id, slug, name, description FROM collections WHERE owner_id IS NULL AND is_public ORDER BY sort_order, name LIMIT 12")
                .fetch_all(&state.db)
                .await?;
        Ok(json!({
            "stats": {"books": stats.0, "editions": stats.1, "authors": stats.2, "volumes": stats.3, "pages": stats.4, "categories": stats.5},
            "categories": categories.into_iter().map(|(id, s, n, a, c)| json!({"id": id, "slug": s, "name": n, "name_ar": a, "books": c})).collect::<Vec<_>>(),
            "latest": latest,
            "popular": popular.into_iter().map(|(q, n)| json!({"query": q, "count": n})).collect::<Vec<_>>(),
            "collections": collections.into_iter().map(|(id, s, n, d)| json!({"id": id, "slug": s, "name": n, "description": d})).collect::<Vec<_>>(),
        }))
    })
    .await?;
    if let Some(u) = &user {
        let recent: Vec<(String, String, i64, i32, Option<String>, i32, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "SELECT b.slug, b.title, rh.page_id, p.seq, p.label, v.number, rh.updated_at
             FROM reading_history rh JOIN pages p ON p.id = rh.page_id JOIN volumes v ON v.id = p.volume_id
             JOIN editions e ON e.id = rh.edition_id JOIN books b ON b.id = e.book_id
             WHERE rh.user_id = $1 AND rh.source = 0 ORDER BY rh.updated_at DESC LIMIT 6",
        )
        .bind(u.id)
        .fetch_all(&state.db)
        .await?;
        v["recent_reading"] = json!(recent
            .into_iter()
            .map(|(slug, title, pid, seq, label, vol, at)| json!({"slug": slug, "title": title, "page_id": pid, "seq": seq, "label": label, "volume": vol, "at": at}))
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
    Ok(Json(v))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct BookListParams {
    pub q: Option<String>,
    pub category: Option<i64>,
    pub author: Option<i64>,
    pub language: Option<i16>,
    pub collection: Option<i64>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub size: Option<i64>,
}

pub async fn list_books(State(state): State<AppState>, MaybeUser(user): MaybeUser, Query(p): Query<BookListParams>) -> ApiResult<Json<Value>> {
    let (lv, unpub) = access_sql(user.as_ref());
    let size = p.size.unwrap_or(24).clamp(1, 100);
    let page = p.page.unwrap_or(1).max(1);
    if let Some(src) = &state.shamela {
        return Ok(Json(crate::shamela::api::list_books(src, p.q.as_deref(), p.category, p.author, p.sort.as_deref(), page, size)));
    }
    let label = p.q.as_deref().map(maktab_text::normalize::normalize_label).filter(|s| !s.is_empty());
    let order = match p.sort.as_deref() {
        Some("newest") => "b.created_at DESC",
        Some("death") => "(SELECT min(pp.death_h) FROM book_authors x JOIN persons pp ON pp.id = x.person_id WHERE x.book_id = b.id) NULLS LAST, b.search_label",
        _ => "b.search_label",
    };
    let where_ = format!(
        "{BOOK_VISIBLE}
         AND ($3::text IS NULL OR b.search_label LIKE '%' || $3 || '%')
         AND ($4::bigint IS NULL OR b.id IN (SELECT bc.book_id FROM book_categories bc WHERE bc.category_id IN
              (WITH RECURSIVE d AS (SELECT $4::bigint AS id UNION SELECT x.id FROM categories x JOIN d ON x.parent_id = d.id) SELECT id FROM d)))
         AND ($5::bigint IS NULL OR b.id IN (SELECT book_id FROM book_authors WHERE person_id = $5))
         AND ($6::smallint IS NULL OR b.language_id = $6)
         AND ($7::bigint IS NULL OR b.id IN (SELECT book_id FROM collection_books WHERE collection_id = $7 AND source = 0))"
    );
    let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM books b WHERE {where_}"))
        .bind(&lv)
        .bind(unpub)
        .bind(&label)
        .bind(p.category)
        .bind(p.author)
        .bind(p.language)
        .bind(p.collection)
        .fetch_one(&state.db)
        .await?;
    let items: Vec<BookCard> = sqlx::query_as(&format!("{BOOK_CARD_SELECT} WHERE {where_} ORDER BY {order} LIMIT $8 OFFSET $9"))
        .bind(&lv)
        .bind(unpub)
        .bind(&label)
        .bind(p.category)
        .bind(p.author)
        .bind(p.language)
        .bind(p.collection)
        .bind(size)
        .bind((page - 1) * size)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(json!({"total": total, "page": page, "size": size, "items": items})))
}

#[derive(FromRow)]
struct BookFull {
    id: i64,
    slug: String,
    title: String,
    alt_titles: Vec<String>,
    short_title: Option<String>,
    transliteration: Option<String>,
    popular_name: Option<String>,
    description: Option<String>,
    field: Option<String>,
    language: Option<String>,
    language_code: Option<String>,
    direction: Option<String>,
    madhhab: Option<String>,
    status: String,
    verification: String,
    access_level: i16,
    rights: Option<String>,
    digital_source: Option<String>,
    cover_file_id: Option<i64>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

async fn load_book(state: &AppState, user: Option<&User>, slug_or_id: &str) -> ApiResult<BookFull> {
    let (lv, unpub) = access_sql(user);
    let id: Option<i64> = slug_or_id.parse().ok();
    sqlx::query_as::<_, BookFull>(&format!(
        "SELECT b.id, b.slug, b.title, b.alt_titles, b.short_title, b.transliteration, b.popular_name, b.description, b.field,
                l.name AS language, l.code AS language_code, l.direction, m.name AS madhhab, b.status, b.verification, b.access_level,
                b.rights, b.digital_source, b.cover_file_id, b.created_at, b.updated_at
         FROM books b LEFT JOIN languages l ON l.id = b.language_id LEFT JOIN madhhabs m ON m.id = b.madhhab_id
         WHERE (b.slug = $3 OR b.id = $4) AND {BOOK_VISIBLE}"
    ))
    .bind(&lv)
    .bind(unpub)
    .bind(slug_or_id)
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)
}

#[derive(FromRow, serde::Serialize)]
pub struct EditionRow {
    pub id: i64,
    pub slug: String,
    pub label: String,
    pub publisher: Option<String>,
    pub place: Option<String>,
    pub year_h: Option<i32>,
    pub year_ce: Option<i32>,
    pub printing: Option<String>,
    pub edition_no: Option<String>,
    pub isbn: Option<String>,
    pub volume_count: i32,
    pub page_count: i32,
    pub is_default: bool,
    pub has_layers: bool,
    pub verification: String,
    pub notes: Option<String>,
    pub pdf_file_id: Option<i64>,
    pub contributors: Option<Value>,
}

const EDITION_SELECT: &str = r#"
    SELECT e.id, e.slug, e.label, pub.name AS publisher, e.place, e.year_h, e.year_ce, e.printing, e.edition_no, e.isbn,
           e.volume_count, e.page_count, e.is_default, e.has_layers, e.verification, e.notes, e.pdf_file_id,
           (SELECT json_agg(json_build_object('id', p.id, 'slug', p.slug, 'name', p.name, 'role', ec.role) ORDER BY ec.role, ec.ord)
              FROM edition_contributors ec JOIN persons p ON p.id = ec.person_id WHERE ec.edition_id = e.id) AS contributors
    FROM editions e LEFT JOIN publishers pub ON pub.id = e.publisher_id
"#;

pub async fn book_detail(State(state): State<AppState>, MaybeUser(user): MaybeUser, Path(slug): Path<String>) -> ApiResult<Json<Value>> {
    if let Some(src) = state.shamela.clone() {
        return Ok(Json(crate::shamela::api::book_detail(&state, &src, &slug).await?));
    }
    let b = load_book(&state, user.as_ref(), &slug).await?;
    let authors: Vec<(i64, String, String, Option<String>, Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT p.id, p.slug, p.name, p.name_ar, p.death_h, p.death_ce FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = $1 ORDER BY ba.ord",
    )
    .bind(b.id)
    .fetch_all(&state.db)
    .await?;
    let categories: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT c.id, c.slug, c.name FROM book_categories bc JOIN categories c ON c.id = bc.category_id WHERE bc.book_id = $1")
            .bind(b.id)
            .fetch_all(&state.db)
            .await?;
    let tags: Vec<(String, String)> =
        sqlx::query_as("SELECT t.slug, t.name FROM book_tags bt JOIN tags t ON t.id = bt.tag_id WHERE bt.book_id = $1").bind(b.id).fetch_all(&state.db).await?;
    let editions: Vec<EditionRow> = sqlx::query_as(&format!("{EDITION_SELECT} WHERE e.book_id = $1 ORDER BY e.is_default DESC, e.id"))
        .bind(b.id)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(json!({
        "id": b.id, "slug": b.slug, "title": b.title, "alt_titles": b.alt_titles, "short_title": b.short_title,
        "transliteration": b.transliteration, "popular_name": b.popular_name, "description": b.description, "field": b.field,
        "language": b.language, "language_code": b.language_code, "direction": b.direction, "madhhab": b.madhhab,
        "status": b.status, "verification": b.verification, "access_level": b.access_level, "rights": b.rights,
        "digital_source": b.digital_source, "cover_file_id": b.cover_file_id, "created_at": b.created_at, "updated_at": b.updated_at,
        "authors": authors.into_iter().map(|(id, s, n, a, d, dc)| json!({"id": id, "slug": s, "name": n, "name_ar": a, "death_h": d, "death_ce": dc})).collect::<Vec<_>>(),
        "categories": categories.into_iter().map(|(id, s, n)| json!({"id": id, "slug": s, "name": n})).collect::<Vec<_>>(),
        "tags": tags.into_iter().map(|(s, n)| json!({"slug": s, "name": n})).collect::<Vec<_>>(),
        "editions": editions,
    })))
}

/// Pastikan edisi dapat diakses pengguna; kembalikan (edition_id, book_id).
pub async fn check_edition_access(state: &AppState, user: Option<&User>, edition_id: i64) -> ApiResult<(i64, i64)> {
    let (lv, unpub) = access_sql(user);
    sqlx::query_as::<_, (i64, i64)>(&format!("SELECT e.id, b.id FROM editions e JOIN books b ON b.id = e.book_id WHERE e.id = $3 AND {BOOK_VISIBLE}"))
        .bind(&lv)
        .bind(unpub)
        .bind(edition_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn edition_detail(State(state): State<AppState>, MaybeUser(user): MaybeUser, Path((slug, ed)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    if let Some(src) = state.shamela.clone() {
        return Ok(Json(crate::shamela::api::edition_detail(&state, &src, &slug, &ed).await?));
    }
    let b = load_book(&state, user.as_ref(), &slug).await?;
    let e: EditionRow = sqlx::query_as(&format!("{EDITION_SELECT} WHERE e.book_id = $1 AND (e.slug = $2 OR e.id::text = $2)"))
        .bind(b.id)
        .bind(&ed)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let volumes: Vec<(i64, i32, Option<String>, Option<String>, i32, Option<i64>, Option<i32>)> = sqlx::query_as(
        "SELECT v.id, v.number, v.label, v.title, v.page_count, v.pdf_file_id, (SELECT min(seq) FROM pages p WHERE p.volume_id = v.id)
         FROM volumes v WHERE v.edition_id = $1 ORDER BY v.number",
    )
    .bind(e.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "book": {"id": b.id, "slug": b.slug, "title": b.title, "direction": b.direction},
        "edition": e,
        "volumes": volumes.into_iter().map(|(id, n, l, t, pc, pdf, first)| json!({"id": id, "number": n, "label": l, "title": t, "page_count": pc, "pdf_file_id": pdf, "first_seq": first})).collect::<Vec<_>>(),
    })))
}

pub async fn edition_toc(State(state): State<AppState>, MaybeUser(user): MaybeUser, Path(edition_id): Path<i64>) -> ApiResult<Json<Value>> {
    if let Some(src) = state.shamela.clone() {
        return Ok(Json(crate::shamela::api::edition_toc(&state, &src, edition_id).await?));
    }
    check_edition_access(&state, user.as_ref(), edition_id).await?;
    let v = cached(&state, format!("toc|{edition_id}"), || async {
        let rows: Vec<(i64, Option<i64>, String, i16, i32, Option<i64>, Option<i32>, Option<String>, Option<i32>)> = sqlx::query_as(
            "SELECT c.id, c.parent_id, c.title, c.level, c.ord, c.start_page_id, p.seq, p.label, v.number
             FROM chapters c LEFT JOIN pages p ON p.id = c.start_page_id LEFT JOIN volumes v ON v.id = p.volume_id
             WHERE c.edition_id = $1 ORDER BY c.ord",
        )
        .bind(edition_id)
        .fetch_all(&state.db)
        .await?;
        Ok(json!(rows
            .into_iter()
            .map(|(id, parent, title, level, ord, page_id, seq, label, vol)| json!({"id": id, "parent_id": parent, "title": title, "level": level, "ord": ord, "page_id": page_id, "seq": seq, "label": label, "volume": vol}))
            .collect::<Vec<_>>()))
    })
    .await?;
    Ok(Json(v))
}

#[derive(FromRow)]
struct PageFull {
    id: i64,
    edition_id: i64,
    volume_id: i64,
    seq: i32,
    printed_no: Option<i32>,
    label: Option<String>,
    pdf_page: Option<i32>,
    kind: String,
    chapter_id: Option<i64>,
    text: String,
    revision: i32,
    updated_at: chrono::DateTime<chrono::Utc>,
    volume_no: i32,
    volume_label: Option<String>,
    volume_pdf: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PageLookup {
    pub seq: Option<i32>,
    pub volume: Option<i32>,
    pub label: Option<String>,
    #[serde(flatten)]
    pub search: crate::routes::search::SearchParams,
}

pub async fn page_by_lookup(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    Path(edition_id): Path<i64>,
    Query(p): Query<PageLookup>,
) -> ApiResult<Json<Value>> {
    if let Some(src) = state.shamela.clone() {
        let ids = crate::shamela::api::page_lookup(&src, edition_id, p.seq.map(i64::from), p.volume.map(i64::from), p.label.clone()).await?;
        let Some(first) = ids.first() else { return Err(ApiError::NotFound) };
        let mut v = crate::shamela::api::page_payload(&state, &src, user.as_ref(), *first, &p.search).await?;
        if ids.len() > 1 {
            v["ambiguous"] = json!(ids);
        }
        return Ok(Json(v));
    }
    check_edition_access(&state, user.as_ref(), edition_id).await?;
    let ids: Vec<i64> = if let Some(seq) = p.seq {
        sqlx::query_scalar("SELECT id FROM pages WHERE edition_id = $1 AND seq = $2").bind(edition_id).bind(seq).fetch_all(&state.db).await?
    } else if let Some(label) = &p.label {
        // Label bisa berulang (penomoran ulang, halaman pendahuluan): kembalikan semua kandidat.
        let folded: String = label.chars().map(|c| maktab_text::arabic::fold_digit(c).unwrap_or(c)).collect();
        sqlx::query_scalar(
            "SELECT p.id FROM pages p JOIN volumes v ON v.id = p.volume_id
             WHERE p.edition_id = $1 AND ($2::int IS NULL OR v.number = $2)
               AND (p.label = $3 OR p.label = $4 OR p.printed_no::text = $4) ORDER BY p.seq LIMIT 20",
        )
        .bind(edition_id)
        .bind(p.volume)
        .bind(label)
        .bind(&folded)
        .fetch_all(&state.db)
        .await?
    } else {
        sqlx::query_scalar("SELECT id FROM pages WHERE edition_id = $1 ORDER BY seq LIMIT 1").bind(edition_id).fetch_all(&state.db).await?
    };
    let Some(first) = ids.first() else { return Err(ApiError::NotFound) };
    let mut v = page_payload(&state, user.as_ref(), *first, &p.search).await?;
    if ids.len() > 1 {
        v["ambiguous"] = json!(ids);
    }
    Ok(Json(v))
}

pub async fn page_by_id(
    State(state): State<AppState>,
    MaybeUser(user): MaybeUser,
    Path(page_id): Path<i64>,
    Query(p): Query<crate::routes::search::SearchParams>,
) -> ApiResult<Json<Value>> {
    if let Some(src) = state.shamela.clone() {
        return Ok(Json(crate::shamela::api::page_payload(&state, &src, user.as_ref(), page_id, &p).await?));
    }
    Ok(Json(page_payload(&state, user.as_ref(), page_id, &p).await?))
}

async fn page_payload(state: &AppState, user: Option<&User>, page_id: i64, sp: &crate::routes::search::SearchParams) -> ApiResult<Value> {
    let pg: PageFull = sqlx::query_as(
        "SELECT p.id, p.edition_id, p.volume_id, p.seq, p.printed_no, p.label, p.pdf_page, p.kind, p.chapter_id, p.text, p.revision, p.updated_at,
                v.number AS volume_no, v.label AS volume_label, v.pdf_file_id AS volume_pdf
         FROM pages p JOIN volumes v ON v.id = p.volume_id WHERE p.id = $1",
    )
    .bind(page_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let (_, book_id) = check_edition_access(state, user, pg.edition_id).await?;
    let footnotes: Vec<(i32, Option<String>, String)> =
        sqlx::query_as("SELECT ord, marker, text FROM footnotes WHERE page_id = $1 ORDER BY ord").bind(page_id).fetch_all(&state.db).await?;
    let layers: Vec<(i16, String)> =
        sqlx::query_as("SELECT layer, text FROM text_segments WHERE page_id = $1 ORDER BY ord").bind(page_id).fetch_all(&state.db).await?;
    let nav: (Option<i64>, Option<i64>, i64, Option<i32>, Option<i32>) = sqlx::query_as(
        "SELECT (SELECT id FROM pages WHERE edition_id = $1 AND seq < $2 ORDER BY seq DESC LIMIT 1),
                (SELECT id FROM pages WHERE edition_id = $1 AND seq > $2 ORDER BY seq LIMIT 1),
                (SELECT count(*) FROM pages WHERE edition_id = $1),
                (SELECT min(seq) FROM pages WHERE edition_id = $1),
                (SELECT max(seq) FROM pages WHERE edition_id = $1)",
    )
    .bind(pg.edition_id)
    .bind(pg.seq)
    .fetch_one(&state.db)
    .await?;
    let chapter: Option<(i64, String, Vec<i64>)> = match pg.chapter_id {
        Some(c) => sqlx::query_as("SELECT id, title, path FROM chapters WHERE id = $1").bind(c).fetch_optional(&state.db).await?,
        None => None,
    };
    let breadcrumb: Vec<(i64, String)> = match &chapter {
        Some((_, _, path)) if !path.is_empty() => {
            sqlx::query_as("SELECT id, title FROM chapters WHERE id = ANY($1) ORDER BY level").bind(path).fetch_all(&state.db).await?
        }
        _ => vec![],
    };
    let meta: (String, String, Option<String>, String, String, Option<String>, Option<i32>, Option<i32>, Option<String>, Option<String>, Option<i64>, String, Option<String>) = sqlx::query_as(
        "SELECT b.slug, b.title, l.direction, e.slug, e.label, pub.name, e.year_ce, e.year_h, e.place, e.printing, e.pdf_file_id, e.verification, l.code
         FROM editions e JOIN books b ON b.id = e.book_id LEFT JOIN languages l ON l.id = b.language_id LEFT JOIN publishers pub ON pub.id = e.publisher_id
         WHERE e.id = $1",
    )
    .bind(pg.edition_id)
    .fetch_one(&state.db)
    .await?;
    let authors: Vec<(i64, String, String, Option<i32>, Option<String>)> = sqlx::query_as(
        "SELECT p.id, p.slug, p.name, p.death_h, p.full_name FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = $1 ORDER BY ba.ord",
    )
    .bind(book_id)
    .fetch_all(&state.db)
    .await?;
    let contributors: Vec<(String, String)> = sqlx::query_as(
        "SELECT ec.role, p.name FROM edition_contributors ec JOIN persons p ON p.id = ec.person_id WHERE ec.edition_id = $1 ORDER BY ec.role, ec.ord",
    )
    .bind(pg.edition_id)
    .fetch_all(&state.db)
    .await?;

    // Highlight opsional (dari hasil pencarian) — dihitung pada teks asli.
    let mut highlighted: Option<Value> = None;
    if !sp.q.trim().is_empty() {
        if let Ok(node) = maktab_search::query::parse(&sp.q) {
            let opts = crate::routes::search::options_from(sp);
            let engine = state.engine();
            let text = pg.text.clone();
            let notes: Vec<String> = footnotes.iter().map(|f| f.2.clone()).collect();
            let (frags, count, foot_frags) = tokio::task::spawn_blocking(move || {
                let h = engine.highlighter(&node, &opts);
                let (f, c) = h.full(&text);
                let ff: Vec<_> = notes.iter().map(|n| h.full(n)).collect();
                (f, c, ff)
            })
            .await
            .map_err(|e| ApiError::Other(e.into()))?;
            let foot_count: usize = foot_frags.iter().map(|x| x.1).sum();
            highlighted = Some(json!({
                "fragments": frags,
                "count": count,
                "footnotes": foot_frags.into_iter().map(|x| x.0).collect::<Vec<_>>(),
                "footnote_count": foot_count,
            }));
        }
    }
    let user_data = match user {
        Some(u) => {
            let bm: Option<i64> = sqlx::query_scalar("SELECT id FROM bookmarks WHERE user_id = $1 AND page_id = $2 AND source = 0").bind(u.id).bind(page_id).fetch_optional(&state.db).await?;
            let hl: Vec<(i64, String, i32, i32, String)> = sqlx::query_as("SELECT id, quote, start_cp, end_cp, color FROM highlights WHERE user_id = $1 AND page_id = $2 AND source = 0 ORDER BY start_cp")
                .bind(u.id)
                .bind(page_id)
                .fetch_all(&state.db)
                .await?;
            let notes: Vec<(i64, Option<String>, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT id, quote, body, updated_at FROM notes WHERE user_id = $1 AND page_id = $2 AND source = 0 ORDER BY created_at")
                .bind(u.id)
                .bind(page_id)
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
    Ok(json!({
        "id": pg.id, "seq": pg.seq, "printed_no": pg.printed_no, "label": pg.label, "pdf_page": pg.pdf_page, "kind": pg.kind,
        "text": pg.text, "revision": pg.revision, "updated_at": pg.updated_at,
        "footnotes": footnotes.into_iter().map(|(o, m, t)| json!({"ord": o, "marker": m, "text": t})).collect::<Vec<_>>(),
        "layers": layers.into_iter().map(|(l, t)| json!({"layer": match l { 1 => "matn", 2 => "sharh", _ => "hashiya" }, "text": t})).collect::<Vec<_>>(),
        "volume": {"id": pg.volume_id, "number": pg.volume_no, "label": pg.volume_label, "pdf_file_id": pg.volume_pdf},
        "chapter": chapter.map(|(id, t, _)| json!({"id": id, "title": t})),
        "breadcrumb": breadcrumb.into_iter().map(|(id, t)| json!({"id": id, "title": t})).collect::<Vec<_>>(),
        "nav": {"prev": nav.0, "next": nav.1, "total": nav.2, "first_seq": nav.3, "last_seq": nav.4},
        "book": {"id": book_id, "slug": meta.0, "title": meta.1, "direction": meta.2, "language_code": meta.12},
        "edition": {"id": pg.edition_id, "slug": meta.3, "label": meta.4, "publisher": meta.5, "year_ce": meta.6, "year_h": meta.7, "place": meta.8, "printing": meta.9, "pdf_file_id": meta.10, "verification": meta.11},
        "authors": authors.into_iter().map(|(id, s, n, d, f)| json!({"id": id, "slug": s, "name": n, "death_h": d, "full_name": f})).collect::<Vec<_>>(),
        "contributors": contributors.into_iter().map(|(r, n)| json!({"role": r, "name": n})).collect::<Vec<_>>(),
        "highlight": highlighted,
        "user": user_data,
    }))
}

pub async fn list_authors(State(state): State<AppState>, Query(p): Query<BookListParams>) -> ApiResult<Json<Value>> {
    let size = p.size.unwrap_or(48).clamp(1, 200);
    let page = p.page.unwrap_or(1).max(1);
    if let Some(src) = &state.shamela {
        return Ok(Json(crate::shamela::api::list_authors(src, p.q.as_deref(), p.sort.as_deref(), page, size)));
    }
    let label = p.q.as_deref().map(maktab_text::normalize::normalize_label).filter(|s| !s.is_empty());
    let order = if p.sort.as_deref() == Some("death") { "p.death_h NULLS LAST, p.search_label" } else { "p.search_label" };
    let rows: Vec<(i64, String, String, Option<String>, Option<i32>, Option<i32>, i64, i64)> = sqlx::query_as(&format!(
        "SELECT p.id, p.slug, p.name, p.name_ar, p.death_h, p.death_ce,
                (SELECT count(*) FROM book_authors ba JOIN books b ON b.id = ba.book_id WHERE ba.person_id = p.id AND b.status = 'published'),
                count(*) OVER ()
         FROM persons p
         WHERE ($1::text IS NULL OR p.search_label LIKE '%' || $1 || '%')
           AND EXISTS (SELECT 1 FROM book_authors ba WHERE ba.person_id = p.id UNION SELECT 1 FROM edition_contributors ec WHERE ec.person_id = p.id)
         ORDER BY {order} LIMIT $2 OFFSET $3"
    ))
    .bind(&label)
    .bind(size)
    .bind((page - 1) * size)
    .fetch_all(&state.db)
    .await?;
    let total = rows.first().map(|r| r.7).unwrap_or(0);
    Ok(Json(json!({
        "total": total, "page": page, "size": size,
        "items": rows.into_iter().map(|(id, s, n, a, d, dc, b, _)| json!({"id": id, "slug": s, "name": n, "name_ar": a, "death_h": d, "death_ce": dc, "books": b})).collect::<Vec<_>>(),
    })))
}

pub async fn author_detail(State(state): State<AppState>, MaybeUser(user): MaybeUser, Path(slug): Path<String>) -> ApiResult<Json<Value>> {
    if let Some(src) = &state.shamela {
        return Ok(Json(crate::shamela::api::author_detail(src, &slug)?));
    }
    let (lv, unpub) = access_sql(user.as_ref());
    let a: (i64, String, String, Option<String>, Option<String>, Option<String>, Option<i32>, Option<i32>, Option<i32>, Option<i32>, Option<String>, Option<String>) = sqlx::query_as(
        "SELECT p.id, p.slug, p.name, p.full_name, p.name_ar, p.transliteration, p.birth_h, p.death_h, p.birth_ce, p.death_ce, m.name, p.bio
         FROM persons p LEFT JOIN madhhabs m ON m.id = p.madhhab_id WHERE p.slug = $1 OR p.id::text = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let books: Vec<BookCard> = sqlx::query_as(&format!(
        "{BOOK_CARD_SELECT} WHERE {BOOK_VISIBLE} AND b.id IN (SELECT book_id FROM book_authors WHERE person_id = $3) ORDER BY b.search_label"
    ))
    .bind(&lv)
    .bind(unpub)
    .bind(a.0)
    .fetch_all(&state.db)
    .await?;
    let contributed: Vec<(String, String, String, String)> = sqlx::query_as(&format!(
        "SELECT b.slug, b.title, e.label, ec.role FROM edition_contributors ec JOIN editions e ON e.id = ec.edition_id JOIN books b ON b.id = e.book_id
         WHERE ec.person_id = $3 AND {BOOK_VISIBLE}"
    ))
    .bind(&lv)
    .bind(unpub)
    .bind(a.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "id": a.0, "slug": a.1, "name": a.2, "full_name": a.3, "name_ar": a.4, "transliteration": a.5,
        "birth_h": a.6, "death_h": a.7, "birth_ce": a.8, "death_ce": a.9, "madhhab": a.10, "bio": a.11,
        "books": books,
        "contributions": contributed.into_iter().map(|(s, t, l, r)| json!({"book_slug": s, "book_title": t, "edition": l, "role": r})).collect::<Vec<_>>(),
    })))
}

pub async fn list_categories(State(state): State<AppState>, MaybeUser(user): MaybeUser) -> ApiResult<Json<Value>> {
    if let Some(src) = &state.shamela {
        return Ok(Json(crate::shamela::api::list_categories(src)));
    }
    let (lv, unpub) = access_sql(user.as_ref());
    let key = format!("cats|{}", access_scope_key(&access_levels(user.as_ref())));
    let v = cached(&state, key, || async {
        let rows: Vec<(i64, Option<i64>, String, String, Option<String>, Option<String>, i64)> = sqlx::query_as(&format!(
            "SELECT c.id, c.parent_id, c.slug, c.name, c.name_ar, c.description,
                    (SELECT count(*) FROM book_categories bc JOIN books b ON b.id = bc.book_id WHERE bc.category_id = c.id AND {BOOK_VISIBLE})
             FROM categories c ORDER BY c.sort_order, c.name"
        ))
        .bind(&lv)
        .bind(unpub)
        .fetch_all(&state.db)
        .await?;
        Ok(json!(rows
            .into_iter()
            .map(|(id, p, s, n, a, d, c)| json!({"id": id, "parent_id": p, "slug": s, "name": n, "name_ar": a, "description": d, "books": c}))
            .collect::<Vec<_>>()))
    })
    .await?;
    Ok(Json(v))
}

pub async fn category_detail(State(state): State<AppState>, Path(slug): Path<String>) -> ApiResult<Json<Value>> {
    if let Some(src) = &state.shamela {
        return Ok(Json(crate::shamela::api::category_detail(src, &slug)?));
    }
    let c: (i64, Option<i64>, String, String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT id, parent_id, slug, name, name_ar, description FROM categories WHERE slug = $1 OR id::text = $1")
            .bind(&slug)
            .fetch_optional(&state.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let children: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT id, slug, name FROM categories WHERE parent_id = $1 ORDER BY sort_order, name").bind(c.0).fetch_all(&state.db).await?;
    let parents: Vec<(i64, String, String)> = sqlx::query_as(
        "WITH RECURSIVE up AS (SELECT id, parent_id, slug, name, 0 AS d FROM categories WHERE id = $1
           UNION SELECT c.id, c.parent_id, c.slug, c.name, up.d + 1 FROM categories c JOIN up ON c.id = up.parent_id)
         SELECT id, slug, name FROM up WHERE id <> $1 ORDER BY d DESC",
    )
    .bind(c.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "id": c.0, "parent_id": c.1, "slug": c.2, "name": c.3, "name_ar": c.4, "description": c.5,
        "children": children.into_iter().map(|(id, s, n)| json!({"id": id, "slug": s, "name": n})).collect::<Vec<_>>(),
        "parents": parents.into_iter().map(|(id, s, n)| json!({"id": id, "slug": s, "name": n})).collect::<Vec<_>>(),
    })))
}

pub async fn collection_detail(State(state): State<AppState>, MaybeUser(user): MaybeUser, Path(slug): Path<String>) -> ApiResult<Json<Value>> {
    let c: (i64, Option<i64>, String, String, Option<String>, bool) =
        sqlx::query_as("SELECT id, owner_id, slug, name, description, is_public FROM collections WHERE (slug = $1 AND owner_id IS NULL) OR id::text = $1 LIMIT 1")
            .bind(&slug)
            .fetch_optional(&state.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let is_owner = user.as_ref().is_some_and(|u| Some(u.id) == c.1);
    if !c.5 && !is_owner {
        return Err(ApiError::NotFound);
    }
    if let Some(src) = &state.shamela {
        // Koleksi pribadi berisi kitab Syamilah: kartu dari katalog di memori.
        let ids: Vec<i64> = sqlx::query_scalar("SELECT book_id FROM collection_books WHERE collection_id = $1 AND source = $2 ORDER BY ord, book_id")
            .bind(c.0)
            .bind(state.source_code())
            .fetch_all(&state.db)
            .await?;
        let books: Vec<Value> = ids.iter().filter_map(|id| src.catalog.book(*id)).map(|b| crate::shamela::api::book_card(src, b)).collect();
        return Ok(Json(json!({"id": c.0, "slug": c.2, "name": c.3, "description": c.4, "is_public": c.5, "is_owner": is_owner, "books": books})));
    }
    let (lv, unpub) = access_sql(user.as_ref());
    let books: Vec<BookCard> = sqlx::query_as(&format!(
        "{BOOK_CARD_SELECT} JOIN collection_books cb ON cb.book_id = b.id AND cb.source = 0 WHERE cb.collection_id = $3 AND {BOOK_VISIBLE} ORDER BY cb.ord, b.search_label"
    ))
    .bind(&lv)
    .bind(unpub)
    .bind(c.0)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({"id": c.0, "slug": c.2, "name": c.3, "description": c.4, "is_public": c.5, "is_owner": is_owner, "books": books})))
}

/// Data sitemap: hanya konten publik.
pub async fn sitemap(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    if let Some(src) = &state.shamela {
        return Ok(Json(crate::shamela::api::sitemap(src)));
    }
    let v = cached(&state, "sitemap".into(), || async {
        let books: Vec<(String, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as("SELECT slug, updated_at FROM books WHERE status = 'published' AND access_level = 0 ORDER BY id").fetch_all(&state.db).await?;
        let authors: Vec<(String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "SELECT DISTINCT p.slug, p.updated_at FROM persons p JOIN book_authors ba ON ba.person_id = p.id JOIN books b ON b.id = ba.book_id
             WHERE b.status = 'published' AND b.access_level = 0",
        )
        .fetch_all(&state.db)
        .await?;
        let cats: Vec<(String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT slug, updated_at FROM categories").fetch_all(&state.db).await?;
        let s = |v: Vec<(String, chrono::DateTime<chrono::Utc>)>| v.into_iter().map(|(s, u)| json!({"slug": s, "updated_at": u})).collect::<Vec<_>>();
        Ok(json!({"books": s(books), "authors": s(authors), "categories": s(cats)}))
    })
    .await?;
    Ok(Json(v))
}

/// Unduh/tampilkan berkas (PDF sumber, sampul) dengan pemeriksaan akses edisi.
pub async fn file(State(state): State<AppState>, MaybeUser(user): MaybeUser, Path(id): Path<i64>) -> ApiResult<Response> {
    let f: (String, String, String, String) =
        sqlx::query_as("SELECT kind, filename, mime, storage_path FROM source_files WHERE id = $1").bind(id).fetch_optional(&state.db).await?.ok_or(ApiError::NotFound)?;
    // Hanya PDF/sampul yang dapat diakses publik, dan hanya bila edisi/buku terkait dapat diakses.
    match f.0.as_str() {
        "pdf" => {
            let ed: Option<i64> = sqlx::query_scalar(
                "SELECT e.id FROM editions e WHERE e.pdf_file_id = $1 UNION SELECT v.edition_id FROM volumes v WHERE v.pdf_file_id = $1 LIMIT 1",
            )
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
            check_edition_access(&state, user.as_ref(), ed.ok_or(ApiError::NotFound)?).await?;
        }
        "cover" => {}
        _ => {
            let u = user.as_ref().ok_or(ApiError::NotFound)?;
            u.require("library.edit")?;
        }
    }
    let path = state.cfg.storage_dir().join(&f.3);
    let bytes = tokio::fs::read(&path).await.map_err(|_| ApiError::NotFound)?;
    let disposition = format!("inline; filename*=UTF-8''{}", urlencode(&f.1));
    let mut resp = Response::new(Body::from(bytes));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(&f.2).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disposition).unwrap_or(HeaderValue::from_static("inline")));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=3600"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    Ok(resp)
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
