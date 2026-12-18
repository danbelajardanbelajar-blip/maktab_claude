# Arsitektur MAKTAB

## Gambaran umum (modular monolith)

```
                 Internet (HTTPS)
                        │
                 ┌──────▼──────┐
                 │    Caddy    │  TLS otomatis, kompresi, header keamanan
                 └──┬───────┬──┘
           /api/*   │       │  selain /api
            ┌───────▼──┐  ┌─▼──────────────┐
            │ backend  │  │ frontend        │  Next.js 16 (SSR + streaming)
            │ Rust/Axum│◄─┤ BACKEND_URL     │  server component → backend
            │          │  └─────────────────┘
            │ ┌──────────────────────────┐  │
            │ │ API (routes/*)           │  │
            │ │ Auth/RBAC/CSRF/ratelimit │  │
            │ │ Cache (moka)             │  │
            │ │ Worker: jobs + outbox    │  │  ← background jobs dalam proses yg sama
            │ │ maktab-search (Tantivy)  │──┼──► data/index/v{N}   (mmap)
            │ │ maktab-text (Arab)       │  │
            │ └──────────────────────────┘  │
            └──────┬────────────────────────┘
                   │ SQLx pool                     data/files (unggahan, PDF, sampul)
            ┌──────▼──────┐
            │ PostgreSQL  │  sumber kebenaran (teks asli, metadata, pengguna, antrean)
            └─────────────┘
```

Komponen yang dipisahkan secara modul: web frontend, API, database, mesin pencarian
(crate `maktab-search`), pemrosesan teks Arab (crate `maktab-text`), cache, worker,
penyimpanan berkas (`DATA_DIR/files`), pemantauan (healthcheck + Uptime Kuma opsional),
reverse proxy. Tidak ada microservice.

## Struktur repository

```
backend/
  crates/maktab-text/     normalisasi Arab, tokenizer ber-offset, stem, akar, konversi offset
  crates/maktab-search/   skema indeks, analyzer, parser query, builder, highlighter, faset, engine
  crates/maktab-server/   API Axum, auth, import, indexer, jobs, migrasi SQL
frontend/                 Next.js (src/app, src/components, src/lib, e2e/)
deploy/                   docker-compose, Caddyfile, profil sumber daya
scripts/                  backup, restore, deploy, update, dataset contoh, smoke test
bench/                    generator & alat uji beban, hasil
samples/                  dataset contoh sintetis
docs/                     dokumentasi
```

## Alur data

### Penulisan (transactional outbox)
1. Perubahan teks/metadata (import, editor halaman, metadata buku) ditulis dalam satu
   transaksi bersama baris `index_outbox(edition_id, op)`.
2. Pemroses outbox (`jobs::run_outbox`, setiap ±1,5 dtk) mengambil edisi yang berubah,
   membangun ulang dokumen segmennya dari PostgreSQL, menghapus segmen lama
   (`delete_term(edition_id)`), menambah segmen baru, commit sekali, lalu menghapus baris
   outbox. Operasi idempoten.
3. `edition_index_state` menyimpan jumlah segmen & hash konten per edisi untuk
   pemeriksaan integritas (`index_check`) dan perbaikan otomatis.

### Reindex penuh tanpa downtime (versioned index)
`reindex_all` membangun indeks baru di `data/index/v{N+1}` sementara pencarian tetap
melayani `v{N}`. Perubahan yang terjadi selama pembangunan diterapkan ke kedua indeks.
Setelah selesai, `index_versions` diperbarui dalam transaksi dan engine ditukar secara
atomik (`ArcSwap`); direktori lama dihapus setelah pembaca lama selesai. Pekerjaan ini
dapat dijeda, dilanjutkan, dan dibatalkan.

### Pencarian
`GET /api/search` → parse query (AST, validasi kompleksitas) → builder Tantivy (mode,
penyatuan huruf, klitik, cakupan, filter, **hak akses**) → satu lintasan kolektor:
TopDocs + Count + FacetCollector → highlighter (analyzer yang sama, teks asli dari
document store) → pengayaan metadata batch dari PostgreSQL (1 query halaman + 1 query
pengarang) → cache (kunci: parameter + cakupan akses + generasi indeks).

Backpressure: semaphore `SEARCH_CONCURRENCY`; timeout `SEARCH_TIMEOUT_MS`; pencarian
dijalankan di thread blocking agar runtime async tidak tersendat.

## Integritas teks

- `pages.text` menyimpan teks **asli**; tidak ada normalisasi yang ditulis ke database.
- Indeks menyimpan representasi turunan (`exact`, `norm`, `rev`, `stem`, `root`) dengan
  offset byte ke teks asli.
- Highlight dihitung ulang dari teks asli dengan analyzer yang sama → rentang kata asli
  (harakat utuh, tidak memotong grapheme).
- Setiap perubahan teks menyimpan revisi sebelumnya (`page_revisions`) dan audit log.

## Model data (ringkas)

Lihat `DATABASE.md`. Inti: `books` → `editions` → `volumes` → `pages` (+ `footnotes`,
`text_segments` untuk matan/syarah/hasyiah) dan `chapters` (hierarki dengan `path`).
Halaman membedakan ID internal, urutan digital (`seq`), nomor cetak (`printed_no`),
label asli (`label`), jilid, dan nomor halaman PDF.

## Kontrol akses

Tingkat akses dokumen: 0 publik, 1 pengguna terdaftar, 2 terbatas, 3 belum terbit.
Tingkat ini disimpan di setiap segmen indeks dan diterapkan sebagai filter wajib pada
semua pencarian, autocomplete, faset, cuplikan, dan jumlah hasil. Cache selalu
berkunci cakupan akses sehingga hasil privat tidak bocor.

## Kesiapan AI (tahap lanjutan)

Pencarian leksikal tidak bergantung pada layanan AI apa pun. Jalur pengembangan:
tabel `segment_embeddings` (pgvector atau indeks vektor terpisah) diisi worker
terpisah dari `text_segments/pages`; hybrid search = gabungan skor BM25 Tantivy dan
skor vektor (RRF) di lapisan `maktab-search`; RAG memakai referensi halaman yang sama
sehingga setiap jawaban dapat dikutip ke edisi & halaman asli. Belum diimplementasikan.

## Jalur skalabilitas

| Skala | Langkah |
|---|---|
| ≤ ~5 juta halaman, 1 VPS | Profil `high`, NVMe, RAM cukup untuk page cache indeks |
| > 5–10 juta halaman | Partisi indeks per koleksi/rentang ID di beberapa proses/node; agregator scatter-gather; PostgreSQL partisi `pages` per edisi/hash |
| Ratusan juta segmen | Migrasi lapisan pencarian ke Quickwit/OpenSearch memakai skema yang sama; backend multi-instance + Valkey |
