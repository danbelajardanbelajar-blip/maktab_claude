import { expect, test, type Page } from "@playwright/test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const EMAIL = process.env.E2E_ADMIN_EMAIL ?? "";
const PASSWORD = process.env.E2E_ADMIN_PASSWORD ?? "";

async function login(page: Page) {
  await page.goto("/login?next=/admin");
  await page.getByLabel("Email").fill(EMAIL);
  await page.getByLabel("Kata sandi").fill(PASSWORD);
  await page.getByRole("button", { name: "Masuk", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Dashboard" })).toBeVisible();
  await expect(page).toHaveURL(/\/admin$/);
}

test.describe("administrator", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  test("dashboard menampilkan statistik nyata", async ({ page }) => {
    await login(page);
    await expect(page.getByRole("heading", { name: "Dashboard" })).toBeVisible();
    await expect(page.getByText("Ukuran indeks")).toBeVisible();
  });

  test("edit teks halaman → revisi baru → terindeks → pulihkan", async ({ page, request }) => {
    await login(page);
    // Ambil halaman pertama edisi 3 (buku berbahasa Indonesia).
    await page.goto("/admin/editions/3");
    await page.getByRole("link", { name: "Edit" }).first().click();
    await expect(page.getByRole("heading", { name: /Halaman #/ })).toBeVisible();
    const editor = page.getByLabel("Teks halaman");
    const original = await editor.inputValue();
    const marker = `kataujie2e${Date.now() % 100000}`;
    await editor.fill(`${original}\n${marker}`);
    await page.getByLabel("Catatan revisi").fill("uji e2e");
    await page.getByRole("button", { name: /Simpan \(Ctrl\+S\)/ }).click();
    await expect(page.getByText(/Disimpan sebagai revisi baru/)).toBeVisible();
    // Indexing inkremental lewat outbox (beberapa detik).
    await expect
      .poll(async () => (await (await request.get(`/api/search?q=${marker}`)).json()).counts.segments, { timeout: 20_000 })
      .toBe(1);
    // Pulihkan revisi sebelumnya.
    page.once("dialog", (d) => d.accept());
    await page.getByRole("button", { name: /Pulihkan revisi/ }).first().click();
    await expect(page.getByText("Revisi dipulihkan")).toBeVisible();
    await expect(editor).toHaveValue(original);
    await expect
      .poll(async () => (await (await request.get(`/api/search?q=${marker}`)).json()).counts.segments, { timeout: 20_000 })
      .toBe(0);
  });

  test("draf autosave ditawarkan lewat banner; undo/redo berfungsi", async ({ page }) => {
    await login(page);
    await page.goto("/admin/editions/3");
    await page.getByRole("link", { name: "Edit" }).first().click();
    await expect(page.getByRole("heading", { name: /Halaman #/ })).toBeVisible();
    const editor = page.getByLabel("Teks halaman");
    const original = await editor.inputValue();
    // Ketik → autosave lokal (debounce 800 ms) → muat ulang halaman.
    await editor.fill(`${original}\ndraf-uji`);
    await page.waitForTimeout(1200);
    await page.reload();
    const banner = page.getByText("Ditemukan draf yang belum disimpan");
    await expect(banner).toBeVisible();
    await expect(editor).toHaveValue(original);
    await page.getByRole("button", { name: "Pulihkan draf" }).click();
    await expect(banner).toBeHidden();
    await expect(editor).toHaveValue(`${original}\ndraf-uji`);
    // Undo kembali ke teks asli, redo ke draf.
    await page.getByRole("button", { name: /Urungkan|Undo/ }).first().click();
    await expect(editor).toHaveValue(original);
    await page.getByRole("button", { name: /Ulangi|Redo/ }).first().click();
    await expect(editor).toHaveValue(`${original}\ndraf-uji`);
    // Buang draf: setelah dimuat ulang tidak ada banner dan teks kembali asli.
    await page.reload();
    await page.getByRole("button", { name: "Buang" }).click();
    await page.reload();
    await expect(page.getByLabel("Teks halaman")).toHaveValue(original);
    await expect(page.getByText("Ditemukan draf yang belum disimpan")).toBeHidden();
  });

  test("audit log mencatat perubahan teks", async ({ page }) => {
    await login(page);
    await page.goto("/admin/audit");
    await expect(page.getByText("page.update").first()).toBeVisible();
  });

  test("impor berkas SQLite nyata: pemetaan otomatis → pratinjau → import → rollback", async ({ page }) => {
    // Berkas SQLite sungguhan dengan nama kolom gaya Syamilah (part/page/nass/hamesh).
    const dir = mkdtempSync(join(tmpdir(), "maktab-e2e-"));
    const file = join(dir, `uji-sqlite-${Date.now() % 100000}.sqlite`);
    const db = new DatabaseSync(file);
    db.exec(`CREATE TABLE pages (id INTEGER PRIMARY KEY, part INTEGER, page INTEGER, nass TEXT, hamesh TEXT, title TEXT);
      INSERT INTO pages VALUES (1, 1, 1, 'بسم الله الرحمن الرحيم مقدمة كتاب الاختبار', '(1) حاشية الاختبار', 'المقدمة');
      INSERT INTO pages VALUES (2, 1, 2, 'الحمد لله رب العالمين والصلاة والسلام', NULL, NULL);
      INSERT INTO pages VALUES (3, 2, 1, 'الجزء الثاني من كتاب الاختبار', NULL, 'باب ثان');`);
    db.close();
    try {
      await login(page);
      await page.goto("/admin/imports");
      await page.locator('input[type="file"]').setInputFiles(file);
      await expect(page).toHaveURL(/\/admin\/imports\/\d+$/, { timeout: 30_000 });
      // Pratinjau tanpa mengisi pemetaan: deteksi otomatis.
      await expect(page.getByText(/Pemetaan SQLite: tabel pages, teks nass, jilid part, halaman page/)).toBeVisible({ timeout: 30_000 });
      await expect(page.getByText("بسم الله الرحمن الرحيم مقدمة كتاب الاختبار")).toBeVisible();
      await expect(page.getByLabel("SQLite: kolom teks")).toBeVisible();

      await page.getByLabel("Judul *").fill("كتاب اختبار SQLite e2e");
      await page.getByRole("button", { name: "Konfirmasi & import" }).click();
      await expect(page.getByRole("heading", { name: "Import berhasil" })).toBeVisible({ timeout: 60_000 });
      await expect(page.getByText(/2 jilid · 3 halaman · .* 1 catatan kaki/)).toBeVisible();

      // Bersihkan: rollback (konfirmasi).
      page.once("dialog", (d) => d.accept());
      await page.getByRole("button", { name: "Rollback import" }).click();
      await expect(page.getByText("Import ini telah di-rollback.")).toBeVisible();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  test("CSRF: permintaan mutasi tanpa token ditolak", async ({ page }) => {
    await login(page);
    const status = await page.evaluate(async () => {
      const r = await fetch("/api/me/bookmarks", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ page_id: 1 }) });
      return r.status;
    });
    expect(status).toBe(403);
  });
});
