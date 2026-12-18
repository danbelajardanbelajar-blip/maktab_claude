# Changelog

## 0.2.0 — 2026-12-16

### Ditambahkan
- Sumber koleksi eksternal `SHAMELA_DB`: basis data SQLite format Maktabah Syamilah
  dipakai langsung secara **baca-saja** (katalog di memori, teks per halaman lewat rowid).
  Lihat `docs/SHAMELA_SOURCE.md`.
- Profil indeks **ramping** di `maktab-search`: tanpa salinan teks, hanya field
  ternormalisasi; cuplikan diisi dari teks sumber (`fill_snippets`).
- Pengindeksan bertahap yang dapat dijeda, dilanjutkan, dan dibatalkan, dengan titik
  lanjut atomik di payload commit Tantivy. Tersedia sebagai pekerjaan `shamela_index`
  dan CLI `shamela-index [--reset]`.
- Panel Admin → Indeks: kemajuan pengindeksan sumber.
- Migrasi `0002_external_source.sql`: data pengguna dapat merujuk halaman sumber eksternal.
- Peluncur Windows: `start-maktab.bat`, `stop-maktab.bat`, `status-maktab.bat`.

### Diubah
- Kolom faset tanpa nilai dilewati. Peningkat skor kedekatan dilewati untuk kata yang
  sangat umum.
- UI menyembunyikan mode pencarian yang tidak didukung indeks aktif, serta menu
  pengelolaan isi bila sumber bersifat baca-saja.

## 0.1.0 — 2026-12-16

Rilis pertama (belum di-deploy ke produksi).

### Ditambahkan
- Crate `maktab-text`: normalisasi Arab bertingkat, tokenizer ber-offset, konversi offset
  (byte/code point/UTF-16/grapheme), light stemming, ekstraksi akar eksperimental.
- Crate `maktab-search`: indeks Tantivy per segmen halaman, 5 analyzer, parser query
  (Boolean, frasa, NEAR/ONEAR, wildcard, fuzzy) dengan batas kompleksitas, penyatuan huruf
  via regex, klitik, faset, highlight teks asli, did-you-mean, autocomplete term.
- `maktab-server`: API Axum, sesi + CSRF + Argon2id + RBAC, Google OIDC, import 11 format
  dengan wizard/rollback, editor halaman dengan revisi & diff, antrean pekerjaan PostgreSQL
  dengan DLQ, transactional outbox, reindex berversi tanpa downtime, pemeriksaan integritas,
  audit log, analitik, cache, rate limit, graceful shutdown, CLI (migrate/reindex/import/create-admin).
- Frontend Next.js 16: beranda, hasil pencarian berfaset, pencarian lanjutan, panduan
  sintaks, detail buku/pengarang/kategori/koleksi, pembaca lengkap, split view, ruang
  pengguna, panel admin 16 menu, SEO (metadata, JSON-LD, sitemap, robots).
- Docker Compose (profil small/high), Caddy, skrip backup/restore/deploy/update.
- Tes: Rust (unit + integrasi), smoke API, Playwright (e2e, responsif 9 lebar, axe WCAG 2.2 AA).
- Dataset contoh sintetis & generator dataset benchmark 100 ribu halaman.

### Diperbaiki selama pengujian
Lihat tabel "Temuan & perbaikan" di `docs/TESTING.md` dan optimasi di `BENCHMARK_RESULTS.md`.
