#!/usr/bin/env node
// Uji beban sederhana (Node 20+, tanpa dependensi). Mengukur latensi
// end-to-end HTTP dan membaca waktu mesin dari respons API (took.*).
//
// node bench/loadtest.mjs --base http://127.0.0.1:8090 --concurrency 16 --duration 30 --scenario simple --nocache
//
// Skenario: autocomplete | simple | phrase | complex | metadata | mixed

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, arr) => (a.startsWith("--") ? [...acc, [a.slice(2), arr[i + 1]?.startsWith("--") || arr[i + 1] === undefined ? "1" : arr[i + 1]]] : acc), []),
);
const BASE = args.base ?? "http://127.0.0.1:8090";
const CONC = Number(args.concurrency ?? 8);
const DURATION = Number(args.duration ?? 20) * 1000;
const SCENARIO = args.scenario ?? "mixed";
const NOCACHE = args.nocache === "1";

const WORDS = "الصلاة الزكاة الصوم الطهارة الوضوء النية البيع الربا العينة السلم الإجارة الشركة الرهن الوقف النكاح الطلاق القصاص الدية الحدود القضاء الشهادات الحديث القياس الإجماع المذهب الصحيح الأصح".split(" ");
const PREFIX = ["الص", "الز", "الط", "الو", "البي", "الإج", "القض", "الشه", "المذ", "الصح"];
const pick = (a) => a[Math.floor(Math.random() * a.length)];
let salt = 0;
const nc = () => (NOCACHE ? `&page=1&size=${20 + (salt++ % 7)}` : "");

const SCEN = {
  autocomplete: () => `/api/suggest?q=${encodeURIComponent(pick(PREFIX))}`,
  simple: () => `/api/search?q=${encodeURIComponent(Math.random() < 0.5 ? pick(WORDS) : `${pick(WORDS)} ${pick(WORDS)}`)}${nc()}`,
  phrase: () => `/api/search?q=${encodeURIComponent(`"${pick(["قال الإمام", "على الصحيح", "في المذهب", "عند الجمهور", "بيع العينة", "صلاة الجمعة"])}"`)}${nc()}`,
  complex: () =>
    `/api/search?q=${encodeURIComponent(pick([
      `(${pick(WORDS)} OR ${pick(WORDS)}) AND ${pick(WORDS)} NOT ${pick(WORDS)}`,
      `${pick(WORDS)} NEAR/5 ${pick(WORDS)}`,
      `${pick(PREFIX)}*`,
    ]))}&fold=alif,ya,ta${nc()}`,
  metadata: () => pick(["/api/home", "/api/categories", "/api/books?size=24", "/api/authors?size=48"]),
};
SCEN.mixed = () => pick([SCEN.autocomplete, SCEN.simple, SCEN.simple, SCEN.phrase, SCEN.complex, SCEN.metadata])();

const lat = [];
const engine = [];
let errors = 0;
let done = 0;
const end = Date.now() + DURATION;

async function worker() {
  while (Date.now() < end) {
    const path = SCEN[SCENARIO]();
    const t0 = performance.now();
    try {
      const r = await fetch(BASE + path);
      const body = await r.json();
      const t = performance.now() - t0;
      if (!r.ok) errors++;
      else {
        lat.push(t);
        if (body?.took?.engine_ms != null && !body.took.cache) engine.push(body.took.engine_ms);
      }
    } catch {
      errors++;
    }
    done++;
  }
}

const pct = (a, p) => {
  if (!a.length) return null;
  const s = [...a].sort((x, y) => x - y);
  return s[Math.min(s.length - 1, Math.floor((p / 100) * s.length))];
};
const f = (v) => (v == null ? "–" : v.toFixed(1));

const t0 = Date.now();
await Promise.all(Array.from({ length: CONC }, worker));
const secs = (Date.now() - t0) / 1000;
const res = {
  scenario: SCENARIO,
  concurrency: CONC,
  duration_s: secs,
  requests: done,
  rps: done / secs,
  error_rate: done ? errors / done : 0,
  http_ms: { p50: pct(lat, 50), p95: pct(lat, 95), p99: pct(lat, 99) },
  engine_ms: { p50: pct(engine, 50), p95: pct(engine, 95), p99: pct(engine, 99), samples: engine.length },
};
console.log(
  `${SCENARIO.padEnd(12)} c=${CONC} n=${done} rps=${res.rps.toFixed(0)} err=${(res.error_rate * 100).toFixed(2)}% | HTTP p50=${f(res.http_ms.p50)} p95=${f(res.http_ms.p95)} p99=${f(res.http_ms.p99)} ms | mesin p50=${f(res.engine_ms.p50)} p95=${f(res.engine_ms.p95)} p99=${f(res.engine_ms.p99)} ms`,
);
if (args.json) console.log(JSON.stringify(res));
