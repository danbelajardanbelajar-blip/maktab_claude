//! State aplikasi bersama.

use crate::config::Config;
use arc_swap::ArcSwap;
use maktab_search::SearchEngine;
use moka::future::Cache;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::Semaphore;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    /// Indeks aktif. Diganti secara atomik saat reindex penuh selesai
    /// (zero-downtime): pembaca lama tetap memakai snapshot sampai selesai.
    pub search: Arc<ArcSwap<SearchEngine>>,
    pub active_index_version: Arc<AtomicU64>,
    /// Naik setiap kali indeks berubah; bagian dari kunci cache pencarian.
    pub index_generation: Arc<AtomicU64>,
    /// Backpressure: batas pencarian bersamaan.
    pub search_permits: Arc<Semaphore>,
    /// Batas query berat (infiks/akhiran tanpa kamus terbalik) agar tidak
    /// menghabiskan CPU server.
    pub heavy_permits: Arc<Semaphore>,
    pub caches: Caches,
    pub rate: crate::ratelimit::RateLimiter,
    pub started_at: std::time::Instant,
    /// Passkey/WebAuthn (None bila PUBLIC_BASE_URL bukan nama host yang valid).
    pub passkeys: Option<Arc<crate::passkey::PasskeyCtx>>,
    /// Sumber koleksi eksternal baca-saja (bila `SHAMELA_DB` diisi).
    pub shamela: Option<Arc<crate::shamela::Shamela>>,
}

#[derive(Clone)]
pub struct Caches {
    /// Hasil pencarian (kunci menyertakan cakupan akses & generasi indeks).
    pub search: Cache<String, Arc<Value>>,
    /// Respons metadata publik (beranda, kategori, statistik).
    pub meta: Cache<String, Arc<Value>>,
}

impl Caches {
    pub fn new(search_entries: u64) -> Self {
        use std::time::Duration;
        Self {
            search: Cache::builder().max_capacity(search_entries).time_to_live(Duration::from_secs(120)).build(),
            meta: Cache::builder().max_capacity(2000).time_to_live(Duration::from_secs(300)).build(),
        }
    }

    /// Dipanggil setelah perubahan data perpustakaan.
    pub fn invalidate_library(&self) {
        self.meta.invalidate_all();
        self.search.invalidate_all();
    }
}

impl AppState {
    pub fn engine(&self) -> Arc<SearchEngine> {
        self.search.load_full()
    }

    pub fn bump_generation(&self) {
        self.index_generation.fetch_add(1, Ordering::SeqCst);
        self.caches.search.invalidate_all();
        self.caches.meta.invalidate_all();
    }

    /// Kode sumber untuk data pengguna (0 = PostgreSQL, 1 = Syamilah).
    pub fn source_code(&self) -> i16 {
        if self.shamela.is_some() { crate::shamela::api::SOURCE_CODE } else { 0 }
    }

    pub fn generation(&self) -> u64 {
        self.index_generation.load(Ordering::SeqCst)
    }
}
