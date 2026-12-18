//! Sumber kitab eksternal: basis data SQLite berformat Maktabah Syamilah
//! (`SHAMELA_DB`), dipakai **langsung dan baca-saja**.
//!
//! - Berkas dibuka dengan `mode=ro` + `PRAGMA query_only`; tidak ada satu pun
//!   perintah tulis ke basis data sumber.
//! - Katalog kecil (kitab, pengarang, kategori) dimuat ke memori saat start.
//! - Teks halaman dibaca per permintaan lewat primary key / rowid.
//! - Indeks pencarian MAKTAB (profil ramping) dibangun dari sumber ini dan
//!   dapat dibangun ulang kapan saja (lihat [`index`]).

pub mod api;
pub mod extra;
pub mod index;

use anyhow::Context;
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// Kumpulan koneksi baca-saja (rusqlite bersifat blocking; panggil dari
/// `spawn_blocking` atau lewat [`Shamela::run`]).
pub struct Pool {
    conns: Vec<Mutex<Connection>>,
    next: AtomicUsize,
}

fn sqlite_uri(path: &Path, immutable: bool) -> String {
    let p = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:");
    if !p.starts_with('/') {
        out.push('/');
    }
    for c in p.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3f"),
            '#' => out.push_str("%23"),
            c => out.push(c),
        }
    }
    out.push_str("?mode=ro");
    if immutable {
        out.push_str("&immutable=1");
    }
    out
}

impl Pool {
    pub fn open(path: &Path, size: usize, immutable: bool) -> anyhow::Result<Self> {
        let uri = sqlite_uri(path, immutable);
        let mut conns = Vec::with_capacity(size);
        for _ in 0..size.max(1) {
            let c = Connection::open_with_flags(
                &uri,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .with_context(|| format!("gagal membuka {} (baca-saja)", path.display()))?;
            c.pragma_update(None, "query_only", true)?;
            c.pragma_update(None, "cache_size", -32768)?;
            c.busy_timeout(std::time::Duration::from_secs(10))?;
            conns.push(Mutex::new(c));
        }
        Ok(Self { conns, next: AtomicUsize::new(0) })
    }

    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> anyhow::Result<T> {
        let n = self.conns.len();
        let start = self.next.fetch_add(1, Ordering::Relaxed);
        for i in 0..n {
            if let Ok(c) = self.conns[(start + i) % n].try_lock() {
                return Ok(f(&c)?);
            }
        }
        let c = self.conns[start % n].lock().map_err(|_| anyhow::anyhow!("koneksi SQLite rusak"))?;
        Ok(f(&c)?)
    }
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub ord: i64,
    pub books: usize,
}

#[derive(Debug, Clone)]
pub struct Author {
    pub id: i64,
    pub name: String,
    pub bio: String,
    pub death_h: Option<i64>,
    pub death_ce: Option<i64>,
    pub label: String,
    /// Biografi ternormalisasi (untuk pencarian daftar pengarang).
    pub bio_label: String,
    pub books: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub label: String,
    pub category: i64,
    pub author: i64,
    pub info: String,
    pub card: String,
    /// Kartu kitab + keterangan ternormalisasi (penerbit, tahqiq, dsb.).
    pub card_label: String,
}

/// Pemetaan halaman matan ↔ syarah (tabel matn_sharh_pages), dua arah.
#[derive(Default)]
pub struct MatnSharh {
    /// (kitab matan, id halaman) → [(kitab syarah, id halaman)]
    pub to_sharh: HashMap<(i64, i64), Vec<(i64, i64)>>,
    /// (kitab syarah, id halaman) → [(kitab matan, id halaman)]
    pub to_matn: HashMap<(i64, i64), Vec<(i64, i64)>>,
}

fn load_matn_sharh(pool: &Pool) -> anyhow::Result<MatnSharh> {
    pool.with(|c| {
        let exists: bool = c
            .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'matn_sharh_pages'", [], |r| r.get::<_, i64>(0))
            .map(|n| n > 0)?;
        let mut m = MatnSharh::default();
        if !exists {
            return Ok(m);
        }
        let mut st = c.prepare("SELECT DISTINCT matn, matn_id, sharh, sharh_id FROM matn_sharh_pages")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let (a, ai, b, bi) = (int_of(r.get(0)?).unwrap_or(0), int_of(r.get(1)?).unwrap_or(0), int_of(r.get(2)?).unwrap_or(0), int_of(r.get(3)?).unwrap_or(0));
            m.to_sharh.entry((a, ai)).or_default().push((b, bi));
            m.to_matn.entry((b, bi)).or_default().push((a, ai));
        }
        Ok(m)
    })
}

pub struct Catalog {
    /// Urut menurut id.
    pub books: Vec<Book>,
    pub book_idx: HashMap<i64, usize>,
    pub authors: HashMap<i64, Author>,
    /// Urut menurut `catord`, lalu nama.
    pub categories: Vec<Category>,
    pub cat_idx: HashMap<i64, usize>,
    /// Waktu modifikasi berkas sumber (dipakai sebagai tanggal katalog).
    pub source_time: chrono::DateTime<chrono::Utc>,
}

impl Catalog {
    pub fn book(&self, id: i64) -> Option<&Book> {
        self.book_idx.get(&id).map(|i| &self.books[*i])
    }
    /// Pengarang yang dikenal (entri "-" atau kosong dianggap tidak diketahui).
    pub fn author(&self, id: i64) -> Option<&Author> {
        self.authors.get(&id).filter(|a| !a.label.is_empty() && a.name != "-")
    }
    pub fn category(&self, id: i64) -> Option<&Category> {
        self.cat_idx.get(&id).map(|i| &self.categories[*i])
    }
}

fn int_of(v: SqlValue) -> Option<i64> {
    match v {
        SqlValue::Integer(i) => Some(i),
        SqlValue::Real(f) => Some(f as i64),
        SqlValue::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

fn text_of(v: SqlValue) -> String {
    match v {
        SqlValue::Text(t) => t,
        SqlValue::Integer(i) => i.to_string(),
        SqlValue::Real(f) => f.to_string(),
        _ => String::new(),
    }
}

/// Tahun wafat yang masuk akal; 99999/kosong = tidak diketahui.
fn plausible_year(y: Option<i64>, max: i64) -> Option<i64> {
    y.filter(|v| *v > 0 && *v <= max)
}

fn load_catalog(pool: &Pool, source_time: chrono::DateTime<chrono::Utc>) -> anyhow::Result<Catalog> {
    pool.with(|c| {
        let mut categories = Vec::new();
        let mut st = c.prepare("SELECT id, name, catord FROM categories")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            categories.push(Category {
                id: int_of(r.get(0)?).unwrap_or(0),
                name: text_of(r.get(1)?).trim().to_owned(),
                ord: int_of(r.get(2)?).unwrap_or(0),
                books: 0,
            });
        }
        let mut authors = HashMap::new();
        let mut st = c.prepare("SELECT authid, auth, inf, HigriD, AD FROM authors")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let id = int_of(r.get(0)?).unwrap_or(0);
            let name = text_of(r.get(1)?).trim().to_owned();
            let bio = text_of(r.get(2)?).replace("\r\n", "\n").replace('\r', "\n");
            authors.insert(
                id,
                Author {
                    id,
                    label: maktab_text::normalize::normalize_label(&name),
                    name,
                    bio_label: maktab_text::normalize::normalize_label(&bio),
                    bio,
                    death_h: plausible_year(int_of(r.get(3)?), 1500),
                    death_ce: plausible_year(int_of(r.get(4)?), 2100),
                    books: Vec::new(),
                },
            );
        }
        let mut books = Vec::new();
        let mut st = c.prepare("SELECT bkid, bk, cat, authno, inf, betaka FROM books_meta ORDER BY bkid")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let title = text_of(r.get(1)?).trim().to_owned();
            let info = text_of(r.get(4)?).trim().to_owned();
            let card = text_of(r.get(5)?).replace("\r\n", "\n").replace('\r', "\n").trim().to_owned();
            books.push(Book {
                id: int_of(r.get(0)?).unwrap_or(0),
                label: maktab_text::normalize::normalize_label(&title),
                title,
                category: int_of(r.get(2)?).unwrap_or(-1),
                author: int_of(r.get(3)?).unwrap_or(-1),
                card_label: maktab_text::normalize::normalize_label(&format!("{info} {card}")),
                info,
                card,
            });
        }
        Ok((categories, authors, books))
    })
    .map(|(mut categories, mut authors, books)| {
        categories.sort_by(|a, b| a.ord.cmp(&b.ord).then(a.id.cmp(&b.id)));
        let cat_idx: HashMap<i64, usize> = categories.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        let book_idx: HashMap<i64, usize> = books.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
        for b in &books {
            if let Some(i) = cat_idx.get(&b.category) {
                categories[*i].books += 1;
            }
            if let Some(a) = authors.get_mut(&b.author) {
                a.books.push(b.id);
            }
        }
        Catalog { books, book_idx, authors, categories, cat_idx, source_time }
    })
}

/// Satu halaman sumber.
#[derive(Debug, Clone)]
pub struct PageRow {
    pub rowid: i64,
    pub book_id: i64,
    /// Nomor urut halaman di dalam kitab (kolom `id`).
    pub seq: i64,
    pub part: i64,
    pub page: i64,
    pub nass: String,
}

impl PageRow {
    pub fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Self> {
        Ok(Self {
            rowid: r.get(0)?,
            book_id: int_of(r.get(1)?).unwrap_or(0),
            seq: int_of(r.get(2)?).unwrap_or(0),
            part: int_of(r.get(3)?).unwrap_or(0),
            page: int_of(r.get(4)?).unwrap_or(0),
            nass: text_of(r.get(5)?),
        })
    }
}

pub const PAGE_COLS: &str = "rowid, book_id, id, part, page, nass";

#[derive(Debug, Clone, serde::Serialize)]
pub struct Footnote {
    pub ord: usize,
    pub marker: Option<String>,
    pub text: String,
}

/// Teks halaman siap tampil: badan teks dan catatan kaki dipisah pada garis
/// pemisah `__________`. Hanya pemisah baris yang diseragamkan (`\r` → `\n`);
/// huruf, harakat, dan tanda baca tidak diubah.
#[derive(Debug, Clone)]
pub struct PageText {
    pub body: String,
    pub footnotes: Vec<Footnote>,
}

impl PageText {
    pub fn foot_joined(&self) -> String {
        self.footnotes.iter().map(|f| f.text.as_str()).collect::<Vec<_>>().join("\n")
    }
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    // Syamilah memakai '¬' (U+00AC) sebagai penanda tautan di depan pemisah/nomor catatan.
    let t = t.trim_start_matches('\u{ac}');
    let underscores = t.chars().filter(|c| *c == '_').count();
    underscores >= 5 && t.chars().count() <= 40 && !t.chars().any(char::is_whitespace)
}

fn footnote_marker(line: &str) -> Option<(String, &str)> {
    let t = line.trim_start();
    let (inner, rest) = if let Some(r) = t.strip_prefix('(') {
        let end = r.find(')')?;
        (r[..end].trim_start_matches('\u{ac}'), &r[end + 1..])
    } else {
        let end = t.find(|c: char| !(c.is_ascii_digit() || ('٠'..='٩').contains(&c))).unwrap_or(t.len());
        (&t[..end], &t[end..])
    };
    if inner.is_empty() || inner.chars().count() > 4 || !inner.chars().all(|c| c.is_ascii_digit() || ('٠'..='٩').contains(&c) || c == '*') {
        return None;
    }
    let rest = rest.trim_start_matches([' ', '-', '–', '.', ':']);
    // Sisa tautan kosong "()" dari konversi Syamilah.
    let rest = rest.strip_prefix("()").unwrap_or(rest).trim_start();
    Some((inner.to_owned(), rest))
}

pub fn split_page(nass: &str) -> PageText {
    let text = nass.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let Some(sep) = lines.iter().position(|l| is_separator(l)) else {
        return PageText { body: text.trim_end().to_owned(), footnotes: vec![] };
    };
    let body = lines[..sep].join("\n").trim_end().to_owned();
    let mut footnotes: Vec<Footnote> = Vec::new();
    for l in &lines[sep + 1..] {
        if l.trim().is_empty() {
            continue;
        }
        match footnote_marker(l) {
            Some((m, rest)) => footnotes.push(Footnote { ord: footnotes.len() + 1, marker: Some(m), text: rest.trim().to_owned() }),
            None => match footnotes.last_mut() {
                Some(f) => {
                    f.text.push('\n');
                    f.text.push_str(l.trim());
                }
                None => footnotes.push(Footnote { ord: 1, marker: None, text: l.trim().to_owned() }),
            },
        }
    }
    PageText { body, footnotes }
}

/// Baca nilai dari kartu kitab (betaka), mis. "الناشر: ...".
pub fn card_field(card: &str, keys: &[&str]) -> Option<String> {
    for line in card.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim();
            if keys.iter().any(|x| *x == k) {
                let v = v.trim();
                if !v.is_empty() {
                    return Some(v.to_owned());
                }
            }
        }
    }
    None
}

pub struct Shamela {
    pub path: PathBuf,
    pub pool: Pool,
    pub catalog: Catalog,
    /// Jumlah halaman per kitab (diisi di latar; kosong sampai selesai).
    pub page_counts: RwLock<HashMap<i64, u32>>,
    pub matn_sharh: MatnSharh,
    /// Perawi hadis & Al-Qur'an (dimuat ke memori, berindeks pencarian sendiri).
    pub extra: extra::Extra,
    /// Jumlah jilid (nilai `part` berbeda) per kitab; diisi di latar.
    pub volume_counts: RwLock<HashMap<i64, u32>>,
    pub index_dir: PathBuf,
}

fn count_query(c: &Connection, sql: &str) -> rusqlite::Result<HashMap<i64, u32>> {
    let mut st = c.prepare(sql)?;
    let rows = st.query_map([], |r| Ok((int_of(r.get(0)?).unwrap_or(0), r.get::<_, i64>(1)? as u32)))?;
    rows.collect()
}

/// Muat hitungan dari cache bila kuncinya cocok; bila tidak, hitung lalu simpan.
fn cached_counts(
    cache: &Path,
    key: &str,
    compute: impl FnOnce() -> anyhow::Result<HashMap<i64, u32>>,
) -> anyhow::Result<HashMap<i64, u32>> {
    if let Some(m) = std::fs::read_to_string(cache)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(|v| v["key"] == key)
        .and_then(|v| serde_json::from_value::<HashMap<i64, u32>>(v["counts"].clone()).ok())
    {
        return Ok(m);
    }
    let t = std::time::Instant::now();
    let m = compute()?;
    std::fs::write(cache, serde_json::json!({"key": key, "counts": m}).to_string())?;
    tracing::info!(file = %cache.display(), books = m.len(), ms = t.elapsed().as_millis() as u64, "hitungan per kitab disimpan");
    Ok(m)
}

impl Shamela {
    pub fn open(path: &Path, data_dir: &Path, pool_size: usize, immutable: bool) -> anyhow::Result<Arc<Self>> {
        let meta = std::fs::metadata(path).with_context(|| format!("SHAMELA_DB tidak ditemukan: {}", path.display()))?;
        let mtime: chrono::DateTime<chrono::Utc> = meta.modified().map(Into::into).unwrap_or_else(|_| chrono::Utc::now());
        let pool = Pool::open(path, pool_size, immutable)?;
        let t = std::time::Instant::now();
        let catalog = load_catalog(&pool, mtime)?;
        tracing::info!(
            books = catalog.books.len(),
            authors = catalog.authors.len(),
            categories = catalog.categories.len(),
            ms = t.elapsed().as_millis() as u64,
            "katalog Syamilah dimuat (baca-saja)"
        );
        let matn_sharh = load_matn_sharh(&pool).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "pemetaan matan–syarah tidak dimuat");
            MatnSharh::default()
        });
        tracing::info!(pages = matn_sharh.to_sharh.len(), "pemetaan matan–syarah dimuat");
        let t = std::time::Instant::now();
        let extra = extra::load(&pool)?;
        tracing::info!(
            narrators = extra.narrators.len(),
            ayahs = extra.ayahs.len(),
            ms = t.elapsed().as_millis() as u64,
            "perawi & Al-Qur'an dimuat dan diindeks di memori"
        );
        let dir = data_dir.join("shamela");
        std::fs::create_dir_all(&dir)?;
        let s = Arc::new(Self {
            path: path.to_owned(),
            pool,
            catalog,
            page_counts: RwLock::new(HashMap::new()),
            matn_sharh,
            extra,
            volume_counts: RwLock::new(HashMap::new()),
            index_dir: dir.join("index"),
        });
        let key = format!("{}:{}", meta.len(), mtime.timestamp());
        // Jumlah halaman (cepat, lewat indeks primary key) lalu jumlah jilid
        // (membaca seluruh tabel pages, ±20 menit sekali; koneksi tersendiri
        // agar tidak menahan pool). Keduanya disimpan ke cache berkunci ukuran
        // + waktu modifikasi berkas sumber.
        let s2 = s.clone();
        let (path2, cache_pages, cache_vols) = (path.to_owned(), dir.join("page_counts.json"), dir.join("volume_counts.json"));
        std::thread::spawn(move || {
            let pages = cached_counts(&cache_pages, &key, || {
                s2.pool.with(|c| count_query(c, "SELECT book_id, count(*) FROM pages GROUP BY book_id"))
            });
            match pages {
                Ok(m) => *s2.page_counts.write().expect("lock") = m,
                Err(e) => tracing::error!(error = %e, "gagal menghitung halaman per kitab"),
            }
            let vols = cached_counts(&cache_vols, &key, || {
                let own = Pool::open(&path2, 1, immutable)?;
                own.with(|c| count_query(c, "SELECT book_id, count(DISTINCT part) FROM pages GROUP BY book_id"))
            });
            match vols {
                Ok(m) => *s2.volume_counts.write().expect("lock") = m,
                Err(e) => tracing::error!(error = %e, "gagal menghitung jilid per kitab"),
            }
        });
        Ok(s)
    }

    pub fn page_count(&self, book: i64) -> Option<u32> {
        self.page_counts.read().ok()?.get(&book).copied()
    }

    pub fn volume_count(&self, book: i64) -> Option<u32> {
        self.volume_counts.read().ok()?.get(&book).copied()
    }

    pub fn total_volumes(&self) -> Option<u64> {
        let m = self.volume_counts.read().ok()?;
        (!m.is_empty()).then(|| m.values().map(|v| *v as u64).sum())
    }

    pub fn total_pages(&self) -> Option<u64> {
        let m = self.page_counts.read().ok()?;
        (!m.is_empty()).then(|| m.values().map(|v| *v as u64).sum())
    }

    /// Jalankan kerja SQLite di thread blocking.
    pub async fn run<T, F>(self: &Arc<Self>, f: F) -> anyhow::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let s = self.clone();
        tokio::task::spawn_blocking(move || s.pool.with(f)).await?
    }

    pub fn page_by_rowid(c: &Connection, rowid: i64) -> rusqlite::Result<Option<PageRow>> {
        c.query_row(&format!("SELECT {PAGE_COLS} FROM pages WHERE rowid = ?1"), [rowid], PageRow::from_row).optional()
    }

    pub fn pages_by_rowids(c: &Connection, rowids: &[i64]) -> rusqlite::Result<Vec<PageRow>> {
        if rowids.is_empty() {
            return Ok(vec![]);
        }
        let list = rowids.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(",");
        let mut st = c.prepare(&format!("SELECT {PAGE_COLS} FROM pages WHERE rowid IN ({list})"))?;
        let rows = st.query_map([], PageRow::from_row)?;
        rows.collect()
    }

    /// Judul bab yang berlaku pada halaman (`seq`) di kitab.
    pub fn chapter_at(c: &Connection, book: i64, seq: i64) -> rusqlite::Result<Option<(i64, i64, String)>> {
        c.query_row(
            "SELECT id, lvl, tit FROM titles WHERE book_id = ?1 AND id <= ?2 ORDER BY id DESC LIMIT 1",
            [book, seq],
            |r| Ok((int_of(r.get(0)?).unwrap_or(0), int_of(r.get(1)?).unwrap_or(1), text_of(r.get(2)?))),
        )
        .optional()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_body_and_footnotes() {
        let p = split_page("نص الصفحة[1]\rسطر ثان\r__________\r(1) حاشية أولى\rتتمة\r2 حاشية ثانية");
        assert_eq!(p.body, "نص الصفحة[1]\nسطر ثان");
        assert_eq!(p.footnotes.len(), 2);
        assert_eq!(p.footnotes[0].marker.as_deref(), Some("1"));
        assert_eq!(p.footnotes[0].text, "حاشية أولى\nتتمة");
        assert_eq!(p.footnotes[1].marker.as_deref(), Some("2"));
    }

    #[test]
    fn shamela_link_markers() {
        let p = split_page("متن (\u{ac}1)\r\u{ac}__________\r(\u{ac}1) () حاشية\r(\u{ac}2) () أخرى");
        assert_eq!(p.body, "متن (\u{ac}1)");
        assert_eq!(p.footnotes.len(), 2);
        assert_eq!(p.footnotes[0].marker.as_deref(), Some("1"));
        assert_eq!(p.footnotes[0].text, "حاشية");
    }

    #[test]
    fn separator_with_word() {
        let p = split_page("متن\r_فاصل__________\r(1) حاشية");
        assert_eq!(p.body, "متن");
        assert_eq!(p.footnotes[0].text, "حاشية");
    }

    #[test]
    fn no_separator_keeps_text() {
        let p = split_page("سطر\r\nسطر");
        assert_eq!(p.body, "سطر\nسطر");
        assert!(p.footnotes.is_empty());
    }

    #[test]
    fn card_fields() {
        let c = "الكتاب: كذا\nالناشر: دار الكتب العلمية - بيروت\nالطبعة: الأولى";
        assert_eq!(card_field(c, &["الناشر"]).as_deref(), Some("دار الكتب العلمية - بيروت"));
        assert_eq!(card_field(c, &["المحقق"]), None);
    }

    #[test]
    fn uri_escapes() {
        assert_eq!(sqlite_uri(Path::new(r"D:\db\my db.db"), false), "file:/D:/db/my%20db.db?mode=ro");
        assert_eq!(sqlite_uri(Path::new("/source/maktabah.db"), true), "file:/source/maktabah.db?mode=ro&immutable=1");
    }
}
