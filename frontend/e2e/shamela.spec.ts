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

test("aksesibilitas & tanpa luapan horizontal (320, 768, 1024 px)", async ({ page }) => {
  test.setTimeout(240_000); // 21 halaman × 3 lebar
  for (const w of [320, 768, 1024])
  for (const url of ["/", "/search?q=" + encodeURIComponent("بيع العينة"), "/books/4552", "/quran", "/quran/1", "/narrators", "/narrators/100"]) {
    await page.setViewportSize({ width: w, height: 800 });
    await page.goto(url);
    await page.waitForLoadState("networkidle");
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(overflow, `${url} @${w}`).toBeLessThanOrEqual(1);
    const res = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
    expect(res.violations.map((v) => `${v.id}: ${v.help}`), `${url} @${w}`).toEqual([]);
  }
});

test("daftar kitab dapat difilter lewat kartu kitab (penerbit)", async ({ request }) => {
  const r = await request.get("/api/books?size=5&q=" + encodeURIComponent("دار الكتب العلمية"));
  const d = await r.json();
  expect(d.total).toBeGreaterThan(100);
  const a = await (await request.get("/api/authors?size=5&q=" + encodeURIComponent("الشافعي"))).json();
  expect(a.total).toBeGreaterThan(0);
});

test("Al-Qur'an: daftar surah, baca surah, cari ayat dengan sorotan", async ({ page }) => {
  await page.goto("/quran");
  await expect(page.getByRole("link", { name: /البقرة/ })).toBeVisible();
  await page.goto("/quran/1");
  await expect(page.getByRole("heading", { name: /الفاتحة/ })).toBeVisible();
  await expect(page.locator("main #ayah-7")).toBeVisible();
  await page.goto("/quran?q=" + encodeURIComponent('"الصراط المستقيم"'));
  await expect(page.getByText(/ayat cocok/)).toBeVisible();
  await expect(page.locator("mark.hl").first()).toBeVisible();
  // Harakat persis: tanpa harakat tidak cocok dengan teks berharakat.
  const r = await page.request.get("/api/quran/search?q=" + encodeURIComponent("الرحمن") + "&mode=exact");
  expect((await r.json()).total).toBe(0);
});

test("perawi: cari, saring tingkatan, buka biografi dengan guru & murid", async ({ page }) => {
  await page.goto("/narrators?q=" + encodeURIComponent("الزهري"));
  await expect(page.getByText(/perawi$/).first()).toBeVisible();
  await page.locator("main a[href^='/narrators/']").first().click();
  await expect(page.getByRole("heading", { name: /Guru/ })).toBeVisible();
  await expect(page.getByRole("heading", { name: /Murid/ })).toBeVisible();
  await page.goto("/narrators");
  await page.getByRole("navigation", { name: "Saring menurut tingkatan" }).getByRole("link").nth(1).click();
  await expect(page).toHaveURL(/rank=/);
});

test("pembaca menampilkan tautan matan → syarah", async ({ page, request }) => {
  const p = await (await request.get("/api/editions/1681/page?seq=9")).json();
  await page.goto(`/read/${p.id}`);
  const nav = page.getByRole("navigation", { name: "Halaman terkait matan dan syarah" });
  await expect(nav).toBeVisible();
  await nav.getByRole("link").first().click();
  await expect(page).toHaveURL(/\/books\/1673\//);
});

test.describe("koleksi pribadi untuk kitab Syamilah", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  test("simpan kitab ke koleksi baru, tampil di halaman koleksi, lalu dihapus", async ({ page }) => {
    await page.goto("/login?next=/books/4552");
    await page.getByLabel("Email").fill(EMAIL);
    await page.getByLabel("Kata sandi").fill(PASSWORD);
    await page.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(page).toHaveURL(/\/books\/4552$/);
    const name = `Uji e2e ${Date.now() % 100000}`;
    await page.getByRole("button", { name: "Simpan ke koleksi" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Nama koleksi baru").fill(name);
    await dialog.getByRole("button", { name: "Buat koleksi dan simpan" }).click();
    await expect(dialog.getByRole("button", { name }).first()).toHaveAttribute("aria-pressed", "true");

    const mine = (await (await page.request.get("/api/me/collections?book=4552")).json()) as { id: number; name: string; has_book: boolean }[];
    const col = mine.find((c) => c.name === name)!;
    expect(col.has_book).toBe(true);
    await page.goto(`/collections/${col.id}`);
    await expect(page.getByRole("heading", { name })).toBeVisible();
    await page.getByRole("button", { name: /dari koleksi/ }).first().click();
    await expect(page.getByText("Koleksi ini masih kosong")).toBeVisible();

    // Bersihkan: hapus koleksi uji (CSRF dari cookie).
    const csrf = (await page.context().cookies()).find((c) => c.name === "mk_csrf")?.value ?? "";
    const del = await page.request.delete(`/api/me/collections/${col.id}`, { headers: { "X-CSRF-Token": csrf } });
    expect(del.ok()).toBeTruthy();
  });
});

test.describe("passkey (WebAuthn)", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  test("daftarkan passkey lalu masuk tanpa kata sandi", async ({ page, request }) => {
    const settings = await (await request.get("/api/settings")).json();
    test.skip(!settings.auth?.passkey, "Passkey nonaktif (PUBLIC_BASE_URL harus memakai nama host)");
    // Authenticator virtual Chrome: kredensial resident + verifikasi pengguna otomatis.
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("WebAuthn.enable");
    await cdp.send("WebAuthn.addVirtualAuthenticator", {
      options: { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
    });

    await page.goto("/login?next=/me?tab=security");
    await page.getByLabel("Email").fill(EMAIL);
    await page.getByLabel("Kata sandi").fill(PASSWORD);
    await page.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Passkey" })).toBeVisible();
    const name = `Uji e2e ${Date.now() % 100000}`;
    await page.getByLabel("Nama passkey").fill(name);
    await page.getByRole("button", { name: "Tambah passkey" }).click();
    await expect(page.getByText(name)).toBeVisible();

    // Keluar (hapus sesi), lalu masuk lagi hanya dengan passkey.
    const csrf = (await page.context().cookies()).find((c) => c.name === "mk_csrf")?.value ?? "";
    await page.request.post("/api/auth/logout", { headers: { "X-CSRF-Token": csrf } });
    await page.context().clearCookies();
    await page.goto("/login?next=/me?tab=security");
    await page.getByRole("button", { name: "Masuk dengan passkey" }).click();
    await expect(page.getByRole("heading", { name: "Passkey" })).toBeVisible();
    await expect(page.getByText(/terakhir dipakai/)).toBeVisible();

    // Bersihkan: hapus passkey uji.
    page.once("dialog", (d) => d.accept());
    await page.getByRole("button", { name: `Hapus passkey ${name}` }).click();
    await expect(page.getByText(name)).toBeHidden();
  });
});

test.describe("administrator (sumber baca-saja)", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  test("panel indeks menampilkan sumber Syamilah dan menu isi disembunyikan", async ({ page }) => {
    await page.goto("/login?next=/admin/index");
    await page.getByLabel("Email").fill(EMAIL);
    await page.getByLabel("Kata sandi").fill(PASSWORD);
    await page.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Indeks pencarian" })).toBeVisible();
    await expect(page.getByText(/Sumber: Maktabah Syamilah/)).toBeVisible();
    const nav = page.getByRole("navigation", { name: "Menu administrator" });
    await expect(nav).toContainText("Indeks pencarian");
    await expect(nav).not.toContainText("Import & ekspor");
    await expect(nav).not.toContainText("Buku & edisi");
  });
});
