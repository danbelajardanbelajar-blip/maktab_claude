import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

// Uji ujung-ke-ujung untuk koleksi Maktabah Syamilah (SHAMELA_DB, baca-saja).
// Jalankan: E2E_SOURCE=shamela E2E_BASE_URL=http://127.0.0.1:3180 npx playwright test

const EMAIL = process.env.E2E_ADMIN_EMAIL ?? "";
const PASSWORD = process.env.E2E_ADMIN_PASSWORD ?? "";

/**
 * Buka halaman lalu tunggu React selesai memasang konten yang dialirkan
 * (streaming). React menunda pemasangan ke frame berikutnya (antrean $RB);
 * sebelum itu konten sempat ada di wadah tersembunyi dan di halaman sekaligus.
 */
async function open(page: Page, url: string) {
  await page.goto(url);
  await page.waitForFunction(() => {
    const w = window as unknown as { $RB?: unknown[] };
    return !w.$RB || w.$RB.length === 0;
  });
}

async function search(page: Page, q: string) {
  await open(page, "/search?q=" + encodeURIComponent(q));
  await expect(page.getByText(/segmen cocok/)).toBeVisible();
}

test("beranda menampilkan statistik koleksi Syamilah", async ({ page }) => {
  await open(page, "/");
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

test("pencarian lanjutan hanya menawarkan mode yang didukung indeks", async ({ page, request }) => {
  const supported: string[] = (await (await request.get("/api/settings")).json()).source.modes;
  await open(page, "/advanced");
  const modes = page.getByRole("radiogroup", { name: "Mode pencocokan" });
  await expect(modes).toContainText("Abaikan harakat");
  for (const [mode, label] of [["exact", "Persis teks asli"], ["stem", "Bentuk dasar"], ["root", "Akar kata"]]) {
    if (supported.includes(mode)) await expect(modes).toContainText(label);
    else await expect(modes).not.toContainText(label);
  }
});

test("mode harakat persis, stem, akar: berfungsi, atau ditolak jelas bila indeks ramping (API)", async ({ request }) => {
  const supported: string[] = (await (await request.get("/api/settings")).json()).source.modes;
  const get = (mode: string) => request.get("/api/search?q=" + encodeURIComponent("الْعِلْمُ") + "&mode=" + mode);
  if (!supported.includes("exact")) {
    const r = await get("exact");
    expect(r.status()).toBe(400);
    expect((await r.json()).error.message).toContain("Gunakan mode Normal");
    return;
  }
  const n: number[] = [];
  for (const mode of ["exact", "normalized", "stem", "root"]) {
    const r = await get(mode);
    expect(r.ok(), mode).toBeTruthy();
    n.push((await r.json()).counts.segments);
  }
  expect(n[0]).toBeGreaterThan(0);
  expect(n, "setiap mode lebih luas dari sebelumnya").toEqual([...new Set(n)].sort((a, b) => a - b));
});

test("mode stem & akar: catatan kaki dinonaktifkan di formulir dan ditolak API", async ({ page, request }) => {
  const supported: string[] = (await (await request.get("/api/settings")).json()).source.modes;
  test.skip(!supported.includes("stem"), "indeks ramping");
  for (const mode of ["stem", "root"]) {
    const r = await request.get("/api/search?q=" + encodeURIComponent("الصلاة") + `&mode=${mode}&scope=foot`);
    expect(r.status(), mode).toBe(400);
    expect((await r.json()).error.message).toContain("hanya mencari di isi halaman");
  }
  await open(page, "/advanced?q=" + encodeURIComponent("الصلاة"));
  const foot = page.getByRole("checkbox", { name: /^Catatan kaki/ });
  await expect(foot).toBeChecked();
  await page.getByText("Bentuk dasar", { exact: true }).click();
  await expect(foot).toBeDisabled();
  await expect(foot).not.toBeChecked();
  // Kembali ke mode Normal memulihkan pilihan semula.
  await page.getByText("Abaikan harakat", { exact: true }).click();
  await expect(foot).toBeEnabled();
  await expect(foot).toBeChecked();
  await page.getByText("Bentuk dasar", { exact: true }).click();
  await page.locator("main form button[type=submit]").last().click();
  await expect(page).toHaveURL(/mode=stem/);
  expect(new URL(page.url()).searchParams.get("scope")).toBe("body");
  await expect(page.locator("mark.hl").first()).toBeVisible();
});

test("akhiran memakai kamus kata terbalik (cepat)", async ({ request }) => {
  const r = await request.get("/api/search?q=" + encodeURIComponent("*لاتين") + "&size=21");
  expect(r.ok()).toBeTruthy();
  const d = await r.json();
  expect(d.counts.segments).toBeGreaterThan(1000);
  expect(d.took.engine_ms).toBeLessThan(800);
});

test("halaman kitab menampilkan kartu kitab dan edisi Syamilah", async ({ page }) => {
  await open(page, "/books/4552");
  await expect(page.getByText("Kartu kitab")).toBeVisible();
  await expect(page.getByText("Edisi Maktabah Syamilah").first()).toBeVisible();
  await page.getByRole("link", { name: /Mulai membaca/ }).click();
  await expect(page.locator("[data-text-root]")).toBeVisible();
});

test("aksesibilitas & tanpa luapan horizontal (320, 768, 1024 px)", async ({ page }) => {
  test.setTimeout(240_000); // 21 halaman × 3 lebar
  for (const w of [320, 768, 1024])
  for (const url of ["/", "/search?q=" + encodeURIComponent("بيع العينة"), "/books/4552", "/books/4552/editions/syamilah/volume/2/page/18", "/quran", "/quran/1", "/narrators", "/narrators/100"]) {
    await page.setViewportSize({ width: w, height: 800 });
    await open(page, url);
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
  await open(page, "/quran");
  await expect(page.getByRole("link", { name: /البقرة/ })).toBeVisible();
  await open(page, "/quran/1");
  await expect(page.getByRole("heading", { name: /الفاتحة/ })).toBeVisible();
  await expect(page.locator("main #ayah-7")).toBeVisible();
  await open(page, "/quran?q=" + encodeURIComponent('"الصراط المستقيم"'));
  await expect(page.getByText(/ayat cocok/)).toBeVisible();
  await expect(page.locator("mark.hl").first()).toBeVisible();
  // Harakat persis: tanpa harakat tidak cocok dengan teks berharakat.
  const r = await page.request.get("/api/quran/search?q=" + encodeURIComponent("الرحمن") + "&mode=exact");
  expect((await r.json()).total).toBe(0);
});

test("perawi: cari, saring tingkatan, buka biografi dengan guru & murid", async ({ page }) => {
  await open(page, "/narrators?q=" + encodeURIComponent("الزهري"));
  await expect(page.getByText(/perawi$/).first()).toBeVisible();
  await page.locator("main a[href^='/narrators/']").first().click();
  await expect(page.getByRole("heading", { name: /Guru/ })).toBeVisible();
  await expect(page.getByRole("heading", { name: /Murid/ })).toBeVisible();
  await open(page, "/narrators");
  await page.getByRole("navigation", { name: "Saring menurut tingkatan" }).getByRole("link").nth(1).click();
  await expect(page).toHaveURL(/rank=/);
});

test("pembaca menampilkan tautan matan → syarah", async ({ page, request }) => {
  const p = await (await request.get("/api/editions/1681/page?seq=9")).json();
  await open(page, `/read/${p.id}`);
  const nav = page.getByRole("navigation", { name: "Halaman terkait matan dan syarah" });
  await expect(nav).toBeVisible();
  await nav.getByRole("link").first().click();
  await expect(page).toHaveURL(/\/books\/1673\//);
});

test.describe("pembaca modern", () => {
  test("mode imersif, popover catatan kaki, pintasan, riwayat tanpa reload", async ({ page, request }) => {
    const p = await (await request.get("/api/editions/103250/page?seq=6")).json();
    await open(page, `/read/${p.id}`);
    await expect(page).toHaveURL(/\/books\/103250\/editions\/syamilah\/volume\/1\/page\/6/);
    // Header situs disembunyikan; bilah pembaca & navigasi mengambang tampil.
    await expect(page.getByRole("navigation", { name: "Navigasi utama" })).toHaveCount(0);
    await expect(page.getByRole("navigation", { name: "Navigasi cepat halaman" })).toBeVisible();
    // Popover catatan kaki.
    await page.getByRole("button", { name: "Catatan kaki 1" }).click();
    const pop = page.getByRole("dialog", { name: "Catatan kaki 1" });
    await expect(pop).toBeVisible();
    await expect(pop).toContainText(/\S{3,}/);
    await page.keyboard.press("Escape");
    await expect(pop).toBeHidden();
    // Pintasan: "?" bantuan, "t" daftar isi + saringan.
    await page.keyboard.press("?");
    await expect(page.getByRole("dialog", { name: "Pintasan keyboard" })).toBeVisible();
    await page.keyboard.press("Escape");
    await page.keyboard.press("t");
    await expect(page.getByRole("heading", { name: "Daftar isi" })).toBeVisible();
    await page.keyboard.press("Escape");
    // Pindah halaman tanpa memuat ulang dokumen; tombol Back juga tanpa reload.
    await page.evaluate(() => ((window as unknown as { __noReload: number }).__noReload = 1));
    await page.getByRole("button", { name: "Halaman berikutnya" }).click();
    await expect(page).toHaveURL(/\/page\/7/);
    await page.goBack();
    await expect(page).toHaveURL(/\/page\/6/);
    await expect(page.getByRole("button", { name: "Catatan kaki 1" })).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as { __noReload?: number }).__noReload)).toBe(1);
  });

  test("penggeser halaman melompat ke halaman terakhir", async ({ page, request }) => {
    const p = await (await request.get("/api/editions/103250/page?seq=6")).json();
    await open(page, `/read/${p.id}`);
    const slider = page.getByRole("slider", { name: "Lompat ke halaman" });
    await slider.focus();
    await page.keyboard.press("End");
    await expect(page).not.toHaveURL(/\/page\/6$/);
    await expect(page.getByRole("button", { name: "Halaman berikutnya" })).toBeDisabled();
  });

  test("geser di layar sentuh berpindah halaman (arah baca kanan-ke-kiri)", async ({ browser, request }) => {
    const p = await (await request.get("/api/editions/103250/page?seq=6")).json();
    const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    const page = await ctx.newPage();
    await open(page, `/read/${p.id}`);
    await page.locator("article").first().waitFor();
    const swipe = async (dx: number) =>
      page.evaluate((d) => {
        const el = document.querySelector("article")!.parentElement!;
        const mk = (x: number) => new Touch({ identifier: 1, target: el, clientX: x, clientY: 400 });
        el.dispatchEvent(new TouchEvent("touchstart", { bubbles: true, touches: [mk(200)], changedTouches: [mk(200)] }));
        el.dispatchEvent(new TouchEvent("touchend", { bubbles: true, touches: [], changedTouches: [mk(200 + d)] }));
      }, dx);
    await swipe(150); // RTL: geser ke kanan = berikutnya
    await expect(page).toHaveURL(/\/page\/7/);
    await swipe(-150);
    await expect(page).toHaveURL(/\/page\/6/);
    // Bilah alat menyembunyikan diri saat menggulir ke bawah, muncul lagi saat ke atas.
    await page.mouse.wheel(0, 900);
    await expect(page.locator(".reader-bar")).toHaveAttribute("data-hidden", "true");
    await page.mouse.wheel(0, -400);
    await expect(page.locator(".reader-bar")).toHaveAttribute("data-hidden", "false");
    await ctx.close();
  });
});

test.describe("koleksi pribadi untuk kitab Syamilah", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  test("simpan kitab ke koleksi baru, tampil di halaman koleksi, lalu dihapus", async ({ page }) => {
    await open(page, "/login?next=/books/4552");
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
    await open(page, `/collections/${col.id}`);
    await expect(page.getByRole("heading", { name })).toBeVisible();
    await page.getByRole("button", { name: /dari koleksi/ }).first().click();
    await expect(page.getByText("Koleksi ini masih kosong")).toBeVisible();

    // Bersihkan: hapus koleksi uji (CSRF dari cookie).
    const csrf = (await page.context().cookies()).find((c) => c.name === "mk_csrf")?.value ?? "";
    const del = await page.request.delete(`/api/me/collections/${col.id}`, { headers: { "X-CSRF-Token": csrf } });
    expect(del.ok()).toBeTruthy();
  });
});

test.describe("highlight & catatan dari teks terpilih", () => {
  test.skip(!EMAIL || !PASSWORD, "Set E2E_ADMIN_EMAIL/E2E_ADMIN_PASSWORD di .env.test.local");

  /** Pilih `len` karakter pertama dari simpul teks panjang pertama di halaman lalu lepaskan mouse. */
  async function selectText(page: Page, len: number) {
    const picked = await page.evaluate((len) => {
      const root = document.querySelector("main article [data-text-root]");
      if (!root) return "";
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      let n: Node | null;
      while ((n = walker.nextNode())) {
        const t = n.textContent ?? "";
        const i = t.search(/\S/);
        if (i >= 0 && t.length - i > len + 2 && !n.parentElement?.closest("button, mark")) {
          const r = document.createRange();
          r.setStart(n, i);
          r.setEnd(n, i + len);
          const s = window.getSelection()!;
          s.removeAllRanges();
          s.addRange(r);
          n.parentElement!.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
          return s.toString();
        }
      }
      return "";
    }, len);
    expect(picked.length).toBe(len);
    return picked;
  }

  test("sorot teks, tetap ada setelah dimuat ulang, catatan dari seleksi, lalu dihapus", async ({ page }) => {
    const url = "/books/4552/editions/syamilah/volume/2/page/18";
    await open(page, "/login?next=" + encodeURIComponent(url));
    await page.getByLabel("Email").fill(EMAIL);
    await page.getByLabel("Kata sandi").fill(PASSWORD);
    await page.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(page).toHaveURL(new RegExp(url + "$"));
    await page.locator("main article [data-text-root]").first().waitFor();
    await page.waitForFunction(() => !(window as unknown as { $RB?: unknown[] }).$RB?.length);

    // Highlight hijau dari seleksi.
    const quote = await selectText(page, 12);
    const bar = page.getByRole("toolbar", { name: "Aksi teks terpilih" });
    await expect(bar).toBeVisible();
    await bar.getByRole("button", { name: "Highlight green" }).click();
    const mark = page.locator("main article mark.user-hl-green");
    await expect(mark).toHaveCount(1);
    await expect(mark).toHaveText(quote);

    // Tersimpan di server dengan offset yang sama: tampil lagi setelah dimuat ulang.
    await open(page, url);
    await expect(page.locator("main article mark.user-hl-green")).toHaveText(quote);

    // Catatan dari seleksi (prompt diisi lewat dialog).
    const noteBody = `catatan e2e ${Date.now() % 100000}`;
    page.once("dialog", (d) => d.accept(noteBody));
    await selectText(page, 8);
    await page.getByRole("toolbar", { name: "Aksi teks terpilih" }).getByRole("button", { name: "Catatan", exact: true }).click();
    await expect(page.getByText("Catatan disimpan")).toBeVisible();

    // Panel catatan menampilkan keduanya.
    await page.getByRole("button", { name: "Catatan & kutipan" }).click();
    const panel = page.getByRole("complementary").or(page.getByRole("dialog")).filter({ hasText: "Highlight" }).first();
    await expect(panel.getByText(noteBody)).toBeVisible();
    await expect(panel.getByText(quote)).toBeVisible();

    // Hapus highlight lewat panel (konfirmasi).
    page.once("dialog", (d) => d.accept());
    await panel.getByRole("button", { name: "Hapus highlight" }).click();
    await expect(page.locator("main article mark.user-hl-green")).toHaveCount(0);

    // Bersihkan catatan uji lewat API.
    const csrf = (await page.context().cookies()).find((c) => c.name === "mk_csrf")?.value ?? "";
    const notes = (await (await page.request.get("/api/me/notes")).json()) as { items?: { id: number; body: string }[] } | { id: number; body: string }[];
    const list = Array.isArray(notes) ? notes : (notes.items ?? []);
    const mine = list.filter((n) => n.body === noteBody);
    expect(mine.length).toBe(1);
    for (const n of mine) {
      expect((await page.request.delete(`/api/me/notes/${n.id}`, { headers: { "X-CSRF-Token": csrf } })).ok()).toBeTruthy();
    }
    const hls = (await (await page.request.get("/api/me/highlights")).json()) as { items?: { quote: string }[] } | { quote: string }[];
    const hlList = Array.isArray(hls) ? hls : (hls.items ?? []);
    expect(hlList.filter((h) => h.quote === quote).length).toBe(0);
  });
});

test.describe("keamanan: Content-Security-Policy", () => {
  test("tanpa 'unsafe-inline' untuk skrip, nonce berbeda tiap permintaan, tanpa pelanggaran", async ({ page, request }) => {
    const a = (await request.get("/books")).headers()["content-security-policy"] ?? "";
    const b = (await request.get("/books")).headers()["content-security-policy"] ?? "";
    const script = a.split(";").find((d) => d.trim().startsWith("script-src")) ?? "";
    expect(script).toContain("'nonce-");
    expect(script).not.toContain("unsafe-inline");
    expect(a).not.toBe(b);
    const violations: string[] = [];
    page.on("console", (m) => {
      if (m.type() === "error" && /Content Security Policy/i.test(m.text())) violations.push(m.text());
    });
    for (const url of ["/", "/books/4552/editions/syamilah/volume/2/page/18", "/login", "/help/search"]) {
      await open(page, url);
    }
    // Navigasi klien & interaksi tetap berjalan (skrip terhidrasi).
    await page.getByRole("link", { name: "Koleksi" }).first().click();
    await expect(page).toHaveURL(/\/books/);
    expect(violations).toEqual([]);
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

    await open(page, "/login?next=/me?tab=security");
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
    await open(page, "/login?next=/me?tab=security");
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
    await open(page, "/login?next=/admin/index");
    await page.getByLabel("Email").fill(EMAIL);
    await page.getByLabel("Kata sandi").fill(PASSWORD);
    await page.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Indeks pencarian" })).toBeVisible();
    await expect(page.getByText(/Sumber: Maktabah Syamilah/)).toBeVisible();
    const nav = page.getByRole("navigation", { name: "Menu administrator" });
    await expect(nav).toContainText("Indeks pencarian");
    await expect(nav).not.toContainText("Import & ekspor");
    await expect(nav).not.toContainText("Buku & edisi");
    // Status pembangunan indeks baru ditampilkan bila sedang berjalan.
    const idx = await (await page.request.get("/api/admin/index")).json();
    if (idx.source?.pending) await expect(page.getByText(/sedang dibangun/)).toBeVisible();
    else if (!idx.source?.extended) await expect(page.getByRole("button", { name: "Bangun indeks diperluas" })).toBeVisible();
  });
});
