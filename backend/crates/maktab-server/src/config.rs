//! Konfigurasi dari variabel lingkungan (lihat .env.example).

use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub data_dir: PathBuf,
    pub db_max_connections: u32,
    pub index_writer_heap_mb: usize,
    pub index_batch_size: usize,
    pub search_concurrency: usize,
    pub search_timeout_ms: u64,
    pub request_timeout_ms: u64,
    pub max_upload_mb: usize,
    pub cookie_secure: bool,
    pub public_base_url: String,
    pub cors_origins: Vec<String>,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub bootstrap_admin_email: Option<String>,
    pub bootstrap_admin_password: Option<String>,
    pub worker_enabled: bool,
    pub log_json: bool,
    pub cache_search_entries: u64,
    pub rate_limit_enabled: bool,
    /// Basis data kitab SQLite (format Maktabah Syamilah) yang dipakai
    /// langsung secara baca-saja sebagai sumber koleksi.
    pub shamela_db: Option<PathBuf>,
    pub shamela_pool: usize,
    pub shamela_index_threads: usize,
    pub shamela_index_heap_mb: usize,
    /// Mulai/lanjutkan pengindeksan otomatis saat server menyala.
    pub shamela_auto_index: bool,
    /// Buka sumber dengan `immutable=1` (media/mount baca-saja; berkas -wal
    /// diabaikan, jadi hanya untuk salinan yang WAL-nya sudah kosong).
    pub shamela_immutable: bool,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty())
}

fn parse<T: std::str::FromStr>(k: &str, d: T) -> T {
    var(k).and_then(|v| v.parse().ok()).unwrap_or(d)
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = var("DATABASE_URL").ok_or_else(|| anyhow::anyhow!("DATABASE_URL wajib diisi"))?;
        Ok(Self {
            database_url,
            bind_addr: parse("BIND_ADDR", "127.0.0.1:8080".parse()?),
            data_dir: PathBuf::from(var("DATA_DIR").unwrap_or_else(|| "./data".into())),
            db_max_connections: parse("DB_MAX_CONNECTIONS", 16),
            index_writer_heap_mb: parse("INDEX_WRITER_HEAP_MB", 128),
            index_batch_size: parse("INDEX_BATCH_SIZE", 2000),
            search_concurrency: parse("SEARCH_CONCURRENCY", 32),
            search_timeout_ms: parse("SEARCH_TIMEOUT_MS", 5000),
            request_timeout_ms: parse("REQUEST_TIMEOUT_MS", 30000),
            max_upload_mb: parse("MAX_UPLOAD_MB", 200),
            cookie_secure: parse("COOKIE_SECURE", false),
            public_base_url: var("PUBLIC_BASE_URL").unwrap_or_else(|| "http://localhost:3000".into()),
            cors_origins: var("CORS_ORIGINS")
                .map(|v| v.split(',').map(|s| s.trim().to_owned()).collect())
                .unwrap_or_default(),
            google_client_id: var("GOOGLE_CLIENT_ID"),
            google_client_secret: var("GOOGLE_CLIENT_SECRET"),
            bootstrap_admin_email: var("BOOTSTRAP_ADMIN_EMAIL"),
            bootstrap_admin_password: var("BOOTSTRAP_ADMIN_PASSWORD"),
            worker_enabled: parse("WORKER_ENABLED", true),
            log_json: parse("LOG_JSON", false),
            cache_search_entries: parse("CACHE_SEARCH_ENTRIES", 5000),
            rate_limit_enabled: parse("RATE_LIMIT_ENABLED", true),
            shamela_db: var("SHAMELA_DB").map(PathBuf::from),
            shamela_pool: parse("SHAMELA_POOL", 8),
            shamela_index_threads: parse("SHAMELA_INDEX_THREADS", 3),
            shamela_index_heap_mb: parse("SHAMELA_INDEX_HEAP_MB", 768),
            shamela_auto_index: parse("SHAMELA_AUTO_INDEX", true),
            shamela_immutable: parse("SHAMELA_IMMUTABLE", false),
        })
    }

    pub fn index_root(&self) -> PathBuf {
        self.data_dir.join("index")
    }

    pub fn storage_dir(&self) -> PathBuf {
        self.data_dir.join("files")
    }
}
