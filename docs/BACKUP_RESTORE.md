# Backup & Restore

Yang di-backup: **database** (`pg_dump -Fc`) dan **berkas unggahan** (`DATA_DIR/files`).
Indeks pencarian **tidak** di-backup: setelah restore, backend mendeteksi indeks kosong,
mereset status indeks, dan membangun ulang seluruh indeks secara otomatis.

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
