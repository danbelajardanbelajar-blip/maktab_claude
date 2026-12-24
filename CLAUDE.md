# CLAUDE.md — panduan kerja untuk agen

Saat melanjutkan sesi: baca `PROJECT_STATUS.md`, `TASKS.md`, `IMPLEMENTATION_PLAN.md`,
`KNOWN_ISSUES.md` lebih dulu.

## Proyek

MAKTAB: perpustakaan digital teks + mesin pencarian Arab. Rust (Axum, Tantivy embedded,
SQLx/PostgreSQL 18) + Next.js 16 (Cache Components) + Tailwind 4. Bahasa UI & dokumentasi:
Indonesia; identifier kode: Inggris.

## Prinsip yang tidak boleh dilanggar

1. **Teks asli tidak pernah dinormalisasi/diubah** di database. Normalisasi hanya di indeks.
2. Analyzer indeks dan highlighter **harus** memakai fungsi yang sama (`maktab_search::analyzer::analyze`).
3. Setiap perubahan teks/metadata yang memengaruhi indeks → baris `index_outbox` dalam
   transaksi yang sama + `audit(...)`.
4. Hak akses diterapkan di SQL **dan** filter indeks; kunci cache menyertakan cakupan akses.
5. Jangan mengklaim performa/tes tanpa menjalankannya; catat hasil di `BENCHMARK_RESULTS.md`.

## Perintah

```bash
# backend (PATH perlu ~/.cargo/bin)
cd backend && cargo test                      # semua tes Rust
cargo build -p maktab-server                  # debug; release: --release
./target/debug/maktab-server.exe serve        # butuh backend/.env
# PostgreSQL dev portabel: .devtools/pgsql/bin/pg_ctl -D .devtools/pgdata -l .devtools/pg.log start  (port 54329)
# frontend
cd frontend && npm run dev | npm run build | npm run lint (tsc) | npx playwright test
# uji
python scripts/smoke_api.py [base]
node bench/loadtest.mjs --base http://127.0.0.1:8090 --scenario mixed --concurrency 8 --nocache
```

Windows: `.exe` yang sedang berjalan terkunci — hentikan server sebelum `cargo build`.

## Alur setiap selesai menyunting

1. Verifikasi dulu: `cargo test`, `npm run lint`, dan `npm run build` untuk bagian yang
   berubah. Jangan push bila ada yang gagal.
2. `git add` berkas terkait, lalu
   `python scripts/catat_perubahan.py "Judul" --alasan "..." --uji "..."`. Skrip mencatat
   waktu, berkas, baris, dan bagian ke `docs/LOG_PERUBAHAN.md`. Perbarui juga `CHANGELOG.md`.
3. `git pull --ff-only`, commit, lalu push.
4. Pull dan pasang di server, lalu periksa situs online.

## Next.js 16 (penting)

Baca `frontend/node_modules/next/dist/docs/` sebelum mengubah pola data. Dengan
`cacheComponents: true`: data runtime (cookies, params, searchParams, fetch tanpa cache)
harus di dalam `<Suspense>`; hook URL (`usePathname`, `useSearchParams`) di komponen klien
juga perlu `<Suspense>`. `params`/`searchParams` adalah Promise.

## Lokasi kode

- Normalisasi Arab: `backend/crates/maktab-text/src/normalize.rs`, `root.rs`, `stem.rs`
- Parser query: `maktab-search/src/query.rs`; builder: `build.rs`; highlight: `highlight.rs`
- API: `maktab-server/src/routes/*`; import: `src/import/*`; indexer/outbox: `src/indexer.rs`; antrean: `src/jobs.rs`
- Sumber Syamilah baca-saja (`SHAMELA_DB`): `maktab-server/src/shamela/` (`mod.rs` katalog+teks,
  `index.rs` pengindeks bertahap, `api.rs` endpoint). Jangan pernah menulis ke berkas sumber.
- Migrasi: `maktab-server/migrations/`
- Frontend: `src/app/*` (rute), `src/components/reader/*`, `src/components/admin/*`
