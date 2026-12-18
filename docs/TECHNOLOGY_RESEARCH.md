# Riset Teknologi

Tanggal riset: 15 Desember 2026. Versi diverifikasi melalui `cargo search`/`cargo info`
(crates.io), `npm view` (npm registry), unduhan resmi PostgreSQL (EnterpriseDB),
serta pencarian web. Sumber web tercantum di akhir dokumen.

> Catatan kejujuran: perbandingan di bawah memakai kombinasi dokumentasi resmi,
> karakteristik arsitektur yang diketahui, dan **pengukuran nyata di proyek ini**
> (lihat `BENCHMARK_RESULTS.md`). Kami **tidak** menjalankan benchmark head-to-head
> OpenSearch/Meilisearch/Typesense di mesin ini (Docker/JVM tidak tersedia), sehingga
> angka relatif untuk kandidat yang tidak dipilih bersifat kualitatif.

## 1. Versi yang tersedia dan dipakai

| Komponen | Versi stable terbaru (cek 2026-12-15) | Dipakai |
|---|---|---|
| Rust toolchain | 1.100.1 | 1.100.1 (MSRV crate: 1.90) |
| Axum | 0.8.9 | 0.8.9 |
| Tokio | 1.54.2 | 1.54.2 |
| tower-http | 0.7.1 | 0.7.1 |
| SQLx | 0.8.6 | 0.8.6 (runtime query, tanpa makro compile-time) |
| Tantivy | 0.27.0 (0.26.1 Mei 2026) | 0.27.0 |
| PostgreSQL | 18.4 (binari Windows), seri 18 | 18.4 lokal, `postgres:18` di Docker |
| Next.js | 16.5.1 | 16.5.1 (App Router, Cache Components) |
| React | 19.3.1 | 19.3.1 |
| Tailwind CSS | 4.3.3 | 4.3.3 |
| lucide-react | 1.92.0 | 1.92.0 |
| Playwright | 1.66.0 | 1.66.0 |
| Node.js | 24.11.1 (LTS di mesin dev) | 24 |
| Caddy | 2.x | `caddy:2-alpine` |

Tidak ada komponen alpha/beta/RC yang dipakai untuk jalur produksi.

## 2. Backend: Rust + Axum vs Actix Web vs Go

| Kriteria | Rust + Axum | Rust + Actix Web | Go (net/http, chi) |
|---|---|---|---|
| Latensi/throughput | Sangat tinggi; zero-cost async (Tokio) | Sangat tinggi; setara Axum dalam praktik | Tinggi; GC menambah jitter p99 |
| Memori | Rendah, tanpa GC | Rendah | Sedang |
| Integrasi mesin pencarian | **Tantivy dapat ditanam langsung (in-process)** | Sama | Perlu Bleve (lebih lambat) atau layanan eksternal |
| Ekosistem | Tokio/Tower standar de facto | Ekosistem sendiri (actor) | Sangat matang |
| Maintainability | Tipe kuat, extractor deklaratif | Baik | Sangat sederhana |

**Keputusan: Rust + Axum.** Alasan utama: memungkinkan mesin pencarian *embedded*
(Tantivy) dengan analyzer Arab buatan sendiri yang berbagi kode dengan highlighter,
sehingga offset highlight selalu konsisten (prioritas #1 dan #2 proyek).

## 3. Mesin pencarian

| Kriteria | OpenSearch/Elasticsearch | Meilisearch | Typesense | **Tantivy (embedded)** | PostgreSQL FTS | Quickwit |
|---|---|---|---|---|---|---|
| Arsitektur | Klaster JVM | Server Rust | Server C++ | Pustaka Rust (Lucene-like) | Built-in | Rust, object storage, log-oriented |
| RAM minimum realistis | 2–4 GB heap | 1–2 GB (indeks di RAM/mmap) | Indeks di RAM | **Puluhan–ratusan MB + page cache** | Rendah | Sedang |
| Frasa & kedekatan | Ya (span/interval) | Frasa terbatas, tanpa NEAR | Terbatas | **Ya: posisi, slop, frasa ber-offset, regex-phrase** | Frasa `<->`, `<N>` | Ya |
| Boolean penuh | Ya | Terbatas | Terbatas | Ya | Ya | Ya |
| Analyzer Arab kustom | Plugin Java | Terbatas | Terbatas | **Tokenizer Rust sendiri** | Kamus C/konfigurasi | Tantivy |
| Highlight akurat pada teks asli setelah normalisasi | Bisa (offset analyzer) | Terbatas | Terbatas | **Penuh — highlighter memakai analyzer yang sama** | `ts_headline` tidak memetakan normalisasi kustom | — |
| Horizontal scaling | Native | Terbatas | Klaster | Manual (shard per indeks) / migrasi ke Quickwit | Replika baca | Native |
| Operasional pada VPS 4 GB | Berat | Ringan | Ringan | **Paling ringan (tanpa proses tambahan)** | Ringan | Sedang |
| Lisensi | Apache 2.0 / Elastic | MIT | GPL-3 | MIT | PostgreSQL | Apache 2.0 |

**Keputusan: Tantivy 0.27 ditanam dalam backend.** Rekomendasi awal (OpenSearch)
disesuaikan karena: (a) profil VPS kecil tidak menyisakan RAM untuk heap JVM 2–4 GB;
(b) kebutuhan normalisasi Arab yang dapat dikonfigurasi per opsi pengguna dan
highlight byte-akurat lebih mudah dicapai bila analyzer & highlighter berbagi kode;
(c) Tantivy mendukung `PhraseQuery` dengan offset eksplisit, `RegexPhraseQuery`,
`FuzzyTermQuery`, `RegexQuery`, kolektor kustom, dan fast fields untuk faset.

Jalur skala (lihat `ARCHITECTURE.md`): partisi indeks per koleksi/shard pada node
terpisah dengan agregasi hasil, atau migrasi ke Quickwit/OpenSearch melalui
lapisan `maktab-search` (antarmuka `SearchRequest`/`SearchResponse` sudah netral).

## 4. Frontend

| Kriteria | **Next.js 16 + React 19** | SvelteKit | Nuxt | Astro |
|---|---|---|---|---|
| SSR/streaming | Ya, PPR + Cache Components | Ya | Ya | Islands |
| Ekosistem komponen/a11y | Terbesar | Baik | Baik | Bergantung framework |
| SEO (metadata, sitemap) | Built-in | Built-in | Built-in | Unggul untuk statis |
| Kebutuhan interaktif (pembaca, admin) | Sangat baik | Sangat baik | Baik | Kurang cocok untuk admin kaya |

**Keputusan: Next.js 16.5 + React 19 + TypeScript + Tailwind 4.** shadcn/ui tidak
dipasang sebagai dependency; komponen ditulis sendiri dengan pola serupa agar
bundle minimal (aturan "hindari dependency yang tidak perlu"). Ikon: lucide-react.

## 5. Database & cache

- **PostgreSQL 18**: sumber kebenaran; `pg_trgm` untuk autocomplete judul/nama;
  antrean pekerjaan memakai `FOR UPDATE SKIP LOCKED` (tanpa broker tambahan).
- **Cache**: in-process (moka) untuk single node — tanpa lompatan jaringan dan
  tanpa layanan tambahan. Valkey **tidak dipakai** pada tahap ini; dibutuhkan bila
  backend dijalankan multi-instance (cache bersama, rate limit terdistribusi).
  Keputusan ini dicatat di `TECHNOLOGY_DECISIONS.md` (TD-05).

## 6. Deployment

Docker Compose + Caddy (HTTPS otomatis via ACME, konfigurasi pendek) dipilih
dibanding Nginx + certbot. Dockerfile multi-stage untuk backend (Rust → Debian slim
+ poppler + pg client) dan frontend (Next standalone).

## Sumber

- Tantivy rilis & changelog: https://github.com/quickwit-oss/tantivy , https://docs.rs/crate/tantivy/latest , https://quickwit.io/blog/tantivy-0.24
- Axum: https://docs.rs/crate/axum/latest , https://tokio.rs/blog/2025-01-01-announcing-axum-0-8-0
- PostgreSQL: https://www.postgresql.org/download/windows/ , https://www.postgresql.org/docs/18/release-18-1.html
- Next.js: https://nextjs.org/blog , https://nextjs.org/blog/next-16 ; dokumentasi lokal `frontend/node_modules/next/dist/docs/` (Cache Components, `instant`).
- Verifikasi versi lokal: `cargo search`, `cargo info`, `npm view` (log sesi pengembangan).
