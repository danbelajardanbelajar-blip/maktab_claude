# Hasil Benchmark

Semua angka di bawah **diukur** (bukan perkiraan). Log mentah: `bench/results/`.

## Lingkungan

| Item | Nilai |
|---|---|
| Mesin | Laptop Windows 11 Pro, Intel Core i7-10610U (4 inti / 8 thread, 1,8 GHz basis), 16 GB RAM, SSD |
| Server | `maktab-server` **release** (Rust 1.100, LTO thin), `SEARCH_CONCURRENCY=8`, rate limit dimatikan untuk uji |
| Database | PostgreSQL 18.4 lokal (konfigurasi bawaan) |
| Klien | `bench/loadtest.mjs` (Node 24) **di mesin yang sama** — klien bersaing CPU dengan server |
| Jaringan | loopback (waktu jaringan ≈ 0; HTTP − `total_ms` server ≈ overhead klien/serialisasi) |

> Mesin ini lebih lemah daripada lingkungan benchmark yang "memadai" di spesifikasi
> (CPU laptop 15 W, klien & DB di host yang sama). Hasil di VPS 8–16 vCPU diharapkan
> lebih baik, tetapi **belum diukur**.

## Dataset

| Item | Nilai |
|---|---|
| Halaman | 100.000 (50 buku × 2.000 halaman, 1 segmen/halaman) |
| Isi | Arab sintetis, kosakata ±190 kata fikih berdistribusi Zipf, 220–320 kata/halaman (±27 juta kata, 176 juta karakter) |
| Import + indexing (CLI, release) | **447 detik** (±224 halaman/detik, termasuk insert PostgreSQL) |
| Ukuran database | 127 MB |
| Ukuran indeks | 274 MB (400 segmen) → **231 MB (1 segmen)** setelah `optimize` (14 detik) |

Catatan: karena kosakata kecil, kata umum cocok dengan 90–100% halaman — **kasus
terburuk** untuk skor & faset. Teks nyata lebih selektif.

## Hasil akhir (16-12-2026 16:49, indeks teroptimasi)

Latensi dalam ms. "Mesin" = `took.engine_ms` (Tantivy: query + skor + faset), hanya
respons non-cache. "HTTP" = end-to-end dari klien.

### Satu pengguna (c=1)

| Skenario | Kondisi | HTTP P50 | HTTP P95 | HTTP P99 | Mesin P50 | Mesin P95 | Target P95 | Status |
|---|---|---|---|---|---|---|---|---|
| Autocomplete | cold | 1,3 | 1,8 | 2,4 | – | – | 50 | ✅ |
| Autocomplete | warm | 1,3 | 1,9 | 2,5 | – | – | 50 | ✅ |
| Sederhana (1–2 kata acak, tanpa cache) | cold | 60,6 | 128,9 | 152,5 | 30,1 | 92,2 | 100 | 🟡 mesin ✅, HTTP ✗ |
| Sederhana | warm | 56,5 | 124,6 | 165,4 | 32,1 | 93,5 | 100 | 🟡 mesin ✅, HTTP ✗ |
| Frasa | cold | 2,7 | 5,0 | 6,6 | 6,7 | 14,6 | 200 | ✅ |
| Frasa | warm | 2,9 | 5,1 | 6,4 | – | – | 200 | ✅ (sebagian cache) |
| Kompleks (Boolean+NOT, NEAR/5, awalan, penyatuan huruf) | cold | 51,8 | 154,6 | 320,6 | 27,8 | 143,4 | 500 | ✅ |
| Kompleks | warm | 47,7 | 160,1 | 225,4 | 26,3 | 147,1 | 500 | ✅ |
| Metadata API | warm | 3,8 | 6,2 | 7,0 | – | – | 100 | ✅ |

"Cold" = proses server baru (cache aplikasi kosong); page cache OS dapat sudah hangat
karena indeks baru saja ditulis — cold-disk sejati (setelah reboot) belum diukur.

### Beban bersamaan (campuran: autocomplete, sederhana, frasa, kompleks, metadata)

| Pengguna bersamaan | Throughput (req/dtk) | HTTP P50 | HTTP P95 | HTTP P99 | Error |
|---|---|---|---|---|---|
| 4 | 113 | 5,7 | 147,1 | 222,8 | 0% |
| 8 | 154 | 8,9 | 225,1 | 366,0 | 0% |
| 16 | 180 | 16,2 | 365,6 | 498,9 | 0% |
| 32 | 193 | 19,2 | 656,3 | 785,9 | 0,72% (503 backpressure) |

Sumber daya server selama seluruh run: **RAM puncak ±1,0 GB** (working set, termasuk
indeks mmap yang terpetakan), **CPU rata-rata 21%** dari 8 logical CPU (fase c=1
mendominasi durasi; pada c≥8 CPU mendekati jenuh karena klien di mesin yang sama).

### Frontend (build produksi, `next start`, Playwright, median 3 run)

| Profil | Halaman | FCP | LCP | CLS | INP* |
|---|---|---|---|---|---|
| Desktop 1440 px | Beranda | 356 | 356 | 0,000 | 32 |
| Desktop | Hasil pencarian | 204 | 620 | 0,002 | 32 |
| Desktop | Daftar buku | 252 | 252 | 0,000 | 24 |
| Desktop | Pembaca | 248 | 564 | 0,007 | 32 |
| Mobile 390 px, 4G (150 ms RTT), CPU ×4 lebih lambat | Beranda | 1.412 | 1.272 | 0,000 | 304 |
| Mobile | Hasil pencarian | 688 | 688 | 0,000 | 312 |
| Mobile | Daftar buku | 1.044 | 1.044 | 0,001 | 24 |
| Mobile | Pembaca | 812 | 812 | 0,001 | 16 |

Target: FCP ≤ 1.500 ✅, LCP ≤ 2.500 ✅, CLS ≤ 0,1 ✅, INP ≤ 200: desktop ✅, mobile
beranda/hasil ✗ (±300 ms). *INP diukur sebagai durasi event terpanjang dari klik + Tab
segera setelah halaman dimuat (saat hidrasi), bukan INP lapangan 75-persentil.

## Riwayat optimasi (profiling → perbaikan → uji ulang)

| Langkah | Sebelum | Sesudah |
|---|---|---|
| Rate limit menolak uji beban | 67–100% error (429) | 0% (opsi `RATE_LIMIT_ENABLED=false` khusus benchmark) |
| Profiling: faset pada 100 ribu kecocokan (`الصلاة`) | mesin 105 ms (faset ±90 ms, inti ±16 ms) | 26 ms (array padat, tanpa HashSet halaman) |
| NEAR/5 tak berurutan | 716 ms (2×(n+1) subkueri) | 163 ms (2 frasa ber-slop, semantik dibuktikan tes batas) |
| 400 segmen kecil (merge terpotong proses CLI) | biaya tetap faset ±16 ms | 1 segmen (`optimize`, CLI menunggu merge) |
| Label faset 8 query berurutan + metadata | berurutan | paralel (`try_join!`) |
| Campuran c=8 | P95 712 ms, mesin P95 1,8 dtk | P95 225 ms, mesin P95 248 ms |
| Campuran c=32 | P95 1.040 ms, error 0,89% | P95 656 ms, error 0,72% |
| Sederhana c=1 (uncached) | mesin P95 115 ms | mesin P95 92 ms |

## Kesimpulan jujur

- **Memenuhi target** di mesin ini: autocomplete, frasa, kompleks, metadata, FCP/LCP/CLS,
  INP desktop; waktu **mesin** pencarian sederhana P95 < 100 ms.
- **Belum memenuhi**: HTTP P95 pencarian sederhana (±125–129 ms vs 100 ms) pada kasus
  terburuk (kata cocok ±100% halaman) dengan klien & DB di mesin yang sama; P95 di bawah
  16–32 pengguna bersamaan pada 4 inti; INP mobile CPU ×4.
- Langkah berikutnya: uji di VPS target dengan klien terpisah dan dataset nyata;
  pertimbangkan faset bertahap (hasil dulu, faset menyusul), `SEARCH_CONCURRENCY` sesuai
  inti, dan pengurangan JS hidrasi beranda.

## Koleksi Maktabah Syamilah nyata (`SHAMELA_DB`) — 17 Desember 2026

Sumber: `D:\db\maktabah.db` (SQLite 53 GB, baca-saja). Isinya 30.725 kitab dan
13.696.433 halaman (±29 GB teks). Mesin: laptop yang sama. Backend `--release`, indeks
profil ramping.

### Pengindeksan

| Ukuran | Nilai |
|---|---|
| Halaman terindeks | 13.696.433 (100%) |
| Ukuran indeks | 8,7 GB di disk (9,23 GB menurut hitungan job, termasuk berkas sementara) |
| Laju saat diamati (20 menit pertama, 3 thread) | 2.750–2.900 halaman/detik |
| Waktu dinding total job | 21.198 detik (5 jam 53 menit), rata-rata 646 halaman/detik |

Rata-rata keseluruhan jauh di bawah laju awal. Penyebabnya belum diselidiki; mungkin
laptop tidur atau merge segmen besar di akhir proses. Layanan juga ditemukan mati setelah
job selesai. Perlu diukur ulang di server yang tidak tidur.

### Pencarian (tanpa cache, 5 kali per query, p50 dan maksimum)

| Jenis | Hasil | Mesin p50 (ms) | HTTP p50 (ms) | HTTP maks (ms) |
|---|---:|---:|---:|---:|
| Kata umum الصلاة | 1.223.971 | 129 | 147 | 998 (pertama, cache OS dingin) |
| Kata sedang الزكاة | 217.594 | 27 | 39 | 145 |
| Frasa jarang "تداخل النيات" | 7 | 6 | 11 | 147 |
| Frasa umum "إنما الأعمال بالنيات" | 11.069 | 14 | 27 | 258 |
| NEAR/5 | 4.414 | 20 | 31 | 128 |
| Boolean (AND + OR) | 30.654 | 23 | 38 | 154 |
| Dua kata | 3.190 | 10 | 23 | 116 |
| Tiga kata sangat umum قال رسول الله | 3.013.043 | 506 | 523 | 872 |
| Awalan العلم* | 1.783.371 | 129 | 143 | 401 |
| **Akhiran \*لاتين** | 23.036 | **2.488** | **2.506** | 3.612 |
| Fuzzy صلاه~ | 837.634 | 97 | 109 | 614 |
| Pelipatan alif اسلام | 57.344 | 15 | 30 | 103 |

Endpoint lain (p50): beranda 1,3 ms; detail kitab 1,5 ms; daftar isi 2,1 ms; halaman
pembaca dengan highlight 2,8 ms; autocomplete 1,4 ms; daftar kitab 9,9 ms.

Optimasi yang berlaku saat pengukuran:
- Kolom faset tanpa nilai dilewati.
- Filter akses dilewati bila seluruh indeks publik.
- Peningkat skor kedekatan dilewati bila semua kata sangat umum (df > 50 ribu).

Pada indeks parsial 3,9 juta halaman sebelum optimasi, "قال رسول الله" butuh 885 ms
waktu mesin. Pada indeks penuh 13,7 juta halaman sesudah optimasi: 506 ms.

**Belum memenuhi target:**
- Akhiran (±2,5 detik), karena indeks ramping tidak punya field kata terbalik.
- Kombinasi kata yang sangat umum (±0,5 detik).
- Permintaan pertama setelah server menyala (cache OS dingin) hingga ±1 detik.

Uji beban bersamaan belum dijalankan pada koleksi ini.
