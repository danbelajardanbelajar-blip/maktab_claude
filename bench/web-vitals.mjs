// Ukur Web Vitals (FCP, LCP, CLS) dan perkiraan INP di Chromium lewat Playwright.
//   node bench/web-vitals.mjs [base]          (bawaan http://127.0.0.1:3180)
// Profil: desktop (tanpa throttling) dan mobile-4G (390 px, RTT 150 ms,
// 1,6 Mbps turun, CPU diperlambat 4×). INP diperkirakan dari Event Timing
// (durasi interaksi terpanjang) untuk interaksi nyata: fokus & ketik di kotak
// pencarian, buka/tutup menu, dan klik tombol tema.
// Jalankan dari folder frontend (butuh @playwright/test terpasang):
//   cd frontend && node ../bench/web-vitals.mjs
import { createRequire } from "node:module";

// Paket diambil dari node_modules folder kerja (frontend).
const { chromium } = createRequire(process.cwd() + "/")("@playwright/test");

const BASE = process.argv[2] ?? "http://127.0.0.1:3180";
const PAGES = [
  "/",
  "/search?q=" + encodeURIComponent("بيع العينة"),
  "/books",
  "/books/4552",
  "/books/4552/editions/syamilah/volume/2/page/18",
];
const PROFILES = [
  { name: "desktop", viewport: { width: 1440, height: 900 }, cpu: 1, net: null },
  { name: "mobile-4G", viewport: { width: 390, height: 844 }, cpu: 4, net: { latency: 150, downloadThroughput: (1.6 * 1024 * 1024) / 8, uploadThroughput: (750 * 1024) / 8 } },
];
const RUNS = Number(process.env.RUNS ?? 3);

const INIT = () => {
  window.__v = { fcp: 0, lcp: 0, cls: 0, inp: 0 };
  new PerformanceObserver((l) => {
    for (const e of l.getEntries()) if (e.name === "first-contentful-paint") window.__v.fcp = e.startTime;
  }).observe({ type: "paint", buffered: true });
  new PerformanceObserver((l) => {
    for (const e of l.getEntries()) window.__v.lcp = e.startTime;
  }).observe({ type: "largest-contentful-paint", buffered: true });
  new PerformanceObserver((l) => {
    for (const e of l.getEntries()) if (!e.hadRecentInput) window.__v.cls += e.value;
  }).observe({ type: "layout-shift", buffered: true });
  new PerformanceObserver((l) => {
    for (const e of l.getEntries()) if (e.interactionId) window.__v.inp = Math.max(window.__v.inp, e.duration);
  }).observe({ type: "event", buffered: true, durationThreshold: 16 });
};

async function interact(page) {
  // Pembaca: popover catatan kaki, daftar isi (t), pindah halaman.
  const nextBtn = page.getByRole("button", { name: "Halaman berikutnya" });
  if (await nextBtn.count()) {
    const fn = page.locator(".fn-ref").first();
    if (await fn.count()) {
      await fn.click();
      await page.keyboard.press("Escape");
    }
    await page.keyboard.press("t");
    await page.keyboard.press("Escape");
    await nextBtn.click();
    await page.waitForTimeout(600);
    return;
  }
  const box = page.getByRole("combobox", { name: "Kata kunci pencarian" }).first();
  if (await box.count()) {
    await box.click();
    await page.keyboard.type("صلا", { delay: 80 });
    await page.keyboard.press("Escape");
  }
  const menu = page.getByRole("button", { name: "Menu" });
  if (await menu.isVisible().catch(() => false)) {
    await menu.click();
    await menu.click();
  }
  const theme = page.getByRole("button", { name: /Mode (gelap|terang)/ }).first();
  if (await theme.isVisible().catch(() => false)) {
    await theme.click();
    await theme.click();
  }
  await page.waitForTimeout(500);
}

const median = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
const browser = await chromium.launch();
for (const prof of PROFILES.filter((p) => !process.env.PROFILE || p.name === process.env.PROFILE)) {
  for (const path of PAGES.filter((p) => !process.env.ONLY || p.startsWith(process.env.ONLY))) {
    const runs = [];
    for (let i = 0; i < RUNS; i++) {
      const ctx = await browser.newContext({ viewport: prof.viewport, locale: "id-ID" });
      const page = await ctx.newPage();
      const cdp = await ctx.newCDPSession(page);
      if (prof.cpu > 1) await cdp.send("Emulation.setCPUThrottlingRate", { rate: prof.cpu });
      if (prof.net) await cdp.send("Network.emulateNetworkConditions", { offline: false, ...prof.net });
      await page.addInitScript(INIT);
      await page.goto(BASE + path, { waitUntil: "load" });
      await page.waitForTimeout(800);
      await interact(page);
      runs.push(await page.evaluate(() => window.__v));
      await ctx.close();
    }
    const m = (k) => median(runs.map((r) => r[k]));
    console.log(
      `${prof.name.padEnd(10)} ${path.slice(0, 40).padEnd(40)} FCP=${m("fcp").toFixed(0)}ms LCP=${m("lcp").toFixed(0)}ms CLS=${m("cls").toFixed(3)} INP~=${m("inp").toFixed(0)}ms (median ${RUNS}×)`,
    );
  }
}
await browser.close();
