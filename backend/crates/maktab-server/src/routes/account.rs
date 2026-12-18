//! Autentikasi (email/kata sandi, Google OIDC) dan fitur pribadi pengguna.

use crate::auth::{self, AuthUser, CSRF_COOKIE, MaybeUser, SESSION_COOKIE, client_ip};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct RegisterBody {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

fn valid_email(e: &str) -> bool {
    let e = e.trim();
    e.len() <= 254 && e.contains('@') && !e.starts_with('@') && !e.ends_with('@') && !e.contains(char::is_whitespace) && e.split('@').nth(1).is_some_and(|d| d.contains('.'))
}

pub async fn register(State(state): State<AppState>, headers: HeaderMap, jar: CookieJar, Json(b): Json<RegisterBody>) -> ApiResult<(CookieJar, Json<Value>)> {
    let ip = client_ip(&headers);
    if !state.rate.check("register", &ip, 10) {
        return Err(ApiError::TooManyRequests);
    }
    let open: bool = sqlx::query_scalar("SELECT COALESCE((value->>'open')::boolean, true) FROM app_settings WHERE key = 'registration'")
        .fetch_optional(&state.db)
        .await?
        .unwrap_or(true);
    if !open {
        return Err(ApiError::Forbidden);
    }
    let email = b.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(ApiError::BadRequest("Alamat email tidak valid".into()));
    }
    auth::validate_password_strength(&b.password)?;
    let name = b.display_name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ApiError::BadRequest("Nama wajib diisi (maksimal 100 karakter)".into()));
    }
    let pw = b.password.clone();
    let hash = tokio::task::spawn_blocking(move || auth::hash_password(&pw)).await.map_err(|e| ApiError::Other(e.into()))??;
    let id: i64 = sqlx::query_scalar("INSERT INTO users (email, password_hash, display_name, role_id) VALUES ($1, $2, $3, 2) RETURNING id")
        .bind(&email)
        .bind(hash)
        .bind(name)
        .fetch_one(&state.db)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(d) if d.is_unique_violation() => ApiError::Conflict("Email sudah terdaftar".into()),
            _ => e.into(),
        })?;
    auth::audit(&state, Some(id), "user.register", "user", id, json!({})).await;
    let ua = headers.get("user-agent").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let (s, c) = auth::create_session(&state, id, Some(ip), ua).await?;
    Ok((jar.add(s).add(c), Json(json!({"ok": true}))))
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub email: String,
    pub password: String,
}

pub async fn login(State(state): State<AppState>, headers: HeaderMap, jar: CookieJar, Json(b): Json<LoginBody>) -> ApiResult<(CookieJar, Json<Value>)> {
    let ip = client_ip(&headers);
    let email = b.email.trim().to_lowercase();
    if !state.rate.check("login-ip", &ip, 20) || !state.rate.check("login-email", &email, 10) {
        return Err(ApiError::TooManyRequests);
    }
    let row: Option<(i64, Option<String>, String)> = sqlx::query_as("SELECT id, password_hash, status FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&state.db)
        .await?;
    // Selalu jalankan verifikasi (hash tiruan) untuk menyamakan waktu respons.
    const DUMMY: &str = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$3oVxW4p0X2sT7lQ8mTn2b6h1j3oF0cWm4Ae9Qm3W1QY";
    let hash = row.as_ref().and_then(|r| r.1.clone()).unwrap_or_else(|| DUMMY.to_owned());
    let pw = b.password.clone();
    let ok = tokio::task::spawn_blocking(move || auth::verify_password(&pw, &hash)).await.map_err(|e| ApiError::Other(e.into()))?;
    let Some((id, Some(_), status)) = row.filter(|_| ok) else {
        return Err(ApiError::BadRequest("Email atau kata sandi salah".into()));
    };
    if status != "active" {
        return Err(ApiError::Forbidden);
    }
    let ua = headers.get("user-agent").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let (s, c) = auth::create_session(&state, id, Some(ip), ua).await?;
    auth::audit(&state, Some(id), "user.login", "user", id, json!({})).await;
    Ok((jar.add(s).add(c), Json(json!({"ok": true}))))
}

pub async fn logout(State(state): State<AppState>, MaybeUser(_u): MaybeUser, jar: CookieJar) -> ApiResult<(CookieJar, Json<Value>)> {
    if let Some(c) = jar.get(SESSION_COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE id_hash = $1").bind(auth::sha256_hex(c.value())).execute(&state.db).await?;
    }
    let jar = jar.remove(Cookie::build(SESSION_COOKIE).path("/")).remove(Cookie::build(CSRF_COOKIE).path("/"));
    Ok((jar, Json(json!({"ok": true}))))
}

pub async fn me(State(state): State<AppState>, MaybeUser(user): MaybeUser) -> ApiResult<Json<Value>> {
    match user {
        None => Ok(Json(json!({"user": null}))),
        Some(u) => {
            let settings: Value = sqlx::query_scalar("SELECT settings FROM users WHERE id = $1").bind(u.id).fetch_one(&state.db).await?;
            Ok(Json(json!({"user": u, "csrf": u.csrf_token, "settings": settings})))
        }
    }
}

// ---------------------------------------------------------------------------
// Google OIDC (authorization code + state + PKCE)
// ---------------------------------------------------------------------------

const GOOGLE_AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";

fn redirect_uri(state: &AppState) -> String {
    format!("{}/api/auth/google/callback", state.cfg.public_base_url.trim_end_matches('/'))
}

pub async fn google_start(State(state): State<AppState>, jar: CookieJar) -> ApiResult<(CookieJar, Redirect)> {
    let client_id = state.cfg.google_client_id.clone().ok_or(ApiError::NotFound)?;
    let st = auth::random_token();
    let verifier = auth::random_token();
    use base64::Engine;
    use sha2::Digest;
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()));
    let url = format!(
        "{GOOGLE_AUTH}?response_type=code&client_id={}&redirect_uri={}&scope=openid%20email%20profile&state={st}&code_challenge={challenge}&code_challenge_method=S256",
        enc(&client_id),
        enc(&redirect_uri(&state))
    );
    let mk = |k: &'static str, v: String| {
        Cookie::build((k, v)).http_only(true).secure(state.cfg.cookie_secure).same_site(SameSite::Lax).path("/api/auth/google").max_age(time::Duration::minutes(10)).build()
    };
    Ok((jar.add(mk("mk_oauth_state", st)).add(mk("mk_oauth_verifier", verifier)), Redirect::to(&url)))
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Deserialize)]
pub struct CallbackParams {
    pub code: Option<String>,
    pub state: Option<String>,
}

pub async fn google_callback(State(state): State<AppState>, headers: HeaderMap, jar: CookieJar, Query(p): Query<CallbackParams>) -> ApiResult<Response> {
    let (cid, secret) = match (&state.cfg.google_client_id, &state.cfg.google_client_secret) {
        (Some(a), Some(b)) => (a.clone(), b.clone()),
        _ => return Err(ApiError::NotFound),
    };
    let expected = jar.get("mk_oauth_state").map(|c| c.value().to_owned());
    let verifier = jar.get("mk_oauth_verifier").map(|c| c.value().to_owned()).ok_or(ApiError::Forbidden)?;
    if expected.is_none() || expected != p.state {
        return Err(ApiError::Forbidden);
    }
    let code = p.code.ok_or_else(|| ApiError::BadRequest("kode otorisasi tidak ada".into()))?;
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).build().map_err(|e| ApiError::Other(e.into()))?;
    let tok: Value = client
        .post(GOOGLE_TOKEN)
        .form(&[
            ("code", code.as_str()),
            ("client_id", cid.as_str()),
            ("client_secret", secret.as_str()),
            ("redirect_uri", redirect_uri(&state).as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await
        .map_err(|e| ApiError::Other(e.into()))?
        .json()
        .await
        .map_err(|e| ApiError::Other(e.into()))?;
    let access = tok["access_token"].as_str().ok_or(ApiError::Forbidden)?;
    let info: Value = client.get(GOOGLE_USERINFO).bearer_auth(access).send().await.map_err(|e| ApiError::Other(e.into()))?.json().await.map_err(|e| ApiError::Other(e.into()))?;
    let sub = info["sub"].as_str().ok_or(ApiError::Forbidden)?.to_owned();
    let email = info["email"].as_str().unwrap_or_default().to_lowercase();
    if info["email_verified"].as_bool() != Some(true) || email.is_empty() {
        return Err(ApiError::BadRequest("Email Google belum terverifikasi".into()));
    }
    let name = info["name"].as_str().unwrap_or(&email).to_owned();
    let id: i64 = match sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE google_sub = $1").bind(&sub).fetch_optional(&state.db).await? {
        Some(id) => id,
        None => match sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE email = $1").bind(&email).fetch_optional(&state.db).await? {
            Some(id) => {
                sqlx::query("UPDATE users SET google_sub = $2 WHERE id = $1").bind(id).bind(&sub).execute(&state.db).await?;
                id
            }
            None => sqlx::query_scalar("INSERT INTO users (email, display_name, role_id, google_sub) VALUES ($1,$2,2,$3) RETURNING id")
                .bind(&email)
                .bind(&name)
                .bind(&sub)
                .fetch_one(&state.db)
                .await?,
        },
    };
    let ua = headers.get("user-agent").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let (s, c) = auth::create_session(&state, id, Some(client_ip(&headers)), ua).await?;
    let jar = jar.add(s).add(c).remove(Cookie::build("mk_oauth_state").path("/api/auth/google")).remove(Cookie::build("mk_oauth_verifier").path("/api/auth/google"));
    Ok((jar, Redirect::to("/")).into_response())
}

// ---------------------------------------------------------------------------
// Fitur pribadi
// ---------------------------------------------------------------------------

async fn page_exists_for(state: &AppState, u: &auth::User, page_id: i64) -> ApiResult<i64> {
    if let Some(src) = &state.shamela {
        return crate::shamela::api::page_book(src, page_id).await;
    }
    let edition: i64 = sqlx::query_scalar("SELECT edition_id FROM pages WHERE id = $1").bind(page_id).fetch_optional(&state.db).await?.ok_or(ApiError::NotFound)?;
    crate::routes::library::check_edition_access(state, Some(u), edition).await?;
    Ok(edition)
}

const PAGE_REF: &str = "json_build_object('page_id', p.id, 'seq', p.seq, 'label', p.label, 'volume', v.number, 'book_slug', b.slug, 'book_title', b.title, 'edition_id', e.id, 'edition_label', e.label)";

/// Daftar data pengguna untuk sumber Syamilah: (id, rowid halaman, nilai lain…) → JSON dengan `ref`.
async fn shamela_refs(state: &AppState, rowids: Vec<i64>) -> ApiResult<std::collections::HashMap<i64, Value>> {
    match &state.shamela {
        Some(src) => crate::shamela::api::page_refs(src, rowids).await,
        None => Ok(Default::default()),
    }
}

pub async fn list_bookmarks(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    if state.shamela.is_some() {
        let rows: Vec<(i64, i64, Option<String>, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as("SELECT id, page_id, label, created_at FROM bookmarks WHERE user_id = $1 AND source = $2 ORDER BY created_at DESC")
                .bind(u.id)
                .bind(state.source_code())
                .fetch_all(&state.db)
                .await?;
        let refs = shamela_refs(&state, rows.iter().map(|r| r.1).collect()).await?;
        return Ok(Json(json!(rows
            .into_iter()
            .filter_map(|(id, pid, l, at)| Some(json!({"id": id, "label": l, "created_at": at, "ref": refs.get(&pid)?})))
            .collect::<Vec<_>>())));
    }
    let rows: Vec<(i64, Option<String>, chrono::DateTime<chrono::Utc>, Value)> = sqlx::query_as(&format!(
        "SELECT bm.id, bm.label, bm.created_at, {PAGE_REF} FROM bookmarks bm JOIN pages p ON p.id = bm.page_id JOIN volumes v ON v.id = p.volume_id
         JOIN editions e ON e.id = p.edition_id JOIN books b ON b.id = e.book_id WHERE bm.user_id = $1 AND bm.source = 0 ORDER BY bm.created_at DESC"
    ))
    .bind(u.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|(id, l, at, r)| json!({"id": id, "label": l, "created_at": at, "ref": r})).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct BookmarkBody {
    pub page_id: i64,
    pub label: Option<String>,
}

pub async fn add_bookmark(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<BookmarkBody>) -> ApiResult<Json<Value>> {
    page_exists_for(&state, &u, b.page_id).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO bookmarks (user_id, page_id, label, source) VALUES ($1,$2,$3,$4) ON CONFLICT (user_id, source, page_id) DO UPDATE SET label = EXCLUDED.label RETURNING id",
    )
    .bind(u.id)
    .bind(b.page_id)
    .bind(b.label.map(|l| l.chars().take(200).collect::<String>()))
    .bind(state.source_code())
    .fetch_one(&state.db)
    .await?;
    Ok(Json(json!({"id": id})))
}

pub async fn delete_bookmark(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let n = sqlx::query("DELETE FROM bookmarks WHERE id = $1 AND user_id = $2").bind(id).bind(u.id).execute(&state.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"ok": true})))
}

pub async fn list_notes(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    if state.shamela.is_some() {
        let rows: Vec<(i64, i64, Option<String>, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "SELECT id, page_id, quote, body, updated_at FROM notes WHERE user_id = $1 AND source = $2 ORDER BY updated_at DESC LIMIT 500",
        )
        .bind(u.id)
        .bind(state.source_code())
        .fetch_all(&state.db)
        .await?;
        let refs = shamela_refs(&state, rows.iter().map(|r| r.1).collect()).await?;
        return Ok(Json(json!(rows
            .into_iter()
            .filter_map(|(id, pid, q, body, at)| Some(json!({"id": id, "quote": q, "body": body, "updated_at": at, "ref": refs.get(&pid)?})))
            .collect::<Vec<_>>())));
    }
    let rows: Vec<(i64, Option<String>, String, chrono::DateTime<chrono::Utc>, Value)> = sqlx::query_as(&format!(
        "SELECT n.id, n.quote, n.body, n.updated_at, {PAGE_REF} FROM notes n JOIN pages p ON p.id = n.page_id JOIN volumes v ON v.id = p.volume_id
         JOIN editions e ON e.id = p.edition_id JOIN books b ON b.id = e.book_id WHERE n.user_id = $1 AND n.source = 0 ORDER BY n.updated_at DESC LIMIT 500"
    ))
    .bind(u.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|(id, q, body, at, r)| json!({"id": id, "quote": q, "body": body, "updated_at": at, "ref": r})).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct NoteBody {
    pub page_id: Option<i64>,
    pub quote: Option<String>,
    pub body: String,
}

pub async fn add_note(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<NoteBody>) -> ApiResult<Json<Value>> {
    let page_id = b.page_id.ok_or_else(|| ApiError::BadRequest("page_id wajib".into()))?;
    page_exists_for(&state, &u, page_id).await?;
    if b.body.trim().is_empty() || b.body.len() > 20_000 {
        return Err(ApiError::BadRequest("Isi catatan wajib (maksimal 20.000 karakter)".into()));
    }
    let id: i64 = sqlx::query_scalar("INSERT INTO notes (user_id, page_id, quote, body, source) VALUES ($1,$2,$3,$4,$5) RETURNING id")
        .bind(u.id)
        .bind(page_id)
        .bind(b.quote.map(|q| q.chars().take(5000).collect::<String>()))
        .bind(b.body.trim())
        .bind(state.source_code())
        .fetch_one(&state.db)
        .await?;
    Ok(Json(json!({"id": id})))
}

pub async fn update_note(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<NoteBody>) -> ApiResult<Json<Value>> {
    if b.body.trim().is_empty() || b.body.len() > 20_000 {
        return Err(ApiError::BadRequest("Isi catatan wajib (maksimal 20.000 karakter)".into()));
    }
    let n = sqlx::query("UPDATE notes SET body = $3, updated_at = now() WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(u.id)
        .bind(b.body.trim())
        .execute(&state.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_note(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let n = sqlx::query("DELETE FROM notes WHERE id = $1 AND user_id = $2").bind(id).bind(u.id).execute(&state.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct HighlightBody {
    pub page_id: i64,
    pub start: i32,
    pub end: i32,
    pub color: Option<String>,
}

/// Highlight pribadi: offset dalam code point teks asli; kutipan diambil
/// dari teks di server (bukan dari klien) agar selalu akurat.
pub async fn add_highlight(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<HighlightBody>) -> ApiResult<Json<Value>> {
    page_exists_for(&state, &u, b.page_id).await?;
    let text: String = match &state.shamela {
        Some(src) => crate::shamela::api::page_text(src, b.page_id).await?,
        None => sqlx::query_scalar("SELECT text FROM pages WHERE id = $1").bind(b.page_id).fetch_one(&state.db).await?,
    };
    let n = text.chars().count() as i32;
    if b.start < 0 || b.end <= b.start || b.end > n || b.end - b.start > 5000 {
        return Err(ApiError::BadRequest("Rentang highlight tidak valid".into()));
    }
    let quote: String = text.chars().skip(b.start as usize).take((b.end - b.start) as usize).collect();
    let color = match b.color.as_deref() {
        Some(c @ ("yellow" | "green" | "blue" | "pink")) => c,
        _ => "yellow",
    };
    let id: i64 = sqlx::query_scalar("INSERT INTO highlights (user_id, page_id, quote, start_cp, end_cp, color, source) VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id")
        .bind(u.id)
        .bind(b.page_id)
        .bind(&quote)
        .bind(b.start)
        .bind(b.end)
        .bind(color)
        .bind(state.source_code())
        .fetch_one(&state.db)
        .await?;
    Ok(Json(json!({"id": id, "quote": quote})))
}

pub async fn delete_highlight(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let n = sqlx::query("DELETE FROM highlights WHERE id = $1 AND user_id = $2").bind(id).bind(u.id).execute(&state.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(json!({"ok": true})))
}

pub async fn list_highlights(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    if state.shamela.is_some() {
        let rows: Vec<(i64, i64, String, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "SELECT id, page_id, quote, color, created_at FROM highlights WHERE user_id = $1 AND source = $2 ORDER BY created_at DESC LIMIT 500",
        )
        .bind(u.id)
        .bind(state.source_code())
        .fetch_all(&state.db)
        .await?;
        let refs = shamela_refs(&state, rows.iter().map(|r| r.1).collect()).await?;
        return Ok(Json(json!(rows
            .into_iter()
            .filter_map(|(id, pid, q, c, at)| Some(json!({"id": id, "quote": q, "color": c, "created_at": at, "ref": refs.get(&pid)?})))
            .collect::<Vec<_>>())));
    }
    let rows: Vec<(i64, String, String, chrono::DateTime<chrono::Utc>, Value)> = sqlx::query_as(&format!(
        "SELECT h.id, h.quote, h.color, h.created_at, {PAGE_REF} FROM highlights h JOIN pages p ON p.id = h.page_id JOIN volumes v ON v.id = p.volume_id
         JOIN editions e ON e.id = p.edition_id JOIN books b ON b.id = e.book_id WHERE h.user_id = $1 AND h.source = 0 ORDER BY h.created_at DESC LIMIT 500"
    ))
    .bind(u.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|(id, q, c, at, r)| json!({"id": id, "quote": q, "color": c, "created_at": at, "ref": r})).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct ProgressBody {
    pub page_id: i64,
}

pub async fn save_progress(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<ProgressBody>) -> ApiResult<Json<Value>> {
    let edition = page_exists_for(&state, &u, b.page_id).await?;
    sqlx::query(
        "INSERT INTO reading_history (user_id, edition_id, page_id, source) VALUES ($1,$2,$3,$4)
         ON CONFLICT (user_id, source, edition_id) DO UPDATE SET page_id = EXCLUDED.page_id, updated_at = now()",
    )
    .bind(u.id)
    .bind(edition)
    .bind(b.page_id)
    .bind(state.source_code())
    .execute(&state.db)
    .await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn history(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    let reading: Vec<(chrono::DateTime<chrono::Utc>, Value)> = if state.shamela.is_some() {
        let rows: Vec<(i64, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as("SELECT page_id, updated_at FROM reading_history WHERE user_id = $1 AND source = $2 ORDER BY updated_at DESC LIMIT 100")
                .bind(u.id)
                .bind(state.source_code())
                .fetch_all(&state.db)
                .await?;
        let refs = shamela_refs(&state, rows.iter().map(|r| r.0).collect()).await?;
        rows.into_iter().filter_map(|(pid, at)| Some((at, refs.get(&pid)?.clone()))).collect()
    } else {
        sqlx::query_as(&format!(
        "SELECT rh.updated_at, {PAGE_REF} FROM reading_history rh JOIN pages p ON p.id = rh.page_id JOIN volumes v ON v.id = p.volume_id
         JOIN editions e ON e.id = rh.edition_id JOIN books b ON b.id = e.book_id WHERE rh.user_id = $1 AND rh.source = 0 ORDER BY rh.updated_at DESC LIMIT 100"
        ))
        .bind(u.id)
        .fetch_all(&state.db)
        .await?
    };
    let searches: Vec<(i64, String, Value, i32, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id, query, params, results, created_at FROM search_log WHERE user_id = $1 ORDER BY created_at DESC LIMIT 200")
            .bind(u.id)
            .fetch_all(&state.db)
            .await?;
    Ok(Json(json!({
        "reading": reading.into_iter().map(|(at, r)| json!({"at": at, "ref": r})).collect::<Vec<_>>(),
        "searches": searches.into_iter().map(|(id, q, p, n, at)| json!({"id": id, "query": q, "params": p, "results": n, "at": at})).collect::<Vec<_>>(),
    })))
}

pub async fn clear_search_history(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    // Data analitik dipertahankan secara anonim.
    sqlx::query("UPDATE search_log SET user_id = NULL WHERE user_id = $1").bind(u.id).execute(&state.db).await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn list_saved(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    let rows: Vec<(i64, String, String, Value, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id, name, query, params, created_at FROM saved_searches WHERE user_id = $1 ORDER BY created_at DESC")
            .bind(u.id)
            .fetch_all(&state.db)
            .await?;
    Ok(Json(json!(rows.into_iter().map(|(id, n, q, p, at)| json!({"id": id, "name": n, "query": q, "params": p, "created_at": at})).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct SavedBody {
    pub name: String,
    pub query: String,
    #[serde(default)]
    pub params: Value,
}

pub async fn add_saved(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<SavedBody>) -> ApiResult<Json<Value>> {
    if b.name.trim().is_empty() || b.query.trim().is_empty() || b.query.len() > 2000 {
        return Err(ApiError::BadRequest("Nama dan query wajib".into()));
    }
    let id: i64 = sqlx::query_scalar("INSERT INTO saved_searches (user_id, name, query, params) VALUES ($1,$2,$3,$4) RETURNING id")
        .bind(u.id)
        .bind(b.name.trim().chars().take(200).collect::<String>())
        .bind(b.query.trim())
        .bind(b.params)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(json!({"id": id})))
}

pub async fn delete_saved(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM saved_searches WHERE id = $1 AND user_id = $2").bind(id).bind(u.id).execute(&state.db).await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn save_settings(State(state): State<AppState>, AuthUser(u): AuthUser, Json(v): Json<Value>) -> ApiResult<Json<Value>> {
    if !v.is_object() || v.to_string().len() > 16_000 {
        return Err(ApiError::BadRequest("Pengaturan tidak valid".into()));
    }
    sqlx::query("UPDATE users SET settings = $2 WHERE id = $1").bind(u.id).bind(&v).execute(&state.db).await?;
    Ok(Json(json!({"ok": true})))
}

// Koleksi pribadi
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct MyCollectionsParams {
    /// Bila diisi: sertakan `has_book` (apakah kitab ini sudah ada di koleksi).
    pub book: Option<i64>,
}

pub async fn my_collections(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<MyCollectionsParams>) -> ApiResult<Json<Value>> {
    let rows: Vec<(i64, String, String, Option<String>, bool, i64, bool)> = sqlx::query_as(
        "SELECT c.id, c.slug, c.name, c.description, c.is_public,
                (SELECT count(*) FROM collection_books cb WHERE cb.collection_id = c.id AND cb.source = $2),
                EXISTS (SELECT 1 FROM collection_books cb WHERE cb.collection_id = c.id AND cb.source = $2 AND cb.book_id = $3)
         FROM collections c WHERE c.owner_id = $1 ORDER BY c.created_at DESC",
    )
    .bind(u.id)
    .bind(state.source_code())
    .bind(p.book.unwrap_or(-1))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|(id, slug, n, d, pubc, c, has)| json!({"id": id, "slug": slug, "name": n, "description": d, "is_public": pubc, "books": c, "has_book": has}))
        .collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct CollectionBody {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub is_public: bool,
}

pub async fn create_collection(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<CollectionBody>) -> ApiResult<Json<Value>> {
    if b.name.trim().is_empty() {
        return Err(ApiError::BadRequest("Nama koleksi wajib".into()));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO collections (owner_id, slug, name, description, is_public) VALUES ($1, 'c-' || gen_random_uuid(), $2, $3, $4) RETURNING id",
    )
    .bind(u.id)
    .bind(b.name.trim())
    .bind(b.description)
    .bind(b.is_public)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(json!({"id": id})))
}

#[derive(Deserialize)]
pub struct CollectionBookBody {
    pub book_id: i64,
}

pub async fn collection_add_book(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<CollectionBookBody>) -> ApiResult<Json<Value>> {
    let owner: Option<i64> = sqlx::query_scalar("SELECT owner_id FROM collections WHERE id = $1").bind(id).fetch_optional(&state.db).await?.flatten();
    if owner != Some(u.id) {
        return Err(ApiError::NotFound);
    }
    // Kitab harus ada dan dapat diakses di sumber aktif.
    match &state.shamela {
        Some(src) => {
            src.catalog.book(b.book_id).ok_or(ApiError::NotFound)?;
        }
        None => {
            let (lv, unpub) = crate::routes::library::access_sql(Some(&u));
            let ok: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM books b WHERE b.id = $3 AND ((b.status = 'published' AND b.access_level = ANY($1)) OR $2))",
            )
            .bind(&lv)
            .bind(unpub)
            .bind(b.book_id)
            .fetch_one(&state.db)
            .await?;
            if !ok {
                return Err(ApiError::NotFound);
            }
        }
    }
    sqlx::query(
        "INSERT INTO collection_books (collection_id, book_id, source, ord)
         VALUES ($1, $2, $3, COALESCE((SELECT max(ord) + 1 FROM collection_books WHERE collection_id = $1), 0))
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(b.book_id)
    .bind(state.source_code())
    .execute(&state.db)
    .await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn collection_remove_book(State(state): State<AppState>, AuthUser(u): AuthUser, Path((id, book)): Path<(i64, i64)>) -> ApiResult<Json<Value>> {
    let owner: Option<i64> = sqlx::query_scalar("SELECT owner_id FROM collections WHERE id = $1").bind(id).fetch_optional(&state.db).await?.flatten();
    if owner != Some(u.id) {
        return Err(ApiError::NotFound);
    }
    sqlx::query("DELETE FROM collection_books WHERE collection_id = $1 AND book_id = $2 AND source = $3")
        .bind(id)
        .bind(book)
        .bind(state.source_code())
        .execute(&state.db)
        .await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_collection(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM collections WHERE id = $1 AND owner_id = $2").bind(id).bind(u.id).execute(&state.db).await?;
    Ok(Json(json!({"ok": true})))
}
