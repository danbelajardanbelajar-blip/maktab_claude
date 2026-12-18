# Status Proyek MAKTAB

Terakhir diperbarui: 16 Desember 2026. Versi 0.1.0 (belum di-deploy ke produksi).

## Ringkasan

Aplikasi berjalan nyata secara lokal: backend Rust (API + worker + mesin pencarian
Tantivy), PostgreSQL 18, frontend Next.js 16. Seluruh fitur inti terhubung ke backend,
database, dan mesin pencarian yang sebenarnya (tanpa API palsu/mock). Data yang ada
hanyalah dataset **sintetis** untuk pengembangan & uji.

## Koleksi utama: Maktabah Syamilah (17 Desember 2026)

`D:\db\maktabah.db` (30.725 kitab, 13,7 juta halaman) dipakai langsung sebagai sumber,
**baca-saja, tanpa impor** (`SHAMELA_DB`). Indeks pencarian ramping sudah lengkap
(13.696.433 halaman, 8,7 GB). Detail di `docs/SHAMELA_SOURCE.md`; angka di
`BENCHMARK_RESULTS.md`; keterbatasan di `KNOWN_ISSUES.md`. Jalankan dengan
`start-maktab.bat` (http://127.0.0.1:3180).

Playwright & `smoke_api.py` disusun untuk data contoh PostgreSQL. Mode PostgreSQL tetap
lolos 29/29 smoke. Uji end-to-end otomatis khusus koleksi Syamilah belum dibuat; yang
dilakukan baru uji manual di browser dan skrip API.

## Definition of Done — status

| Kriteria | Status | Bukti |
|---|---|---|
| Aplikasi dapat dijalankan nyata | ✅ | backend :8080 + frontend dev :3001; build produksi frontend sukses |
| Backend berfungsi | ✅ | 76 tes Rust; smoke 29/29 |
| Frontend berfungsi | ✅ | Playwright 26/26 |
| Database terhubung | ✅ | migrasi otomatis, PostgreSQL 18.4 |
| Search engine terhubung | ✅ | Tantivy embedded, indexing via outbox |
| Buku dapat diimpor | ✅ | CLI (JSONL/TXT/CSV/HTML) + wizard UI (DOCX) |
| Buku dapat dibaca | ✅ | pembaca + Playwright |
| Isi buku dapat dicari, Arab, tanpa harakat, frasa persis, Boolean | ✅ | smoke API + tes integrasi |
| Filter | ✅ | faset + Playwright |
| Highlight akurat | ✅ | tes highlight teks asli berharakat |
| Referensi buku benar | ✅ | kutipan dari metadata edisi; edisi berbeda tidak tercampur (tes) |
| Navigasi jilid & halaman | ✅ | pembaca (label berulang ditangani) |
| Panel administrator | ✅ | dashboard, editor + revisi (Playwright), import wizard (browser) |
| Autentikasi | ✅ email/sandi · 🟡 Google (belum diuji ujung-ke-ujung) · ⏳ Passkey |
| Bookmark & catatan | ✅ | API & UI |
| Responsive design teruji | ✅ | 9 lebar layar (Playwright) |
| Production build berhasil | ✅ | `next build`, `cargo build --release` |
| Automated tests dijalankan | ✅ | lihat docs/TESTING.md |
| Benchmark dilakukan | ✅ | BENCHMARK_RESULTS.md (sebagian target belum tercapai) |
| Docker Compose dapat dijalankan | ⛔ Blocked | Docker tidak tersedia di mesin dev; berkas lengkap, belum diuji |
| Backup & restore diuji | ✅ | docs/BACKUP_RESTORE.md (restore → reindex → 29/29) |
| Dokumentasi tersedia | ✅ | README, docs/*, file status |

## Yang belum memenuhi target / belum selesai

Lihat `KNOWN_ISSUES.md`. Pokoknya: HTTP P95 pencarian sederhana kasus terburuk ±125 ms
(target 100), P95 di bawah beban bersamaan tinggi, INP mobile, uji Docker, Google
Sign-In, passkey, evaluasi relevansi berlabel, morfologi Arab berbasis kamus.

## Cara melanjutkan sesi

1. Baca `CLAUDE.md`, `TASKS.md`, `KNOWN_ISSUES.md`.
2. Jalankan PostgreSQL dev: `.devtools/pgsql/bin/pg_ctl -D .devtools/pgdata -l .devtools/pg.log start`.
3. Backend: `cd backend && ./target/debug/maktab-server.exe serve` (env di `backend/.env`).
4. Frontend: `cd frontend && npm run dev`.
5. Uji: `python scripts/smoke_api.py`, `cd frontend && npx playwright test`.

## Berkas penting yang dibuat

`backend/` (3 crate), `frontend/` (±45 rute/komponen), `deploy/`, `scripts/`, `bench/`,
`samples/`, `docs/` (17 dokumen), `README.md`, `CLAUDE.md`, `CHANGELOG.md`,
`IMPLEMENTATION_PLAN.md`, `TASKS.md`, `DECISIONS.md`, `KNOWN_ISSUES.md`,
`BENCHMARK_RESULTS.md`, `.env.example`.
