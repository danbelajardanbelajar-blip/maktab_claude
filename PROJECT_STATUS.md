# Status Proyek MAKTAB

Terakhir diperbarui: 18 Desember 2026. Belum di-deploy ke produksi. Rincian perubahan per
versi ada di `CHANGELOG.md`.

## Ringkasan

Aplikasi berjalan nyata secara lokal: backend Rust (API, worker, mesin pencarian Tantivy),
PostgreSQL 18, dan frontend Next.js 16. Semua fitur terhubung ke backend, database, dan
mesin pencarian yang sebenarnya, tanpa API palsu atau mock.

**Koleksi utama: Maktabah Syamilah.** `D:\db\maktabah.db` dipakai langsung sebagai sumber,
**baca-saja dan tanpa impor** (`SHAMELA_DB`). Isinya 30.725 kitab, 13,7 juta halaman,
114 surah (6.236 ayat), dan 8.858 perawi. Data contoh PostgreSQL tetap ada untuk mode
lama dan pengujian.

Jalankan dengan `start-maktab.bat`, lalu buka **http://localhost:3180**. Alamat harus
berupa nama host (bukan IP) supaya passkey bisa dipakai.

## Fitur utama koleksi Syamilah

- **Pencarian isi kitab.** Normal (abaikan harakat), penyatuan huruf, klitik, frasa,
  Boolean, NEAR, awalan, akhiran, infiks, dan fuzzy. Faset: kitab, pengarang, kategori,
  abad wafat. Hasil diurutkan BM25 dengan bonus kedekatan dan urutan persis. Ada kotak
  "Judul kitab yang cocok".
- **Mode harakat persis, stem, dan akar kata.** Membutuhkan indeks profil diperluas,
  yang sedang dibangun di latar (lihat di bawah).
- **Pembaca.** Catatan kaki, daftar isi, breadcrumb bab, sorotan kata yang dicari, dan
  tautan **matan ↔ syarah**.
- **Al-Qur'an.** Baca per surah dan cari ayat. Semua mode tersedia, termasuk harakat
  persis dan akar kata.
- **Perawi hadis.** Daftar, saringan tingkatan, pencarian, serta biografi dengan guru
  dan murid.
- **Fitur pengguna.** Bookmark, catatan, highlight, riwayat, dan koleksi pribadi
  ("Simpan ke koleksi"). Login dengan email/sandi atau **passkey**.
- **Katalog.** Daftar kitab dicari lewat judul atau kartu kitab (penerbit, muhaqqiq);
  daftar pengarang lewat nama atau biografi. Statistik jilid tersedia.

## Indeks pencarian

| Indeks | Status | Ukuran | Mode |
|---|---|---|---|
| Ramping (`data/shamela/index`) | **Aktif**, lengkap 13.696.433 halaman | 8,7 GB | Normal |
| Diperluas (`index-ext-…`) | **Sedang dibangun** (job `shamela_rebuild`) | perkiraan ±35 GB | Normal, harakat persis, stem, akar |

- Setelah indeks diperluas selesai, indeks itu otomatis menggantikan yang lama tanpa
  menghentikan layanan, dan indeks lama dihapus.
- Kemajuannya terlihat di Admin → Indeks pencarian dan Admin → Pekerjaan latar.
- Laptop harus tetap menyala selama pembangunan berjalan.
- Ingin tetap memakai indeks ramping saja? Batalkan job tersebut di Admin → Pekerjaan
  latar, lalu hapus folder `index-ext-…` dan berkas `data/shamela/PENDING`.

## Hasil uji terakhir (18 Desember 2026)

| Uji | Hasil |
|---|---|
| Tes Rust (`cargo test`) | 88 lolos |
| ESLint + TypeScript (`npm run lint`) | 0 error, 0 peringatan |
| `scripts/smoke_shamela.py` (termasuk bukti `maktabah.db` tidak berubah) | 12/12 |
| Playwright koleksi Syamilah (build produksi, `E2E_SOURCE=shamela`) | 15/15. Tes yang sebelumnya flaky diulang 8×: 24/24 |
| Playwright mode PostgreSQL | 27/27; tes passkey juga lolos di mode ini |
| `scripts/smoke_api.py` mode PostgreSQL | 29/29 |
| Evaluasi relevansi otomatis (`scripts/eval_relevance.py`) | Lihat BENCHMARK_RESULTS.md |
| Uji beban (32 pengguna bersamaan) | 0% error, ±160 permintaan/detik |
| Web Vitals mobile 4G | CLS ≤ 0,042; INP 96–184 ms |

## Definition of Done

| Kriteria | Status |
|---|---|
| Aplikasi berjalan nyata, build produksi berhasil | ✅ |
| Kitab dapat dicari (Arab, tanpa harakat, frasa, Boolean), dibaca, disorot akurat | ✅ |
| Mode harakat persis, stem, akar pada koleksi Syamilah | 🟡 indeks diperluas sedang dibangun |
| Filter, faset, referensi, navigasi jilid & halaman | ✅ |
| Panel administrator | ✅ (menu isi disembunyikan karena sumber baca-saja) |
| Autentikasi | ✅ email/sandi · ✅ passkey · 🟡 Google (butuh kredensial OAuth) |
| Bookmark, catatan, koleksi pribadi | ✅ |
| Responsif & aksesibel (axe WCAG 2.2 AA, 320–1920 px) | ✅ |
| Backup & restore diuji (termasuk indeks) | ✅ |
| Docker Compose | ⛔ belum dijalankan (Docker tidak tersedia di mesin ini) |
| Dokumentasi | ✅ |

## Yang belum selesai

- Indeks diperluas: tunggu selesai, lalu uji ketiga mode tambahan dan ukur ulang
  kecepatannya.
- Google Sign-In: butuh Client ID dan Secret.
- Evaluasi relevansi oleh penilai manusia.
- Uji Docker di server. Lihat juga `KNOWN_ISSUES.md`.

## Cara melanjutkan sesi

1. Baca `CLAUDE.md`, `KNOWN_ISSUES.md`, dan `docs/SHAMELA_SOURCE.md`.
2. Jalankan `start-maktab.bat` (atau `scripts/maktab-launcher.ps1 start`).
3. Uji:
   - `python scripts/smoke_shamela.py`
   - `cd frontend && E2E_SOURCE=shamela E2E_BASE_URL=http://localhost:3180 npx playwright test`
   - Mode PostgreSQL: backend dengan `SHAMELA_DB=` kosong, lalu `npx playwright test`.
