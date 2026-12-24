# Sumber Koleksi: Basis Data Maktabah Syamilah (SQLite, baca-saja)

MAKTAB dapat memakai basis data kitab SQLite berformat Maktabah Syamilah **langsung**
sebagai sumber koleksi utama, tanpa mengimpor isinya ke PostgreSQL.

```env
# backend/.env
SHAMELA_DB=D:/db/maktabah.db
SHAMELA_INDEX_THREADS=3      # thread pengindeks
SHAMELA_INDEX_HEAP_MB=768    # memori pengindeks
SHAMELA_AUTO_INDEX=true      # mulai/lanjutkan pengindeksan saat server menyala
```

## Jaminan baca-saja

- Berkas dibuka dengan URI `file:…?mode=ro`, flag `SQLITE_OPEN_READ_ONLY`, dan
  `PRAGMA query_only = 1`. Kode tidak berisi satu pun perintah tulis ke sumber.
- Isi berkas sumber tidak pernah diubah. Bukti: `scripts/smoke_shamela.py` memeriksa
  ukuran dan waktu modifikasi `maktabah.db` sebelum dan sesudah uji.
- Catatan teknis: `maktabah.db` memakai mode WAL. Saat membaca, SQLite memperbarui
  berkas indeks memori bersama `maktabah.db-shm`. Ini perilaku normal pembaca SQLite dan
  tidak menyentuh data. Berkas `maktabah.db-wal` **berisi perubahan yang belum digabung**
  ke berkas utama (diuji 18 Des: tanpa WAL, tabel `categories` hanya terbaca 78 baris,
  bukan 139). Karena itu ketiga berkas (`.db`, `-wal`, `-shm`) harus selalu disalin
  bersama, dan `SHAMELA_IMMUTABLE=true` hanya boleh dipakai pada salinan yang WAL-nya
  sudah digabung.
- Teks asli tidak diubah. Untuk tampilan, pemisah baris `\r` diseragamkan menjadi `\n`,
  dan halaman dipisah menjadi badan teks + catatan kaki pada garis `__________`.
  Huruf, harakat, dan tanda baca tetap seperti aslinya.

## Struktur sumber yang dipakai

| Tabel sumber | Dipakai sebagai |
|---|---|
| `books_meta` (bkid, bk, cat, authno, inf, betaka) | Kitab. Satu kitab = satu edisi "Edisi Maktabah Syamilah". `betaka` = kartu kitab (penerbit, tahqiq, cetakan) |
| `authors` (authid, auth, inf, HigriD, AD) | Pengarang (wafat H/M; 99999/kosong = tidak diketahui) |
| `categories` (id, name, catord) | Kategori (datar) |
| `pages` (rowid, book_id, id, part, page, nass) | Halaman. `rowid` = id halaman global MAKTAB; `id` = urutan dalam kitab (URL pembaca); `part` = jilid; `page` = nomor cetak |
| `titles` (book_id, id, lvl, tit) | Daftar isi; `id` = halaman awal bab, `lvl` = tingkat |

Katalog kitab, pengarang, dan kategori (±30 ribu baris) dimuat ke memori saat server
menyala (±0,7 detik). Teks halaman dibaca per permintaan lewat `rowid` atau primary key.
Jumlah halaman per kitab dihitung sekali di latar (±8 detik), lalu disimpan di
`DATA_DIR/shamela/page_counts.json`. Cache ini dibuat ulang bila ukuran atau waktu
berkas sumber berubah.

Tabel lain (`pages_fts`, `rowa`, `quran_*`, `matn_sharh_*`, `book_pdf`, dsb.) belum
dipakai.

## Indeks pencarian (profil ramping & diperluas)

Mesin pencarian MAKTAB (Tantivy, analyzer Arab yang sama dengan highlighter) membangun
indeks di `DATA_DIR/shamela/index`. Profil **ramping** dipilih karena ukuran koleksi
(13,7 juta halaman, ±29 GB teks):

- Field yang diindeks: badan teks, catatan kaki, judul bab, judul kitab + pengarang, dan
  jembatan lintas halaman. Semuanya ternormalisasi dan berposisi (frasa, NEAR).
- Indeks tidak menyimpan salinan teks. Cuplikan hasil dihitung dari teks sumber untuk
  hasil yang ditampilkan saja.
- Fitur yang didukung: mode Normal (abaikan harakat), penyatuan huruf, klitik, frasa,
  Boolean, NEAR/ONEAR, awalan/akhiran/infiks, fuzzy, did-you-mean, faset (kitab,
  pengarang, kategori, abad wafat).
- Profil **diperluas** (`lean-ext`) juga mengisi field harakat persis, stem, dan akar
  kata, tetap tanpa salinan teks. Ukuran nyata 28 GB (perkiraan awal
  ±35 GB). Stem dan akar hanya mencakup isi utama, bukan catatan kaki.
  - Dibangun lewat job `shamela_rebuild` (Admin → Indeks: "Bangun indeks diperluas",
    atau CLI `maktab-server shamela-rebuild`).
  - Pembangunan berjalan di direktori baru `index-ext-…` sementara indeks lama tetap
    melayani pencarian.
  - Setelah selesai, kamus kata terbalik dibuat, indeks dipanaskan, lalu ditukar secara
    atomik (berkas `ACTIVE`). Indeks lama dihapus.
  - Bila server mati di tengah jalan, pembangunan berlanjut otomatis (berkas `PENDING`
    + payload commit).
- Selama indeks aktif masih ramping, mode harakat persis, stem, dan akar ditolak API
  dengan pesan jelas dan disembunyikan di UI (`/api/settings` → `source.modes`).

### Pengindeksan bertahap, dapat dijeda dan dilanjutkan

- Tabel `pages` dibaca berurutan menurut `rowid` per 2.000 halaman.
- Commit dilakukan setiap 300 ribu halaman atau 5 menit. Titik lanjut (`last_rowid`)
  tersimpan sebagai payload commit Tantivy, sehingga atomik dengan isi indeks.
- Kitab yang sudah ter-commit langsung dapat dicari.
- Jeda, lanjut, dan batal tersedia di Admin → Pekerjaan latar. Bila server mati
  mendadak, pengindeksan berlanjut dari commit terakhir saat server menyala lagi.
- CLI: `maktab-server shamela-index [--reset]`.
- Admin → Indeks pencarian menampilkan kemajuan dan tombol "Bangun ulang dari awal".

### Kamus kata terbalik (pencarian akhiran)

Pencarian akhiran (`*كلمة`) memakai kamus kata terbalik `DATA_DIR/shamela/rev_terms.fst`.
Kamus ini berisi semua term unik yang dibalik per huruf, disimpan sebagai FST.

- Dibangun otomatis saat server menyala bila indeks sudah lengkap, dan setelah
  pengindeksan selesai. Kamus usang (isi indeks berubah) dibangun ulang.
- Akhiran diubah menjadi awalan pada kamus terbalik, lalu diperluas menjadi daftar
  kata asli.
- Infiks (`*كلم*`) tetap memindai kamus term dan dibatasi 2 query berat bersamaan.

## Uji

```bash
python scripts/smoke_shamela.py http://127.0.0.1:8180 D:/db/maktabah.db
cd frontend && E2E_SOURCE=shamela E2E_BASE_URL=http://localhost:3180 npx playwright test
```

## Al-Qur'an, perawi hadis, matan–syarah

| Tabel sumber | Dipakai sebagai |
|---|---|
| `quran_surah`, `quran_ayah` | `/quran` (daftar surah, cari ayat), `/quran/{surah}` (baca, jangkar `#ayah-N`) |
| `rowa` | `/narrators` (daftar, saringan tingkatan, cari), `/narrators/{id}` (biografi, guru, murid) |
| `matn_sharh_pages` | Tautan "Syarah:" / "Matan:" di atas teks pembaca (dua arah, baris ganda diabaikan) |

Data ini kecil (±15 ribu baris), jadi dimuat ke memori saat start dan diberi indeks
pencarian MAKTAB di memori dengan profil lengkap. Hasilnya, pencarian ayat dan perawi
mendukung semua mode (termasuk harakat persis dan akar) meskipun indeks kitab masih
ramping.

## Data pengguna

Bookmark, catatan, highlight pribadi, dan riwayat baca merujuk `rowid` halaman sumber
dengan kolom `source = 1` (migrasi `0002_external_source.sql`). Untuk data `source = 0`
(PostgreSQL), konsistensinya dijaga oleh trigger.

## Yang tidak berlaku pada sumber baca-saja

Menu admin untuk mengelola isi (buku, pengarang, kategori, penerbit, tag, koleksi,
import) disembunyikan. Endpoint import dan reindex per edisi menolak dengan pesan yang
jelas. Koleksi pribadi pengguna belum mendukung kitab Syamilah.
