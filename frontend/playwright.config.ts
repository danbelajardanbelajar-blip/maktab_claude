import { defineConfig, devices } from "@playwright/test";
import { readFileSync, existsSync } from "node:fs";

// Kredensial admin uji dibaca dari .env.test.local (tidak di-commit).
if (existsSync(".env.test.local")) {
  for (const line of readFileSync(".env.test.local", "utf8").split(/\r?\n/)) {
    const m = line.match(/^([A-Z0-9_]+)=(.*)$/);
    if (m && !process.env[m[1]]) process.env[m[1]] = m[2];
  }
}

const BASE = process.env.E2E_BASE_URL ?? "http://localhost:3001";

// E2E_SOURCE=shamela → uji koleksi Syamilah (+ regresi visual, yang butuh data
// tetap); selain itu uji data contoh PostgreSQL.
const SHAMELA = process.env.E2E_SOURCE === "shamela";

export default defineConfig({
  testDir: "./e2e",
  ...(SHAMELA ? { testMatch: ["shamela.spec.ts", "visual.spec.ts"] } : { testIgnore: ["shamela.spec.ts", "visual.spec.ts"] }),
  // Snapshot visual per platform (font & antialiasing berbeda antar-OS).
  snapshotPathTemplate: "{testDir}/__screenshots__/{testFilePath}/{arg}-{projectName}-{platform}{ext}",
  timeout: 45_000,
  expect: { timeout: 10_000 },
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [["list"], ["html", { open: "never" }]],
  use: { baseURL: BASE, trace: "retain-on-failure", screenshot: "only-on-failure", locale: "id-ID" },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } },
  ],
});
