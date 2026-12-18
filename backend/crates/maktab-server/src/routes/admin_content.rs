//! Admin: pengelolaan konten (buku, edisi, halaman, entitas referensi,
//! import, ekspor). Setiap perubahan dicatat di audit log dan dijadwalkan
//! ke outbox indeks dalam transaksi yang sama.

use crate::auth::{AuthUser, audit};
use crate::error::{ApiError, ApiResult};
use crate::import;
use crate::state::AppState;
use axum::Json;
use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum_extra::extract::Query;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Transaction};

async fn outbox_book(tx: &mut Transaction<'_, Postgres>, book_id: i64) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO index_outbox (edition_id, op) SELECT id, 'upsert' FROM editions WHERE book_id = $1")
        .bind(book_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn outbox_edition(tx: &mut Transaction<'_, Postgres>, edition_id: i64, op: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO index_outbox (edition_id, op) VALUES ($1, $2)").bind(edition_id).bind(op).execute(&mut **tx).await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Buku
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AdminListParams {
    pub q: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub size: Option<i64>,
}

pub async fn list_books(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<AdminListParams>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let size = p.size.unwrap_or(50).clamp(1, 200);
    let page = p.page.unwrap_or(1).max(1);
    let label = p.q.as_deref().map(maktab_text::normalize::normalize_label).filter(|s| !s.is_empty());
    let rows: Vec<(i64, String, String, String, String, i16, i64, i64, Option<String>, chrono::DateTime<chrono::Utc>, i64)> = sqlx::query_as(
        "SELECT b.id, b.slug, b.title, b.status, b.verification, b.access_level,
                (SELECT count(*) FROM editions e WHERE e.book_id = b.id),
                (SELECT COALESCE(sum(page_count),0)::bigint FROM editions e WHERE e.book_id = b.id),
                (SELECT string_agg(p.name, ', ' ORDER BY ba.ord) FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = b.id),
                b.updated_at, count(*) OVER ()
         FROM books b
         WHERE ($1::text IS NULL OR b.search_label LIKE '%' || $1 || '%' OR b.id::text = $1)
           AND ($2::text IS NULL OR b.status = $2)
         ORDER BY b.updated_at DESC LIMIT $3 OFFSET $4",
    )
    .bind(&label)
    .bind(&p.status)
    .bind(size)
    .bind((page - 1) * size)
    .fetch_all(&state.db)
    .await?;
    let total = rows.first().map(|r| r.10).unwrap_or(0);
    Ok(Json(json!({
        "total": total, "page": page, "size": size,
        "items": rows.into_iter().map(|r| json!({"id": r.0, "slug": r.1, "title": r.2, "status": r.3, "verification": r.4, "access_level": r.5, "editions": r.6, "pages": r.7, "authors": r.8, "updated_at": r.9})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct BookBody {
    pub title: String,
    pub alt_titles: Vec<String>,
    pub short_title: Option<String>,
    pub transliteration: Option<String>,
    pub popular_name: Option<String>,
    pub description: Option<String>,
    pub field: Option<String>,
    pub language_id: Option<i16>,
    pub madhhab_id: Option<i16>,
    pub status: Option<String>,
    pub verification: Option<String>,
    pub access_level: Option<i16>,
    pub rights: Option<String>,
    pub digital_source: Option<String>,
    pub author_ids: Vec<i64>,
    pub category_ids: Vec<i64>,
    pub tag_ids: Vec<i64>,
}

async fn set_book_relations(tx: &mut Transaction<'_, Postgres>, id: i64, b: &BookBody) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM book_authors WHERE book_id = $1").bind(id).execute(&mut **tx).await?;
    for (i, a) in b.author_ids.iter().enumerate() {
        sqlx::query("INSERT INTO book_authors (book_id, person_id, ord) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(id).bind(a).bind(i as i16).execute(&mut **tx).await?;
    }
    sqlx::query("DELETE FROM book_categories WHERE book_id = $1").bind(id).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO book_categories (book_id, category_id) SELECT $1, unnest($2::bigint[]) ON CONFLICT DO NOTHING").bind(id).bind(&b.category_ids).execute(&mut **tx).await?;
    sqlx::query("DELETE FROM book_tags WHERE book_id = $1").bind(id).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO book_tags (book_id, tag_id) SELECT $1, unnest($2::bigint[]) ON CONFLICT DO NOTHING").bind(id).bind(&b.tag_ids).execute(&mut **tx).await?;
    Ok(())
}

fn check_status(u: &crate::auth::User, b: &BookBody) -> ApiResult<()> {
    if let Some(s) = &b.status {
        if !["draft", "published", "archived"].contains(&s.as_str()) {
            return Err(ApiError::BadRequest("Status tidak valid".into()));
        }
        if s == "published" {
            u.require("library.publish")?;
        }
    }
    if let Some(v) = &b.verification {
        if !["unverified", "in_review", "verified", "ocr_unverified"].contains(&v.as_str()) {
            return Err(ApiError::BadRequest("Status verifikasi tidak valid".into()));
        }
        u.require("library.verify")?;
    }
    if b.title.trim().is_empty() {
        return Err(ApiError::BadRequest("Judul wajib diisi".into()));
    }
    Ok(())
}

pub async fn create_book(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<BookBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    check_status(&u, &b)?;
    let mut tx = state.db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO books (slug, title, alt_titles, short_title, transliteration, popular_name, description, field, language_id, madhhab_id,
                            status, verification, access_level, rights, digital_source, search_label)
         VALUES ('tmp-' || gen_random_uuid(), $1,$2,$3,$4,$5,$6,$7,$8,$9, COALESCE($10,'draft'), COALESCE($11,'unverified'), COALESCE($12,0), $13,$14,$15) RETURNING id",
    )
    .bind(b.title.trim())
    .bind(&b.alt_titles)
    .bind(&b.short_title)
    .bind(&b.transliteration)
    .bind(&b.popular_name)
    .bind(&b.description)
    .bind(&b.field)
    .bind(b.language_id)
    .bind(b.madhhab_id)
    .bind(&b.status)
    .bind(&b.verification)
    .bind(b.access_level.map(|a| a.clamp(0, 2)))
    .bind(&b.rights)
    .bind(&b.digital_source)
    .bind(maktab_text::normalize::normalize_label(&b.title))
    .fetch_one(&mut *tx)
    .await?;
    let slug = format!("{}-{id}", import::make_slug(b.transliteration.as_deref().unwrap_or(&b.title), "kitab"));
    sqlx::query("UPDATE books SET slug = $2 WHERE id = $1").bind(id).bind(&slug).execute(&mut *tx).await?;
    set_book_relations(&mut tx, id, &b).await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "book.create", "book", id, json!({"title": b.title})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"id": id, "slug": slug})))
}

pub async fn get_book(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let v: Value = sqlx::query_scalar(
        "SELECT to_jsonb(b) - 'search_label' || jsonb_build_object(
            'author_ids', COALESCE((SELECT jsonb_agg(person_id ORDER BY ord) FROM book_authors WHERE book_id = b.id), '[]'),
            'authors', COALESCE((SELECT jsonb_agg(jsonb_build_object('id', p.id, 'name', p.name) ORDER BY ba.ord) FROM book_authors ba JOIN persons p ON p.id = ba.person_id WHERE ba.book_id = b.id), '[]'),
            'category_ids', COALESCE((SELECT jsonb_agg(category_id) FROM book_categories WHERE book_id = b.id), '[]'),
            'tag_ids', COALESCE((SELECT jsonb_agg(tag_id) FROM book_tags WHERE book_id = b.id), '[]'),
            'editions', COALESCE((SELECT jsonb_agg(jsonb_build_object('id', e.id, 'slug', e.slug, 'label', e.label, 'is_default', e.is_default,
                         'volume_count', e.volume_count, 'page_count', e.page_count, 'verification', e.verification, 'year_ce', e.year_ce, 'year_h', e.year_h,
                         'publisher_id', e.publisher_id, 'place', e.place, 'printing', e.printing, 'edition_no', e.edition_no, 'isbn', e.isbn, 'notes', e.notes,
                         'has_layers', e.has_layers, 'pdf_file_id', e.pdf_file_id,
                         'contributors', COALESCE((SELECT jsonb_agg(jsonb_build_object('person_id', ec.person_id, 'name', p.name, 'role', ec.role)) FROM edition_contributors ec JOIN persons p ON p.id = ec.person_id WHERE ec.edition_id = e.id), '[]'),
                         'indexed', (SELECT jsonb_build_object('segments', s.segment_count, 'at', s.indexed_at) FROM edition_index_state s WHERE s.edition_id = e.id))
                         ORDER BY e.id) FROM editions e WHERE e.book_id = b.id), '[]'))
         FROM books b WHERE b.id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(v))
}

pub async fn update_book(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<BookBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    check_status(&u, &b)?;
    let mut tx = state.db.begin().await?;
    let before: Value = sqlx::query_scalar("SELECT to_jsonb(b) - 'search_label' FROM books b WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;
    sqlx::query(
        "UPDATE books SET title = $2, alt_titles = $3, short_title = $4, transliteration = $5, popular_name = $6, description = $7, field = $8,
                language_id = $9, madhhab_id = $10, status = COALESCE($11, status), verification = COALESCE($12, verification),
                access_level = COALESCE($13, access_level), rights = $14, digital_source = $15, search_label = $16, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(b.title.trim())
    .bind(&b.alt_titles)
    .bind(&b.short_title)
    .bind(&b.transliteration)
    .bind(&b.popular_name)
    .bind(&b.description)
    .bind(&b.field)
    .bind(b.language_id)
    .bind(b.madhhab_id)
    .bind(&b.status)
    .bind(&b.verification)
    .bind(b.access_level.map(|a| a.clamp(0, 2)))
    .bind(&b.rights)
    .bind(&b.digital_source)
    .bind(maktab_text::normalize::normalize_label(&b.title))
    .execute(&mut *tx)
    .await?;
    set_book_relations(&mut tx, id, &b).await?;
    outbox_book(&mut tx, id).await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "book.update", "book", id, json!({"before": before})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_book(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.publish")?;
    let mut tx = state.db.begin().await?;
    let editions: Vec<i64> = sqlx::query_scalar("SELECT id FROM editions WHERE book_id = $1").bind(id).fetch_all(&mut *tx).await?;
    let title: String = sqlx::query_scalar("SELECT title FROM books WHERE id = $1").bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    sqlx::query("DELETE FROM books WHERE id = $1").bind(id).execute(&mut *tx).await?;
    for e in &editions {
        outbox_edition(&mut tx, *e, "delete").await?;
    }
    tx.commit().await?;
    audit(&state, Some(u.id), "book.delete", "book", id, json!({"title": title, "editions": editions})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

/// Unggah sampul (PNG/JPEG/WebP, maks 5 MB, diverifikasi magic bytes).
pub async fn upload_cover(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, mut mp: Multipart) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let field = mp.next_field().await.map_err(|e| ApiError::BadRequest(e.to_string()))?.ok_or_else(|| ApiError::BadRequest("berkas tidak ada".into()))?;
    let name = field.file_name().unwrap_or("cover").to_owned();
    let bytes = field.bytes().await.map_err(|e| ApiError::BadRequest(e.to_string()))?;
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(ApiError::PayloadTooLarge);
    }
    let ok = bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xFF\xD8\xFF") || (bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP");
    if !ok {
        return Err(ApiError::BadRequest("Sampul harus PNG, JPEG, atau WebP".into()));
    }
    let (fid, _, _) = import::store_upload(&state, &name, &bytes, "cover", Some(u.id)).await?;
    sqlx::query("UPDATE books SET cover_file_id = $2, updated_at = now() WHERE id = $1").bind(id).bind(fid).execute(&state.db).await?;
    audit(&state, Some(u.id), "book.cover", "book", id, json!({"file_id": fid})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"file_id": fid})))
}

// ---------------------------------------------------------------------------
// Edisi & jilid & bab
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct EditionBody {
    pub label: String,
    pub publisher_id: Option<i64>,
    pub place: Option<String>,
    pub year_h: Option<i32>,
    pub year_ce: Option<i32>,
    pub printing: Option<String>,
    pub edition_no: Option<String>,
    pub isbn: Option<String>,
    pub is_default: bool,
    pub verification: Option<String>,
    pub notes: Option<String>,
    pub contributors: Vec<ContributorBody>,
}

#[derive(Deserialize, Default, Clone)]
pub struct ContributorBody {
    pub person_id: i64,
    pub role: String,
}

pub async fn update_edition(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<EditionBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    if b.verification.is_some() {
        u.require("library.verify")?;
    }
    let mut tx = state.db.begin().await?;
    let book_id: i64 = sqlx::query_scalar("SELECT book_id FROM editions WHERE id = $1 FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    if b.is_default {
        sqlx::query("UPDATE editions SET is_default = false WHERE book_id = $1 AND id <> $2").bind(book_id).bind(id).execute(&mut *tx).await?;
    }
    sqlx::query(
        "UPDATE editions SET label = $2, publisher_id = $3, place = $4, year_h = $5, year_ce = $6, printing = $7, edition_no = $8, isbn = $9,
                is_default = $10, verification = COALESCE($11, verification), notes = $12, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(b.label.trim())
    .bind(b.publisher_id)
    .bind(&b.place)
    .bind(b.year_h)
    .bind(b.year_ce)
    .bind(&b.printing)
    .bind(&b.edition_no)
    .bind(&b.isbn)
    .bind(b.is_default)
    .bind(&b.verification)
    .bind(&b.notes)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM edition_contributors WHERE edition_id = $1").bind(id).execute(&mut *tx).await?;
    for (i, c) in b.contributors.iter().enumerate() {
        if !["muhaqqiq", "editor", "translator"].contains(&c.role.as_str()) {
            return Err(ApiError::BadRequest("Peran kontributor tidak valid".into()));
        }
        sqlx::query("INSERT INTO edition_contributors (edition_id, person_id, role, ord) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(c.person_id)
            .bind(&c.role)
            .bind(i as i16)
            .execute(&mut *tx)
            .await?;
    }
    outbox_edition(&mut tx, id, "upsert").await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "edition.update", "edition", id, json!({"label": b.label})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_edition(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.publish")?;
    let mut tx = state.db.begin().await?;
    let n = sqlx::query("DELETE FROM editions WHERE id = $1").bind(id).execute(&mut *tx).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    outbox_edition(&mut tx, id, "delete").await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "edition.delete", "edition", id, json!({})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

/// Unggah PDF sumber untuk edisi (atau jilid dengan ?volume=N).
pub async fn upload_pdf(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Query(q): Query<std::collections::HashMap<String, String>>, mut mp: Multipart) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let field = mp.next_field().await.map_err(|e| ApiError::BadRequest(e.to_string()))?.ok_or_else(|| ApiError::BadRequest("berkas tidak ada".into()))?;
    let name = field.file_name().unwrap_or("sumber.pdf").to_owned();
    let bytes = field.bytes().await.map_err(|e| ApiError::BadRequest(e.to_string()))?;
    if !bytes.starts_with(b"%PDF-") {
        return Err(ApiError::BadRequest("Berkas bukan PDF".into()));
    }
    let (fid, _, _) = import::store_upload(&state, &name, &bytes, "pdf", Some(u.id)).await?;
    match q.get("volume").and_then(|v| v.parse::<i32>().ok()) {
        Some(vn) => sqlx::query("UPDATE volumes SET pdf_file_id = $3 WHERE edition_id = $1 AND number = $2").bind(id).bind(vn).bind(fid).execute(&state.db).await?,
        None => sqlx::query("UPDATE editions SET pdf_file_id = $2 WHERE id = $1").bind(id).bind(fid).execute(&state.db).await?,
    };
    audit(&state, Some(u.id), "edition.pdf", "edition", id, json!({"file_id": fid})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"file_id": fid})))
}

#[derive(Deserialize)]
pub struct VolumeBody {
    pub label: Option<String>,
    pub title: Option<String>,
}

pub async fn update_volume(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<VolumeBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    sqlx::query("UPDATE volumes SET label = $2, title = $3 WHERE id = $1").bind(id).bind(&b.label).bind(&b.title).execute(&state.db).await?;
    audit(&state, Some(u.id), "volume.update", "volume", id, json!({"label": b.label})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct ChapterBody {
    pub title: String,
    pub parent_id: Option<i64>,
    pub start_page_id: Option<i64>,
}

async fn recompute_chapters(tx: &mut Transaction<'_, Postgres>, edition_id: i64) -> sqlx::Result<()> {
    // Hitung ulang level/path, urutan (berdasarkan halaman awal), dan bab tiap halaman.
    sqlx::query(
        "WITH RECURSIVE t AS (
            SELECT id, parent_id, 1 AS level, ARRAY[]::bigint[] AS path FROM chapters WHERE edition_id = $1 AND parent_id IS NULL
            UNION ALL SELECT c.id, c.parent_id, t.level + 1, t.path || t.id FROM chapters c JOIN t ON c.parent_id = t.id)
         UPDATE chapters c SET level = t.level, path = t.path FROM t WHERE c.id = t.id",
    )
    .bind(edition_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE chapters c SET ord = s.rn FROM (
            SELECT c2.id, row_number() OVER (ORDER BY p.seq NULLS LAST, c2.level, c2.id) AS rn
            FROM chapters c2 LEFT JOIN pages p ON p.id = c2.start_page_id WHERE c2.edition_id = $1) s WHERE c.id = s.id",
    )
    .bind(edition_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE pages p SET chapter_id = (
            SELECT c.id FROM chapters c JOIN pages sp ON sp.id = c.start_page_id
            WHERE c.edition_id = p.edition_id AND sp.seq <= p.seq ORDER BY sp.seq DESC, c.level DESC LIMIT 1)
         WHERE p.edition_id = $1",
    )
    .bind(edition_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn create_chapter(State(state): State<AppState>, AuthUser(u): AuthUser, Path(edition_id): Path<i64>, Json(b): Json<ChapterBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let mut tx = state.db.begin().await?;
    let id: i64 = sqlx::query_scalar("INSERT INTO chapters (edition_id, parent_id, title, ord, start_page_id) VALUES ($1,$2,$3,0,$4) RETURNING id")
        .bind(edition_id)
        .bind(b.parent_id)
        .bind(b.title.trim())
        .bind(b.start_page_id)
        .fetch_one(&mut *tx)
        .await?;
    recompute_chapters(&mut tx, edition_id).await?;
    outbox_edition(&mut tx, edition_id, "upsert").await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "chapter.create", "chapter", id, json!({"title": b.title})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"id": id})))
}

pub async fn update_chapter(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<ChapterBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let mut tx = state.db.begin().await?;
    let edition_id: i64 = sqlx::query_scalar("UPDATE chapters SET title = $2, parent_id = $3, start_page_id = $4 WHERE id = $1 RETURNING edition_id")
        .bind(id)
        .bind(b.title.trim())
        .bind(b.parent_id.filter(|p| *p != id))
        .bind(b.start_page_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;
    recompute_chapters(&mut tx, edition_id).await?;
    outbox_edition(&mut tx, edition_id, "upsert").await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "chapter.update", "chapter", id, json!({"title": b.title})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_chapter(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let mut tx = state.db.begin().await?;
    let edition_id: i64 = sqlx::query_scalar("DELETE FROM chapters WHERE id = $1 RETURNING edition_id").bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    recompute_chapters(&mut tx, edition_id).await?;
    outbox_edition(&mut tx, edition_id, "upsert").await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "chapter.delete", "chapter", id, json!({})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Halaman: editor teks, revisi, validasi
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PageListParams {
    pub volume: Option<i32>,
    pub from: Option<i32>,
    pub size: Option<i64>,
}

pub async fn list_pages(State(state): State<AppState>, AuthUser(u): AuthUser, Path(edition_id): Path<i64>, Query(p): Query<PageListParams>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let rows: Vec<(i64, i32, Option<String>, Option<i32>, i32, String, i32, i32, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT p.id, p.seq, p.label, p.printed_no, v.number, p.kind, p.char_count, p.revision, p.updated_at FROM pages p JOIN volumes v ON v.id = p.volume_id
         WHERE p.edition_id = $1 AND ($2::int IS NULL OR v.number = $2) AND p.seq >= COALESCE($3, 0) ORDER BY p.seq LIMIT $4",
    )
    .bind(edition_id)
    .bind(p.volume)
    .bind(p.from)
    .bind(p.size.unwrap_or(200).clamp(1, 1000))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|r| json!({"id": r.0, "seq": r.1, "label": r.2, "printed_no": r.3, "volume": r.4, "kind": r.5, "chars": r.6, "revision": r.7, "updated_at": r.8}))
        .collect::<Vec<_>>())))
}

pub async fn get_page(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let v: Value = sqlx::query_scalar(
        "SELECT to_jsonb(p) || jsonb_build_object('volume', v.number, 'footnotes',
            COALESCE((SELECT jsonb_agg(jsonb_build_object('marker', f.marker, 'text', f.text) ORDER BY f.ord) FROM footnotes f WHERE f.page_id = p.id), '[]'),
            'prev', (SELECT id FROM pages x WHERE x.edition_id = p.edition_id AND x.seq < p.seq ORDER BY x.seq DESC LIMIT 1),
            'next', (SELECT id FROM pages x WHERE x.edition_id = p.edition_id AND x.seq > p.seq ORDER BY x.seq LIMIT 1))
         FROM pages p JOIN volumes v ON v.id = p.volume_id WHERE p.id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(v))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PageBody {
    pub text: String,
    pub footnotes: Vec<import::model::ParsedFootnote>,
    pub label: Option<String>,
    pub printed_no: Option<i32>,
    pub kind: Option<String>,
    pub expected_revision: i32,
    pub note: Option<String>,
}

pub async fn update_page(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<PageBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    if b.text.len() > 2_000_000 {
        return Err(ApiError::PayloadTooLarge);
    }
    let kind = b.kind.clone().unwrap_or_else(|| "body".into());
    if !["front", "body", "back", "unnumbered"].contains(&kind.as_str()) {
        return Err(ApiError::BadRequest("Jenis halaman tidak valid".into()));
    }
    let mut tx = state.db.begin().await?;
    let (edition_id, revision, old_text, old_label): (i64, i32, String, Option<String>) =
        sqlx::query_as("SELECT edition_id, revision, text, label FROM pages WHERE id = $1 FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    if revision != b.expected_revision {
        return Err(ApiError::Conflict(format!("Halaman telah diubah orang lain (revisi {revision}). Muat ulang sebelum menyimpan.")));
    }
    let old_notes: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(jsonb_build_object('marker', marker, 'text', text) ORDER BY ord), '[]') FROM footnotes WHERE page_id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO page_revisions (page_id, revision, text, footnotes, editor_id, note) VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(revision)
        .bind(&old_text)
        .bind(&old_notes)
        .bind(u.id)
        .bind(&b.note)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE pages SET text = $2, label = $3, printed_no = $4, kind = $5, char_count = $6, checksum = $7, revision = revision + 1, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(&b.text)
    .bind(&b.label)
    .bind(b.printed_no.or_else(|| b.label.as_deref().and_then(import::text::parse_number)))
    .bind(&kind)
    .bind(b.text.chars().count() as i32)
    .bind(import::checksum(&b.text, &b.footnotes))
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM footnotes WHERE page_id = $1").bind(id).execute(&mut *tx).await?;
    for (i, f) in b.footnotes.iter().enumerate().filter(|(_, f)| !f.text.trim().is_empty()) {
        sqlx::query("INSERT INTO footnotes (page_id, ord, marker, text) VALUES ($1,$2,$3,$4)").bind(id).bind(i as i32 + 1).bind(&f.marker).bind(&f.text).execute(&mut *tx).await?;
    }
    outbox_edition(&mut tx, edition_id, "upsert").await?;
    tx.commit().await?;
    let diff = similar::TextDiff::from_words(&old_text, &b.text);
    let (ins, del) = diff.iter_all_changes().fold((0, 0), |(i, d), c| match c.tag() {
        similar::ChangeTag::Insert => (i + 1, d),
        similar::ChangeTag::Delete => (i, d + 1),
        _ => (i, d),
    });
    audit(&state, Some(u.id), "page.update", "page", id, json!({"revision": revision + 1, "words_inserted": ins, "words_deleted": del, "label_before": old_label, "note": b.note})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true, "revision": revision + 1})))
}

pub async fn page_revisions(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let rows: Vec<(i32, Option<String>, Option<String>, chrono::DateTime<chrono::Utc>, i32)> = sqlx::query_as(
        "SELECT r.revision, u.display_name, r.note, r.created_at, length(r.text) FROM page_revisions r LEFT JOIN users u ON u.id = r.editor_id
         WHERE r.page_id = $1 ORDER BY r.revision DESC",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|r| json!({"revision": r.0, "editor": r.1, "note": r.2, "created_at": r.3, "length": r.4})).collect::<Vec<_>>())))
}

/// Perbandingan revisi (per kata) terhadap teks saat ini.
pub async fn revision_diff(State(state): State<AppState>, AuthUser(u): AuthUser, Path((id, rev)): Path<(i64, i32)>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let old: (String, Value) = sqlx::query_as("SELECT text, footnotes FROM page_revisions WHERE page_id = $1 AND revision = $2")
        .bind(id)
        .bind(rev)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let current: String = sqlx::query_scalar("SELECT text FROM pages WHERE id = $1").bind(id).fetch_one(&state.db).await?;
    let diff = similar::TextDiff::from_words(&old.0, &current);
    let ops: Vec<Value> = diff
        .iter_all_changes()
        .map(|c| {
            let tag = match c.tag() {
                similar::ChangeTag::Equal => "equal",
                similar::ChangeTag::Insert => "insert",
                similar::ChangeTag::Delete => "delete",
            };
            json!({"tag": tag, "text": c.value()})
        })
        .collect();
    Ok(Json(json!({"revision": rev, "old_text": old.0, "old_footnotes": old.1, "current_text": current, "ops": ops})))
}

pub async fn restore_revision(State(state): State<AppState>, AuthUser(u): AuthUser, Path((id, rev)): Path<(i64, i32)>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let old: (String, Value) = sqlx::query_as("SELECT text, footnotes FROM page_revisions WHERE page_id = $1 AND revision = $2")
        .bind(id)
        .bind(rev)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let (current_rev, label, printed, kind): (i32, Option<String>, Option<i32>, String) =
        sqlx::query_as("SELECT revision, label, printed_no, kind FROM pages WHERE id = $1").bind(id).fetch_one(&state.db).await?;
    let footnotes: Vec<import::model::ParsedFootnote> = serde_json::from_value(old.1).unwrap_or_default();
    let body = PageBody { text: old.0, footnotes, label, printed_no: printed, kind: Some(kind), expected_revision: current_rev, note: Some(format!("Pemulihan revisi {rev}")) };
    update_page(State(state), AuthUser(u), Path(id), Json(body)).await
}

/// Validasi struktur halaman edisi.
pub async fn validate_edition(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let gaps: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT seq, next FROM (SELECT seq, lead(seq) OVER (ORDER BY seq) AS next FROM pages WHERE edition_id = $1) t WHERE next IS NOT NULL AND next <> seq + 1",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let dups: Vec<(i32, String, i64)> = sqlx::query_as(
        "SELECT v.number, p.label, count(*) FROM pages p JOIN volumes v ON v.id = p.volume_id WHERE p.edition_id = $1 AND p.label IS NOT NULL
         GROUP BY v.number, p.label HAVING count(*) > 1 ORDER BY v.number, min(p.seq) LIMIT 200",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let empty: Vec<(i64, i32)> = sqlx::query_as("SELECT id, seq FROM pages WHERE edition_id = $1 AND char_count = 0 ORDER BY seq LIMIT 200").bind(id).fetch_all(&state.db).await?;
    let non_monotonic: Vec<(i32, i32, Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT number, seq, printed_no, prev FROM (
            SELECT v.number, p.seq, p.printed_no, lag(p.printed_no) OVER (PARTITION BY p.volume_id ORDER BY p.seq) AS prev
            FROM pages p JOIN volumes v ON v.id = p.volume_id WHERE p.edition_id = $1 AND p.printed_no IS NOT NULL) t
         WHERE prev IS NOT NULL AND printed_no <> prev + 1 LIMIT 200",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "seq_gaps": gaps.into_iter().map(|(a, b)| json!({"after": a, "next": b})).collect::<Vec<_>>(),
        "duplicate_labels": dups.into_iter().map(|(v, l, c)| json!({"volume": v, "label": l, "count": c})).collect::<Vec<_>>(),
        "empty_pages": empty.into_iter().map(|(i, s)| json!({"id": i, "seq": s})).collect::<Vec<_>>(),
        "numbering_jumps": non_monotonic.into_iter().map(|(v, s, p, prev)| json!({"volume": v, "seq": s, "printed_no": p, "previous": prev})).collect::<Vec<_>>(),
    })))
}

// ---------------------------------------------------------------------------
// Entitas referensi: tokoh (pengarang/muhaqqiq), kategori, penerbit, tag, koleksi
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PersonBody {
    pub name: String,
    pub full_name: Option<String>,
    pub name_ar: Option<String>,
    pub transliteration: Option<String>,
    pub birth_h: Option<i32>,
    pub death_h: Option<i32>,
    pub birth_ce: Option<i32>,
    pub death_ce: Option<i32>,
    pub madhhab_id: Option<i16>,
    pub bio: Option<String>,
}

fn person_label(b: &PersonBody) -> String {
    let all = [Some(b.name.as_str()), b.full_name.as_deref(), b.name_ar.as_deref(), b.transliteration.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    maktab_text::normalize::normalize_label(&all)
}

pub async fn list_persons(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<AdminListParams>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let label = p.q.as_deref().map(maktab_text::normalize::normalize_label).filter(|s| !s.is_empty());
    let role = p.status.clone(); // "author" | "muhaqqiq" | "translator" | "editor"
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(p) - 'search_label' || jsonb_build_object(
            'books', (SELECT count(*) FROM book_authors ba WHERE ba.person_id = p.id),
            'roles', (SELECT COALESCE(jsonb_agg(DISTINCT ec.role), '[]') FROM edition_contributors ec WHERE ec.person_id = p.id))
         FROM persons p
         WHERE ($1::text IS NULL OR p.search_label LIKE '%' || $1 || '%')
           AND ($2::text IS NULL OR ($2 = 'author' AND EXISTS (SELECT 1 FROM book_authors ba WHERE ba.person_id = p.id))
                OR EXISTS (SELECT 1 FROM edition_contributors ec WHERE ec.person_id = p.id AND ec.role = $2))
         ORDER BY p.search_label LIMIT $3 OFFSET $4",
    )
    .bind(&label)
    .bind(&role)
    .bind(p.size.unwrap_or(100).clamp(1, 500))
    .bind((p.page.unwrap_or(1).max(1) - 1) * p.size.unwrap_or(100).clamp(1, 500))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows)))
}

pub async fn create_person(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<PersonBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    if b.name.trim().is_empty() {
        return Err(ApiError::BadRequest("Nama wajib".into()));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO persons (slug, name, full_name, name_ar, transliteration, birth_h, death_h, birth_ce, death_ce, madhhab_id, bio, search_label)
         VALUES ('tmp-' || gen_random_uuid(), $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id",
    )
    .bind(b.name.trim())
    .bind(&b.full_name)
    .bind(&b.name_ar)
    .bind(&b.transliteration)
    .bind(b.birth_h)
    .bind(b.death_h)
    .bind(b.birth_ce)
    .bind(b.death_ce)
    .bind(b.madhhab_id)
    .bind(&b.bio)
    .bind(person_label(&b))
    .fetch_one(&state.db)
    .await?;
    let slug = format!("{}-{id}", import::make_slug(b.transliteration.as_deref().unwrap_or(&b.name), "tokoh"));
    sqlx::query("UPDATE persons SET slug = $2 WHERE id = $1").bind(id).bind(&slug).execute(&state.db).await?;
    audit(&state, Some(u.id), "person.create", "person", id, json!({"name": b.name})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"id": id, "slug": slug})))
}

pub async fn update_person(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<PersonBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let mut tx = state.db.begin().await?;
    let n = sqlx::query(
        "UPDATE persons SET name = $2, full_name = $3, name_ar = $4, transliteration = $5, birth_h = $6, death_h = $7, birth_ce = $8, death_ce = $9,
                madhhab_id = $10, bio = $11, search_label = $12, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(b.name.trim())
    .bind(&b.full_name)
    .bind(&b.name_ar)
    .bind(&b.transliteration)
    .bind(b.birth_h)
    .bind(b.death_h)
    .bind(b.birth_ce)
    .bind(b.death_ce)
    .bind(b.madhhab_id)
    .bind(&b.bio)
    .bind(person_label(&b))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    // Tahun wafat & nama memengaruhi filter/sort indeks.
    sqlx::query(
        "INSERT INTO index_outbox (edition_id, op) SELECT e.id, 'upsert' FROM editions e WHERE e.book_id IN (SELECT book_id FROM book_authors WHERE person_id = $1)
         UNION SELECT edition_id, 'upsert' FROM edition_contributors WHERE person_id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "person.update", "person", id, json!({"name": b.name})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_person(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let used: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM book_authors WHERE person_id = $1) OR EXISTS (SELECT 1 FROM edition_contributors WHERE person_id = $1)")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    if used {
        return Err(ApiError::Conflict("Tokoh masih terhubung dengan buku/edisi".into()));
    }
    sqlx::query("DELETE FROM persons WHERE id = $1").bind(id).execute(&state.db).await?;
    audit(&state, Some(u.id), "person.delete", "person", id, json!({})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CategoryBody {
    pub name: String,
    pub name_ar: Option<String>,
    pub parent_id: Option<i64>,
    pub description: Option<String>,
    pub sort_order: i32,
    pub slug: Option<String>,
}

pub async fn create_category(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<CategoryBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let slug = b.slug.clone().filter(|s| !s.trim().is_empty()).map(|s| import::make_slug(&s, "kategori")).unwrap_or_else(|| import::make_slug(&b.name, "kategori"));
    let id: i64 = sqlx::query_scalar("INSERT INTO categories (slug, name, name_ar, parent_id, description, sort_order) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id")
        .bind(&slug)
        .bind(b.name.trim())
        .bind(&b.name_ar)
        .bind(b.parent_id)
        .bind(&b.description)
        .bind(b.sort_order)
        .fetch_one(&state.db)
        .await?;
    audit(&state, Some(u.id), "category.create", "category", id, json!({"name": b.name})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"id": id, "slug": slug})))
}

pub async fn update_category(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<CategoryBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    if b.parent_id == Some(id) {
        return Err(ApiError::BadRequest("Kategori tidak boleh menjadi induk dirinya".into()));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE categories SET name = $2, name_ar = $3, parent_id = $4, description = $5, sort_order = $6, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(b.name.trim())
        .bind(&b.name_ar)
        .bind(b.parent_id)
        .bind(&b.description)
        .bind(b.sort_order)
        .execute(&mut *tx)
        .await?;
    // Struktur kategori memengaruhi filter turunan di indeks.
    sqlx::query("INSERT INTO index_outbox (edition_id, op) SELECT e.id, 'upsert' FROM editions e JOIN book_categories bc ON bc.book_id = e.book_id WHERE bc.category_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "category.update", "category", id, json!({"name": b.name})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_category(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let used: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM book_categories WHERE category_id = $1)").bind(id).fetch_one(&state.db).await?;
    if used {
        return Err(ApiError::Conflict("Kategori masih memiliki buku".into()));
    }
    sqlx::query("DELETE FROM categories WHERE id = $1").bind(id).execute(&state.db).await?;
    audit(&state, Some(u.id), "category.delete", "category", id, json!({})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct SimpleBody {
    pub name: String,
    pub city: Option<String>,
    pub country: Option<String>,
    pub description: Option<String>,
    pub is_public: Option<bool>,
    pub sort_order: Option<i32>,
    pub book_ids: Option<Vec<i64>>,
}

/// Penerbit, tag, dan koleksi kurasi publik memakai pola CRUD yang sama.
pub async fn list_simple(State(state): State<AppState>, AuthUser(u): AuthUser, Path(kind): Path<String>) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let sql = match kind.as_str() {
        "publishers" => "SELECT to_jsonb(t) || jsonb_build_object('editions', (SELECT count(*) FROM editions e WHERE e.publisher_id = t.id)) FROM publishers t ORDER BY name",
        "tags" => "SELECT to_jsonb(t) || jsonb_build_object('books', (SELECT count(*) FROM book_tags bt WHERE bt.tag_id = t.id)) FROM tags t ORDER BY name",
        "collections" => "SELECT to_jsonb(t) || jsonb_build_object('book_ids', COALESCE((SELECT jsonb_agg(book_id ORDER BY ord) FROM collection_books cb WHERE cb.collection_id = t.id AND cb.source = 0), '[]')) FROM collections t WHERE owner_id IS NULL ORDER BY sort_order, name",
        "languages" => "SELECT to_jsonb(t) FROM languages t ORDER BY id",
        "madhhabs" => "SELECT to_jsonb(t) FROM madhhabs t ORDER BY id",
        _ => return Err(ApiError::NotFound),
    };
    let rows: Vec<Value> = sqlx::query_scalar(sql).fetch_all(&state.db).await?;
    Ok(Json(json!(rows)))
}

pub async fn create_simple(State(state): State<AppState>, AuthUser(u): AuthUser, Path(kind): Path<String>, Json(b): Json<SimpleBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    if b.name.trim().is_empty() {
        return Err(ApiError::BadRequest("Nama wajib".into()));
    }
    let slug = import::make_slug(&b.name, &kind[..kind.len() - 1]);
    let id: i64 = match kind.as_str() {
        "publishers" => sqlx::query_scalar("INSERT INTO publishers (slug, name, city, country) VALUES ($1 || '-' || nextval('publishers_id_seq'), $2, $3, $4) RETURNING id")
            .bind(&slug).bind(b.name.trim()).bind(&b.city).bind(&b.country).fetch_one(&state.db).await?,
        "tags" => sqlx::query_scalar("INSERT INTO tags (slug, name) VALUES ($1 || '-' || nextval('tags_id_seq'), $2) RETURNING id")
            .bind(&slug).bind(b.name.trim()).fetch_one(&state.db).await?,
        "collections" => sqlx::query_scalar("INSERT INTO collections (owner_id, slug, name, description, is_public, sort_order) VALUES (NULL, $1 || '-' || nextval('collections_id_seq'), $2, $3, $4, $5) RETURNING id")
            .bind(&slug).bind(b.name.trim()).bind(&b.description).bind(b.is_public.unwrap_or(true)).bind(b.sort_order.unwrap_or(0)).fetch_one(&state.db).await?,
        _ => return Err(ApiError::NotFound),
    };
    if kind == "collections" {
        set_collection_books(&state, id, b.book_ids.as_deref().unwrap_or(&[])).await?;
    }
    audit(&state, Some(u.id), &format!("{kind}.create"), &kind, id, json!({"name": b.name})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"id": id})))
}

async fn set_collection_books(state: &AppState, id: i64, books: &[i64]) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let before: Vec<i64> = sqlx::query_scalar("SELECT book_id FROM collection_books WHERE collection_id = $1 AND source = 0").bind(id).fetch_all(&mut *tx).await?;
    sqlx::query("DELETE FROM collection_books WHERE collection_id = $1 AND source = 0").bind(id).execute(&mut *tx).await?;
    for (i, b) in books.iter().enumerate() {
        sqlx::query("INSERT INTO collection_books (collection_id, book_id, ord) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(id).bind(b).bind(i as i32).execute(&mut *tx).await?;
    }
    let mut affected: Vec<i64> = before;
    affected.extend_from_slice(books);
    sqlx::query("INSERT INTO index_outbox (edition_id, op) SELECT id, 'upsert' FROM editions WHERE book_id = ANY($1)").bind(&affected).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn update_simple(State(state): State<AppState>, AuthUser(u): AuthUser, Path((kind, id)): Path<(String, i64)>, Json(b): Json<SimpleBody>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    match kind.as_str() {
        "publishers" => {
            sqlx::query("UPDATE publishers SET name = $2, city = $3, country = $4 WHERE id = $1").bind(id).bind(b.name.trim()).bind(&b.city).bind(&b.country).execute(&state.db).await?;
        }
        "tags" => {
            sqlx::query("UPDATE tags SET name = $2 WHERE id = $1").bind(id).bind(b.name.trim()).execute(&state.db).await?;
        }
        "collections" => {
            sqlx::query("UPDATE collections SET name = $2, description = $3, is_public = COALESCE($4, is_public), sort_order = COALESCE($5, sort_order) WHERE id = $1 AND owner_id IS NULL")
                .bind(id)
                .bind(b.name.trim())
                .bind(&b.description)
                .bind(b.is_public)
                .bind(b.sort_order)
                .execute(&state.db)
                .await?;
            if let Some(books) = &b.book_ids {
                set_collection_books(&state, id, books).await?;
            }
        }
        _ => return Err(ApiError::NotFound),
    }
    audit(&state, Some(u.id), &format!("{kind}.update"), &kind, id, json!({"name": b.name})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_simple(State(state): State<AppState>, AuthUser(u): AuthUser, Path((kind, id)): Path<(String, i64)>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let sql = match kind.as_str() {
        "publishers" => "DELETE FROM publishers WHERE id = $1 AND NOT EXISTS (SELECT 1 FROM editions WHERE publisher_id = $1)",
        "tags" => "DELETE FROM tags WHERE id = $1",
        "collections" => "DELETE FROM collections WHERE id = $1 AND owner_id IS NULL",
        _ => return Err(ApiError::NotFound),
    };
    let n = sqlx::query(sql).bind(id).execute(&state.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::Conflict("Data tidak ditemukan atau masih dipakai".into()));
    }
    audit(&state, Some(u.id), &format!("{kind}.delete"), &kind, id, json!({})).await;
    state.caches.invalidate_library();
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Import & ekspor
// ---------------------------------------------------------------------------

pub async fn upload_import(State(state): State<AppState>, AuthUser(u): AuthUser, mut mp: Multipart) -> ApiResult<Json<Value>> {
    u.require("library.contribute")?;
    let mut created = Vec::new();
    let max = state.cfg.max_upload_mb * 1024 * 1024;
    while let Some(field) = mp.next_field().await.map_err(|e| ApiError::BadRequest(e.to_string()))? {
        if field.name() != Some("file") {
            continue;
        }
        let name = field.file_name().unwrap_or("berkas.txt").to_owned();
        let bytes = field.bytes().await.map_err(|_| ApiError::PayloadTooLarge)?;
        if bytes.len() > max {
            return Err(ApiError::PayloadTooLarge);
        }
        if bytes.is_empty() {
            return Err(ApiError::BadRequest(format!("Berkas '{name}' kosong")));
        }
        let format = import::formats::detect_format(&name, &bytes).ok_or_else(|| ApiError::BadRequest(format!("Format berkas '{name}' tidak dikenali")))?;
        let (fid, sha, _) = import::store_upload(&state, &name, &bytes, "import", Some(u.id)).await?;
        let id: i64 = sqlx::query_scalar("INSERT INTO import_jobs (created_by, format, source_file_id) VALUES ($1,$2,$3) RETURNING id")
            .bind(u.id)
            .bind(format.as_str())
            .bind(fid)
            .fetch_one(&state.db)
            .await?;
        let preview = match import::build_preview(&state, id).await {
            Ok(p) => p,
            Err(e) => {
                let msg = format!("{e:#}");
                sqlx::query("UPDATE import_jobs SET status = 'failed', error = $2 WHERE id = $1").bind(id).bind(&msg).execute(&state.db).await?;
                json!({"error": msg})
            }
        };
        audit(&state, Some(u.id), "import.upload", "import", id, json!({"filename": name, "sha256": sha, "format": format.as_str()})).await;
        created.push(json!({"id": id, "filename": name, "format": format.as_str(), "result": preview}));
    }
    if created.is_empty() {
        return Err(ApiError::BadRequest("Tidak ada berkas pada field 'file'".into()));
    }
    Ok(Json(json!({"imports": created})))
}

pub async fn list_imports(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    u.require("library.contribute")?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', i.id, 'status', i.status, 'format', i.format, 'filename', f.filename, 'size', f.size_bytes,
                'book_id', i.book_id, 'edition_id', i.edition_id, 'stats', i.stats, 'error', i.error, 'created_at', i.created_at,
                'updated_at', i.updated_at, 'user', u.display_name, 'title', COALESCE(i.metadata->>'title', i.preview->'detected_meta'->>'title'))
         FROM import_jobs i LEFT JOIN source_files f ON f.id = i.source_file_id LEFT JOIN users u ON u.id = i.created_by
         ORDER BY i.id DESC LIMIT 200",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows)))
}

pub async fn get_import(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.contribute")?;
    let v: Value = sqlx::query_scalar(
        "SELECT to_jsonb(i) || jsonb_build_object('filename', f.filename, 'size', f.size_bytes, 'sha256', f.sha256)
         FROM import_jobs i LEFT JOIN source_files f ON f.id = i.source_file_id WHERE i.id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct ImportUpdate {
    #[serde(default)]
    pub metadata: Value,
    #[serde(default)]
    pub options: Value,
}

pub async fn update_import(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<ImportUpdate>) -> ApiResult<Json<Value>> {
    u.require("library.contribute")?;
    let _: import::model::ImportMeta = serde_json::from_value(b.metadata.clone()).map_err(|e| ApiError::BadRequest(format!("metadata: {e}")))?;
    let opts: import::model::ParseOptions = serde_json::from_value(b.options.clone()).map_err(|e| ApiError::BadRequest(format!("opsi: {e}")))?;
    let format = opts.format.clone();
    let status: String = sqlx::query_scalar("SELECT status FROM import_jobs WHERE id = $1").bind(id).fetch_optional(&state.db).await?.ok_or(ApiError::NotFound)?;
    if !["uploaded", "previewed", "failed"].contains(&status.as_str()) {
        return Err(ApiError::Conflict("Import sudah diproses".into()));
    }
    sqlx::query("UPDATE import_jobs SET metadata = $2, options = $3, format = COALESCE($4, format), error = NULL, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(&b.metadata)
        .bind(&b.options)
        .bind(format.and_then(|f| import::formats::Format::parse(&f)).map(|f| f.as_str().to_owned()))
        .execute(&state.db)
        .await?;
    let preview = import::build_preview(&state, id).await.map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    Ok(Json(preview))
}

pub async fn commit_import(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.edit")?;
    let (status, meta): (String, Value) = sqlx::query_as("SELECT status, metadata FROM import_jobs WHERE id = $1").bind(id).fetch_optional(&state.db).await?.ok_or(ApiError::NotFound)?;
    if status != "previewed" {
        return Err(ApiError::Conflict("Import harus dipratinjau terlebih dahulu".into()));
    }
    if meta.get("status").and_then(Value::as_str) == Some("published") {
        u.require("library.publish")?;
    }
    sqlx::query("UPDATE import_jobs SET status = 'queued', updated_at = now() WHERE id = $1").bind(id).execute(&state.db).await?;
    let job = crate::jobs::enqueue(&state, "import", json!({"import_id": id}), Some(format!("import:{id}")), Some(u.id)).await?;
    Ok(Json(json!({"job_id": job})))
}

pub async fn rollback_import(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    u.require("library.publish")?;
    let r = import::rollback_import(&state, id, Some(u.id)).await.map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct ExportParams {
    pub format: Option<String>,
}

/// Ekspor edisi ke format import MAKTAB (JSON/JSONL) atau teks bertanda.
pub async fn export_edition(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Query(p): Query<ExportParams>) -> ApiResult<Response> {
    u.require("library.read_restricted")?;
    let meta: (String, String, Vec<String>, Option<String>, Option<String>, Option<i32>, Option<i32>, Option<String>, Option<String>, String) = sqlx::query_as(
        "SELECT b.slug, b.title, b.alt_titles, e.label, pub.name, e.year_h, e.year_ce, e.place, e.printing, b.status
         FROM editions e JOIN books b ON b.id = e.book_id LEFT JOIN publishers pub ON pub.id = e.publisher_id WHERE e.id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let authors: Vec<String> = sqlx::query_scalar("SELECT p.name FROM editions e JOIN book_authors ba ON ba.book_id = e.book_id JOIN persons p ON p.id = ba.person_id WHERE e.id = $1 ORDER BY ba.ord")
        .bind(id)
        .fetch_all(&state.db)
        .await?;
    let pages: Vec<(i32, Option<String>, String, Value, Option<String>, Option<i16>)> = sqlx::query_as(
        "SELECT v.number, p.label, p.text,
                COALESCE((SELECT jsonb_agg(jsonb_build_object('marker', f.marker, 'text', f.text) ORDER BY f.ord) FROM footnotes f WHERE f.page_id = p.id), '[]'),
                (SELECT c.title FROM chapters c WHERE c.start_page_id = p.id ORDER BY c.ord LIMIT 1),
                (SELECT c.level FROM chapters c WHERE c.start_page_id = p.id ORDER BY c.ord LIMIT 1)
         FROM pages p JOIN volumes v ON v.id = p.volume_id WHERE p.edition_id = $1 ORDER BY p.seq",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    let metadata = json!({"title": meta.1, "alt_titles": meta.2, "authors": authors, "edition_label": meta.3, "publisher": meta.4, "year_h": meta.5, "year_ce": meta.6, "place": meta.7, "printing": meta.8, "status": meta.9});
    let fmt = p.format.as_deref().unwrap_or("jsonl");
    let (body, ctype, ext) = match fmt {
        "txt" => {
            let mut s = String::new();
            let mut vol = 0;
            for (v, label, text, notes, head, level) in &pages {
                if *v != vol {
                    s.push_str(&format!("[[volume:{v}]]\n"));
                    vol = *v;
                }
                s.push_str(&format!("[[page:{}]]\n", label.clone().unwrap_or_default()));
                if let Some(h) = head {
                    s.push_str(&format!("[[h{}:{}]]\n", level.unwrap_or(1), h));
                }
                s.push_str(text);
                s.push('\n');
                if let Some(arr) = notes.as_array().filter(|a| !a.is_empty()) {
                    s.push_str("_____\n");
                    for (i, n) in arr.iter().enumerate() {
                        let marker = n["marker"].as_str().map(str::to_owned).unwrap_or_else(|| format!("({})", i + 1));
                        s.push_str(&format!("{marker} {}\n", n["text"].as_str().unwrap_or("")));
                    }
                }
            }
            (s, "text/plain; charset=utf-8", "txt")
        }
        _ => {
            let mut s = serde_json::to_string(&json!({"type": "metadata"}).as_object().map(|o| {
                let mut m = o.clone();
                if let Some(obj) = metadata.as_object() {
                    m.extend(obj.clone());
                }
                Value::Object(m)
            }))
            .unwrap_or_default();
            s.push('\n');
            for (v, label, text, notes, head, level) in &pages {
                let headings = head.as_ref().map(|h| json!([{"level": level.unwrap_or(1), "title": h}])).unwrap_or(json!([]));
                s.push_str(&json!({"type": "page", "volume": v, "label": label, "text": text, "footnotes": notes, "headings": headings}).to_string());
                s.push('\n');
            }
            (s, "application/x-ndjson; charset=utf-8", "jsonl")
        }
    };
    audit(&state, Some(u.id), "edition.export", "edition", id, json!({"format": ext})).await;
    let mut resp = Response::new(Body::from(body));
    resp.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    let fname = format!("attachment; filename=\"{}-e{id}.{ext}\"", meta.0.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>());
    resp.headers_mut().insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&fname).unwrap_or(HeaderValue::from_static("attachment")));
    Ok(resp)
}
