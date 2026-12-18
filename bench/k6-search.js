// Skrip k6 untuk lingkungan staging/produksi (https://k6.io).
//   k6 run -e BASE=https://maktab.example.org bench/k6-search.js
import http from "k6/http";
import { check } from "k6";

const BASE = __ENV.BASE || "http://localhost:8080";
const WORDS = ["الصلاة", "الزكاة", "الطهارة", "البيع", "النية", "المذهب", "الصحيح"];
const PHRASES = ['"على الصحيح"', '"قال الإمام"', '"بيع العينة"'];

export const options = {
  scenarios: {
    search: { executor: "ramping-vus", startVUs: 1, stages: [{ duration: "30s", target: 50 }, { duration: "1m", target: 50 }, { duration: "15s", target: 0 }] },
  },
  thresholds: {
    "http_req_duration{kind:autocomplete}": ["p(95)<50"],
    "http_req_duration{kind:simple}": ["p(95)<100"],
    "http_req_duration{kind:phrase}": ["p(95)<200"],
    http_req_failed: ["rate<0.01"],
  },
};

const pick = (a) => a[Math.floor(Math.random() * a.length)];

export default function () {
  const r1 = http.get(`${BASE}/api/suggest?q=${encodeURIComponent(pick(WORDS).slice(0, 3))}`, { tags: { kind: "autocomplete" } });
  check(r1, { "suggest 200": (r) => r.status === 200 });
  const r2 = http.get(`${BASE}/api/search?q=${encodeURIComponent(pick(WORDS))}`, { tags: { kind: "simple" } });
  check(r2, { "search 200": (r) => r.status === 200 });
  const r3 = http.get(`${BASE}/api/search?q=${encodeURIComponent(pick(PHRASES))}`, { tags: { kind: "phrase" } });
  check(r3, { "phrase 200": (r) => r.status === 200 });
}
