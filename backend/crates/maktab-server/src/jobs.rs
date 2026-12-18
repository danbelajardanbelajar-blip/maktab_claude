//! Antrean pekerjaan latar berbasis PostgreSQL (`FOR UPDATE SKIP LOCKED`).
//!
//! - Retry dengan backoff eksponensial; melebihi `max_attempts` → status
//!   `dead` (dead letter queue) dan tampil di panel admin.
//! - Pause/resume/cancel: pekerjaan panjang memanggil `JobCtl::checkpoint`
//!   yang membaca status terbaru dari database.
//! - Graceful shutdown lewat `CancellationToken`.

use crate::state::AppState;
use serde_json::{Value, json};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, sqlx::FromRow)]
pub struct JobRow {
    pub id: i64,
    pub kind: String,
    pub payload: Value,
    pub attempts: i32,
    pub max_attempts: i32,
}

pub struct JobCtl {
    pub id: i64,
    pub state: AppState,
    pub shutdown: CancellationToken,
}

#[derive(Debug, thiserror::Error)]
pub enum Interrupted {
    #[error("pekerjaan dibatalkan")]
    Cancelled,
    #[error("server dimatikan")]
    Shutdown,
}

impl JobCtl {
    /// Laporkan progres dan patuhi pause/cancel.
    pub async fn checkpoint(&self, progress: f32, text: &str) -> anyhow::Result<()> {
        loop {
            if self.shutdown.is_cancelled() {
                return Err(Interrupted::Shutdown.into());
            }
            let status: String = sqlx::query_scalar(
                "UPDATE jobs SET progress = $2, progress_text = $3, updated_at = now(), locked_at = now()
                 WHERE id = $1 RETURNING status",
            )
            .bind(self.id)
            .bind(progress)
            .bind(text)
            .fetch_one(&self.state.db)
            .await?;
            match status.as_str() {
                "cancelled" => return Err(Interrupted::Cancelled.into()),
                "paused" => {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                        _ = self.shutdown.cancelled() => return Err(Interrupted::Shutdown.into()),
                    }
                }
                _ => return Ok(()),
            }
        }
    }
}

pub async fn enqueue(state: &AppState, kind: &str, payload: Value, dedupe: Option<String>, actor: Option<i64>) -> anyhow::Result<Option<i64>> {
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO jobs (kind, payload, dedupe_key, created_by) VALUES ($1, $2, $3, $4)
         ON CONFLICT (dedupe_key) WHERE dedupe_key IS NOT NULL AND status IN ('queued','running','paused') DO NOTHING
         RETURNING id",
    )
    .bind(kind)
    .bind(payload)
    .bind(dedupe)
    .bind(actor)
    .fetch_optional(&state.db)
    .await?;
    Ok(id)
}

/// Jenis pekerjaan yang hanya bisa dijalankan instans dengan sumber Syamilah.
const SHAMELA_KINDS: &[&str] = &["shamela_index", "shamela_rebuild"];

async fn claim(state: &AppState, worker: &str) -> anyhow::Result<Option<JobRow>> {
    // Instans tanpa SHAMELA_DB (mis. backend uji yang berbagi database) tidak
    // boleh mengambil pekerjaan Syamilah: pekerjaan itu akan gagal berulang
    // sampai masuk dead letter queue, padahal instans lain bisa menjalankannya.
    let skip: Vec<String> = if state.shamela.is_some() { vec![] } else { SHAMELA_KINDS.iter().map(|k| (*k).to_owned()).collect() };
    Ok(sqlx::query_as::<_, JobRow>(
        "UPDATE jobs SET status = 'running', attempts = attempts + 1, locked_at = now(), locked_by = $1, updated_at = now()
         WHERE id = (SELECT id FROM jobs WHERE status = 'queued' AND run_at <= now() AND NOT (kind = ANY($2))
                     ORDER BY priority DESC, run_at, id LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING id, kind, payload, attempts, max_attempts",
    )
    .bind(worker)
    .bind(&skip)
    .fetch_optional(&state.db)
    .await?)
}

async fn run_job(ctl: &JobCtl, job: &JobRow) -> anyhow::Result<Value> {
    let st = &ctl.state;
    match job.kind.as_str() {
        "reindex_all" if st.shamela.is_some() => crate::shamela::index::run(st, ctl, true).await,
        "shamela_rebuild" => {
            let extended = job.payload.get("extended").and_then(Value::as_bool).unwrap_or(true);
            crate::shamela::index::rebuild(st, ctl, extended).await
        }
        "shamela_index" => {
            let reset = job.payload.get("reset").and_then(Value::as_bool).unwrap_or(false);
            crate::shamela::index::run(st, ctl, reset).await
        }
        "reindex_editions" | "index_check" | "import" if st.shamela.is_some() => {
            Err(anyhow::anyhow!("tidak berlaku: koleksi bersumber dari SHAMELA_DB (baca-saja)"))
        }
        "reindex_all" => crate::indexer::rebuild_all(st, ctl).await,
        "reindex_editions" => {
            // payload: {"edition_ids": [...]} atau {"category_id": n} atau {"book_id": n}
            let ids: Vec<i64> = if let Some(arr) = job.payload.get("edition_ids").and_then(Value::as_array) {
                arr.iter().filter_map(Value::as_i64).collect()
            } else if let Some(cat) = job.payload.get("category_id").and_then(Value::as_i64) {
                sqlx::query_scalar(
                    "WITH RECURSIVE down AS (SELECT id FROM categories WHERE id = $1
                       UNION SELECT c.id FROM categories c JOIN down ON c.parent_id = down.id)
                     SELECT DISTINCT e.id FROM editions e JOIN book_categories bc ON bc.book_id = e.book_id
                     WHERE bc.category_id IN (SELECT id FROM down)",
                )
                .bind(cat)
                .fetch_all(&st.db)
                .await?
            } else if let Some(book) = job.payload.get("book_id").and_then(Value::as_i64) {
                sqlx::query_scalar("SELECT id FROM editions WHERE book_id = $1").bind(book).fetch_all(&st.db).await?
            } else {
                vec![]
            };
            for (i, id) in ids.iter().enumerate() {
                ctl.checkpoint(i as f32 / ids.len().max(1) as f32, "Menjadwalkan edisi").await?;
                sqlx::query("INSERT INTO index_outbox (edition_id, op) VALUES ($1, 'upsert')").bind(id).execute(&st.db).await?;
            }
            Ok(json!({ "scheduled": ids.len() }))
        }
        "index_check" => {
            let repair = job.payload.get("repair").and_then(Value::as_bool).unwrap_or(false);
            ctl.checkpoint(0.1, "Memeriksa integritas indeks").await?;
            crate::indexer::integrity_check(st, repair).await
        }
        "index_optimize" => {
            ctl.checkpoint(0.1, "Menggabungkan segmen indeks").await?;
            let engine = st.engine();
            let (before, after) = tokio::task::spawn_blocking(move || engine.optimize(1_000_000)).await??;
            st.bump_generation();
            Ok(json!({ "segments_before": before, "segments_after": after }))
        }
        "import" => {
            let import_id = job.payload.get("import_id").and_then(Value::as_i64).ok_or_else(|| anyhow::anyhow!("import_id"))?;
            crate::import::run_import(st, ctl, import_id).await
        }
        other => Err(anyhow::anyhow!("jenis pekerjaan tidak dikenal: {other}")),
    }
}

async fn finish(state: &AppState, job: &JobRow, res: anyhow::Result<Value>) {
    let q = match res {
        Ok(v) => sqlx::query("UPDATE jobs SET status = 'done', progress = 1, result = $2, updated_at = now(), locked_at = NULL WHERE id = $1 AND status = 'running'")
            .bind(job.id)
            .bind(v),
        Err(e) => {
            let msg = format!("{e:#}");
            if let Some(Interrupted::Cancelled) = e.downcast_ref::<Interrupted>() {
                sqlx::query("UPDATE jobs SET status = 'cancelled', last_error = $2, updated_at = now(), locked_at = NULL WHERE id = $1").bind(job.id).bind(msg)
            } else if let Some(Interrupted::Shutdown) = e.downcast_ref::<Interrupted>() {
                // Dijalankan ulang setelah server hidup kembali (tidak dihitung gagal).
                sqlx::query("UPDATE jobs SET status = 'queued', attempts = GREATEST(attempts - 1, 0), locked_at = NULL, updated_at = now() WHERE id = $1").bind(job.id)
            } else if job.attempts >= job.max_attempts {
                tracing::error!(job = job.id, kind = %job.kind, error = %msg, "pekerjaan masuk dead letter queue");
                sqlx::query("UPDATE jobs SET status = 'dead', last_error = $2, updated_at = now(), locked_at = NULL WHERE id = $1").bind(job.id).bind(msg)
            } else {
                tracing::warn!(job = job.id, kind = %job.kind, error = %msg, "pekerjaan gagal, dicoba lagi");
                sqlx::query(
                    "UPDATE jobs SET status = 'queued', last_error = $2, locked_at = NULL, updated_at = now(),
                     run_at = now() + make_interval(secs => power(2, attempts)::double precision * 5) WHERE id = $1",
                )
                .bind(job.id)
                .bind(msg)
            }
        }
    };
    if let Err(e) = q.execute(&state.db).await {
        tracing::error!(error = %e, "gagal memperbarui status pekerjaan");
    }
}

/// Pekerjaan yang terkunci terlalu lama (server mati mendadak) dikembalikan ke
/// antrean. Terputus bukan kegagalan, jadi percobaan tidak ikut dihitung; tanpa
/// ini, pekerjaan panjang yang sering terputus (pengindeksan berjam-jam) bisa
/// masuk dead letter queue pada galat sungguhan pertamanya.
pub async fn requeue_stale(state: &AppState) -> anyhow::Result<u64> {
    Ok(sqlx::query("UPDATE jobs SET status = 'queued', locked_at = NULL, attempts = GREATEST(attempts - 1, 0) WHERE status = 'running' AND locked_at < now() - interval '10 minutes'")
        .execute(&state.db)
        .await?
        .rows_affected())
}

/// Loop worker pekerjaan.
pub async fn run_worker(state: AppState, shutdown: CancellationToken, name: String) {
    let _ = requeue_stale(&state).await;
    let mut ticks = 0u64;
    loop {
        if shutdown.is_cancelled() {
            break;
        }
        ticks += 1;
        if ticks % 120 == 0 {
            let _ = requeue_stale(&state).await;
        }
        match claim(&state, &name).await {
            Ok(Some(job)) => {
                tracing::info!(job = job.id, kind = %job.kind, attempt = job.attempts, "menjalankan pekerjaan");
                let ctl = JobCtl { id: job.id, state: state.clone(), shutdown: shutdown.clone() };
                let res = run_job(&ctl, &job).await;
                finish(&state, &job, res).await;
                continue;
            }
            Ok(None) => {}
            Err(e) => tracing::error!(error = %e, "gagal mengambil pekerjaan"),
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(1000)) => {}
            _ = shutdown.cancelled() => break,
        }
    }
    tracing::info!("worker pekerjaan berhenti");
}

/// Loop pemroses outbox indeks (pembaruan inkremental mendekati real-time).
pub async fn run_outbox(state: AppState, shutdown: CancellationToken) {
    loop {
        match crate::indexer::process_outbox(&state, 50).await {
            Ok(n) if n > 0 => {
                tracing::info!(editions = n, "indeks inkremental diperbarui");
                continue;
            }
            Ok(_) => {}
            Err(e) => tracing::error!(error = %format!("{e:#}"), "gagal memproses outbox indeks"),
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(1500)) => {}
            _ = shutdown.cancelled() => break,
        }
    }
    tracing::info!("pemroses outbox berhenti");
}
