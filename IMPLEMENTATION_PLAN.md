# Rencana Implementasi

Status per fase (✅ selesai & teruji · 🟡 selesai sebagian / belum teruji penuh · ⏳ belum).

| Fase | Isi | Status |
|---|---|---|
| 0 Inspeksi | Repo kosong; toolchain: Node 24, Python 3.14, MSVC; Rust & PostgreSQL dipasang (portabel) | ✅ |
| 1 Riset & arsitektur | `docs/TECHNOLOGY_RESEARCH.md`, `TECHNOLOGY_DECISIONS.md`, `ARCHITECTURE.md`, skema DB, desain indeks, design system | ✅ |
| 2 Fondasi | Workspace Rust 3 crate, Next.js 16, migrasi SQL, auth (Argon2id, sesi, CSRF, RBAC), Docker | ✅ (Docker 🟡 belum dijalankan) |
| 3 Inti pencarian | Normalisasi Arab, analyzer, indexing, query parser, frasa, Boolean, NEAR, wildcard, fuzzy, filter, faset, highlight, ranking, autocomplete, did-you-mean, benchmark awal | ✅ |
| 4 Manajemen perpustakaan | CRUD buku/edisi/jilid/bab/halaman/tokoh/kategori/penerbit/tag/koleksi, import 11 format + wizard + rollback, outbox, reindex berversi, integritas | ✅ |
| 5 UI | Beranda, hasil, lanjutan, sintaks, buku, pembaca, pengarang, kategori, koleksi, login/daftar, ruang pengguna, split view | ✅ |
| 6 Admin | Dashboard, import, indeks, pekerjaan, pengguna, peran, pengaturan, analitik, audit, kesehatan, editor teks + revisi | ✅ |
| 7 Optimasi | Profiling; faset array padat; NEAR 2-frasa; penggabungan segmen; query paralel; a11y kontras; responsif | ✅ (target beban tinggi 🟡) |
| 8 Pengujian | Rust 76 tes, smoke 29, Playwright 26, build produksi, Web Vitals, benchmark 100 ribu halaman, backup-restore | ✅ |
| 9 Kesiapan produksi | Compose, Caddy, skrip, dokumentasi, laporan status | 🟡 (perlu uji Docker di staging) |

Langkah berikutnya: lihat `TASKS.md` (Pending) dan `docs/ROADMAP.md`.
