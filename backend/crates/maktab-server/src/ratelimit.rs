//! Rate limiter jendela-tetap sederhana di memori (per proses).
//! Untuk deployment multi-instance, letakkan pembatasan di reverse proxy
//! atau pindahkan ke Valkey (lihat docs/SECURITY.md).

use moka::sync::Cache;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[derive(Clone)]
pub struct RateLimiter {
    windows: Cache<String, Arc<AtomicU32>>,
    enabled: bool,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::with_enabled(true)
    }

    /// `enabled = false` hanya untuk benchmark/uji beban terkendali.
    pub fn with_enabled(enabled: bool) -> Self {
        Self { windows: Cache::builder().max_capacity(200_000).time_to_live(Duration::from_secs(60)).build(), enabled }
    }

    /// `true` bila permintaan masih di bawah batas `per_minute` untuk kunci.
    pub fn check(&self, bucket: &str, key: &str, per_minute: u32) -> bool {
        if !self.enabled {
            return true;
        }
        let k = format!("{bucket}:{key}");
        let c = self.windows.get_with(k, || Arc::new(AtomicU32::new(0)));
        c.fetch_add(1, Ordering::Relaxed) < per_minute
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}
