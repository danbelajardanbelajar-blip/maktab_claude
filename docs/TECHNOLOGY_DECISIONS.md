# Keputusan Teknologi (ADR ringkas)

| ID | Keputusan | Alasan | Konsekuensi / jalan keluar |
|---|---|---|---|
| TD-01 | Backend **Rust + Axum 0.8** | Performa, memori rendah, dapat menanam Tantivy | Waktu kompilasi lebih lama |
| TD-02 | Mesin pencarian **Tantivy embedded** (bukan OpenSearch) | VPS 4 GB tidak muat heap JVM; analyzer & highlighter Arab berbagi kode → highlight akurat | Skala horizontal memerlukan sharding manual atau migrasi (abstraksi `maktab-search`) |
| TD-03 | **PostgreSQL = sumber kebenaran**, indeks dapat dibangun ulang | Integritas teks; indeks dapat hilang tanpa kehilangan data | Reindex penuh diperlukan setelah perubahan skema indeks (`SCHEMA_VERSION`) |
| TD-04 | Unit indeks = **segmen (halaman × lapisan teks)** | Referensi halaman tepat; filter matan/syarah/hasyiah; tidak mengindeks buku sebagai satu dokumen | Frasa lintas halaman memakai field jembatan opsional |
| TD-05 | Cache **in-process (moka)**, tanpa Valkey | Single node: lebih cepat dan sederhana | Multi-instance: tambah Valkey untuk cache bersama & rate-limit |
| TD-06 | Antrean pekerjaan & outbox di **PostgreSQL** (`SKIP LOCKED`) | Tanpa broker tambahan; transaksional dengan data | Throughput antrean cukup untuk beban import/reindex |
| TD-07 | Normalisasi huruf opsional lewat **ekspansi regex saat query** (bukan field per kombinasi) | Setiap kotak centang independen tanpa menggandakan indeks | Query berpenyatuan huruf sedikit lebih lambat (lihat benchmark) |
| TD-08 | Akhiran (`*kata`) memakai **field kata terbalik** | Mengubah pencarian akhiran menjadi awalan (FST) | Indeks +1 field tanpa posisi |
| TD-09 | NEAR/n diimplementasikan sebagai **gabungan frasa ber-offset** | Semantik urutan tepat (slop Tantivy semi-berurutan) | O(n) subquery; n dibatasi 20 |
| TD-10 | Mode **akar kata eksperimental** berbasis wazan tanpa kamus | Dapat diuji, tanpa dependensi data berlisensi | Akurasi terbatas pada kata berhuruf lemah; diberi label eksperimental |
| TD-11 | Frontend **Next.js 16 Cache Components**; data pengguna diambil di klien | Shell statis cepat; data dinamis dalam `<Suspense>` | Header & data pengguna muncul setelah hidrasi |
| TD-12 | Komponen UI ditulis sendiri (pola shadcn) | Bundle minimal, kontrol penuh RTL/a11y | — |
| TD-13 | Sesi cookie HttpOnly + token CSRF double-submit; **Argon2id** | Standar web modern, tanpa JWT di browser | — |
| TD-14 | ESLint **tidak dipasang** saat ini | Paket Babel di registry npm tidak konsisten saat instalasi (ETARGET); `tsc --noEmit` dipakai sebagai lint | Pasang kembali `eslint-config-next` saat registry stabil |
| TD-15 | Caddy sebagai reverse proxy | HTTPS otomatis, konfigurasi singkat | — |
| TD-16 | Import PDF via **pdftotext (poppler)** eksternal | Ekstraksi teks PDF yang matang; tidak menambah crate besar | Harus terpasang di server (sudah di Dockerfile) |
