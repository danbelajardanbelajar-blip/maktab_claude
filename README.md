# MAKTAB — Perpustakaan Digital Teks & Mesin Pencarian

Perpustakaan digital berbasis teks untuk kitab Arab klasik, buku kontemporer, jurnal,
Bahtsul Masail, fatwa, dan dokumen referensi, dengan mesin pencarian teks lengkap yang
peka bahasa Arab. Teks asli tidak pernah diubah; setiap hasil menunjuk ke edisi, jilid,
dan halaman yang tepat.

Nama, logo, dan identitas dapat diubah di **Admin → Pengaturan**.

## Fitur utama

- **Pencarian**: kata, frasa persis (asli / ternormalisasi), Boolean (AND/OR/NOT, kurung),
  kedekatan (`NEAR/n`, `ONEAR/n`), awalan/akhiran/bagian kata, salah ketik (opsional,
  ditandai), "did you mean", pencarian dalam hasil, filter & faset, pengurutan, autocomplete.
- **Bahasa Arab**: abaikan harakat/tatwil, penyatuan huruf opsional per jenis
  (أ إ آ ٱ ا / ى ي / ؤ و / ئ ي / ة ه), kata bersambung (و ف ب ك ل), bentuk dasar, akar kata
  (eksperimental), ligatur & bentuk presentasi, angka Arab-Indik/Persia, tanpa stopword.
  Highlight selalu pada teks asli berharakat.
- **Struktur kitab**: buku → edisi/tahqiq → jilid → bab bertingkat → halaman (ID internal,
  urutan digital, nomor cetak, label asli, nomor PDF) → catatan kaki; matan/syarah/hasyiah.
- **Pembaca**: daftar isi, cari dalam buku, navigasi, gulir bersambung, layar penuh,
  tema terang/sepia/gelap, font Arab (Noto Naskh, Amiri, Scheherazade New), highlight,
  catatan, bookmark, kutipan (Chicago, APA, Turabian, Arab, BibTeX, RIS, dll.), PDF
  berdampingan, bandingkan dua teks.
- **Admin**: import 10+ format dengan wizard & rollback, editor teks dengan revisi/diff,
  manajemen buku/edisi/tokoh/kategori/penerbit/tag/koleksi, pengguna & peran, indeks
  (reindex tanpa downtime, integritas), pekerjaan latar, analitik, audit log, kesehatan.
- **Koleksi Syamilah**: Al-Qur'an (cari ayat dengan semua mode), perawi hadis (tingkatan,
  guru, murid), tautan matan ↔ syarah, koleksi pribadi, kartu kitab.
- **Akun**: email/kata sandi (Argon2id), passkey (WebAuthn), Google Sign-In, RBAC 7 peran.

## Teknologi

Rust 1.100 + Axum 0.8 · Tantivy 0.27 (embedded) · PostgreSQL 18 · Next.js 16.5 + React 19
+ TypeScript + Tailwind 4 · Docker Compose + Caddy. Alasan pemilihan:
`docs/TECHNOLOGY_RESEARCH.md`, `docs/TECHNOLOGY_DECISIONS.md`.

## Mulai cepat

Pengembangan lokal: `docs/INSTALLATION.md`. Produksi: `docs/DEPLOYMENT.md`.

```bash
cd backend && cargo run -p maktab-server -- serve      # API :8080 (butuh DATABASE_URL)
cd frontend && npm install && npm run dev              # UI :3000
python scripts/smoke_api.py                            # uji asap
```

### Koleksi Maktabah Syamilah (SQLite, baca-saja)

Isi `SHAMELA_DB=D:/db/maktabah.db` di `backend/.env`. Kitab dibaca langsung dari berkas
itu tanpa impor dan tanpa diubah. Indeks pencarian dibangun bertahap di latar
(±1,5 jam untuk 13,7 juta halaman); kitab yang sudah terindeks langsung dapat dicari.
Rinciannya ada di [docs/SHAMELA_SOURCE.md](docs/SHAMELA_SOURCE.md).

Di Windows, cukup klik dua kali `start-maktab.bat`. Skrip itu menyalakan PostgreSQL,
backend, dan frontend, lalu membuka Chrome di http://localhost:3180. Untuk mematikan,
pakai `stop-maktab.bat`; untuk melihat layanan yang berjalan, pakai `status-maktab.bat`.

## Struktur folder

```
backend/   Rust workspace: maktab-text (Arab), maktab-search (Tantivy), maktab-server (API, worker)
frontend/  Next.js (src/app, src/components, src/lib, e2e/)
deploy/    docker-compose.yml, Caddyfile, profil small/high
scripts/   backup, restore, deploy, update, generate_samples, smoke_api
bench/     uji beban (loadtest.mjs, k6), import benchmark, hasil
samples/   dataset contoh sintetis (bukan rujukan)
docs/      dokumentasi lengkap
```

## Dokumentasi

[Instalasi](docs/INSTALLATION.md) · [Arsitektur](docs/ARCHITECTURE.md) ·
[Riset teknologi](docs/TECHNOLOGY_RESEARCH.md) · [Keputusan teknologi](docs/TECHNOLOGY_DECISIONS.md) ·
[Database](docs/DATABASE.md) · [API](docs/API.md) · [Mesin pencarian](docs/SEARCH_ENGINE.md) ·
[Normalisasi Arab](docs/ARABIC_NORMALIZATION.md) · [Import](docs/IMPORT.md) ·
[Deployment](docs/DEPLOYMENT.md) · [Backup & restore](docs/BACKUP_RESTORE.md) ·
[Performa](docs/PERFORMANCE.md) · [Keamanan](docs/SECURITY.md) · [Pengujian](docs/TESTING.md) ·
[Panduan admin](docs/ADMIN_GUIDE.md) · [Panduan pengguna](docs/USER_GUIDE.md) ·
[Roadmap](docs/ROADMAP.md) · [Status proyek](PROJECT_STATUS.md) · [Masalah diketahui](KNOWN_ISSUES.md)

## Status

Versi 0.1 — berfungsi dan teruji secara lokal; lihat `PROJECT_STATUS.md` dan
`KNOWN_ISSUES.md` untuk hal yang belum memenuhi target (terutama performa di bawah
beban bersamaan tinggi dan pengujian Docker).
