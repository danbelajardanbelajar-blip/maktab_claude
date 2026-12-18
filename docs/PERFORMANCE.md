# Performa

Hasil terukur ada di `BENCHMARK_RESULTS.md` (dengan spesifikasi mesin, dataset, metode).
Dokumen ini menjelaskan cara mengukur, faktor performa, dan cara meningkatkan kapasitas.

## Cara mengukur

```bash
# 1. Dataset benchmark (100 ribu halaman sintetis)
python scripts/generate_samples.py --bench 100000 bench/data
createdb maktab_bench
bash bench/import_bench.sh                         # mencatat waktu import+index
maktab-server optimize                             # (dengan env bench) gabungkan segmen

# 2. Server release terpisah (rate limit dimatikan HANYA untuk uji beban)
DATABASE_URL=…/maktab_bench DATA_DIR=./data-bench BIND_ADDR=127.0.0.1:8090 \
  RATE_LIMIT_ENABLED=false SEARCH_CONCURRENCY=8 backend/target/release/maktab-server serve

# 3. Uji
node bench/loadtest.mjs --base http://127.0.0.1:8090 --scenario simple --concurrency 1 --duration 10 --nocache
node bench/loadtest.mjs --base http://127.0.0.1:8090 --scenario mixed  --concurrency 16 --duration 20 --nocache
k6 run -e BASE=https://staging.example.org bench/k6-search.js      # dari mesin terpisah
```

`loadtest.mjs` melaporkan latensi HTTP (P50/P95/P99), throughput, error rate, dan
**waktu mesin** dari respons API (`took.engine_ms`, hanya untuk respons non-cache).
API juga memisahkan `highlight_ms`, `enrich_ms` (metadata PostgreSQL), dan `total_ms`
(server). Waktu jaringan = HTTP − total server. Waktu render frontend diukur terpisah
dengan Playwright (FCP/LCP/CLS/INP) pada build produksi.

## Faktor utama

| Faktor | Penjelasan |
|---|---|
| Selektivitas kata | Kata yang muncul di hampir semua halaman memaksa skor & faset atas seluruh dokumen |
| Jumlah segmen Tantivy | Banyak segmen kecil = biaya tetap per segmen; jalankan *Optimasi segmen* setelah import massal (reindex penuh melakukannya otomatis) |
| Faset | Dihitung dalam lintasan yang sama; array padat per nilai |
| NEAR berurutan / regex penyatuan huruf / bagian kata `*x*` | Lebih mahal daripada kata/frasa biasa |
| Page cache OS | Indeks di-mmap: RAM bebas = indeks "panas". Sisakan RAM ≥ ukuran indeks |
| `SEARCH_CONCURRENCY` | Set ≈ jumlah inti fisik ×1–2; lebih tinggi hanya menambah antrean |
| Cache hasil (moka, 120 dtk) | Query populer dilayani < 5 ms |

## Perkiraan kapasitas (perkiraan, belum diverifikasi di VPS)

Indeks ±2,3 KB/halaman (teks Arab ±1.760 karakter/halaman, 5 representasi + teks
tersimpan, setelah merge). PostgreSQL ±1,3 KB/halaman.

| Koleksi | Indeks | DB | Rekomendasi |
|---|---|---|---|
| 100 ribu halaman | ±0,23 GB | ±0,13 GB | profil small |
| 5 juta halaman | ±12 GB | ±7 GB | profil high (≥ 32 GB RAM, NVMe) |
| 50 juta halaman | ±115 GB | ±65 GB | partisi indeks multi-node (ARCHITECTURE.md) |

## Meningkatkan kapasitas

1. Profil `high` + NVMe + RAM ≥ indeks + DB working set.
2. Jalankan *Optimasi segmen* setelah import massal.
3. PostgreSQL di host tersendiri; `DB_MAX_CONNECTIONS` sesuai.
4. Multi-instance backend (read replicas indeks via salinan direktori/rsync) di belakang
   Caddy, cache & rate limit di Valkey.
5. Partisi indeks per koleksi dengan agregasi scatter-gather; atau migrasi lapisan
   pencarian ke Quickwit/OpenSearch.
