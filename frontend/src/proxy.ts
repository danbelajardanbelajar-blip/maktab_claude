import { NextResponse, type NextRequest } from "next/server";
import { themeScript } from "@/lib/theme-script";

/**
 * Content Security Policy dengan nonce per permintaan (tanpa 'unsafe-inline'
 * untuk skrip).
 *
 * - Skrip inline yang dialirkan saat permintaan (data RSC, skrip streaming
 *   React) diberi nonce oleh Next dari header CSP permintaan ini.
 * - Cangkang statis (prerender) hanya berisi dua skrip inline dengan isi tetap:
 *   skrip tema dan penanda waktu React. Keduanya diizinkan lewat hash SHA-256.
 * - File skrip dari situs sendiri diizinkan lewat 'self'. Tanpa 'strict-dynamic',
 *   karena file skrip di cangkang statis tidak membawa nonce.
 * - Setiap rute punya lubang dinamis (`RequestTime` di layout akar), sehingga
 *   tidak ada rute statis penuh yang data inline-nya tanpa nonce.
 *
 * `bench/csp-check.mjs` memeriksa 14 halaman untuk pelanggaran CSP; jalankan
 * setelah memperbarui Next/React (isi skrip React bisa berubah).
 */
const REACT_SHELL_SCRIPTS = ["requestAnimationFrame(function(){$RT=performance.now()});"];

let hashes: string | undefined;
async function sha256(s: string) {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return `'sha256-${btoa(String.fromCharCode(...new Uint8Array(d)))}'`;
}

export async function proxy(request: NextRequest) {
  hashes ??= (await Promise.all([themeScript, ...REACT_SHELL_SCRIPTS].map(sha256))).join(" ");
  const nonce = btoa(crypto.randomUUID());
  const isDev = process.env.NODE_ENV !== "production";
  const csp = [
    "default-src 'self'",
    `script-src 'self' 'nonce-${nonce}' ${hashes}${isDev ? " 'unsafe-eval'" : ""}`,
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob: https:",
    "font-src 'self' data:",
    "connect-src 'self'" + (isDev ? " ws: wss:" : ""),
    "frame-src 'self'",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self' https://accounts.google.com",
    "frame-ancestors 'self'",
  ].join("; ");
  const headers = new Headers(request.headers);
  headers.set("Content-Security-Policy", csp);
  const res = NextResponse.next({ request: { headers } });
  res.headers.set("Content-Security-Policy", csp);
  return res;
}

export const config = {
  matcher: [
    {
      source: "/((?!api|_next/static|_next/image|favicon.ico|robots.txt|sitemap.xml).*)",
      // Prefetch tautan tidak perlu nonce baru.
      missing: [
        { type: "header", key: "next-router-prefetch" },
        { type: "header", key: "purpose", value: "prefetch" },
      ],
    },
  ],
};
