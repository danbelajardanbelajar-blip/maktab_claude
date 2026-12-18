import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

// Uji ujung-ke-ujung untuk koleksi Maktabah Syamilah (SHAMELA_DB, baca-saja).
// Jalankan: E2E_SOURCE=shamela E2E_BASE_URL=http://127.0.0.1:3180 npx playwright test

const EMAIL = process.env.E2E_ADMIN_EMAIL ?? "";
const PASSWORD = process.env.E2E_ADMIN_PASSWORD ?? "";

async function search(page: Page, q: string) {
  await page.goto("/search?q=" + encodeURIComponent(q));
  await expect(page.getByText(/segmen cocok/)).toBeVisible();
}

test("beranda menampilkan statistik koleksi Syamilah", async ({ page }) => {
  await page.goto("/");
  const stats = page.getByRole("region", { name: "Statistik koleksi" });
  await expect(stats).toContainText("30.725");
  await expect(stats).toContainText("Halaman");
  // "Jilid" muncul setelah hitungan jilid di latar selesai; tidak boleh berupa angka kosong/0.
  const text = await stats.innerText();
  expect(text).not.toMatch(/(^|\n)(–|0)\s*\n\s*Jilid/);
});

test("frasa langka ditemukan, disorot, dan dibuka di pembaca", async ({ page }) => {
  await search(page, '"تداخل النيات"');
  const first = page.locator("article").first();
  await expect(first.locator("mark.hl").first()).toBeVisible();
  await expect(page.getByRole("complementary").or(page.locator("aside")).first()).toContainText(/Kategori|KATEGORI/i);
  await first.getByRole("link").first().click();
  await expect(page).toHaveURL(/\/books\/\d+\/editions\/syamilah\/volume\/\d+\/page\/\d+/);
  const text = page.locator("[data-text-root]");
  await expect(text.locator("mark.hl").first()).toBeVisible();
  // Penanda tautan Syamilah tidak tampak, tetapi teks asli tidak diubah.
  expect(await text.innerText()).not.toContain("\u00ac");
});

test("judul kitab yang cocok tampil di atas hasil isi", async ({ page }) => {
  await search(page, "صحيح البخاري");
  const box = page.getByRole("region", { name: "Judul kitab yang cocok" });
  await expect(box).toBeVisible();
  await expect(box.getByRole("link").first()).toContainText("البخاري");
  await box.getByRole("link").first().click();
  await expect(page).toHaveURL(/\/books\/\d+$/);
});

test("pencarian lanjutan hanya menawarkan mode yang didukung indeks", async ({ page }) => {
  await page.goto("/advanced");
  const modes = page.getByRole("radiogroup", { name: "Mode pencocokan" });
  await expect(modes).toContainText("Abaikan harakat");
  await expect(modes).not.toContainText("Akar kata");
  await expect(modes).not.toContainText("Persis teks asli");
});

test("mode yang tidak didukung ditolak dengan pesan jelas (API)", async ({ request }) => {
  const r = await request.get("/api/search?q=" + encodeURIComponent("الصلاة") + "&mode=exact");
  expect(r.status()).toBe(400);
  expect((await r.json()).error.message).toContain("Gunakan mode Normal");
});

test("akhiran memakai kamus kata terbalik (cepat)", async ({ request }) => {
  const r = await request.get("/api/search?q=" + encodeURIComponent("*لاتين") + "&size=21");
  expect(r.ok()).toBeTruthy();
  const d = await r.json();
  expect(d.counts.segments).toBeGreaterThan(1000);
  expect(d.took.engine_ms).toBeLessThan(800);
});

test("halaman kitab menampilkan kartu kitab dan edisi Syamilah", async ({ page }) => {
  await page.goto("/books/4552");
  await expect(page.getByText("Kartu kitab")).toBeVisible();
  await expect(page.getByText("Edisi Maktabah Syamilah").first()).toBeVisible();
  await page.getByRole("link", { name: /Mulai membaca/ }).click();
  await expect(page.locator("[data-text-root]")).toBeVisible();
});

test("aksesibilitas & tanpa luapan horizontal pada 320 px", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  for (const url of ["/", "/search?q=" + encodeURIComponent("بيع العينة"), "/books/4552"]) {
    await page.goto(url);
    await page.waitForLoadState("networkidle");
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(overflow, url).toBeLessThanOrEqual(1);
    const res = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
    expect(res.violations.map((v) => `${v.id}: ${v.help}`), url).toEqual([]);
  }
});

test.describe("administrator (sumber baca-saja)", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  test("panel indeks menampilkan sumber Syamilah dan menu isi disembunyikan", async ({ page }) => {
    await page.goto("/login?next=/admin/index");
    await page.getByLabel("Email").fill(EMAIL);
    await page.getByLabel("Kata sandi").fill(PASSWORD);
    await page.getByRole("button", { name: "Masuk" }).click();
    await expect(page.getByRole("heading", { name: "Indeks pencarian" })).toBeVisible();
    await expect(page.getByText(/Sumber: Maktabah Syamilah/)).toBeVisible();
    const nav = page.getByRole("navigation", { name: "Menu administrator" });
    await expect(nav).toContainText("Indeks pencarian");
    await expect(nav).not.toContainText("Import & ekspor");
    await expect(nav).not.toContainText("Buku & edisi");
  });
});
