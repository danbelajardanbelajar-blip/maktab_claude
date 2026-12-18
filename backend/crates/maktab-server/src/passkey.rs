//! Login tanpa kata sandi dengan passkey (WebAuthn, kredensial *discoverable*).
//!
//! - Relying Party = host dari `PUBLIC_BASE_URL` (harus nama domain atau
//!   `localhost`; alamat IP tidak diizinkan oleh WebAuthn). Bila tidak valid,
//!   fitur passkey dinonaktifkan dan endpoint menjawab 404.
//! - Status tantangan (registrasi/autentikasi) disimpan di memori proses
//!   (TTL 5 menit, sekali pakai) dengan kunci tiket acak yang dikembalikan ke klien.
//! - Hanya kunci publik & penghitung yang disimpan (`user_passkeys.passkey`).

use crate::auth::{self, AuthUser, client_ip};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use webauthn_rs::prelude::*;

#[derive(Clone)]
pub enum Pending {
    Register { user_id: i64, state: Arc<PasskeyRegistration> },
    Login(Arc<DiscoverableAuthentication>),
}

pub struct PasskeyCtx {
    pub webauthn: Webauthn,
    pub pending: moka::sync::Cache<String, Pending>,
}

/// Bangun konteks WebAuthn dari URL publik situs.
pub fn build(public_base_url: &str) -> Option<Arc<PasskeyCtx>> {
    let origin = Url::parse(public_base_url).ok()?;
    let host = origin.domain()?.to_owned();
    let webauthn = WebauthnBuilder::new(&host, &origin).ok()?.rp_name("MAKTAB").build().ok()?;
    Some(Arc::new(PasskeyCtx {
        webauthn,
        pending: moka::sync::Cache::builder().max_capacity(10_000).time_to_live(Duration::from_secs(300)).build(),
    }))
}

fn ctx(state: &AppState) -> ApiResult<Arc<PasskeyCtx>> {
    state.passkeys.clone().ok_or(ApiError::NotFound)
}

fn wa_err(e: WebauthnError) -> ApiError {
    tracing::info!(error = %e, "verifikasi passkey gagal");
    ApiError::BadRequest("Verifikasi passkey gagal. Coba lagi.".into())
}

fn ticket() -> String {
    auth::random_token()
}

// ---------------------------------------------------------------------------
// Registrasi (pengguna sudah login)
// ---------------------------------------------------------------------------

pub async fn register_start(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    let pk = ctx(&state)?;
    let (wid, email, name): (uuid::Uuid, String, String) =
        sqlx::query_as("SELECT webauthn_id, email, display_name FROM users WHERE id = $1").bind(u.id).fetch_one(&state.db).await?;
    let existing: Vec<Vec<u8>> = sqlx::query_scalar("SELECT cred_id FROM user_passkeys WHERE user_id = $1").bind(u.id).fetch_all(&state.db).await?;
    let exclude: Vec<CredentialID> = existing.into_iter().map(CredentialID::from).collect();
    let (options, reg) = pk
        .webauthn
        .start_passkey_registration(Uuid::from_bytes(*wid.as_bytes()), &email, &name, (!exclude.is_empty()).then_some(exclude))
        .map_err(wa_err)?;
    let t = ticket();
    pk.pending.insert(t.clone(), Pending::Register { user_id: u.id, state: Arc::new(reg) });
    Ok(Json(json!({"ticket": t, "options": options})))
}

#[derive(Deserialize)]
pub struct RegisterFinish {
    pub ticket: String,
    pub name: Option<String>,
    pub credential: RegisterPublicKeyCredential,
}

pub async fn register_finish(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<RegisterFinish>) -> ApiResult<Json<Value>> {
    let pk = ctx(&state)?;
    let Some(Pending::Register { user_id, state: reg }) = pk.pending.remove(&b.ticket) else {
        return Err(ApiError::BadRequest("Sesi pendaftaran passkey kedaluwarsa. Ulangi.".into()));
    };
    if user_id != u.id {
        return Err(ApiError::Forbidden);
    }
    let passkey = pk.webauthn.finish_passkey_registration(&b.credential, &reg).map_err(wa_err)?;
    let name = b.name.map(|n| n.trim().chars().take(80).collect::<String>()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Passkey".into());
    let id: i64 = sqlx::query_scalar("INSERT INTO user_passkeys (user_id, cred_id, passkey, name) VALUES ($1,$2,$3,$4) RETURNING id")
        .bind(u.id)
        .bind(AsRef::<[u8]>::as_ref(passkey.cred_id()).to_vec())
        .bind(serde_json::to_value(&passkey).map_err(|e| ApiError::Other(e.into()))?)
        .bind(&name)
        .fetch_one(&state.db)
        .await?;
    auth::audit(&state, Some(u.id), "passkey.register", "passkey", id, json!({"name": name})).await;
    Ok(Json(json!({"id": id, "name": name})))
}

pub async fn list(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    let rows: Vec<(i64, String, chrono::DateTime<chrono::Utc>, Option<chrono::DateTime<chrono::Utc>>)> =
        sqlx::query_as("SELECT id, name, created_at, last_used_at FROM user_passkeys WHERE user_id = $1 ORDER BY created_at")
            .bind(u.id)
            .fetch_all(&state.db)
            .await?;
    Ok(Json(json!({
        "enabled": state.passkeys.is_some(),
        "items": rows.into_iter().map(|(id, n, c, l)| json!({"id": id, "name": n, "created_at": c, "last_used_at": l})).collect::<Vec<_>>(),
    })))
}

pub async fn delete(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let n = sqlx::query("DELETE FROM user_passkeys WHERE id = $1 AND user_id = $2").bind(id).bind(u.id).execute(&state.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    auth::audit(&state, Some(u.id), "passkey.delete", "passkey", id, json!({})).await;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Login (tanpa email: authenticator memilih akun)
// ---------------------------------------------------------------------------

pub async fn login_start(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pk = ctx(&state)?;
    if !state.rate.check("login-ip", &client_ip(&headers), 20) {
        return Err(ApiError::TooManyRequests);
    }
    let (options, auth_state) = pk.webauthn.start_discoverable_authentication().map_err(wa_err)?;
    let t = ticket();
    pk.pending.insert(t.clone(), Pending::Login(Arc::new(auth_state)));
    Ok(Json(json!({"ticket": t, "options": options})))
}

#[derive(Deserialize)]
pub struct LoginFinish {
    pub ticket: String,
    pub credential: PublicKeyCredential,
}

pub async fn login_finish(State(state): State<AppState>, headers: HeaderMap, jar: CookieJar, Json(b): Json<LoginFinish>) -> ApiResult<(CookieJar, Json<Value>)> {
    let pk = ctx(&state)?;
    let ip = client_ip(&headers);
    if !state.rate.check("login-ip", &ip, 20) {
        return Err(ApiError::TooManyRequests);
    }
    let Some(Pending::Login(auth_state)) = pk.pending.remove(&b.ticket) else {
        return Err(ApiError::BadRequest("Sesi login passkey kedaluwarsa. Ulangi.".into()));
    };
    let (wid, cred_id) = pk.webauthn.identify_discoverable_authentication(&b.credential).map_err(wa_err)?;
    let wid = uuid::Uuid::from_bytes(*wid.as_bytes());
    let user: Option<(i64, String)> = sqlx::query_as("SELECT id, status FROM users WHERE webauthn_id = $1").bind(wid).fetch_optional(&state.db).await?;
    let Some((user_id, status)) = user else {
        return Err(ApiError::BadRequest("Passkey tidak dikenal.".into()));
    };
    let row: Option<(i64, Value)> = sqlx::query_as("SELECT id, passkey FROM user_passkeys WHERE user_id = $1 AND cred_id = $2")
        .bind(user_id)
        .bind(cred_id.to_vec())
        .fetch_optional(&state.db)
        .await?;
    let Some((pk_id, stored)) = row else {
        return Err(ApiError::BadRequest("Passkey tidak dikenal atau sudah dihapus.".into()));
    };
    let mut passkey: Passkey = serde_json::from_value(stored).map_err(|e| ApiError::Other(e.into()))?;
    let result = pk
        .webauthn
        .finish_discoverable_authentication_v2(&b.credential, (*auth_state).clone(), &passkey)
        .map_err(wa_err)?;
    if status != "active" {
        return Err(ApiError::Forbidden);
    }
    // Perbarui penghitung tanda tangan (deteksi kloning authenticator).
    passkey.update_credential(&result);
    sqlx::query("UPDATE user_passkeys SET passkey = $2, last_used_at = now() WHERE id = $1")
        .bind(pk_id)
        .bind(serde_json::to_value(&passkey).map_err(|e| ApiError::Other(e.into()))?)
        .execute(&state.db)
        .await?;
    let ua = headers.get("user-agent").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let (s, c) = auth::create_session(&state, user_id, Some(ip), ua).await?;
    auth::audit(&state, Some(user_id), "user.login_passkey", "user", user_id, json!({"passkey": pk_id})).await;
    Ok((jar.add(s).add(c), Json(json!({"ok": true}))))
}
