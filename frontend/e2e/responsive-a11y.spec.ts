import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const WIDTHS = [320, 360, 390, 430, 768, 1024, 1280, 1440, 1920];
const PAGES = [
  "/",
  "/search?q=" + encodeURIComponent("الصلاة"),
  "/books",
  "/advanced",
  "/books/al-mukhtashar-at-tajribi-fil-fiqh-1/editions/e1/volume/1/page/5",
];

for (const w of WIDTHS) {
  test(`tanpa overflow horizontal pada lebar ${w}px`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: 900 });
    for (const p of PAGES) {
      await page.goto(p);
      await page.waitForLoadState("networkidle");
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow, `overflow di ${p} @${w}px`).toBeLessThanOrEqual(1);
    }
  });
}

for (const p of PAGES) {
  test(`aksesibilitas (axe, WCAG 2.2 AA) ${p.slice(0, 40)}`, async ({ page }) => {
    await page.goto(p);
    await page.waitForLoadState("networkidle");
    const r = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
    const serious = r.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
    expect(serious.map((v) => `${v.id}: ${v.nodes.length} node — ${v.help}`)).toEqual([]);
  });
}
