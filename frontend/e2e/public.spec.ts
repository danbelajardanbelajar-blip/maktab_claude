import { expect, test } from "@playwright/test";

// Memerlukan backend + dataset contoh (scripts/generate_samples.py).

test("beranda: kotak pencarian siap pakai dan Ctrl+K memfokuskan", async ({ page }) => {
  await page.goto("/");
  const box = page.getByRole("combobox", { name: "Kata kunci pencarian" });
  await expect(box).toBeVisible();
  await expect(page.getByText("Judul", { exact: true })).toBeVisible();
  await page.locator("body").click({ position: { x: 5, y: 300 } });
  await page.keyboard.press("Control+k");
  await expect(box).toBeFocused();
});

test("pencarian frasa Arab tanpa harakat menyorot teks asli berharakat", async ({ page }) => {
  await page.goto("/");
  const box = page.getByRole("combobox", { name: "Kata kunci pencarian" });
  await box.fill('"صلاة الحاجة"');
  await box.press("Enter");
  await expect(page).toHaveURL(/\/search\?q=/);
  await expect(page.getByText(/segmen cocok/)).toBeVisible();
  const marks = page.locator("article mark.hl");
  await expect(marks.first()).toBeVisible();
  // Highlight memuat harakat (teks asli), bukan bentuk ternormalisasi.
  const texts = await marks.allTextContents();
  expect(texts.some((t) => /[ً-ْ]/.test(t))).toBeTruthy();
});

test("filter faset dan URL dapat dibagikan", async ({ page }) => {
  await page.goto("/search?q=" + encodeURIComponent("الصلاة"));
  const before = await page.getByText(/segmen cocok/).textContent();
  const facet = page.locator("aside a[data-facet]").first();
  await facet.click();
  await expect(page).toHaveURL(/(category|book|author)=/);
  await expect(page.locator("a", { hasText: "Hapus semua filter" })).toBeVisible();
  expect(before).toBeTruthy();
});

test("query tidak valid menampilkan posisi kesalahan", async ({ page }) => {
  await page.goto("/search?q=" + encodeURIComponent("(الصلاة"));
  await expect(page.getByRole("alert")).toContainText("Tanda kurung");
});

test("pembaca: membuka hasil, highlight, navigasi halaman, daftar isi", async ({ page }) => {
  await page.goto("/search?q=" + encodeURIComponent('"الجمع بين الصلاتين"'));
  await page.getByRole("link", { name: "Buka halaman" }).first().click();
  await expect(page).toHaveURL(/\/volume\/\d+\/page\/\d+/);
  await expect(page.locator("article mark.hl").first()).toBeVisible();
  const label = await page.locator("[aria-valuenow]").getAttribute("aria-valuenow");
  expect(Number(label)).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Daftar isi" }).click();
  await expect(page.getByRole("heading", { name: "Daftar isi" })).toBeVisible();
  await page.getByRole("button", { name: /Berikutnya/ }).click();
  await expect(page).toHaveURL(/page\/\d+/);
});

test("pencarian lanjutan menyusun query dan memvalidasinya", async ({ page }) => {
  await page.goto("/advanced");
  await page.getByLabel("Semua kata berikut").fill("الصلاة");
  await page.getByLabel("Tidak mengandung kata berikut").fill("الجمعة");
  await expect(page.getByText("Sintaks valid")).toBeVisible();
  await page.getByRole("button", { name: "Cari", exact: true }).click();
  await expect(page).toHaveURL(/q=/);
  await expect(page.getByText(/segmen cocok/)).toBeVisible();
});

test("halaman buku: edisi berbeda ditampilkan terpisah", async ({ page }) => {
  await page.goto("/books");
  await page.getByRole("link", { name: /المختصر التجريبي/ }).first().click();
  await expect(page.getByText(/Edisi & versi tahqiq \(2\)/)).toBeVisible();
});

test("SEO: robots dan sitemap hanya konten publik", async ({ request }) => {
  const robots = await (await request.get("/robots.txt")).text();
  expect(robots).toContain("Disallow: /search");
  const sitemap = await (await request.get("/sitemap.xml")).text();
  expect(sitemap).toContain("/books/");
});
