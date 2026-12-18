# Instalasi (pengembangan lokal)

## Prasyarat

| Alat | Versi teruji |
|---|---|
| Rust (rustup) | 1.100.1 stable (MSRV 1.90). Windows: MSVC Build Tools |
| Node.js | 24.x |
| PostgreSQL | 18.x (ekstensi `pg_trgm`) |
| Python | 3.10+ (skrip dataset & smoke test) |
| poppler-utils (`pdftotext`) | opsional, untuk import PDF |

## Langkah

```bash
# 1. Database
createdb maktab                      # atau PostgreSQL portabel (lihat di bawah)

# 2. Backend
cp .env.example backend/.env          # isi DATABASE_URL dan BOOTSTRAP_ADMIN_* (sementara)
cd backend
cargo run -p maktab-server -- serve   # migrasi berjalan otomatis; API di 127.0.0.1:8080

# 3. Dataset contoh (opsional, sintetis)
python ../scripts/generate_samples.py ../samples
cargo run -p maktab-server -- import ../samples/01-mukhtashar-edisi-a.jsonl
echo '{"existing_book_id": 1}' > /tmp/m.json
cargo run -p maktab-server -- import ../samples/02-mukhtashar-edisi-b.jsonl /tmp/m.json
cargo run -p maktab-server -- import ../samples/03-pendidikan-islam-multikultural.jsonl
cargo run -p maktab-server -- import ../samples/04-matn-wa-sharh.txt ../samples/04-matn-wa-sharh.meta.json
cargo run -p maktab-server -- import ../samples/05-bahtsul-masail.csv ../samples/05-bahtsul-masail.meta.json
cargo run -p maktab-server -- import ../samples/06-islamic-commercial-law.html ../samples/06-islamic-commercial-law.meta.json

# 4. Frontend
cd ../frontend
printf 'BACKEND_URL=http://127.0.0.1:8080\nNEXT_PUBLIC_SITE_URL=http://localhost:3000\n' > .env.local
npm install
npm run dev                            # http://localhost:3000
```

Login dengan akun `BOOTSTRAP_ADMIN_EMAIL` lalu **hapus** variabel `BOOTSTRAP_ADMIN_*`
dari `.env`. Alternatif: `ADMIN_PASSWORD='…' maktab-server create-admin email@domain "Nama"`.

### PostgreSQL portabel (tanpa instalasi sistem)

Lingkungan pengembangan proyek ini memakai binari EnterpriseDB 18.4 di `.devtools/`
(diabaikan git):

```bash
.devtools/pgsql/bin/initdb -D .devtools/pgdata -U maktab --pwfile=<berkas-sandi> -E UTF8 --locale=C
# set port = 54329 di .devtools/pgdata/postgresql.conf
.devtools/pgsql/bin/pg_ctl -D .devtools/pgdata -l .devtools/pg.log start
.devtools/pgsql/bin/createdb -h 127.0.0.1 -p 54329 -U maktab maktab
```

## Perintah backend

| Perintah | Fungsi |
|---|---|
| `maktab-server serve` | API + worker (bawaan) |
| `maktab-server migrate` | migrasi saja |
| `maktab-server reindex` | bangun ulang indeks ke versi baru |
| `maktab-server import <berkas> [meta.json] [--publish]` | import langsung |
| `maktab-server create-admin <email> <nama>` | buat/atur Super Administrator (`ADMIN_PASSWORD`) |

## Konfigurasi

Semua opsi ada di `.env.example` (dengan komentar). Yang penting: `DATABASE_URL`,
`DATA_DIR` (indeks + berkas), `INDEX_WRITER_HEAP_MB`, `SEARCH_CONCURRENCY`,
`COOKIE_SECURE` (true di HTTPS), `PUBLIC_BASE_URL`, `MAX_UPLOAD_MB`,
`RATE_LIMIT_ENABLED` (hanya `false` untuk benchmark).

Nama aplikasi, tagline, logo, domain, dan teks kaki diubah di **Admin → Pengaturan**.
