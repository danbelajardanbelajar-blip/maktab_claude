# Deployment (VPS Linux + Docker Compose)

> Status pengujian: berkas Docker/Compose/Caddy disusun lengkap tetapi **belum
> dijalankan** di lingkungan pengembangan proyek ini (Docker tidak tersedia di mesin
> Windows tersebut). Uji pada staging sebelum produksi.

## 1. Siapkan server

- Ubuntu/Debian terbaru, Docker Engine + Compose plugin.
- DNS `A/AAAA` domain → IP VPS. Buka port 80 & 443 saja (mis. `ufw allow 80,443/tcp`).
- Pengguna non-root dalam grup `docker`.

## 2. Konfigurasi

```bash
git clone <repo> maktab && cd maktab
cp deploy/.env.example deploy/.env
nano deploy/.env        # MAKTAB_DOMAIN, ACME_EMAIL, POSTGRES_PASSWORD (acak, panjang), BOOTSTRAP_ADMIN_*
```

Pilih profil sumber daya:

| Profil | Target | Berkas |
|---|---|---|
| `small` | 2–4 vCPU, 4–8 GB RAM, SSD/NVMe | `deploy/profiles/small.env` |
| `high` | 8–16+ vCPU, 16–64+ GB RAM, NVMe | `deploy/profiles/high.env` |

Profil kecil **tidak** dimaksudkan untuk seluruh target jangka panjang (100 ribu judul /
50 juta halaman). Lihat `PERFORMANCE.md` untuk perkiraan kapasitas.

## 3. Jalankan

```bash
PROFILE=small scripts/deploy.sh
# setara: docker compose -f deploy/docker-compose.yml --env-file deploy/.env \
#         --env-file deploy/profiles/small.env up -d --build
```

Layanan: `postgres` (internal saja), `backend` (internal), `frontend` (internal),
`caddy` (80/443, HTTPS otomatis Let's Encrypt). Opsional: `--profile monitoring`
untuk Uptime Kuma di `127.0.0.1:3001` (akses via SSH tunnel).

Setelah login pertama sebagai Super Administrator: ganti sandi, hapus
`BOOTSTRAP_ADMIN_*` dari `deploy/.env`, lalu `docker compose … up -d`.

## 4. Mengisi koleksi

Admin → Import & ekspor (wizard), atau massal di server:

```bash
docker compose -f deploy/docker-compose.yml --env-file deploy/.env cp buku.jsonl backend:/tmp/
docker compose -f deploy/docker-compose.yml --env-file deploy/.env exec backend maktab-server import /tmp/buku.jsonl
```

## 4b. Koleksi Maktabah Syamilah (sumber SQLite baca-saja)

Kitab dibaca langsung dari `maktabah.db` tanpa impor. Lihat `docs/SHAMELA_SOURCE.md`.

**Kebutuhan server** (perkiraan dari pengukuran lokal; belum diukur di VPS):

| Komponen | Disk |
|---|---|
| `maktabah.db` + `-wal` + `-shm` | ±49 GB |
| Indeks (`/data/shamela`) | ±9 GB (+48 MB kamus terbalik) |
| Ruang kerja (backup indeks, pembangunan ulang) | ±20 GB |

- Disk minimal 80 GB SSD/NVMe.
- RAM minimal 8 GB, disarankan 16 GB, agar sebagian besar indeks muat di page cache.

**1. Salin berkas sumber ke server, ketiganya bersama.** Berkas `-wal` berisi data yang
belum digabung ke berkas utama.

```bash
# dari komputer lokal (contoh)
rsync -av --progress /d/db/maktabah.db /d/db/maktabah.db-wal /d/db/maktabah.db-shm deploy@vps:/srv/maktab-source/
# di server: container berjalan sebagai uid 10001 → beri izin baca
chmod 755 /srv/maktab-source && chmod 644 /srv/maktab-source/maktabah.db*
```

**2. Isi `deploy/.env`:**

```env
SHAMELA_HOST_DIR=/srv/maktab-source
SHAMELA_FILE=maktabah.db
SHAMELA_IMMUTABLE=false
```

Bila `SHAMELA_HOST_DIR` diisi, `scripts/deploy.sh`, `update.sh`, `backup.sh`, dan
`restore.sh` otomatis menambahkan `deploy/docker-compose.shamela.yml`.

- Folder sumber dipasang **read-only** di `/source`, sehingga container tidak dapat
  mengubahnya.
- Batas memori backend: `SHAMELA_BACKEND_MEM_LIMIT` (bawaan 6g).

**3. Indeks, pilih salah satu:**

a. Biarkan dibangun di server. Pengindeksan berjalan otomatis setelah `deploy.sh`
   (±1,5 jam pada 4 inti, bisa lebih lama di VPS kecil), dapat dijeda/dilanjutkan di
   Admin → Pekerjaan latar. Selama proses, pencarian hanya mencakup kitab yang sudah
   terindeks.

b. Unggah indeks yang sudah dibangun di komputer lokal. Paling cepat, karena indeks
   sama persis selama `maktabah.db` sama.

```bash
# lokal: buat arsip indeks (±9 GB)
DATABASE_URL=… DATA_DIR=./data PG_BIN=.devtools/pgsql/bin INCLUDE_INDEX=1 scripts/backup.sh
rsync -av backups/maktab-YYYYmmdd-HHMMSS/shamela-index.tar deploy@vps:/srv/
# server: masukkan ke volume data sebelum/ketika backend dihentikan
docker compose -f deploy/docker-compose.yml -f deploy/docker-compose.shamela.yml --env-file deploy/.env stop backend
docker compose -f deploy/docker-compose.yml -f deploy/docker-compose.shamela.yml --env-file deploy/.env \
  run --rm --no-deps -T --entrypoint sh backend -c 'rm -rf /data/shamela && tar -C /data -xf -' < /srv/shamela-index.tar
docker compose … up -d backend
```

Kamus kata terbalik (`rev_terms.fst`) ikut dalam arsip. Bila tidak ikut, kamus dibangun
otomatis saat start (±85 detik, memori ±1 GB).

**Status:** langkah-langkah ini belum diuji di Docker atau server. Yang sudah diuji lokal
(18 Des): backup dengan indeks, restore ke database dan folder terpisah, server membaca
indeks hasil restore, dan `smoke_shamela.py` lolos 12/12.

## 5. Update & rollback

```bash
git pull
PROFILE=small scripts/update.sh     # backup otomatis → build image bertag commit → up -d
```

Rollback: `git checkout <commit-sebelumnya> && PROFILE=small scripts/deploy.sh`.
Migrasi database bersifat maju (forward-only); bila migrasi baru sudah berjalan,
rollback kode memerlukan restore backup yang dibuat otomatis sebelum update
(`scripts/restore.sh`).

## 6. Log & pemantauan

- Log JSON terstruktur (`LOG_JSON=true`), rotasi Docker (5 × 20 MB per layanan).
- `docker compose … logs -f backend`
- Health: `/api/healthz` (publik), Admin → Kesehatan sistem (DB, indeks, antrean, memori).
- Healthcheck Docker pada backend, frontend, postgres.

## 7. Mendiagnosis galat

| Gejala | Periksa |
|---|---|
| 502 dari Caddy | `docker compose ps`; healthcheck backend/frontend; log backend |
| Pencarian kosong setelah restore/reinstall | Admin → Indeks: "antrean perubahan" & "edisi belum terindeks"; jalankan "Periksa & perbaiki" |
| Import gagal | Admin → Import (pesan galat), Admin → Pekerjaan latar (status `dead`) |
| Lambat | Admin → Dashboard (P95 24 jam), `log_min_duration_statement` PostgreSQL, CPU/RAM VPS |

## 8. Menambah kapasitas

1. Naikkan ke profil `high` (lebih banyak RAM = page cache indeks lebih besar).
2. Pindahkan PostgreSQL ke VPS/managed DB tersendiri.
3. Lihat jalur skala di `ARCHITECTURE.md` (partisi indeks, multi-instance + Valkey).
