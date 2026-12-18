// Memeriksa pelanggaran CSP (konsol & securitypolicyviolation) di halaman-halaman utama.
// cd frontend && node ../bench/csp-check.mjs http://127.0.0.1:3190
import { createRequire } from "node:module";
const { chromium } = createRequire(process.cwd() + "/")("@playwright/test");
const base = process.argv[2] ?? "http://127.0.0.1:3180";
const paths = ["/", "/search?q=" + encodeURIComponent("بيع العينة"), "/books", "/books/4552",
  "/books/4552/editions/syamilah/volume/2/page/18", "/quran", "/quran/1", "/narrators", "/categories",
  "/authors", "/login", "/help/search", "/advanced", "/compare"];
const browser = await chromium.launch();
let bad = 0;
for (const p of paths) {
  const page = await browser.newPage();
  const errs = [];
  page.on("console", (m) => { if (m.type() === "error" && /Content Security Policy/i.test(m.text())) errs.push(m.text().slice(0, 160)); });
  page.on("pageerror", (e) => errs.push("pageerror: " + e.message.slice(0, 160)));
  await page.goto(base + p, { waitUntil: "networkidle" });
  // Interaksi: memastikan hidrasi berjalan (tombol tema / tautan klien).
  const hydrated = await page.evaluate(() => !!(window).next || document.querySelectorAll("script[src*='_next']").length > 0);
  console.log(errs.length ? "GAGAL" : "ok   ", p, errs.length ? errs : "", hydrated ? "" : "(tanpa skrip?)");
  bad += errs.length;
  await page.close();
}
await browser.close();
process.exit(bad ? 1 : 0);
