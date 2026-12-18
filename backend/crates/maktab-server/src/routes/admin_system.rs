//! Admin: dashboard, pengguna & peran, pengaturan, analitik, audit,
//! pekerjaan latar, indeks, kesehatan sistem.

use crate::auth::{AuthUser, audit};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, State};
use axum_extra::extract::Query;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::time::Instant;

pub async fn dashboard(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    u.require("library.read_restricted")?;
    let counts: Value = sqlx::query_scalar(
        "SELECT jsonb_build_object(
            'books', (SELECT count(*) FROM books), 'books_published', (SELECT count(*) FROM books WHERE status = 'published'),
            'editions', (SELECT count(*) FROM editions), 'authors', (SELECT count(*) FROM persons),
            'volumes', (SELECT count(*) FROM volumes), 'pages', (SELECT count(*) FROM pages),
            'categories', (SELECT count(*) FROM categories), 'users', (SELECT count(*) FROM users),
            'searches_total', (SELECT count(*) FROM search_log),
            'searches_24h', (SELECT count(*) FROM search_log WHERE created_at > now() - interval '24 hours'),
            'zero_results_7d', (SELECT count(*) FROM search_log WHERE results = 0 AND created_at > now() - interval '7 days'),
            'db_bytes', pg_database_size(current_database()),
            'jobs', (SELECT COALESCE(jsonb_object_agg(status, n), '{}') FROM (SELECT status, count(*) n FROM jobs GROUP BY status) t),
            'outbox_pending', (SELECT count(*) FROM index_outbox),
            'imports_failed', (SELECT count(*) FROM import_jobs WHERE status = 'failed'))",
    )
    .fetch_one(&state.db)
    .await?;
    let mut counts = counts;
    if let Some(src) = &state.shamela {
        // Koleksi dari sumber eksternal: hitungan isi diambil dari katalog sumber.
        let c = &src.catalog;
        counts["books"] = json!(c.books.len());
        counts["books_published"] = json!(c.books.len());
        counts["editions"] = json!(c.books.len());
        counts["authors"] = json!(c.authors.values().filter(|a| !a.books.is_empty()).count());
        counts["volumes"] = json!(src.total_volumes());
        counts["pages"] = json!(src.total_pages());
        counts["categories"] = json!(c.categories.len());
        counts["outbox_pending"] = json!(0);
        counts["imports_failed"] = json!(0);
    }
    let popular: Vec<(String, i64)> = sqlx::query_as(
        "SELECT min(query), count(*) FROM search_log WHERE created_at > now() - interval '30 days' GROUP BY query_norm ORDER BY count(*) DESC LIMIT 10",
    )
    .fetch_all(&state.db)
    .await?;
    let zero: Vec<(String, i64)> = sqlx::query_as(
        "SELECT min(query), count(*) FROM search_log WHERE results = 0 AND created_at > now() - interval '30 days' GROUP BY query_norm ORDER BY count(*) DESC LIMIT 10",
    )
    .fetch_all(&state.db)
    .await?;
    let perf: (Option<f64>, Option<f64>, Option<f64>) = sqlx::query_as(
        "SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY took_ms), percentile_cont(0.95) WITHIN GROUP (ORDER BY took_ms), percentile_cont(0.99) WITHIN GROUP (ORDER BY took_ms)
         FROM search_log WHERE created_at > now() - interval '24 hours'",
    )
    .fetch_one(&state.db)
    .await?;
    let engine = state.engine();
    let building = crate::indexer::BUILDING.lock().await.is_some();
    Ok(Json(json!({
        "counts": counts,
        "popular": popular.into_iter().map(|(q, n)| json!({"query": q, "count": n})).collect::<Vec<_>>(),
        "zero_results": zero.into_iter().map(|(q, n)| json!({"query": q, "count": n})).collect::<Vec<_>>(),
        "search_latency_24h_ms": {"p50": perf.0, "p95": perf.1, "p99": perf.2, "note": "Diukur di server (tanpa jaringan), termasuk cache hit."},
        "index": {"version": state.active_index_version.load(Ordering::SeqCst), "docs": engine.num_docs(), "bytes": engine.disk_bytes(), "rebuilding": building},
        "uptime_s": state.started_at.elapsed().as_secs(),
    })))
}

// ---------------------------------------------------------------------------
// Pengguna & peran
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct UserListParams {
    pub q: Option<String>,
    pub page: Option<i64>,
}

pub async fn list_users(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<UserListParams>) -> ApiResult<Json<Value>> {
    u.require("users.manage")?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', u.id, 'email', u.email, 'display_name', u.display_name, 'role_id', u.role_id, 'role', r.name, 'status', u.status,
                'google', u.google_sub IS NOT NULL, 'created_at', u.created_at, 'last_login_at', u.last_login_at)
         FROM users u JOIN roles r ON r.id = u.role_id
         WHERE ($1::text IS NULL OR u.email ILIKE '%' || $1 || '%' OR u.display_name ILIKE '%' || $1 || '%')
         ORDER BY u.id LIMIT 100 OFFSET $2",
    )
    .bind(&p.q)
    .bind((p.page.unwrap_or(1).max(1) - 1) * 100)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows)))
}

#[derive(Deserialize)]
pub struct UserUpdate {
    pub role_id: Option<i16>,
    pub status: Option<String>,
    pub display_name: Option<String>,
}

async fn role_rank(state: &AppState, role_id: i16) -> ApiResult<i16> {
    sqlx::query_scalar("SELECT rank FROM roles WHERE id = $1").bind(role_id).fetch_optional(&state.db).await?.ok_or_else(|| ApiError::BadRequest("Peran tidak dikenal".into()))
}

pub async fn update_user(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i64>, Json(b): Json<UserUpdate>) -> ApiResult<Json<Value>> {
    u.require("users.manage")?;
    if id == u.id && (b.role_id.is_some() || b.status.as_deref() == Some("disabled")) {
        return Err(ApiError::BadRequest("Tidak dapat mengubah peran/status akun sendiri".into()));
    }
    let target_role: i16 = sqlx::query_scalar("SELECT role_id FROM users WHERE id = $1").bind(id).fetch_optional(&state.db).await?.ok_or(ApiError::NotFound)?;
    // Tidak boleh mengelola pengguna dengan peringkat setara/lebih tinggi, atau
    // memberikan peran yang lebih tinggi dari peran sendiri.
    if u.role_key != "superadmin" && role_rank(&state, target_role).await? >= u.role_rank {
        return Err(ApiError::Forbidden);
    }
    if let Some(r) = b.role_id {
        if u.role_key != "superadmin" && role_rank(&state, r).await? >= u.role_rank {
            return Err(ApiError::Forbidden);
        }
    }
    if let Some(s) = &b.status {
        if !["active", "disabled"].contains(&s.as_str()) {
            return Err(ApiError::BadRequest("Status tidak valid".into()));
        }
    }
    sqlx::query("UPDATE users SET role_id = COALESCE($2, role_id), status = COALESCE($3, status), display_name = COALESCE($4, display_name) WHERE id = $1")
        .bind(id)
        .bind(b.role_id)
        .bind(&b.status)
        .bind(&b.display_name)
        .execute(&state.db)
        .await?;
    if b.status.as_deref() == Some("disabled") {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(id).execute(&state.db).await?;
    }
    audit(&state, Some(u.id), "user.update", "user", id, json!({"role_id": b.role_id, "status": b.status})).await;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct UserCreate {
    pub email: String,
    pub password: String,
    pub display_name: String,
    pub role_id: i16,
}

pub async fn create_user(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<UserCreate>) -> ApiResult<Json<Value>> {
    u.require("users.manage")?;
    if u.role_key != "superadmin" && role_rank(&state, b.role_id).await? >= u.role_rank {
        return Err(ApiError::Forbidden);
    }
    crate::auth::validate_password_strength(&b.password)?;
    let email = b.email.trim().to_lowercase();
    if !email.contains('@') {
        return Err(ApiError::BadRequest("Email tidak valid".into()));
    }
    let pw = b.password.clone();
    let hash = tokio::task::spawn_blocking(move || crate::auth::hash_password(&pw)).await.map_err(|e| ApiError::Other(e.into()))??;
    let id: i64 = sqlx::query_scalar("INSERT INTO users (email, password_hash, display_name, role_id) VALUES ($1,$2,$3,$4) RETURNING id")
        .bind(&email)
        .bind(hash)
        .bind(b.display_name.trim())
        .bind(b.role_id)
        .fetch_one(&state.db)
        .await?;
    audit(&state, Some(u.id), "user.create", "user", id, json!({"email": email, "role_id": b.role_id})).await;
    Ok(Json(json!({"id": id})))
}

pub async fn list_roles(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    u.require("users.manage")?;
    let roles: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', r.id, 'key', r.key, 'name', r.name, 'rank', r.rank,
                'permissions', COALESCE((SELECT jsonb_agg(permission_key ORDER BY permission_key) FROM role_permissions rp WHERE rp.role_id = r.id), '[]'),
                'users', (SELECT count(*) FROM users WHERE role_id = r.id))
         FROM roles r ORDER BY r.rank",
    )
    .fetch_all(&state.db)
    .await?;
    let perms: Vec<(String, String)> = sqlx::query_as("SELECT key, description FROM permissions ORDER BY key").fetch_all(&state.db).await?;
    Ok(Json(json!({"roles": roles, "permissions": perms.into_iter().map(|(k, d)| json!({"key": k, "description": d})).collect::<Vec<_>>()})))
}

pub async fn set_role_permissions(State(state): State<AppState>, AuthUser(u): AuthUser, Path(id): Path<i16>, Json(perms): Json<Vec<String>>) -> ApiResult<Json<Value>> {
    if u.role_key != "superadmin" {
        return Err(ApiError::Forbidden);
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM role_permissions WHERE role_id = $1").bind(id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO role_permissions (role_id, permission_key) SELECT $1, key FROM permissions WHERE key = ANY($2)").bind(id).bind(&perms).execute(&mut *tx).await?;
    tx.commit().await?;
    audit(&state, Some(u.id), "role.permissions", "role", id, json!({"permissions": perms})).await;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Pengaturan aplikasi
// ---------------------------------------------------------------------------

const SETTING_KEYS: [&str; 3] = ["site", "search", "registration"];

pub async fn get_settings(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    u.require("settings.manage")?;
    let rows: Vec<(String, Value, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT key, value, updated_at FROM app_settings ORDER BY key").fetch_all(&state.db).await?;
    Ok(Json(json!(rows.into_iter().map(|(k, v, at)| json!({"key": k, "value": v, "updated_at": at})).collect::<Vec<_>>())))
}

pub async fn put_setting(State(state): State<AppState>, AuthUser(u): AuthUser, Path(key): Path<String>, Json(v): Json<Value>) -> ApiResult<Json<Value>> {
    u.require("settings.manage")?;
    if !SETTING_KEYS.contains(&key.as_str()) || !v.is_object() || v.to_string().len() > 20_000 {
        return Err(ApiError::BadRequest("Pengaturan tidak valid".into()));
    }
    if key == "site" {
        if let Some(url) = v.get("logo_url").and_then(Value::as_str) {
            if !(url.is_empty() || url.starts_with("https://") || url.starts_with('/')) {
                return Err(ApiError::BadRequest("URL logo harus https:// atau path relatif".into()));
            }
        }
    }
    let before: Option<Value> = sqlx::query_scalar("SELECT value FROM app_settings WHERE key = $1").bind(&key).fetch_optional(&state.db).await?;
    sqlx::query("INSERT INTO app_settings (key, value) VALUES ($1,$2) ON CONFLICT (key) DO UPDATE SET value = $2, updated_at = now()")
        .bind(&key)
        .bind(&v)
        .execute(&state.db)
        .await?;
    audit(&state, Some(u.id), "settings.update", "settings", &key, json!({"before": before, "after": v})).await;
    state.caches.meta.invalidate_all();
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------------------
// Analitik & audit
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DaysParams {
    pub days: Option<i32>,
}

pub async fn analytics(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<DaysParams>) -> ApiResult<Json<Value>> {
    u.require("audit.read")?;
    let days = p.days.unwrap_or(30).clamp(1, 365);
    let by_day: Vec<(chrono::NaiveDate, i64, i64, Option<f64>)> = sqlx::query_as(
        "SELECT created_at::date, count(*), count(*) FILTER (WHERE results = 0), percentile_cont(0.95) WITHIN GROUP (ORDER BY took_ms)
         FROM search_log WHERE created_at > now() - make_interval(days => $1) GROUP BY 1 ORDER BY 1",
    )
    .bind(days)
    .fetch_all(&state.db)
    .await?;
    let top: Vec<(String, i64, f64)> = sqlx::query_as(
        "SELECT min(query), count(*), avg(results)::float8 FROM search_log WHERE created_at > now() - make_interval(days => $1)
         GROUP BY query_norm ORDER BY count(*) DESC LIMIT 50",
    )
    .bind(days)
    .fetch_all(&state.db)
    .await?;
    let zero: Vec<(String, i64)> = sqlx::query_as(
        "SELECT min(query), count(*) FROM search_log WHERE results = 0 AND created_at > now() - make_interval(days => $1)
         GROUP BY query_norm ORDER BY count(*) DESC LIMIT 50",
    )
    .bind(days)
    .fetch_all(&state.db)
    .await?;
    let modes: Vec<(Option<String>, i64)> = sqlx::query_as(
        "SELECT params->>'mode', count(*) FROM search_log WHERE created_at > now() - make_interval(days => $1) GROUP BY 1 ORDER BY 2 DESC",
    )
    .bind(days)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "days": days,
        "by_day": by_day.into_iter().map(|(d, n, z, p95)| json!({"date": d, "searches": n, "zero": z, "p95_ms": p95})).collect::<Vec<_>>(),
        "top": top.into_iter().map(|(q, n, r)| json!({"query": q, "count": n, "avg_results": r})).collect::<Vec<_>>(),
        "zero_results": zero.into_iter().map(|(q, n)| json!({"query": q, "count": n})).collect::<Vec<_>>(),
        "modes": modes.into_iter().map(|(m, n)| json!({"mode": m.unwrap_or_else(|| "normalized".into()), "count": n})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AuditParams {
    pub entity: Option<String>,
    pub action: Option<String>,
    pub actor: Option<i64>,
    pub page: Option<i64>,
}

pub async fn audit_logs(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<AuditParams>) -> ApiResult<Json<Value>> {
    u.require("audit.read")?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', a.id, 'action', a.action, 'entity', a.entity, 'entity_id', a.entity_id, 'data', a.data,
                'actor', u.display_name, 'actor_id', a.actor_id, 'created_at', a.created_at)
         FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_id
         WHERE ($1::text IS NULL OR a.entity = $1) AND ($2::text IS NULL OR a.action LIKE $2 || '%') AND ($3::bigint IS NULL OR a.actor_id = $3)
         ORDER BY a.id DESC LIMIT 100 OFFSET $4",
    )
    .bind(&p.entity)
    .bind(&p.action)
    .bind(p.actor)
    .bind((p.page.unwrap_or(1).max(1) - 1) * 100)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows)))
}

// ---------------------------------------------------------------------------
// Pekerjaan latar & indeks
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct JobListParams {
    pub status: Option<String>,
}

pub async fn list_jobs(State(state): State<AppState>, AuthUser(u): AuthUser, Query(p): Query<JobListParams>) -> ApiResult<Json<Value>> {
    u.require("index.manage")?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT to_jsonb(j) || jsonb_build_object('user', u.display_name) FROM jobs j LEFT JOIN users u ON u.id = j.created_by
         WHERE ($1::text IS NULL OR j.status = $1) ORDER BY j.id DESC LIMIT 200",
    )
    .bind(&p.status)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!(rows)))
}

#[derive(Deserialize)]
pub struct NewJob {
    pub kind: String,
    #[serde(default)]
    pub payload: Value,
}

pub async fn create_job(State(state): State<AppState>, AuthUser(u): AuthUser, Json(b): Json<NewJob>) -> ApiResult<Json<Value>> {
    u.require("index.manage")?;
    let dedupe = match b.kind.as_str() {
        "reindex_all" => Some("reindex_all".to_owned()),
        "index_check" => Some("index_check".to_owned()),
        "index_optimize" => Some("index_optimize".to_owned()),
        "reindex_editions" => None,
        "shamela_index" if state.shamela.is_some() => Some("shamela_index".to_owned()),
        "shamela_rebuild" if state.shamela.is_some() => Some("shamela_rebuild".to_owned()),
        _ => return Err(ApiError::BadRequest("Jenis pekerjaan tidak dikenal".into())),
    };
    let id = crate::jobs::enqueue(&state, &b.kind, b.payload.clone(), dedupe, Some(u.id)).await?;
    let Some(id) = id else { return Err(ApiError::Conflict("Pekerjaan serupa sedang berjalan atau mengantre".into())) };
    audit(&state, Some(u.id), "job.create", "job", id, json!({"kind": b.kind, "payload": b.payload})).await;
    Ok(Json(json!({"id": id})))
}

pub async fn job_action(State(state): State<AppState>, AuthUser(u): AuthUser, Path((id, action)): Path<(i64, String)>) -> ApiResult<Json<Value>> {
    u.require("index.manage")?;
    let sql = match action.as_str() {
        "pause" => "UPDATE jobs SET status = 'paused', updated_at = now() WHERE id = $1 AND status IN ('queued','running')",
        "resume" => "UPDATE jobs SET status = CASE WHEN locked_at IS NOT NULL AND locked_at > now() - interval '10 minutes' THEN 'running' ELSE 'queued' END, updated_at = now() WHERE id = $1 AND status = 'paused'",
        "cancel" => "UPDATE jobs SET status = 'cancelled', updated_at = now() WHERE id = $1 AND status IN ('queued','running','paused')",
        "retry" => "UPDATE jobs SET status = 'queued', attempts = 0, run_at = now(), last_error = NULL, updated_at = now() WHERE id = $1 AND status IN ('failed','dead','cancelled')",
        _ => return Err(ApiError::NotFound),
    };
    let n = sqlx::query(sql).bind(id).execute(&state.db).await?.rows_affected();
    if n == 0 {
        return Err(ApiError::Conflict("Status pekerjaan tidak memungkinkan aksi ini".into()));
    }
    audit(&state, Some(u.id), &format!("job.{action}"), "job", id, json!({})).await;
    Ok(Json(json!({"ok": true})))
}

pub async fn index_status(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    u.require("index.manage")?;
    let versions: Vec<Value> = sqlx::query_scalar("SELECT to_jsonb(v) FROM index_versions v ORDER BY version DESC LIMIT 20").fetch_all(&state.db).await?;
    let outbox: i64 = sqlx::query_scalar("SELECT count(*) FROM index_outbox").fetch_one(&state.db).await?;
    let unindexed: i64 = sqlx::query_scalar("SELECT count(*) FROM editions e WHERE NOT EXISTS (SELECT 1 FROM edition_index_state s WHERE s.edition_id = e.id)").fetch_one(&state.db).await?;
    let engine = state.engine();
    let segments = engine.reader.searcher().segment_readers().len();
    // Kemajuan pekerjaan pengindeksan yang sedang berjalan (laju & perkiraan selesai).
    let running: Option<(i64, String, f32, Option<String>)> = sqlx::query_as(
        "SELECT id, kind, progress, progress_text FROM jobs WHERE kind IN ('shamela_index','shamela_rebuild','reindex_all')
         AND status IN ('running','paused','queued') ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(Json(json!({
        "active_version": state.active_index_version.load(Ordering::SeqCst),
        "schema_version": maktab_search::schema::SCHEMA_VERSION,
        "docs": engine.num_docs(),
        "bytes": engine.disk_bytes(),
        "segments": segments,
        "path": engine.path.display().to_string(),
        "rebuilding": crate::indexer::BUILDING.lock().await.is_some(),
        "outbox_pending": outbox,
        "editions_unindexed": unindexed,
        "generation": state.generation(),
        "versions": versions,
        "job": running.map(|(id, kind, progress, text)| json!({"id": id, "kind": kind, "progress": progress, "text": text})),
        "source": state.shamela.as_ref().map(|src| {
            let p = crate::shamela::index::read_progress(&engine);
            json!({
                "kind": "shamela",
                "path": src.path.display().to_string(),
                "read_only": true,
                "books": src.catalog.books.len(),
                "pages_total": src.total_pages(),
                "indexed_pages": p.pages,
                "last_rowid": p.last_rowid,
                "max_rowid": p.max_rowid,
                "done": p.done,
                "lean": engine.is_lean(),
                "extended": engine.is_extended(),
                "pending": src.index_dir.parent().and_then(crate::shamela::index::read_pending),
            })
        }),
    })))
}

pub async fn health(State(state): State<AppState>, AuthUser(u): AuthUser) -> ApiResult<Json<Value>> {
    u.require("index.manage")?;
    let t = Instant::now();
    let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&state.db).await.is_ok();
    let db_ms = t.elapsed().as_secs_f64() * 1000.0;
    let pool = json!({"size": state.db.size(), "idle": state.db.num_idle()});
    let engine = state.engine();
    let t = Instant::now();
    let docs = engine.num_docs();
    let idx_ms = t.elapsed().as_secs_f64() * 1000.0;
    let stuck: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status = 'running' AND locked_at < now() - interval '10 minutes'").fetch_one(&state.db).await?;
    let dead: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status = 'dead'").fetch_one(&state.db).await?;
    let storage = state.cfg.data_dir.display().to_string();
    Ok(Json(json!({
        "status": if db_ok && stuck == 0 { "ok" } else { "degraded" },
        "database": {"ok": db_ok, "latency_ms": db_ms, "pool": pool},
        "search": {"ok": true, "docs": docs, "latency_ms": idx_ms, "permits_available": state.search_permits.available_permits()},
        "jobs": {"stuck": stuck, "dead": dead},
        "cache": {"search_entries": state.caches.search.entry_count(), "meta_entries": state.caches.meta.entry_count()},
        "memory": memory_info(),
        "data_dir": storage,
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_s": state.started_at.elapsed().as_secs(),
    })))
}

/// RSS proses (Linux: /proc/self/status). Di platform lain `null`.
fn memory_info() -> Value {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok())))
        .flatten()
        .map(|kb| json!({"rss_bytes": kb * 1024}))
        .unwrap_or(Value::Null)
}
