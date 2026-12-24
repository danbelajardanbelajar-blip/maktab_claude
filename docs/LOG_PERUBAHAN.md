# Log Perubahan Rinci

Dibuat oleh `scripts/catat_perubahan.py`. Ringkasan per versi ada di `CHANGELOG.md`.
Nomor baris mengacu pada versi berkas di commit entri tersebut, dan waktu berkas
adalah waktu simpan terakhir di komputer penyunting.

<!-- entri terbaru di bawah baris ini -->

## 2026-12-25 02:56:38 +0700 — Indeks produksi dibangun ulang tanpa salinan

**Alasan:** Jumlah hasil dan faset membengkak karena indeks lama memuat 3-4 salinan per halaman

**Verifikasi:** Situs langsung: 17.414.590 dokumen, 60/60 kartu unik, total hadis 8.829 menjadi 2.942, tetap sama setelah restart. Hanya dokumen yang berubah, tes kode tidak dijalankan ulang

- **`BENCHMARK_RESULTS.md`** (diubah, disimpan 2026-12-25 02:56:37)
  - baris 376–390 (+15/−0) · `## Indeks diperluas aktif, 23 Desember 2026`
- **`CHANGELOG.md`** (diubah, disimpan 2026-12-25 02:56:37)
  - baris 10–11 (+2/−0) · `### Diperbaiki`
- **`KNOWN_ISSUES.md`** (diubah, disimpan 2026-12-25 02:56:37)
  - baris 31–33 (+3/−6) · `## Koleksi Syamilah ('SHAMELA_DB')`
- **`PROJECT_STATUS.md`** (diubah, disimpan 2026-12-25 02:56:37)
  - baris 3–5 (+3/−2) · `# Status Proyek MAKTAB`

## 2026-12-25 00:27:28 +0700 — Nama fungsi di log perubahan; status pemasangan di server

**Alasan:** Bagian yang berubah harus menyebut fungsi, bukan hanya blok impl

**Verifikasi:** Diff engine.rs menampilkan nama fungsi; versi 07bd681 terpasang dan diuji di shamela.my.id, termasuk restart

- **`.gitattributes`** (diubah, disimpan 2026-12-25 00:18:40)
  - baris 7–12 (+6/−0) · `Caddyfile text eol=lf`
- **`KNOWN_ISSUES.md`** (diubah, disimpan 2026-12-25 00:27:28)
  - baris 32–33 (+2/−2) · `## Koleksi Syamilah ('SHAMELA_DB')`

## 2026-12-25 00:17:41 +0700 — Hasil pencarian dobel dan indeks tergandakan saat restart

**Alasan:** Commit saat server berhenti menghapus titik lanjut; log produksi: 0 → 17.414.590 → 34.829.180 → 52.271.769 dokumen

**Verifikasi:** cargo test (98 lolos), npm run lint, npm run build, smoke_shamela.py (semua lolos), uji browser dengan data produksi (7 kartu unik)

- **`CHANGELOG.md`** (diubah, disimpan 2026-12-25 00:17:41)
  - baris 6–14 (+9/−0)
- **`CLAUDE.md`** (diubah, disimpan 2026-12-25 00:16:08)
  - baris 38–47 (+10/−0) · `Windows: '.exe' yang sedang berjalan terkunci — hentikan server sebelum 'cargo`
- **`KNOWN_ISSUES.md`** (diubah, disimpan 2026-12-25 00:12:16)
  - baris 31–36 (+6/−0) · `Dilaporkan secara transparan sesuai prinsip proyek.`
- **`backend/crates/maktab-search/src/engine.rs`** (diubah, disimpan 2026-12-25 00:07:02)
  - baris 11–12 (+2/−1) · `use serde::Serialize;`
  - baris 15 (+1/−0) · `use std::sync::Mutex;`
  - baris 25–26 (+2/−0) · `pub const MAX_LIMIT: usize = 100;`
  - baris 143–144 (+2/−0) · `pub struct SearchEngine {`
  - baris 208 (+1/−1) · `impl SearchEngine {`
  - baris 217 (+1/−1) · `impl SearchEngine {`
  - baris 405–407 (+3/−1) · `impl SearchEngine {`
  - baris 410–415 (+6/−1) · `impl SearchEngine {`
  - baris 496–532 (+37/−0) · `impl SearchEngine {`
  - setelah baris 607 (+0/−2) · `impl SearchEngine {`
  - baris 610–631 (+22/−0) · `impl SearchEngine {`
  - baris 633–653 (+21/−19) · `impl SearchEngine {`
  - baris 655–656 (+2/−1) · `impl SearchEngine {`
- **`backend/crates/maktab-search/tests/search_modes.rs`** (diubah, disimpan 2026-12-25 00:07:02)
  - baris 420–454 (+35/−0) · `fn unsupported_scope_is_rejected() {`
- **`backend/crates/maktab-server/src/main.rs`** (diubah, disimpan 2026-12-25 00:08:16)
  - baris 259–265 (+7/−0) · `async fn build_shamela_state(cfg: Config, db: sqlx::PgPool, path: &std::path::Pa`
  - baris 366–372 (+7/−3) · `async fn serve(state: AppState) -> anyhow::Result<()> {`
- **`backend/crates/maktab-server/src/shamela/index.rs`** (diubah, disimpan 2026-12-25 00:07:02)
  - baris 37–40 (+4/−0) · `pub struct Progress {`
  - baris 42 (+1/−1) · `pub fn read_progress(engine: &SearchEngine) -> Progress {`
  - baris 47–57 (+11/−1) · `pub fn read_progress(engine: &SearchEngine) -> Progress {`
  - baris 294–297 (+4/−0) · `async fn index_into(state: &AppState, ctl: &JobCtl, engine: Arc<SearchEngine>, r`
  - baris 441–484 (+44/−0) · `mod tests {`
- **`frontend/src/app/search/page.tsx`** (diubah, disimpan 2026-12-25 00:07:02)
  - baris 283–286 (+4/−1) · `function ViewSwitch({ sp, view }: { sp: SP; view: string }) {`
- **`scripts/catat_perubahan.py`** (baru, disimpan 2026-12-25 00:16:08)
- **`scripts/lib-compose.sh`** (diubah, disimpan 2026-12-25 00:17:41)
  - baris 5–6 (+2/−0)
  - baris 18–20 (+3/−0) · `compose_cmd() {`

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
