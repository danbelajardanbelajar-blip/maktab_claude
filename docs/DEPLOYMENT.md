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
