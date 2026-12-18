# Pengujian

## Ringkasan (dijalankan 15–16 Desember 2026)

| Lapisan | Alat | Perintah | Hasil terakhir |
|---|---|---|---|
| Unit: teks Arab | cargo test | `cargo test -p maktab-text` | 25/25 lolos |
| Unit + integrasi: mesin pencarian | cargo test | `cargo test -p maktab-search` | 16 unit + 19 integrasi lolos |
| Unit: server (auth, import, indexer) | cargo test | `cargo test -p maktab-server` | 16/16 lolos |
| Smoke API (server nyata, dataset contoh) | Python | `python scripts/smoke_api.py http://127.0.0.1:8080` | 29/29 lolos |
| End-to-end + responsif + aksesibilitas | Playwright 1.66 + axe-core | `cd frontend && npx playwright test` | 26/26 lolos setelah perbaikan (lihat di bawah) |
| Tipe frontend | TypeScript | `npm run lint` (`tsc --noEmit`) | bersih |
| Build produksi frontend | Next.js | `npm run build` | lihat `PROJECT_STATUS.md` |
| Backup → restore → reindex | skrip | `docs/BACKUP_RESTORE.md` | lolos (29/29 smoke pada hasil restore) |
| Performa & beban | bench/loadtest.mjs | `docs/PERFORMANCE.md` | lihat `BENCHMARK_RESULTS.md` |

## Cakupan kasus pencarian

Kueri wajib dari spesifikasi semuanya diuji di `scripts/smoke_api.py`: الصلاة،
الصَّلَاةُ، صلاة الحاجة، تداخل النيات، الجمع بين الصلاتين، بيع العينة، "على الصحيح"،
"قال الإمام النووي"، pendidikan Islam، "pendidikan multikultural" — serta mode exact,
normalized, frasa, fuzzy, Boolean, awalan/akhiran/bagian kata, akar kata, penyatuan
huruf, klitik, lapisan syarah, NEAR berurutan/tidak, validasi query rusak.

Integritas teks: highlight dibandingkan dengan teks asli berharakat
(`highlight_is_on_original_text`, tes Playwright pencarian frasa), dua edisi dengan
penomoran berbeda tidak tercampur (`filters_and_editions_are_separate`), penghapusan
edisi hanya menghapus edisi itu, konversi offset byte/code point/UTF-16/grapheme.

## Dataset uji

- `samples/` — sintetis (dibuat `scripts/generate_samples.py`): kitab fikih berharakat
  2 edisi (penomoran berbeda, halaman pendahuluan berlabel huruf, penomoran ulang per
  jilid, catatan kaki), teks tanpa harakat, buku Indonesia, matan+syarah (TXT),
  Bahtsul Masail campuran (CSV), artikel Inggris (HTML), DOCX uji (`data/e2e`).
- `bench/data/` — 100.000 halaman Arab sintetis berdistribusi Zipf untuk benchmark.

Penilaian kualitas relevansi (Precision@K, Recall@K, MRR, NDCG@K) **belum** dilakukan
karena belum ada dataset berlabel relevansi; kerangkanya dijelaskan di `ROADMAP.md`.

## Temuan & perbaikan selama pengujian

| Temuan | Perbaikan |
|---|---|
| Judul sebelum penanda halaman menjadi halaman tersendiri | judul dibawa ke halaman berikut (`trailing_headings`) + tes |
| Teks tanpa tanda kalimat tidak dipecah otomatis | pemotongan di batas kata + tes |
| Harakat yatim dianggap awal kata | tokenizer menolak tanda kombinasi sebagai awal kata |
| `usePathname()` di luar `<Suspense>` memblokir prerender | header dibungkus Suspense |
| Segmen admin di-drop saat validasi navigasi | halaman anak selalu dirender |
| Kontras warna (axe): teks redup 2,7–3,0:1, aksen 3,3:1 | token `--subtle` & `--accent` digelapkan (≥4,8:1) |
| Overflow horizontal 38 px pada lebar 320 px | `min-w-0`/`shrink-0` pada form pencarian-dalam-hasil |
| `aria-pressed` tidak sah pada tautan faset | `aria-current` + teks pembaca layar |
| Tes login lolos palsu (regex `/admin$` cocok dengan `/login?next=/admin`) | tes menunggu judul Dashboard |
| Indeks kosong setelah restore tidak dibangun ulang | deteksi indeks kosong saat start |
| Faset & NEAR lambat pada hasil besar | lihat `BENCHMARK_RESULTS.md` |

## Menjalankan Playwright

Prasyarat: backend (`:8080`) + frontend dev (`:3001` atau set `E2E_BASE_URL`), dataset
contoh, dan `frontend/.env.test.local` berisi `E2E_ADMIN_EMAIL`/`E2E_ADMIN_PASSWORD`
(akun uji lokal; buat dengan `maktab-server create-admin`). Uji responsif mencakup lebar
320, 360, 390, 430, 768, 1024, 1280, 1440, 1920 px pada beranda, hasil pencarian,
daftar buku, pencarian lanjutan, dan pembaca. Uji axe memeriksa WCAG 2.0/2.1/2.2 A–AA
(gagal bila ada pelanggaran *serious/critical*).

Belum tersedia: visual regression berbasis snapshot piksel, stress test di lingkungan
server terpisah, uji Docker Compose (Docker tidak tersedia di mesin pengembangan).
