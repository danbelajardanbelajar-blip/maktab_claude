# Roadmap

## Selesai di versi 0.1 (lihat PROJECT_STATUS.md)

Mesin pencarian Arab (Tantivy), API, import multi-format, pembaca, admin, autentikasi,
fitur pengguna, Docker Compose, backup/restore, dokumentasi.

## Berikutnya (prioritas)

1. **Performa beban tinggi**: lihat `BENCHMARK_RESULTS.md` — target P95 pada konkurensi
   tinggi belum terpenuhi di laptop pengembangan. Langkah: faset ditunda/dipisah dari
   hasil (streaming terpisah di UI), cache faset per query, `SEARCH_CONCURRENCY` ≈ jumlah
   inti, warmer indeks, uji ulang di VPS target.
2. **Evaluasi relevansi**: kumpulan query berlabel (≥100 query × penilaian 0–3) →
   Precision@10, Recall@50, MRR, NDCG@10 otomatis di CI; penyetelan bobot judul/bab/kedekatan.
3. **Morfologi Arab berbasis kamus** (AlKhalil Morpho Sys / CAMeL Tools, diproses offline)
   menggantikan field `body_root` eksperimental.
4. **Passkey (WebAuthn)**, uji end-to-end Google Sign-In di staging.
5. **CSP berbasis nonce**, `cargo audit` + `npm audit` di CI, ESLint kembali.
6. **OCR opsional** (Tesseract/Kraken dengan model Arab) sebagai pipeline terpisah; hasil
   selalu `ocr_unverified`.
7. **Visual regression** (snapshot Playwright) & uji Docker Compose di CI.
8. **Lokalisasi antarmuka** (Arab, Inggris) — saat ini antarmuka berbahasa Indonesia.

## Kesiapan AI (tahap lanjutan, opsional, tanpa ketergantungan wajib)

- Embedding segmen (model lokal multilingual) → pgvector/indeks HNSW.
- Hybrid search (BM25 + vektor, Reciprocal Rank Fusion) di `maktab-search`.
- Pencarian kemiripan teks, deteksi kutipan/teks paralel antarkitab (MinHash/shingling).
- Perbandingan redaksi antaredisi (diff selaras halaman).
- QA/RAG dengan kutipan wajib ke edisi & halaman; dapat memakai model lokal.
- Knowledge graph pengarang–kitab–syarah–hasyiah dari metadata.

Pencarian leksikal akan tetap berfungsi penuh tanpa layanan AI, GPU, atau API berbayar.

## Skala jangka panjang

Lihat jalur skala di `ARCHITECTURE.md`: partisi indeks, PostgreSQL terpisah & partisi
tabel, backend multi-instance + Valkey, migrasi lapisan pencarian ke Quickwit/OpenSearch
bila melampaui ratusan juta segmen.
