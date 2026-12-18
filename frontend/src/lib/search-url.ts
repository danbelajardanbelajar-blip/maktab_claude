// Representasi parameter pencarian dalam URL (dapat dibagikan).

export type SP = Record<string, string | string[] | undefined>;

export const SEARCH_PARAM_KEYS = [
  "q", "mode", "fold", "tatweel", "clitics", "whole", "fuzzy", "scope", "cross", "layers", "within",
  "book", "edition", "volume", "chapter", "author", "category", "collection", "lang", "madhhab", "publisher",
  "muhaqqiq", "century", "verified", "death_min", "death_max", "year_min", "year_max", "page_min", "page_max",
  "sort", "order", "page", "size", "view",
] as const;

export function toQuery(sp: SP, patch: Record<string, string | string[] | null | undefined> = {}): string {
  const u = new URLSearchParams();
  const merged: SP = { ...sp };
  for (const [k, v] of Object.entries(patch)) merged[k] = v === null ? undefined : v;
  for (const k of SEARCH_PARAM_KEYS) {
    const v = merged[k];
    if (v === undefined || v === "") continue;
    if (Array.isArray(v)) v.filter(Boolean).forEach((x) => u.append(k, x));
    else u.set(k, v);
  }
  return u.toString();
}

export function first(v: string | string[] | undefined): string | undefined {
  return Array.isArray(v) ? v[0] : v;
}

export function list(v: string | string[] | undefined): string[] {
  const s = first(v);
  return s ? s.split(",").filter(Boolean) : [];
}

/** Tambah/hapus id dari filter daftar (dipisah koma). */
export function toggleInList(sp: SP, key: string, id: string | number): string {
  const cur = list(sp[key]);
  const s = String(id);
  const next = cur.includes(s) ? cur.filter((x) => x !== s) : [...cur, s];
  return toQuery(sp, { [key]: next.length ? next.join(",") : null, page: null });
}

/** Parameter backend saja (tanpa parameter tampilan). */
export function backendQuery(sp: SP): string {
  const u = new URLSearchParams(toQuery(sp, { view: null }));
  return u.toString();
}

export function readerHref(h: { book: { slug: string }; edition: { slug: string }; volume: { number: number }; page: { seq: number } }, q?: string, sp?: SP): string {
  const base = `/books/${encodeURIComponent(h.book.slug)}/editions/${encodeURIComponent(h.edition.slug)}/volume/${h.volume.number}/page/${h.page.seq}`;
  if (!q) return base;
  const keep: SP = { q };
  if (sp) for (const k of ["mode", "fold", "tatweel", "clitics", "whole", "fuzzy", "scope"] as const) keep[k] = sp[k];
  return `${base}?${toQuery(keep)}`;
}

export function fmtNumber(n: number | null | undefined): string {
  return n == null ? "–" : new Intl.NumberFormat("id-ID").format(n);
}

export function isArabic(s: string | null | undefined): boolean {
  if (!s) return false;
  const letters = s.replace(/[^\p{L}]/gu, "");
  if (!letters) return false;
  const ar = letters.replace(/[^؀-ۿݐ-ݿࢠ-ࣿﭐ-﷿ﹰ-﻿]/g, "");
  return ar.length / letters.length > 0.5;
}

/** "Jilid n · " untuk teks gabungan; kosong untuk kitab tanpa nomor jilid (0). */
export function volPrefix(n: number | null | undefined, label?: string | null): string {
  if (label) return `Jilid ${label} · `;
  return n ? `Jilid ${n} · ` : "";
}

/** Penanda tautan Syamilah (¬, U+00AC) disembunyikan dari tampilan. Hanya untuk
 *  teks tampilan yang tidak dipakai menghitung offset (cuplikan, catatan kaki). */
export function displayText(s: string): string {
  return s.includes("\u00ac") ? s.replaceAll("\u00ac", "") : s;
}
