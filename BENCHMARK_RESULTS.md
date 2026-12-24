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

**Penyebab perlambatan sudah terkonfirmasi** dari Windows Event Log (Kernel-Power 42/107/506):
laptop tidur dari 17 Des 00.00 sampai 04.24 (15.858 detik). Waktu kerja efektifnya
21.198 − 15.858 = **5.340 detik (±1 jam 29 menit), atau ±2.565 halaman/detik**.
Setelah itu laptop di-restart pukul 06.41, sehingga layanan mati. Pengindeksan sendiri
sudah selesai dan ter-commit sebelum restart.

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

### Pembaruan 18 Desember 2026: kamus kata terbalik dan uji beban

**Kamus kata terbalik** (`data/shamela/rev_terms.fst`), dipakai untuk pencarian akhiran:
- Isi 6.811.491 term unik, file 48 MB.
- Dibangun sekali dalam 85 detik (memori puncak proses ±1,06 GB).
- Saat server menyala, cukup dimuat dari disk (50 ms).

`*لاتين` (23.036 hasil):

| Kondisi | Waktu mesin |
|---|---:|
| Sebelumnya (regex atas kamus term 352 MB) | 2.488 ms |
| Kini, cache dingin | 252 ms |
| Kini, cache hangat | ±60 ms |

**Uji beban** `node bench/loadtest.mjs --scenario mixed --nocache --duration 30`:
- Campuran: autocomplete, kata, frasa, Boolean/NEAR/awalan, dan metadata.
- Rate limit dimatikan hanya selama uji.
- Backend release di laptop yang sama, dengan frontend dan PostgreSQL menyala.

| Konkurensi | Permintaan | RPS | Error | HTTP p50 | HTTP p95 | HTTP p99 |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 583 | 19 | 0% | 30 ms | 194 ms | 530 ms |
| 8 | 3.990 | 132 | 0% | 15 ms | 219 ms | 463 ms |
| 16 | 5.091 | 160 | 0% | 45 ms | 320 ms | 561 ms |
| 32 | 4.887 | 161 | 0% | 145 ms | 568 ms | 873 ms |

Throughput jenuh di ±160 permintaan/detik (CPU laptop 4 inti/8 thread). Tidak ada
permintaan yang ditolak.

**Uji otomatis:**
- `scripts/smoke_shamela.py`: 12/12 lolos, termasuk bukti bahwa ukuran dan waktu
  modifikasi `maktabah.db` tidak berubah.
- Playwright `E2E_SOURCE=shamela`: 8/8 lolos (axe WCAG 2.2 AA dan luapan pada 320 px).
- Tes Rust lolos, termasuk tes baru untuk kamus terbalik.

## Evaluasi relevansi (known-item search), 18 Desember 2026

Skrip: `python scripts/eval_relevance.py http://127.0.0.1:8180 D:/db/maktabah.db 150`.
Seed tetap 20261218; 525 query per putaran; sampel halaman dan kitab acak dari
`maktabah.db`.

**Metode.** Query dibentuk dari dokumen yang diketahui; dokumen itu harus muncul di
posisi atas. Metode ini mengukur kemampuan menemukan teks yang diingat sebagian. Ia
**bukan** penilaian relevansi topikal, yang tetap memerlukan set query yang dinilai
manusia.

Teks Syamilah banyak berulang antar-kitab (hadis, kutipan), sehingga halaman asal
sering bukan satu-satunya jawaban benar. Karena itu diukur juga apakah hasil teratas
memuat keempat kata persis berurutan.

| Set uji | n | Recall@1 | Recall@10 | MRR@10 |
|---|---:|---:|---:|---:|
| A. 4 kata berurutan → halaman asal | 150 | 0.393 → **0.460** | 0.653 → **0.733** | 0.477 → **0.547** |
| B. 2 kata berurutan → halaman asal | 150 | 0.093 → **0.133** | 0.240 → **0.333** | 0.130 → **0.193** |
| C. 4 kata, ejaan alif/ta divariasikan (penyatuan huruf aktif) | 150 | 0.213 → **0.313** | 0.433 → **0.553** | 0.282 → **0.386** |
| D. Judul kitab → kitab itu (hasil isi saja) | 75 | 0.627 → **0.600** | 0.707 → **0.693** | 0.657 → **0.637** |
| D'. Judul kitab → kitab itu (hasil isi + kotak judul) | 75 | 0.627 → **0.867** | 0.707 → **0.920** | 0.657 → **0.886** |

Hasil teratas memuat keempat kata persis berurutan: 0.753 → **0.893**.

Perbaikan yang diukur (sebelum → sesudah):
1. **Penyatuan huruf/klitik kini berperingkat BM25.** Sebelumnya pola regex berskor
   konstan, sehingga semua hasil dianggap sama relevan (set C). Kini pola berhingga
   diperluas menjadi term nyata (maksimal 256) yang digabung sebagai `TermQuery`.
2. **Bonus urutan persis** (frasa slop 0, bobot 2,0) di samping kedekatan (slop 4, 1,5).
   Ambang "kata paling jarang" dinaikkan dari 50 ribu ke 200 ribu dokumen.
3. **Kotak "Judul kitab yang cocok"** di atas hasil (katalog di memori). Bobot judul
   pada hasil isi tidak dinaikkan, agar peringkat teks tidak terganggu.

Median waktu mesin pada set evaluasi: 38 → 66 ms
(tambahan klausa peringkat).

Ulang ukur setelah perubahan, 10 kali per query, p50 mesin:
- الصلاة: ±129–190 ms.
- قال رسول الله: ±550–690 ms. Ketiga kata terlalu umum sehingga bonus kedekatan tidak
  diterapkan; selisih dari 506 ms sebelumnya adalah variasi beban mesin.
- بيع العينة: 12 ms.
- NEAR: 21 ms.

**Batas evaluasi.**
- Set B (2 kata) inheren ambigu.
- Kegagalan set A sebagian besar adalah teks duplikat: halaman lain memuat urutan yang
  sama.
- Evaluasi topikal dengan penilai manusia belum dilakukan.

## Web Vitals koleksi Syamilah, 18 Desember 2026

Skrip: `cd frontend && node ../bench/web-vitals.mjs`.
- Chromium (Playwright), build produksi, backend release.
- Median 3 kali per halaman.
- Profil mobile: 390 px, RTT 150 ms, unduh 1,6 Mbps, CPU 4×.
- INP diperkirakan dari Event Timing untuk interaksi nyata: ketik di kotak pencarian,
  buka/tutup menu, ganti tema.

| Profil | Halaman | FCP | LCP | CLS | INP~ |
|---|---|---:|---:|---:|---:|
| desktop | / | 188 ms | 188 ms | 0,000 | 32 ms |
| desktop | /search (بيع العينة) | 152 ms | 428 ms | 0,005 | 48 ms |
| desktop | /books | 128 ms | 300 ms | 0,045 | 48 ms |
| desktop | /books/4552 | 140 ms | 140 ms | 0,001 | 32 ms |
| mobile-4G | / | 1.456 ms | 1.456 ms | **0,001** (sebelumnya 0,166) | 112 ms |
| mobile-4G | /search | 1.848 ms | 2.096 ms | 0,042 | 184 ms |
| mobile-4G | /books | 1.336 ms | 1.336 ms | 0,001 | 144 ms |
| mobile-4G | /books/4552 | 1.208 ms | 1.208 ms | 0,014 | 96 ms |

**CLS beranda mobile 0,166 → 0,001.** Penyebabnya terlacak lewat sumber layout-shift:
pertukaran font Inter (`display: swap`) mengubah lebar judul besar, sehingga kotak
pencarian dan seluruh isi di bawahnya terdorong. Perbaikan: Inter memakai
`display: optional`.

Semua INP mobile kini di bawah target 200 ms. Pengukuran 16 Des (±300 ms) memakai data
contoh dan skenario interaksi yang berbeda, sehingga perbandingannya tidak setara
persis.

## Pembaca modern, 19 Desember 2026

`cd frontend && node ../bench/web-vitals.mjs`. Pengukuran ini memakai:
- halaman pembaca yang ditambahkan;
- interaksi khusus pembaca: popover catatan kaki, daftar isi (`t`), pindah halaman.

Job pembangunan indeks diperluas **dijeda** selama pengukuran, tetapi penggabungan
segmen indeks di latar mungkin masih berjalan.

| Profil | Halaman | FCP | LCP | CLS | INP~ |
|---|---|---:|---:|---:|---:|
| desktop | pembaca (`/books/4552/…/page/18`) | 188 ms | 392 ms | 0,000 | 80 ms |
| mobile-4G | pembaca | 1.284 ms | 1.376 ms | 0,046 | **168 ms** |
| mobile-4G | beranda | 1.876 ms | 1.876 ms | 0,002 | 200 ms |
| mobile-4G | pencarian | 920 ms | 2.304 ms | 0,043 | 240 ms |

Pembaca memenuhi target INP (< 200 ms) dan CLS (< 0,1) di mobile.

Beranda dan pencarian mobile kali ini 200–240 ms, padahal pada pengukuran 18 Des 112 dan
184 ms. Kode kedua halaman itu tidak diubah di antara kedua pengukuran, sehingga
selisihnya diduga dari beban CPU latar (indeks yang sedang dibangun). Perlu diukur ulang
setelah pembangunan indeks selesai.

## Faset per rangkaian edisi + CSP nonce, 19 Desember 2026

Ini pencarian tanpa cache di koleksi Syamilah. Kolom "faset" adalah selisih waktu respons
dengan dan tanpa faset. Pengukuran "sebelum" diambil saat job indeks berjalan;
pengukuran "sesudah" saat job dijeda dan cache sudah hangat. Kondisinya tidak setara
persis, jadi angka faset adalah perkiraan.

| Kueri | Sebelum: total / faset | Sesudah: total / faset |
|---|---:|---:|
| الله | ±1.850 / ±1.300 ms | 443 / ±150 ms |
| قال | ±1.400 / ±1.000 ms | 376 / ±130 ms |
| قال رسول الله | ±2.670 / ±1.700 ms | 736 / ±220 ms |

Web Vitals setelah CSP nonce, dengan job indeks dijeda:

| Halaman | Desktop | Mobile-4G |
|---|---|---|
| pembaca | LCP 356 ms, INP 56 ms | LCP 1.604 ms, INP 192 ms |
| pencarian | LCP 504 ms, INP 64 ms | LCP 2.728 ms, **INP 256 ms** |

- INP pencarian di HP melewati target 200 ms (lihat KNOWN_ISSUES).
- Satu pengukuran sebelumnya timeout pada pembaca mobile dan mencatat LCP pencarian
  4,2 detik. Keduanya tidak terulang pada pengukuran ulang.

## Indeks diperluas aktif, 23 Desember 2026

Indeks `lean-ext`, 13.696.433 halaman, 28 GB, laptop pengembangan tanpa job latar.
`python bench/modes.py`: tanpa cache, dengan faset, 10 kali per baris, cache disk hangat (ms).

```
query             mode            hasil  mesin p50  total p50   maks
kata umum         exact          906092         95        132    196
kata umum         normalized    1223971         75         98    155
kata umum         stem          1710443         82        107    115
kata umum         root          1951344         89        163    181
kata sangat umum  exact         5618039        254        288    385
kata sangat umum  normalized    7951927        370        408    489
kata sangat umum  stem          8357381        345        386    442
kata sangat umum  root          7778055        310        400    434
kata berharakat   exact           15657         26         70    103
kata berharakat   normalized    1069515        121        159    183
kata berharakat   stem          2125261        141        170    226
kata berharakat   root          5152959        232        290    362
dua kata          exact            2639         32         71     89
dua kata          normalized       3190         35         75     99
dua kata          stem            68923         70        105    120
dua kata          root           107899         87        183    219
frasa umum        exact            8154         59        103    121
frasa umum        normalized      11069         38         69     93
frasa umum        stem            11503         37         85    117
frasa umum        root            11796         53        169    233
```

Query pertama tiap mode setelah server menyala lebih lambat; الصلاة mode harakat persis
1.023 ms.

**Kelengkapan** (`python scripts/check_modes.py`, 50 frasa tiga kata berharakat dari halaman
acak, dicari di kitab asalnya): tidak ada halaman asal yang terbukti hilang. Ditemukan di
100 hasil pertama: harakat persis 47, normal 46, stem 45, akar 46. Sisanya punya lebih dari
100 hasil sehingga tidak dapat dipastikan. Sorotan harakat persis: 3.078/3.078 sama persis.

**Web Vitals mobile-4G** (median 3 kali; rincian di
`bench/results/web-vitals-ext-20261223.txt`):

| Halaman | LCP | CLS | INP~ |
|---|---:|---:|---:|
| beranda | 1.812 ms | 0,001 | 168 ms |
| pencarian | 2.496 ms | 0,043 | **240 ms** |
| daftar kitab | 1.596 ms | 0,001 | 184 ms |
| kitab | 1.424 ms | 0,014 | 104 ms |
| pembaca | 1.472 ms | 0,046 | 184 ms |

INP pencarian tetap di atas target 200 ms walau tidak ada job indeks, jadi beban latar
bukan penyebabnya.

## Indeks produksi dibangun ulang, 25 Desember 2026

Server `shamela.my.id`, indeks ramping, job `shamela_rebuild`: 17.414.590 halaman dalam
8.063 detik (2.160 halaman/detik), ukuran 11,28 GB. Situs tetap melayani selama proses.

| Query (API publik) | Total sebelum | Total sesudah |
|---|---|---|
| من حسن إسلام المرء تركه ما لا يعنيه | 8.829 | 2.942 |
| kamu | 13.821 | 4.367 |
| الله | 35.083.433 | 11.690.714 |

Waktu mesin untuk الله: 1.743 ms sebelum, 566 dan 462 ms sesudah (masing-masing satu kali
ukur, jadi hanya gambaran kasar). Tiga halaman pertama query hadis memuat 60 kartu, semuanya
unik. Setelah backend dimulai ulang, jumlah dokumen dan semua total tidak berubah.
