# Backup & Restore

Yang di-backup: **database** (`pg_dump -Fc`) dan **berkas unggahan** (`DATA_DIR/files`).
Indeks pencarian **tidak** di-backup: setelah restore, backend mendeteksi indeks kosong,
mereset status indeks, dan membangun ulang seluruh indeks secara otomatis.

### Koleksi Maktabah Syamilah

- `INCLUDE_INDEX=1` ikut menyimpan indeks koleksi (`DATA_DIR/shamela`, ±9 GB). Restore
  memulihkannya apa adanya, sehingga tidak perlu pengindeksan ulang ±1,5 jam.
- Tanpa opsi ini, indeks dibangun ulang otomatis setelah restore.
- `maktabah.db` **tidak** di-backup oleh skrip (53 GB, baca-saja, tidak pernah diubah).
  `manifest.json` mencatat path, ukuran, dan waktu modifikasinya. Simpan salinan aslinya
  (beserta `-wal` dan `-shm`) di tempat terpisah.

Uji lokal 18 Desember 2026:
- Backup dengan indeks: 8,7 GB dalam 111 detik.
- Restore ke database `maktab_restore_test` dan folder `data-restore`: 105 detik.
  SHA-256 ketiga arsip cocok.
- Server pada data hasil restore langsung membuka 13.696.433 dokumen dan memuat kamus
  terbalik dari disk (59 ms).
- `smoke_shamela.py` lolos 12/12. Pada percobaan pertama, satu cek waktu akhiran
  melewati batas (865 ms) karena berkas hasil restore belum ada di cache disk;
  percobaan kedua 24 ms.
- Database dan folder uji dihapus sesudahnya.

## Produksi (Docker)

```bash
MODE=docker scripts/backup.sh                 # → backups/maktab-YYYYmmdd-HHMMSS/{db.dump,files.tar,SHA256SUMS}
MODE=docker scripts/restore.sh backups/maktab-20261216-133005
```

Backup otomatis harian (cron pengguna deploy):

```cron
30 2 * * * cd /home/deploy/maktab && MODE=docker KEEP=14 scripts/backup.sh >> backups/backup.log 2>&1
```

Salin direktori `backups/` ke lokasi lain (object storage/rsync) — backup di disk yang
sama tidak melindungi dari kerusakan disk.

## Lokal

```bash
DATABASE_URL=postgres://… DATA_DIR=./data PG_BIN=.devtools/pgsql/bin scripts/backup.sh
CONFIRM=yes DATABASE_URL=postgres://…/db_tujuan DATA_DIR=./data-restore PG_BIN=.devtools/pgsql/bin scripts/restore.sh <dir>
```

Restore memverifikasi SHA-256 terlebih dahulu dan meminta konfirmasi (`yes`) kecuali
`CONFIRM=yes`.

## Uji restore yang telah dilakukan (16 Desember 2026)

1. Backup database dev (6 buku, 7 edisi, 28 halaman, catatan kaki, berkas unggahan) → 162 KB.
2. Restore ke database baru `maktab_restore` + direktori data baru (tanpa indeks).
3. Server dijalankan pada hasil restore: log `indeks kosong; status indeks direset dan semua
   edisi dijadwalkan ulang editions=7`, indeks selesai dibangun ±2 detik kemudian.
4. `scripts/smoke_api.py` terhadap server hasil restore: **29/29 kasus lolos**.

Lakukan uji restore berkala (mis. bulanan) di staging.
