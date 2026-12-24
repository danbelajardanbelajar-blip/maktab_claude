# Masalah & Keterbatasan yang Diketahui

Dilaporkan secara transparan sesuai prinsip proyek.

## Belum memenuhi target / belum teruji

1. **Latensi pencarian sederhana tanpa cache** pada dataset benchmark 100 ribu halaman
   sedikit di atas target P95 100 ms pada laptop pengembangan (lihat `BENCHMARK_RESULTS.md`).
   Dataset sintetis Zipf membuat kata umum cocok dengan ±90–100% halaman (kasus terburuk);
   teks nyata umumnya jauh lebih selektif. Perlu diukur ulang di VPS target.
2. **Beban bersamaan tinggi** (c ≥ 16 pada 4 inti): P95 HTTP melebihi target; pada c=32
   sebagian kecil permintaan ditolak 503 (backpressure semaphore, perilaku yang disengaja).
3. (Diperbarui 18 Des) INP mobile (CPU 4×) koleksi Syamilah: 96–184 ms, semuanya di
   bawah target 200 ms (lihat BENCHMARK_RESULTS.md, Web Vitals).
4. **Docker Compose, Dockerfile, Caddy belum dijalankan** — Docker tidak tersedia di mesin
   pengembangan. Wajib diuji di staging sebelum produksi.
5. **Google Sign-In** belum diuji ujung-ke-ujung (butuh kredensial OAuth). Passkey sudah
   diuji ujung-ke-ujung dengan authenticator virtual Chrome.
6. **Import PDF** membutuhkan `pdftotext` (ada di image Docker, tidak di mesin dev).
   Import SQLite sudah diuji dengan berkas nyata (tes Rust + Playwright lewat UI admin).
7. Evaluasi relevansi otomatis (known-item) sudah dilakukan untuk koleksi Syamilah
   (lihat BENCHMARK_RESULTS.md). Evaluasi topikal dengan penilai manusia (NDCG) belum.
8. (Selesai 19 Des) Highlight & catatan dari teks terpilih dan alur import SQLite lewat UI
   kini punya tes Playwright.
9. **INP halaman pencarian di HP 240 ms** (target < 200 ms), diukur 23 Des setelah
   pembangunan indeks selesai. Dugaan bahwa penyebabnya beban indeks di latar dengan
   demikian gugur; perlu diprofilkan.

## Koleksi Syamilah (`SHAMELA_DB`)

- **Indeks di server produksi memuat 3–4 salinan per halaman** (52.271.769 dokumen, diperiksa
  25 Des 2026). Versi perbaikan sudah dipasang 25 Des: kartu ganda disaring dan indeks tidak
  bertambah lagi setelah restart (diuji di server), tetapi jumlah hasil, angka faset, dan ukuran indeks tetap membengkak sampai
  indeks dibangun ulang (pekerjaan `shamela_rebuild`). Log start menampilkan peringatan selama
  salinan masih ada.

- Mode **stem dan akar kata hanya mencari di isi halaman**, karena indeks tidak punya field
  stem dan akar untuk catatan kaki. Sejak 23 Des, cakupan tanpa isi halaman ditolak API
  dengan pesan jelas dan pilihannya dinonaktifkan di Pencarian lanjutan (sebelumnya
  diabaikan tanpa pesan). Dukungan penuh butuh field `foot_stem`/`foot_root` dan indeks
  yang dibangun ulang.
- Mode **harakat persis, stem, dan akar kata** membutuhkan indeks profil diperluas
  (`lean-ext`, 28 GB; indeks ramping 8,7 GB). Dengan indeks ramping, mode-mode itu ditolak
  dengan pesan jelas dan disembunyikan di UI.
- Kata yang sangat umum (mis. قال, الله) cocok dengan ratusan ribu sampai jutaan halaman.
  Pencarian tanpa cache untuk kata-kata ini butuh ratusan ms hingga beberapa detik,
  karena jumlah hasil dan faset dihitung persis atas semua kecocokan. Lihat
  BENCHMARK_RESULTS.md.
- Akhiran dan infiks memakai kamus kata terbalik. Pola yang terlalu umum (lebih dari
  50 ribu bentuk kata) ditolak dengan pesan jelas.
  - Tanpa kamus itu (misalnya saat kamus sedang dibangun), keduanya memindai kamus term
    dan dibatasi 2 query berat bersamaan.
- Kamus kata terbalik dibangun ulang (±85 detik, memori ±1 GB) setiap kali isi indeks
  berubah.
- Jumlah jilid per kitab dihitung sekali di latar (membaca seluruh tabel `pages`,
  ±20 menit) lalu disimpan di `DATA_DIR/shamela/volume_counts.json`. Sebelum selesai,
  statistik "Jilid" tidak ditampilkan.
- Penanda tautan Syamilah `¬` disembunyikan di tampilan. Teks asli dan offset seleksi
  tidak berubah.
- 14.590 kitab merujuk pengarang yang tidak ada di tabel `authors`; ditampilkan tanpa
  pengarang.
- Server dimatikan paksa (mis. `stop-maktab.bat`): pengindeksan berlanjut dari commit
  terakhir, sehingga kerja maksimal ±5 menit diulang. Laptop yang tidur juga menghentikan
  pengindeksan; pada 16–17 Des laptop tidur 4 jam 24 menit.
- Tabel `book_pdf`, `book_shorts`, `external_links`, dan `user_comments` belum
  dimanfaatkan. Perawi, Al-Qur'an, dan matan–syarah sudah.
- Pemetaan matan–syarah di sumber memuat beberapa kitab syarah yang tidak ada di
  katalog; tautannya dilewati.
- Kategori Syamilah datar. Data sumber hanya memiliki 1 kategori tingkat 1 ("Piss-Ktb")
  yang induknya tidak dapat ditentukan, sehingga tidak ada hierarki yang bisa
  dibangun. 61 kategori tanpa kitab disembunyikan dari daftar.

- `maktabah.db-wal` berisi data yang belum digabung ke berkas utama. Ketiga berkas
  harus selalu disalin bersama; `SHAMELA_IMMUTABLE=true` mengabaikan WAL (kategori
  terbaca 78, bukan 139).
- Konfigurasi Docker untuk koleksi Syamilah (`deploy/docker-compose.shamela.yml`) sudah
  divalidasi sintaksnya, tetapi belum dijalankan (Docker tidak tersedia di mesin
  pengembangan).

- Pemanasan indeks saat start membaca ±0,66 GB (kamus term, fast field, fieldnorm) dan
  menjalankan 6 query umum. Efeknya pada query pertama setelah komputer dinyalakan
  ulang (cache disk benar-benar kosong) belum diukur.

## Keterbatasan desain saat ini

- Mode akar kata eksperimental (tanpa kamus morfologi).
- CSP skrip memakai nonce per permintaan (`src/proxy.ts`), tanpa `'unsafe-inline'`. Ada
  dua konsekuensi:
  - Setiap rute kini prerender parsial (lubang dinamis `RequestTime` di layout akar),
    sehingga tidak ada lagi halaman HTML statis penuh.
  - Hash dua skrip inline cangkang statis (tema dan penanda waktu React) ditulis di
    kode. Bila React mengubah isi skripnya, tes CSP dan `bench/csp-check.mjs` akan gagal.
  `'unsafe-inline'` untuk **gaya** masih ada (atribut `style` React).
- Antarmuka hanya bahasa Indonesia; pengaturan bahasa UI belum ada.
- Passkey hanya aktif bila `PUBLIC_BASE_URL` berupa nama host (mis. `localhost`), karena
  WebAuthn menolak alamat IP. Status tantangan disimpan di memori proses (perlu
  penyimpanan bersama bila backend multi-instance).
- Konten halaman yang dialirkan (streaming) sempat ada dua kali di DOM selama satu frame:
  React 19 menunda pemasangannya (`$RB`). Ini perilaku bawaan, bukan bug. Tes Playwright
  menunggu sampai pemasangan selesai (`open()` di `e2e/shamela.spec.ts`). Di tab yang
  tidak terlihat, salinan tersembunyi itu bertahan sampai tab terlihat.
- Rate limit & cache in-process → perlu Valkey bila backend multi-instance.
- (Selesai 18 Des) ESLint terpasang: `npm run lint` = `tsc --noEmit && eslint .`,
  0 error/peringatan.
- `next start` memperingatkan konfigurasi `output: standalone`; produksi memakai
  `node .next/standalone/server.js` (Dockerfile frontend sudah demikian).
- OCR tidak termasuk (hanya dirancang sebagai pipeline terpisah).
- Regresi visual (`e2e/visual.spec.ts`) memakai snapshot Windows (`*-win32.png`) dan data
  Syamilah. Di OS lain snapshot harus dibuat ulang (`--update-snapshots`).
