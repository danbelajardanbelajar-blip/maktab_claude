# Log Perubahan Rinci

Dibuat oleh `scripts/catat_perubahan.py`. Ringkasan per versi ada di `CHANGELOG.md`.
Nomor baris mengacu pada versi berkas di commit entri tersebut, dan waktu berkas
adalah waktu simpan terakhir di komputer penyunting.

<!-- entri terbaru di bawah baris ini -->

## 2026-12-25 00:17:26 +0700 — Mode pencarian menolak cakupan yang tidak didukung; alat ukur mode

**Alasan:** Pekerjaan 23 Desember yang belum di-commit

**Verifikasi:** cargo test (98 lolos), npm run lint, npm run build, smoke_shamela.py (semua lolos)

- **`BENCHMARK_RESULTS.md`** (diubah, disimpan 2026-12-23 00:39:36)
  - baris 325–375 (+51/−0) · `Web Vitals setelah CSP nonce, dengan job indeks dijeda:`
- **`CHANGELOG.md`** (diubah, disimpan 2026-12-25 00:12:16)
  - baris 3–14 (+12/−0)
- **`KNOWN_ISSUES.md`** (diubah, disimpan 2026-12-25 00:12:16)
  - baris 25–27 (+3/−3) · `Dilaporkan secara transparan sesuai prinsip proyek.`
  - baris 31–35 (+5/−0) · `Dilaporkan secara transparan sesuai prinsip proyek.`
  - baris 37–38 (+2/−4) · `Dilaporkan secara transparan sesuai prinsip proyek.`
- **`PROJECT_STATUS.md`** (diubah, disimpan 2026-12-23 04:46:46)
  - baris 3 (+1/−1)
  - baris 26–27 (+2/−2) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 43 (+1/−2) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 45 (+1/−6) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 47–50 (+4/−1) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 54–58 (+5/−4) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 63 (+1/−1) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 71 (+1/−1) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
  - baris 83–85 (+3/−2) · `berupa nama host (bukan IP) supaya passkey bisa dipakai.`
- **`backend/crates/maktab-search/src/build.rs`** (diubah, disimpan 2026-12-23 04:35:08)
  - baris 97–101 (+5/−1) · `impl Builder<'_> {`
  - baris 114–127 (+14/−1) · `impl Builder<'_> {`
- **`backend/crates/maktab-search/tests/search_modes.rs`** (diubah, disimpan 2026-12-25 00:07:02)
  - baris 398–419 (+22/−0) · `fn lean_extended_supports_exact_stem_root() {`
- **`bench/modes.py`** (baru, disimpan 2026-12-23 00:36:08)
- **`bench/results/modes-shamela-20261223.txt`** (baru, disimpan 2026-12-23 00:37:07)
- **`bench/results/web-vitals-ext-20261223.txt`** (baru, disimpan 2026-12-23 00:39:14)
- **`docs/API.md`** (diubah, disimpan 2026-12-23 04:46:46)
  - baris 33–35 (+3/−1) · `pengguna login, kirim header 'X-CSRF-Token' bernilai cookie 'mk_csrf'.`
- **`docs/SHAMELA_SOURCE.md`** (diubah, disimpan 2026-12-23 00:39:36)
  - baris 64–65 (+2/−1) · `indeks di 'DATA_DIR/shamela/index'. Profil **ramping** dipilih karena ukuran kol`
- **`frontend/e2e/shamela.spec.ts`** (diubah, disimpan 2026-12-23 04:35:08)
  - baris 60–61 (+2/−1) · `test("judul kitab yang cocok tampil di atas hasil isi", async ({ page }) => {`
  - baris 65–68 (+4/−2) · `test("pencarian lanjutan hanya menawarkan mode yang didukung indeks", async ({ p`
  - baris 71–112 (+42/−4) · `test("pencarian lanjutan hanya menawarkan mode yang didukung indeks", async ({ p`
- **`frontend/src/components/advanced-form.tsx`** (diubah, disimpan 2026-12-23 04:35:08)
  - baris 72–75 (+4/−0) · `export function AdvancedForm({ categories, initial }: Props) {`
  - baris 96–97 (+2/−1) · `export function AdvancedForm({ categories, initial }: Props) {`
  - baris 182–184 (+3/−3) · `export function AdvancedForm({ categories, initial }: Props) {`
- **`scripts/check_modes.py`** (baru, disimpan 2026-12-23 00:33:17)
- **`scripts/smoke_shamela.py`** (diubah, disimpan 2026-12-23 00:35:54)
  - baris 20 (+1/−0) · `SRC = sys.argv[2] if len(sys.argv) > 2 else "D:/db/maktabah.db"`
  - baris 60–61 (+2/−1) · `def t_settings():`
  - baris 84–94 (+11/−3) · `def t_search(query, min_hits, max_engine_ms, **kw):`
  - baris 133 (+1/−1) · `print(f"Uji asap koleksi Syamilah \u2192 {BASE}")`
  - baris 141 (+1/−1) · `check("akhiran (kamus terbalik)", t_search("*لاتين", 1000, 1500))`
