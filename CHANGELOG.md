# Changelog

## Belum dirilis

### Diperbaiki
- Indeks Syamilah tidak lagi tergandakan saat server dimulai ulang. Commit saat server
  berhenti menghapus titik lanjut pengindeksan, sehingga start berikutnya mengindeks
  seluruh koleksi lagi di atas isi lama. Titik lanjut kini dipertahankan, tidak pernah di
  bawah `rowid` terbesar di indeks, dan sisa percobaan yang gagal dibuang.
  Indeks produksi sudah dibangun ulang (52.271.769 → 17.414.590 dokumen), sehingga jumlah
  hasil kembali benar.
- Hasil pencarian tidak menampilkan halaman yang sama berulang walaupun indeks memuat
  salinan, juga antar halaman hasil.
- Skrip deploy/update menyertakan `deploy/docker-compose.local-nginx.yml` bila ada, sehingga
  port untuk nginx di server tidak hilang saat update.
- Kartu pencarian sebelumnya tidak lagi tertinggal di layar (key React kembar).
- Mode bentuk dasar dan akar kata tidak lagi diam-diam mencari di isi halaman saat hanya
  "Catatan kaki" atau "Judul bab" dipilih. API menolak dengan pesan jelas, dan pilihan itu
  dinonaktifkan di Pencarian lanjutan. Hal yang sama berlaku untuk mode harakat persis
  dengan cakupan "Judul bab" saja.

### Ditambahkan
- `scripts/check_modes.py` (kelengkapan keempat mode terhadap teks sumber) dan
  `bench/modes.py` (latensi per mode).

## 0.3.2 — 2026-12-19

### Diperbaiki
- Pencarian kata sangat umum lebih cepat. Faset kini dihitung per rangkaian dokumen
  satu edisi, bukan dengan membaca 10 kolom per dokumen. Hasilnya tetap persis (ada tes
  kesetaraan). Porsi faset untuk الله turun dari ±1,3 detik menjadi ±150 ms.
- Antrean pekerjaan:
  - Instans tanpa `SHAMELA_DB` tidak lagi mengambil job Syamilah. Sebelumnya backend
    uji yang berbagi database mengambil job indeks, gagal 5 kali, lalu menandainya
    *dead*.
  - Job yang terputus karena server mati tidak lagi menambah hitungan percobaan.
- Import SQLite:
  - Isian kosong di formulir tidak lagi ditolak sebagai nama kolom tidak valid.
  - Tabel dan kolom terdeteksi otomatis bila pemetaan tidak diisi, dengan pesan galat
    yang menyebut tabel dan kolom yang tersedia.
  - Pemetaan yang dipakai tampil di peringatan pratinjau, dan label formulir kini
    berbahasa Indonesia.

### Keamanan
- CSP skrip dengan nonce per permintaan (`src/proxy.ts`), tanpa `'unsafe-inline'`. Dua
  skrip inline cangkang statis diizinkan lewat hash.

### Tes
- Playwright:
  - highlight dan catatan dari teks terpilih;
  - CSP (nonce, tanpa pelanggaran);
  - import SQLite lewat UI admin;
  - regresi visual (13 snapshot: 6 halaman × terang/gelap, plus pembaca HP).
- Rust: 3 tes import SQLite dengan berkas nyata, 1 tes kesetaraan faset.
- `bench/csp-check.mjs`.

## 0.3.1 — 2026-12-19

### Ditambahkan (pembaca modern)
- Mode imersif: header situs disembunyikan di halaman baca, bilah alat auto-hide saat
  menggulir, garis kemajuan baca tetap di tepi atas.
- Navigasi mengambang dengan penggeser halaman (lompat ke mana saja; API `nav.first_seq`
  dan `nav.last_seq`).
- Pindah halaman instan: prefetch halaman sebelum/sesudah, Back/Forward tanpa reload
  (state riwayat).
- Gestur geser di layar sentuh (mengikuti arah baca), pintasan keyboard + dialog bantuan
  (`?`).
- Popover catatan kaki dari nomor di teks. Offset seleksi dan highlight tidak berubah.
- Panel bergaya bottom sheet di HP; daftar isi dengan penyaring dan gulir ke bab aktif;
  hasil pencarian langsung digulir ke kemunculan pertama; transisi halaman halus
  (menghormati `prefers-reduced-motion`).

### Diperbaiki
- Laju pengindeksan di panel admin. Sebelumnya total halaman (termasuk dari sesi sebelum
  server dimulai ulang) dibagi waktu sesi ini, sehingga angkanya berlebihan. Kini dihitung
  dengan jendela geser 10 menit, ditambah perkiraan waktu selesai. Panel Admin → Indeks
  menampilkan pekerjaan berjalan dan diperbarui setiap 10 detik.
- Navigasi akhir halaman pembaca meluap 11 px pada layar 320 px.

## 0.3.0 — 2026-12-18

### Ditambahkan
- **Al-Qur'an** (114 surah, 6.236 ayat) dan **perawi hadis** (8.858) dari `maktabah.db`:
  - halaman baca, daftar, dan biografi (guru & murid);
  - pencarian dengan mesin MAKTAB di memori (semua mode, sorotan pada teks asli).
- **Tautan matan ↔ syarah** di pembaca (`matn_sharh_pages`, dua arah).
- **Passkey (WebAuthn)**: daftar & hapus di tab "Keamanan", login tanpa kata sandi.
  Memakai webauthn-rs 0.6 (murni Rust). Migrasi `0004_passkeys.sql`.
- **Profil indeks diperluas** (`lean-ext`: harakat persis, stem, akar), dibangun ke
  direktori baru lalu ditukar atomik tanpa henti layanan dan dapat dilanjutkan.
  CLI `shamela-rebuild`, job `shamela_rebuild`.
- Infiks (`*kata*`) lewat kamus kata terbalik.
- Header menampilkan menu Al-Qur'an & Perawi untuk sumber Syamilah (breakpoint lg).
  Sitemap memuat surah & perawi.

### Diubah
- Peluncur: alamat situs `http://localhost:3180`, karena WebAuthn menolak alamat IP.

### Diperbaiki
- Tes Playwright yang flaky: menunggu pemasangan konten streaming React (`$RB`) selesai.
- Luapan horizontal: formulir cari Al-Qur'an pada 320 px, menu header pada 768 px.

## 0.2.4 — 2026-12-18

### Ditambahkan
- ESLint (`eslint-config-next` core-web-vitals + typescript). `npm run lint` kini
  menjalankan `tsc` lalu `eslint`, dengan 0 error dan 0 peringatan.
- Koleksi pribadi untuk kitab Syamilah, juga untuk buku PostgreSQL:
  - Tombol "Simpan ke koleksi" di halaman kitab (centang per koleksi, buat koleksi
    baru).
  - Hapus kitab dari halaman koleksi (khusus pemilik).
  - Migrasi `0003_collection_source.sql`.
- Daftar kitab bisa dicari lewat kartu kitab (penerbit, muhaqqiq, cetakan); daftar
  pengarang lewat biografi.
- `bench/web-vitals.mjs`: FCP/LCP/CLS/INP untuk desktop dan mobile 4G (CPU 4×).

### Diperbaiki
- 16 pola `setState` di dalam `useEffect` (render berantai) diganti pola yang
  dianjurkan React:
  - `useResetOnChange` untuk state yang direset saat prop berubah;
  - nilai turunan dihitung saat render;
  - `useSyncExternalStore` untuk tema dan preferensi pembaca;
  - pembaruan state hanya di callback respons.
- Editor halaman: draf autosave ditawarkan lewat banner (sebelumnya `window.confirm`
  di dalam effect); undo/redo berbasis state.
- CLS beranda di mobile 0,166 → lihat BENCHMARK_RESULTS. Font antarmuka (Inter) kini
  `display: optional`.
- Kategori tanpa kitab tidak ditampilkan di daftar kategori Syamilah.

## 0.2.3 — 2026-12-18

### Diperbaiki (diukur dengan `scripts/eval_relevance.py`)
- Penyatuan huruf/klitik kini berperingkat BM25: pola berhingga diperluas menjadi term
  nyata. Recall@10 set varian ejaan 0,433 → 0,553.
- Bonus urutan persis (frasa slop 0). Hasil teratas yang memuat urutan kata persis
  0,753 → 0,893.

### Ditambahkan
- Kotak "Judul kitab yang cocok" di atas hasil pencarian. Recall@10 pencarian judul
  0,707 → 0,920.
- Pemanasan indeks setelah start: ±0,66 GB berkas kamus/fast field dibaca dalam ±5
  detik, plus 6 query umum.
- Jumlah jilid per kitab dihitung dan di-cache di latar; statistik "Jilid" di beranda
  dan jumlah jilid di kartu kitab.
- "Pengarang tidak diketahui" untuk kitab tanpa pengarang (halaman kitab, pembaca,
  hasil pencarian).
- `scripts/eval_relevance.py` (evaluasi known-item, seed tetap).

## 0.2.2 — 2026-12-18

### Ditambahkan
- `deploy/docker-compose.shamela.yml`: sumber Syamilah dipasang read-only, indeks di
  volume data, batas memori tersendiri.
- `scripts/lib-compose.sh`: deploy/update/backup/restore otomatis memakai override
  Syamilah bila `SHAMELA_HOST_DIR` diisi.
- Backup `INCLUDE_INDEX=1` (arsip indeks Syamilah); restore memulihkannya. Manifest
  mencatat identitas berkas sumber.
- Opsi `SHAMELA_IMMUTABLE` untuk salinan sumber yang WAL-nya sudah digabung.

### Diperbaiki
- `backend/Dockerfile`: `/data` kini milik pengguna `maktab`. Sebelumnya volume baru
  dimiliki root, sehingga indeks tidak dapat ditulis di container.

## 0.2.1 — 2026-12-18

### Ditambahkan
- Kamus kata terbalik (FST) untuk pencarian akhiran pada indeks ramping: dari ±2,5 detik
  menjadi ±60–250 ms. Dibangun otomatis bila indeks lengkap, lalu disimpan ke disk.
- Batas 2 query berat bersamaan (infiks, atau akhiran tanpa kamus).
- Uji koleksi Syamilah: `scripts/smoke_shamela.py` (termasuk cek berkas sumber tidak
  berubah) dan `frontend/e2e/shamela.spec.ts` (`E2E_SOURCE=shamela`).

### Diperbaiki
- Tautan "Masuk" di header kini punya label aksesibel pada layar sempit (temuan axe).
- Penanda `¬` disembunyikan di pembaca, cuplikan, dan catatan kaki tanpa mengubah offset.
- Jilid 0 (kitab tanpa nomor jilid) tidak lagi ditampilkan sebagai "Jilid 0".

## 0.2.0 — 2026-12-16

### Ditambahkan
- Sumber koleksi eksternal `SHAMELA_DB`: basis data SQLite format Maktabah Syamilah
  dipakai langsung secara **baca-saja** (katalog di memori, teks per halaman lewat rowid).
  Lihat `docs/SHAMELA_SOURCE.md`.
- Profil indeks **ramping** di `maktab-search`: tanpa salinan teks, hanya field
  ternormalisasi; cuplikan diisi dari teks sumber (`fill_snippets`).
- Pengindeksan bertahap yang dapat dijeda, dilanjutkan, dan dibatalkan, dengan titik
  lanjut atomik di payload commit Tantivy. Tersedia sebagai pekerjaan `shamela_index`
  dan CLI `shamela-index [--reset]`.
- Panel Admin → Indeks: kemajuan pengindeksan sumber.
- Migrasi `0002_external_source.sql`: data pengguna dapat merujuk halaman sumber eksternal.
- Peluncur Windows: `start-maktab.bat`, `stop-maktab.bat`, `status-maktab.bat`.

### Diubah
- Kolom faset tanpa nilai dilewati. Peningkat skor kedekatan dilewati untuk kata yang
  sangat umum.
- UI menyembunyikan mode pencarian yang tidak didukung indeks aktif, serta menu
  pengelolaan isi bila sumber bersifat baca-saja.

## 0.1.0 — 2026-12-16

Rilis pertama (belum di-deploy ke produksi).

### Ditambahkan
- Crate `maktab-text`: normalisasi Arab bertingkat, tokenizer ber-offset, konversi offset
  (byte/code point/UTF-16/grapheme), light stemming, ekstraksi akar eksperimental.
- Crate `maktab-search`: indeks Tantivy per segmen halaman, 5 analyzer, parser query
  (Boolean, frasa, NEAR/ONEAR, wildcard, fuzzy) dengan batas kompleksitas, penyatuan huruf
  via regex, klitik, faset, highlight teks asli, did-you-mean, autocomplete term.
- `maktab-server`: API Axum, sesi + CSRF + Argon2id + RBAC, Google OIDC, import 11 format
  dengan wizard/rollback, editor halaman dengan revisi & diff, antrean pekerjaan PostgreSQL
  dengan DLQ, transactional outbox, reindex berversi tanpa downtime, pemeriksaan integritas,
  audit log, analitik, cache, rate limit, graceful shutdown, CLI (migrate/reindex/import/create-admin).
- Frontend Next.js 16: beranda, hasil pencarian berfaset, pencarian lanjutan, panduan
  sintaks, detail buku/pengarang/kategori/koleksi, pembaca lengkap, split view, ruang
  pengguna, panel admin 16 menu, SEO (metadata, JSON-LD, sitemap, robots).
- Docker Compose (profil small/high), Caddy, skrip backup/restore/deploy/update.
- Tes: Rust (unit + integrasi), smoke API, Playwright (e2e, responsif 9 lebar, axe WCAG 2.2 AA).
- Dataset contoh sintetis & generator dataset benchmark 100 ribu halaman.

### Diperbaiki selama pengujian
Lihat tabel "Temuan & perbaikan" di `docs/TESTING.md` dan optimasi di `BENCHMARK_RESULTS.md`.
