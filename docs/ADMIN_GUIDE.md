# Panduan Administrator

Masuk, lalu buka **Panel admin** dari menu akun (kanan atas). Menu yang tampil
mengikuti izin peran Anda.

## Menambahkan buku

1. **Import & ekspor** → seret berkas (TXT, MD, HTML, XML/TEI, JSON, JSONL, CSV, DOCX,
   EPUB, PDF berbasis teks, SQLite). Beberapa berkas boleh sekaligus.
2. Periksa **Struktur terdeteksi**: jumlah jilid/halaman/bab/catatan kaki, contoh halaman,
   peringatan validasi, kemungkinan duplikat.
3. Bila perlu: paksa format, ubah "kata per halaman otomatis", atau isi pemetaan SQLite,
   lalu **Perbarui pratinjau**.
4. Isi **Metadata** (judul wajib). Untuk edisi lain dari kitab yang sudah ada, isi
   "ID buku" agar menjadi edisi baru — nomor halaman antaredisi tidak pernah tercampur.
5. **Konfirmasi & import**. Kemajuan tampil otomatis; isi dapat dicari beberapa detik
   setelah selesai. **Rollback** tersedia bila ada kesalahan.

Format penanda teks: lihat `docs/IMPORT.md` atau tautan "Format & penanda" di halaman import.

## Menyunting

- **Buku & edisi** → buku: metadata, pengarang (berurutan), kategori, tag, status
  publikasi (Draf/Terbit/Arsip), status verifikasi, hak akses (Publik / Pengguna
  terdaftar / Terbatas), sampul.
- Per edisi: label, penerbit, tempat, tahun H/M, cetakan, ISBN, muhaqqiq/penerjemah/editor,
  edisi utama, unggah PDF sumber (tampil berdampingan di pembaca), ekspor JSONL/TXT, reindex.
- **Halaman & bab**: daftar halaman, editor teks, daftar isi bertingkat (tambah/ubah/hapus
  bab, tentukan halaman awal & induk), **Validasi struktur** (celah urutan, label berulang,
  halaman kosong, lompatan nomor cetak).
- **Editor halaman**: teks (RTL/LTR otomatis), catatan kaki, label & nomor cetak, jenis
  halaman; undo/redo, draf tersimpan otomatis di perangkat, Ctrl+S untuk simpan, pratinjau.
  Setiap simpan membuat revisi baru; **Riwayat revisi** menampilkan perbandingan per kata
  dan tombol pulihkan. Bila orang lain menyimpan lebih dulu, Anda diberi tahu (tidak ada
  penimpaan diam-diam).

## Indeks & pekerjaan latar

- **Indeks pencarian**: versi aktif, jumlah segmen, ukuran, antrean; *Periksa integritas*,
  *Periksa & perbaiki*, *Reindex seluruh koleksi* (zero-downtime).
- **Pekerjaan latar**: jeda/lanjutkan/batalkan/ulangi; status `dead` = gagal setelah
  percobaan maksimum (lihat pesan galat).

## Pengguna & keamanan

- **Pengguna**: buat akun, ubah peran, nonaktifkan (sesi langsung dicabut).
- **Peran & izin**: matriks izin (hanya Super Administrator yang dapat mengubah).
- **Audit log**: semua perubahan teks, metadata, pengguna, pengaturan, import.

## Lainnya

- **Pengaturan**: nama aplikasi, tagline, logo, domain, teks kaki, pencatatan pencarian,
  pendaftaran terbuka/tertutup.
- **Analitik pencarian**: grafik harian, query teratas, query tanpa hasil (kandidat koleksi baru).
- **Kesehatan sistem**: status DB, indeks, antrean, cache, memori.
- **Backup/restore**: dilakukan di server dengan skrip (`docs/BACKUP_RESTORE.md`).
