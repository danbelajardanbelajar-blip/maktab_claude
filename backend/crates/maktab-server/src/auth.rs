//! Autentikasi: Argon2id, sesi berbasis cookie, CSRF, RBAC.
//!
//! - Token sesi acak 256-bit hanya ada di cookie HttpOnly `mk_session`;
//!   database hanya menyimpan SHA-256-nya.
//! - Token CSRF per sesi dikirim lewat cookie `mk_csrf` (dapat dibaca JS)
//!   dan wajib dikirim ulang pada header `X-CSRF-Token` untuk setiap
//!   permintaan yang mengubah data (double-submit + verifikasi server).

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::extract::{FromRef, FromRequestParts};
use axum::http::{Method, request::Parts};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::FromRow;

pub const SESSION_COOKIE: &str = "mk_session";
pub const CSRF_COOKIE: &str = "mk_csrf";
pub const SESSION_DAYS: i64 = 30;

/// Tingkat akses dokumen.
pub const ACCESS_PUBLIC: u64 = 0;
pub const ACCESS_REGISTERED: u64 = 1;
pub const ACCESS_RESTRICTED: u64 = 2;
/// Buku belum terbit (draft/arsip): hanya editor ke atas.
pub const ACCESS_UNPUBLISHED: u64 = 3;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub role_key: String,
    pub role_name: String,
    pub role_rank: i16,
    pub permissions: Vec<String>,
    #[serde(skip)]
    pub csrf_token: String,
}

impl User {
    pub fn can(&self, perm: &str) -> bool {
        self.role_key == "superadmin" || self.permissions.iter().any(|p| p == perm)
    }

    pub fn require(&self, perm: &str) -> ApiResult<()> {
        if self.can(perm) { Ok(()) } else { Err(ApiError::Forbidden) }
    }
}

/// Tingkat akses dokumen yang boleh dilihat (dipakai di DB, indeks, & cache).
pub fn access_levels(user: Option<&User>) -> Vec<u64> {
    match user {
        None => vec![ACCESS_PUBLIC],
        Some(u) if u.can("library.read_restricted") => {
            vec![ACCESS_PUBLIC, ACCESS_REGISTERED, ACCESS_RESTRICTED, ACCESS_UNPUBLISHED]
        }
        Some(_) => vec![ACCESS_PUBLIC, ACCESS_REGISTERED],
    }
}

/// Kunci cakupan akses untuk cache (tidak pernah mencampur data privat).
pub fn access_scope_key(levels: &[u64]) -> String {
    levels.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
}

pub fn hash_password(pw: &str) -> anyhow::Result<String> {
    Argon2::default()
        .hash_password(pw.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("hash error: {e}"))
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    Argon2::default().verify_password(pw.as_bytes(), hash).is_ok()
}

pub fn random_token() -> String {
    let mut buf = [0u8; 32];
    rand::fill(&mut buf);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf)
}

pub fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

pub fn validate_password_strength(pw: &str) -> ApiResult<()> {
    if pw.chars().count() < 10 {
        return Err(ApiError::BadRequest("Kata sandi minimal 10 karakter".into()));
    }
    if pw.len() > 256 {
        return Err(ApiError::BadRequest("Kata sandi terlalu panjang".into()));
    }
    Ok(())
}

const USER_SELECT: &str = r#"
    SELECT u.id, u.email, u.display_name, r.key AS role_key, r.name AS role_name, r.rank AS role_rank,
           COALESCE(ARRAY(SELECT permission_key FROM role_permissions rp WHERE rp.role_id = r.id), '{}') AS permissions,
           s.csrf_token
    FROM sessions s
    JOIN users u ON u.id = s.user_id
    JOIN roles r ON r.id = u.role_id
    WHERE s.id_hash = $1 AND s.expires_at > now() AND u.status = 'active'
"#;

pub async fn load_session_user(state: &AppState, token: &str) -> ApiResult<Option<User>> {
    let hash = sha256_hex(token);
    Ok(sqlx::query_as::<_, User>(USER_SELECT).bind(hash).fetch_optional(&state.db).await?)
}

/// Buat sesi baru dan kembalikan cookie yang harus dipasang.
pub async fn create_session(
    state: &AppState,
    user_id: i64,
    ip: Option<String>,
    ua: Option<String>,
) -> ApiResult<(Cookie<'static>, Cookie<'static>)> {
    let token = random_token();
    let csrf = random_token();
    sqlx::query(
        "INSERT INTO sessions (id_hash, user_id, csrf_token, ip, user_agent, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(days => $6))",
    )
    .bind(sha256_hex(&token))
    .bind(user_id)
    .bind(&csrf)
    .bind(ip)
    .bind(ua.map(|u| u.chars().take(300).collect::<String>()))
    .bind(SESSION_DAYS as i32)
    .execute(&state.db)
    .await?;
    sqlx::query("UPDATE users SET last_login_at = now() WHERE id = $1").bind(user_id).execute(&state.db).await?;
    Ok(session_cookies(state, token, csrf))
}

pub fn session_cookies(state: &AppState, token: String, csrf: String) -> (Cookie<'static>, Cookie<'static>) {
    let max_age = time::Duration::days(SESSION_DAYS);
    let s = Cookie::build((SESSION_COOKIE, token))
        .http_only(true)
        .secure(state.cfg.cookie_secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(max_age)
        .build();
    let c = Cookie::build((CSRF_COOKIE, csrf))
        .http_only(false)
        .secure(state.cfg.cookie_secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(max_age)
        .build();
    (s, c)
}

/// Pengguna opsional (pengunjung tanpa login diperbolehkan).
pub struct MaybeUser(pub Option<User>);

/// Pengguna wajib login.
pub struct AuthUser(pub User);

fn is_mutating(m: &Method) -> bool {
    !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS)
}

impl<S> FromRequestParts<S> for MaybeUser
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, s: &S) -> Result<Self, Self::Rejection> {
        let state = AppState::from_ref(s);
        let jar = CookieJar::from_headers(&parts.headers);
        let Some(token) = jar.get(SESSION_COOKIE).map(|c| c.value().to_owned()) else {
            return Ok(MaybeUser(None));
        };
        if token.len() > 128 {
            return Ok(MaybeUser(None));
        }
        let user = load_session_user(&state, &token).await?;
        if let Some(u) = &user {
            if is_mutating(&parts.method) {
                let header = parts.headers.get("x-csrf-token").and_then(|v| v.to_str().ok()).unwrap_or("");
                if !constant_time_eq(header.as_bytes(), u.csrf_token.as_bytes()) {
                    return Err(ApiError::Forbidden);
                }
            }
        }
        Ok(MaybeUser(user))
    }
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, s: &S) -> Result<Self, Self::Rejection> {
        match MaybeUser::from_request_parts(parts, s).await? {
            MaybeUser(Some(u)) => Ok(AuthUser(u)),
            MaybeUser(None) => Err(ApiError::Unauthorized),
        }
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// IP klien (di belakang reverse proxy tepercaya, pakai X-Forwarded-For).
pub fn client_ip(headers: &axum::http::HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_owned())
        .or_else(|| headers.get("x-real-ip").and_then(|v| v.to_str().ok()).map(str::to_owned))
        .unwrap_or_else(|| "local".into())
}

pub async fn audit(
    state: &AppState,
    actor: Option<i64>,
    action: &str,
    entity: &str,
    entity_id: impl ToString,
    data: serde_json::Value,
) {
    let r = sqlx::query("INSERT INTO audit_logs (actor_id, action, entity, entity_id, data) VALUES ($1,$2,$3,$4,$5)")
        .bind(actor)
        .bind(action)
        .bind(entity)
        .bind(entity_id.to_string())
        .bind(data)
        .execute(&state.db)
        .await;
    if let Err(e) = r {
        tracing::error!(error = %e, "gagal menulis audit log");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2id_roundtrip() {
        let h = hash_password("kata-sandi-panjang").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("kata-sandi-panjang", &h));
        assert!(!verify_password("salah", &h));
    }

    #[test]
    fn ct_eq() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"", b""));
    }
}
