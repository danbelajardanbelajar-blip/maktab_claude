import { expect, test, type Page } from "@playwright/test";

// Regresi visual: tangkapan layar halaman utama dibandingkan dengan snapshot
// yang di-commit (e2e/__screenshots__). Bagian yang berubah sendiri (angka
// statistik, waktu, progres indeks) disamarkan.
//
// Perbarui snapshot setelah perubahan tampilan yang disengaja:
//   E2E_SOURCE=shamela E2E_BASE_URL=http://localhost:3180 npx playwright test visual --update-snapshots
// Tinjau dulu perbedaannya di laporan HTML (npx playwright show-report).

async function settle(page: Page, url: string) {
  await page.goto(url);
  await page.waitForFunction(() => !(window as unknown as { $RB?: unknown[] }).$RB?.length);
  await page.evaluate(() => document.fonts.ready);
  await page.waitForLoadState("networkidle");
  // Tanpa kursor berkedip & tanpa transisi.
  await page.addStyleTag({ content: "*,*::before,*::after{transition:none!important;animation:none!important;caret-color:transparent!important}" });
}

const shot = { fullPage: false, animations: "disabled" as const, maxDiffPixelRatio: 0.01 };

const PAGES: { name: string; url: string; mask?: string[] }[] = [
  { name: "beranda", url: "/", mask: ["[data-dynamic]", ".tabular-nums"] },
  { name: "pembaca", url: "/books/4552/editions/syamilah/volume/2/page/18" },
  { name: "kitab", url: "/books/4552", mask: [".tabular-nums"] },
  { name: "quran-fatihah", url: "/quran/1" },
  { name: "panduan-pencarian", url: "/help/search" },
  { name: "masuk", url: "/login" },
];

for (const theme of ["terang", "gelap"] as const) {
  test.describe(`tema ${theme}`, () => {
    test.use({ colorScheme: theme === "gelap" ? "dark" : "light" });
    for (const p of PAGES) {
      test(p.name, async ({ page }) => {
        await settle(page, p.url);
        await expect(page).toHaveScreenshot(`${p.name}-${theme}.png`, {
          ...shot,
          mask: (p.mask ?? []).map((m) => page.locator(m)),
        });
      });
    }
  });
}

test("pembaca di HP (375 px)", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await settle(page, "/books/4552/editions/syamilah/volume/2/page/18");
  await expect(page).toHaveScreenshot("pembaca-hp.png", shot);
});
