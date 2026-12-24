//! MAKTAB server: API HTTP + worker latar dalam satu biner (modular monolith).
//!
//! Subperintah:
//!   serve                     (bawaan) jalankan API + worker
//!   migrate                   jalankan migrasi database lalu keluar
//!   reindex                   bangun ulang indeks penuh (versi baru) lalu keluar
//!   import <berkas> [meta.json] [--publish]   import satu berkas secara langsung
//!   create-admin <email> <nama>               buat Super Administrator (sandi dari env ADMIN_PASSWORD)
//!   optimize                  gabungkan segmen indeks kecil
//!   shamela-index [--reset]   bangun/lanjutkan indeks koleksi SHAMELA_DB di latar depan
//!   shamela-rebuild [--lean]  bangun indeks baru (bawaan: diperluas) lalu jadikan aktif

mod auth;
mod config;
mod error;
mod import;
mod indexer;
mod jobs;
mod passkey;
mod ratelimit;
mod routes;
mod shamela;
mod state;

use anyhow::Context;
use arc_swap::ArcSwap;
use config::Config;
use maktab_search::SearchEngine;
use sqlx::postgres::PgPoolOptions;
use state::{AppState, Caches};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env()?;
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,tower_http=info,sqlx=warn,tantivy=warn"));
    if cfg.log_json {
        tracing_subscriber::fmt().with_env_filter(filter).json().init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("serve");

    let db = PgPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&cfg.database_url)
        .await
        .context("gagal terhubung ke PostgreSQL")?;
    sqlx::migrate!("./migrations").run(&db).await.context("migrasi gagal")?;
    if cmd == "migrate" {
        tracing::info!("migrasi selesai");
        return Ok(());
    }

    let state = build_state(cfg.clone(), db.clone()).await?;
    bootstrap_admin(&state).await?;

    match cmd {
        "serve" => serve(state).await,
        "reindex" => {
            let ctl = jobs::JobCtl { id: 0, state: state.clone(), shutdown: CancellationToken::new() };
            let id = jobs::enqueue(&state, "reindex_all", serde_json::json!({"source": "cli"}), None, None).await?.unwrap_or(0);
            let ctl = jobs::JobCtl { id, ..ctl };
            let r = indexer::rebuild_all(&state, &ctl).await?;
            sqlx::query("UPDATE jobs SET status = 'done', progress = 1, result = $2 WHERE id = $1").bind(id).bind(&r).execute(&state.db).await?;
            println!("{r}");
            Ok(())
        }
        "import" => {
            let path = args.get(1).context("pemakaian: import <berkas> [meta.json] [--publish]")?;
            let bytes = std::fs::read(path)?;
            let format = import::formats::detect_format(path, &bytes).context("format tidak dikenali")?;
            let (mut book, _) = import::formats::parse_file(std::path::Path::new(path), &bytes, format, &Default::default())?;
            if let Some(meta_path) = args.get(2).filter(|a| !a.starts_with("--")) {
                let m: import::model::ImportMeta = serde_json::from_str(&std::fs::read_to_string(meta_path)?)?;
                book.meta.fill_from(&m);
            }
            if args.iter().any(|a| a == "--publish") {
                book.meta.status = Some("published".into());
            }
            let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("berkas");
            let (fid, _, _) = import::store_upload(&state, name, &bytes, "import", None).await?;
            let (_, edition, stats) = import::commit_book(&state, &book, Some(fid), None).await?;
            indexer::process_outbox(&state, 1000).await?;
            // Proses CLI berumur pendek: tunggu merge segmen selesai sebelum keluar.
            let engine = state.engine();
            tokio::task::spawn_blocking(move || engine.finish_merges()).await??;
            println!("edisi {edition} diimpor: {stats}");
            Ok(())
        }
        "create-admin" => {
            let email = args.get(1).context("pemakaian: create-admin <email> <nama>")?.to_lowercase();
            let name = args.get(2).cloned().unwrap_or_else(|| "Administrator".into());
            let pw = std::env::var("ADMIN_PASSWORD").context("set ADMIN_PASSWORD")?;
            auth::validate_password_strength(&pw).map_err(|e| anyhow::anyhow!(e.to_string()))?;
            let hash = auth::hash_password(&pw)?;
            sqlx::query(
                "INSERT INTO users (email, password_hash, display_name, role_id) VALUES ($1,$2,$3,7)
                 ON CONFLICT (email) DO UPDATE SET password_hash = $2, role_id = 7, status = 'active'",
            )
            .bind(&email)
            .bind(hash)
            .bind(name)
            .execute(&state.db)
            .await?;
            println!("Super Administrator {email} siap");
            Ok(())
        }
        "shamela-index" | "shamela-rebuild" => {
            let reset = args.iter().any(|a| a == "--reset");
            let rebuild = cmd == "shamela-rebuild";
            let extended = !args.iter().any(|a| a == "--lean");
            let kind = if rebuild { "shamela_rebuild" } else { "shamela_index" };
            let id = jobs::enqueue(&state, kind, serde_json::json!({"source": "cli", "extended": extended}), None, None).await?.unwrap_or(0);
            sqlx::query("UPDATE jobs SET status = 'running', locked_at = now(), locked_by = 'cli' WHERE id = $1").bind(id).execute(&state.db).await?;
            let shutdown = CancellationToken::new();
            let sd = shutdown.clone();
            tokio::spawn(async move {
                shutdown_signal().await;
                sd.cancel();
            });
            let ctl = jobs::JobCtl { id, state: state.clone(), shutdown };
            let r = if rebuild { shamela::index::rebuild(&state, &ctl, extended).await } else { shamela::index::run(&state, &ctl, reset).await };
            let engine = state.engine();
            tokio::task::spawn_blocking(move || engine.finish_merges()).await??;
            match r {
                Ok(v) => {
                    sqlx::query("UPDATE jobs SET status = 'done', progress = 1, result = $2 WHERE id = $1").bind(id).bind(&v).execute(&state.db).await?;
                    println!("{v}");
                }
                Err(e) => {
                    sqlx::query("UPDATE jobs SET status = 'cancelled', last_error = $2 WHERE id = $1").bind(id).bind(format!("{e:#}")).execute(&state.db).await?;
                    println!("dihentikan: {e:#} (kemajuan tersimpan; jalankan lagi untuk melanjutkan)");
                }
            }
            Ok(())
        }
        "optimize" => {
            let engine = state.engine();
            let (b, a) = tokio::task::spawn_blocking(move || engine.optimize(1_000_000)).await??;
            println!("segmen indeks: {b} → {a}");
            Ok(())
        }
        other => anyhow::bail!("subperintah tidak dikenal: {other}"),
    }
}

async fn build_state(cfg: Config, db: sqlx::PgPool) -> anyhow::Result<AppState> {
    std::fs::create_dir_all(cfg.index_root())?;
    std::fs::create_dir_all(cfg.storage_dir())?;
    if let Some(path) = cfg.shamela_db.clone() {
        return build_shamela_state(cfg, db, &path).await;
    }
    // Versi indeks aktif dari database; bila belum ada, buat versi 1.
    let active: Option<i32> = sqlx::query_scalar("SELECT version FROM index_versions WHERE status = 'active' ORDER BY version DESC LIMIT 1").fetch_optional(&db).await?;
    let version = match active {
        Some(v) => v as i64,
        None => {
            let v: i32 = sqlx::query_scalar("SELECT COALESCE(max(version), 0) + 1 FROM index_versions").fetch_one(&db).await?;
            sqlx::query("INSERT INTO index_versions (version, schema_version, status, activated_at) VALUES ($1, $2, 'active', now())")
                .bind(v)
                .bind(maktab_search::schema::SCHEMA_VERSION as i32)
                .execute(&db)
                .await?;
            v as i64
        }
    };
    let dir = cfg.index_root().join(format!("v{version}"));
    let engine = SearchEngine::open(&dir, cfg.index_writer_heap_mb * 1024 * 1024).with_context(|| format!("gagal membuka indeks {}", dir.display()))?;
    tracing::info!(version, docs = engine.num_docs(), dir = %dir.display(), "indeks pencarian dibuka");
    let rate_enabled = cfg.rate_limit_enabled;
    let cfg_url = cfg.public_base_url.clone();
    if !rate_enabled {
        tracing::warn!("RATE_LIMIT_ENABLED=false — hanya untuk benchmark, jangan di produksi");
    }
    let state = AppState {
        db,
        search_permits: Arc::new(Semaphore::new(cfg.search_concurrency)),
        heavy_permits: Arc::new(Semaphore::new(2)),
        caches: Caches::new(cfg.cache_search_entries),
        cfg: Arc::new(cfg),
        search: Arc::new(ArcSwap::from_pointee(engine)),
        active_index_version: Arc::new(AtomicU64::new(version as u64)),
        index_generation: Arc::new(AtomicU64::new(1)),
        rate: ratelimit::RateLimiter::with_enabled(rate_enabled),
        started_at: std::time::Instant::now(),
        passkeys: passkey_ctx(&cfg_url),
        shamela: None,
    };
    // Indeks kosong (mis. setelah restore database atau direktori indeks
    // hilang) sementara catatan status masih ada: anggap semua belum terindeks.
    if state.engine().num_docs() == 0 {
        let n = sqlx::query("DELETE FROM edition_index_state").execute(&state.db).await?.rows_affected();
        if n > 0 {
            tracing::warn!(editions = n, "indeks kosong; status indeks direset dan semua edisi dijadwalkan ulang");
        }
    }
    // Edisi yang belum pernah diindeks (mis. indeks baru/terhapus) dijadwalkan ulang.
    let n = sqlx::query(
        "INSERT INTO index_outbox (edition_id, op) SELECT e.id, 'upsert' FROM editions e
         WHERE NOT EXISTS (SELECT 1 FROM edition_index_state s WHERE s.edition_id = e.id AND s.index_version = $1)
           AND NOT EXISTS (SELECT 1 FROM index_outbox o WHERE o.edition_id = e.id)",
    )
    .bind(version as i32)
    .execute(&state.db)
    .await?
    .rows_affected();
    if n > 0 {
        tracing::info!(editions = n, "edisi dijadwalkan untuk diindeks");
    }
    // Bersihkan direktori indeks pensiun yang tersisa.
    if let Ok(rd) = std::fs::read_dir(state.cfg.index_root()) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('v') && name != format!("v{version}") {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    Ok(state)
}

/// Mode sumber Syamilah: koleksi dibaca langsung dari SQLite (baca-saja),
/// indeks ramping terpisah di `data/shamela/index`.
async fn build_shamela_state(cfg: Config, db: sqlx::PgPool, path: &std::path::Path) -> anyhow::Result<AppState> {
    let src = shamela::Shamela::open(path, &cfg.data_dir, cfg.shamela_pool, cfg.shamela_immutable)?;
    let base = src.index_dir.parent().map(|p| p.to_owned()).unwrap_or_default();
    let dir = shamela::index::active_dir(&base);
    let extended = SearchEngine::read_profile(&dir).as_deref() == Some("lean-ext");
    let engine = SearchEngine::open_lean(&dir, cfg.shamela_index_heap_mb * 1024 * 1024, cfg.shamela_index_threads, extended)
        .with_context(|| format!("gagal membuka indeks {}", dir.display()))?;
    // Bersihkan direktori indeks lama yang tidak aktif dan tidak sedang dibangun.
    let pending = shamela::index::read_pending(&base).map(|p| p.dir);
    if let Ok(rd) = std::fs::read_dir(&base) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let is_index = name == "index" || name.starts_with("index-");
            let keep = e.path() == dir || pending.as_deref() == Some(name.trim_end_matches(".rev.fst"));
            let rev_of_active = shamela::index::rev_path(&dir).file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false);
            if is_index && !keep && !rev_of_active {
                let r = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
                match r {
                    Ok(()) => tracing::info!(path = %e.path().display(), "indeks lama dihapus"),
                    Err(err) => tracing::warn!(path = %e.path().display(), error = %err, "gagal menghapus indeks lama"),
                }
            }
        }
    }
    let prog = shamela::index::read_progress(&engine);
    tracing::info!(docs = engine.num_docs(), last_rowid = prog.last_rowid, done = prog.done, extended, dir = %dir.display(), "indeks Syamilah dibuka");
    if let Some(pages) = src.total_pages().filter(|n| engine.num_docs() > *n) {
        tracing::warn!(
            docs = engine.num_docs(),
            pages,
            "indeks memuat salinan halaman; jalankan shamela-rebuild agar jumlah hasil benar"
        );
    }
    let rate_enabled = cfg.rate_limit_enabled;
    let cfg_url = cfg.public_base_url.clone();
    Ok(AppState {
        db,
        search_permits: Arc::new(Semaphore::new(cfg.search_concurrency)),
        heavy_permits: Arc::new(Semaphore::new(2)),
        caches: Caches::new(cfg.cache_search_entries),
        cfg: Arc::new(cfg),
        search: Arc::new(ArcSwap::from_pointee(engine)),
        active_index_version: Arc::new(AtomicU64::new(1)),
        index_generation: Arc::new(AtomicU64::new(1)),
        rate: ratelimit::RateLimiter::with_enabled(rate_enabled),
        started_at: std::time::Instant::now(),
        passkeys: passkey_ctx(&cfg_url),
        shamela: Some(src),
    })
}

fn passkey_ctx(public_base_url: &str) -> Option<Arc<passkey::PasskeyCtx>> {
    let ctx = passkey::build(public_base_url);
    if ctx.is_none() {
        tracing::warn!(url = public_base_url, "passkey nonaktif: PUBLIC_BASE_URL harus memakai nama host (mis. localhost), bukan alamat IP");
    }
    ctx
}

async fn bootstrap_admin(state: &AppState) -> anyhow::Result<()> {
    let (Some(email), Some(pw)) = (&state.cfg.bootstrap_admin_email, &state.cfg.bootstrap_admin_password) else { return Ok(()) };
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE role_id = 7)").fetch_one(&state.db).await?;
    if exists {
        return Ok(());
    }
    auth::validate_password_strength(pw).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let hash = auth::hash_password(pw)?;
    sqlx::query("INSERT INTO users (email, password_hash, display_name, role_id) VALUES ($1,$2,'Super Administrator',7) ON CONFLICT (email) DO UPDATE SET role_id = 7")
        .bind(email.to_lowercase())
        .bind(hash)
        .execute(&state.db)
        .await?;
    tracing::warn!(email = %email, "Super Administrator awal dibuat dari BOOTSTRAP_ADMIN_*; ganti kata sandinya");
    Ok(())
}

async fn serve(state: AppState) -> anyhow::Result<()> {
    let shutdown = CancellationToken::new();
    let mut tasks = Vec::new();
    if state.cfg.worker_enabled {
        tasks.push(tokio::spawn(jobs::run_worker(state.clone(), shutdown.clone(), format!("worker-{}", std::process::id()))));
        if state.shamela.is_none() {
            tasks.push(tokio::spawn(jobs::run_outbox(state.clone(), shutdown.clone())));
        } else if let Some(p) = state.shamela.as_ref().and_then(|s| shamela::index::read_pending(s.index_dir.parent()?)) {
            // Lanjutkan pembangunan indeks baru yang terputus.
            if let Some(id) = jobs::enqueue(&state, "shamela_rebuild", serde_json::json!({"extended": p.extended, "source": "auto"}), Some("shamela_rebuild".into()), None).await? {
                tracing::info!(job = id, dir = %p.dir, "pembangunan indeks baru dilanjutkan");
            }
        } else if state.cfg.shamela_auto_index && !shamela::index::read_progress(&state.engine()).done {
            // Lanjutkan pengindeksan yang belum selesai (dedupe: satu pekerjaan aktif).
            if let Some(id) = jobs::enqueue(&state, "shamela_index", serde_json::json!({"source": "auto"}), Some("shamela_index".into()), None).await? {
                tracing::info!(job = id, "pengindeksan Syamilah dijadwalkan");
            }
        }
    }
    // Pembersihan sesi kedaluwarsa berkala.
    {
        let st = state.clone();
        let sd = shutdown.clone();
        tasks.push(tokio::spawn(async move {
            loop {
                let _ = sqlx::query("DELETE FROM sessions WHERE expires_at < now()").execute(&st.db).await;
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(3600)) => {}
                    _ = sd.cancelled() => break,
                }
            }
        }));
    }
    if state.shamela.is_some() && shamela::index::read_progress(&state.engine()).done {
        // Kamus kata terbalik untuk akhiran cepat (dimuat dari disk atau dibangun sekali).
        let st = state.clone();
        tokio::spawn(async move {
            shamela::index::refresh_rev_terms(&st).await;
            shamela::index::warm_up(&st).await;
        });
    }
    let addr = state.cfg.bind_addr;
    let app = routes::router(state.clone());
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "MAKTAB API berjalan");
    let sd = shutdown.clone();
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!("sinyal berhenti diterima, menyelesaikan permintaan berjalan…");
            sd.cancel();
        })
        .await?;
    shutdown.cancel();
    for t in tasks {
        let _ = tokio::time::timeout(Duration::from_secs(20), t).await;
    }
    // Commit perubahan indeks terakhir sebelum keluar. Pengindeks Syamilah
    // melakukan commit sendiri bersama titik lanjutnya; commit di sini bisa
    // menyimpan halaman yang belum tercatat dan menggandakannya nanti.
    if state.shamela.is_none() {
        let engine = state.engine();
        let _ = tokio::task::spawn_blocking(move || engine.commit()).await;
    }
    tracing::info!("server berhenti dengan bersih");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}
