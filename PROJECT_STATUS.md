# Status Proyek MAKTAB

Terakhir diperbarui: 25 Desember 2026. Berjalan di produksi: https://shamela.my.id (indeks
ramping, 17.414.590 halaman, dibangun ulang 25 Desember 2026). Angka koleksi dan indeks di
bawah menggambarkan lingkungan lokal. Rincian perubahan per versi ada di `CHANGELOG.md`.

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
- **Mode harakat persis, stem, dan akar kata.** Aktif sejak indeks diperluas selesai
  (19 Desember 2026). Stem dan akar hanya mencakup isi utama, bukan catatan kaki.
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
| Diperluas (`data/shamela/index-ext-20261218150110`) | **Aktif**, lengkap 13.696.433 halaman | 28 GB | Normal, harakat persis, stem, akar |

Indeks ramping (8,7 GB) sudah digantikan dan dihapus otomatis pada 19 Desember 2026.

## Hasil uji terakhir

Baris bertanda † dijalankan ulang 23 Desember 2026 dengan indeks diperluas; lainnya
18 Desember 2026.

| Uji | Hasil |
|---|---|
| † Tes Rust (`cargo test`) | 94 lolos |
| † ESLint + TypeScript (`npm run lint`) | 0 error, 0 peringatan |
| † `scripts/check_modes.py`: halaman asal ditemukan di keempat mode | Tidak ada yang hilang (50 frasa; 3–5 per mode tak dapat dipastikan). Sorotan harakat persis 3.078/3.078 |
| † `scripts/smoke_shamela.py` (termasuk bukti `maktabah.db` tidak berubah) | 12/12 |
| † Playwright koleksi Syamilah (build produksi, `E2E_SOURCE=shamela`) | 34/34 (21 fungsi, 13 visual) |
| Playwright mode PostgreSQL | 27/27; tes passkey juga lolos di mode ini |
| `scripts/smoke_api.py` mode PostgreSQL | 29/29 |
| Evaluasi relevansi otomatis (`scripts/eval_relevance.py`) | Lihat BENCHMARK_RESULTS.md |
| Uji beban (32 pengguna bersamaan) | 0% error, ±160 permintaan/detik |
| † Web Vitals mobile 4G | CLS ≤ 0,046; INP 104–184 ms, kecuali pencarian **240 ms** (target 200 ms) |

## Definition of Done

| Kriteria | Status |
|---|---|
| Aplikasi berjalan nyata, build produksi berhasil | ✅ |
| Kitab dapat dicari (Arab, tanpa harakat, frasa, Boolean), dibaca, disorot akurat | ✅ |
| Mode harakat persis, stem, akar pada koleksi Syamilah | 🟡 aktif dan teruji; stem & akar belum mencakup catatan kaki |
| Filter, faset, referensi, navigasi jilid & halaman | ✅ |
| Panel administrator | ✅ (menu isi disembunyikan karena sumber baca-saja) |
| Autentikasi | ✅ email/sandi · ✅ passkey · 🟡 Google (butuh kredensial OAuth) |
| Bookmark, catatan, koleksi pribadi | ✅ |
| Responsif & aksesibel (axe WCAG 2.2 AA, 320–1920 px) | ✅ |
| Backup & restore diuji (termasuk indeks) | ✅ |
| Docker Compose | ⛔ belum dijalankan (Docker tidak tersedia di mesin ini) |
| Dokumentasi | ✅ |

## Yang belum selesai

- Mode stem dan akar belum mencakup catatan kaki; perlu field baru dan indeks dibangun
  ulang (lihat `KNOWN_ISSUES.md`).
- INP halaman pencarian di HP masih 240 ms.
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
