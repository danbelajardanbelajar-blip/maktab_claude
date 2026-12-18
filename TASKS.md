# Daftar Tugas

Status: Pending · In progress · Implemented · Tested · Verified · Blocked
(*Verified* = diuji ujung-ke-ujung pada sistem berjalan.)

## Mesin pencarian
| Tugas | Status |
|---|---|
| Normalisasi Arab bertingkat + offset | Verified |
| Pencarian sederhana, frasa (asli/normalisasi), Boolean, kurung | Verified |
| NEAR/ONEAR (berurutan/tidak, jarak maks) | Verified |
| Awalan / akhiran (indeks terbalik) / bagian kata | Verified |
| Fuzzy opsional + "did you mean" | Verified |
| Pencarian dalam hasil, dalam buku/edisi/pengarang/kategori/jilid/bab/rentang halaman | Verified (API); UI: buku, kategori, pengarang, edisi |
| Autocomplete (judul, pengarang, istilah, riwayat, populer) | Verified |
| Highlight akurat (judul tidak disorot — hanya cuplikan/halaman/catatan kaki) | Verified |
| Ranking BM25 + penambah skor judul/bab/kedekatan | Implemented (belum dievaluasi dengan dataset berlabel) |
| Pengurutan (7 mode) | Tested |
| Faset dengan jumlah | Verified |
| Mode bentuk dasar | Tested |
| Mode akar kata | Tested (eksperimental) |
| Frasa lintas halaman | Tested (unit); belum diuji di UI |

## Perpustakaan & admin
| Tugas | Status |
|---|---|
| Import TXT/MD/JSON/JSONL/CSV/HTML | Verified (CLI) |
| Import DOCX | Verified (UI wizard, berkas uji sintetis) |
| Import XML/TEI, EPUB | Tested (unit) |
| Import PDF teks | Implemented (butuh poppler; tidak tersedia di mesin dev) |
| Import SQLite | Implemented (belum diuji dengan berkas nyata) |
| Rollback import | Implemented |
| Editor halaman + revisi + diff + pulihkan | Verified (Playwright) |
| Reindex penuh berversi (zero-downtime), pause/resume/cancel | Implemented; reindex via CLI Tested |
| Integritas indeks + perbaikan | Implemented |
| Optimasi segmen | Verified (400→1 segmen) |
| Manajemen pengguna/peran/pengaturan/analitik/audit/kesehatan | Implemented; dashboard & audit Verified |

## Pengguna
| Tugas | Status |
|---|---|
| Daftar/masuk email + Argon2id | Verified |
| Google Sign-In (OIDC + PKCE) | Implemented, Blocked (butuh kredensial Google untuk uji) |
| Passkey | Pending |
| Bookmark, catatan, highlight, riwayat, pencarian tersimpan, koleksi pribadi, sinkron pengaturan | Implemented; bookmark/catatan via API Tested |

## Non-fungsional
| Tugas | Status |
|---|---|
| Responsif 320–1920 px | Verified (Playwright) |
| WCAG 2.2 AA (axe, tanpa pelanggaran serius) | Verified pada 5 halaman utama |
| Web Vitals | Desktop Verified; mobile 4G×4 CPU: INP di atas target |
| Benchmark & target latensi | Lihat BENCHMARK_RESULTS.md (sebagian target belum) |
| Docker Compose / Caddy | Implemented, Blocked (Docker tidak tersedia di mesin dev) |
| Backup & restore | Verified (lokal) |
| Evaluasi relevansi (P@K, MRR, NDCG) | Pending (butuh dataset berlabel) |
| Visual regression | Pending |
| `cargo audit` / `npm audit` | Pending |
| Lokalisasi UI selain Indonesia | Pending |
