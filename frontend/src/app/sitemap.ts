import type { MetadataRoute } from "next";
import { cacheLife } from "next/cache";
import { publicApi } from "@/lib/server";

const SITE = process.env.NEXT_PUBLIC_SITE_URL ?? "http://localhost:3000";

interface SitemapData {
  books: { slug: string; updated_at: string }[];
  authors: { slug: string; updated_at: string }[];
  categories: { slug: string; updated_at: string }[];
  /** Sumber Syamilah: nomor surah & id perawi. */
  quran?: number[];
  narrators?: number[];
}

/** Hanya konten publik (status terbit & akses publik) — disediakan backend. */
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  "use cache";
  cacheLife("hours");
  const d = await publicApi<SitemapData>("/sitemap");
  const base: MetadataRoute.Sitemap = [
    { url: `${SITE}/`, changeFrequency: "daily", priority: 1 },
    { url: `${SITE}/books`, changeFrequency: "daily" },
    { url: `${SITE}/authors`, changeFrequency: "weekly" },
    { url: `${SITE}/categories`, changeFrequency: "weekly" },
  ];
  if (!d) return base;
  return [
    ...base,
    ...d.books.map((b) => ({ url: `${SITE}/books/${encodeURIComponent(b.slug)}`, lastModified: b.updated_at, changeFrequency: "monthly" as const })),
    ...d.authors.map((a) => ({ url: `${SITE}/authors/${encodeURIComponent(a.slug)}`, lastModified: a.updated_at })),
    ...d.categories.map((c) => ({ url: `${SITE}/categories/${encodeURIComponent(c.slug)}`, lastModified: c.updated_at })),
    ...(d.quran?.length ? [{ url: `${SITE}/quran`, changeFrequency: "monthly" as const }, ...d.quran.map((s) => ({ url: `${SITE}/quran/${s}` }))] : []),
    ...(d.narrators?.length ? [{ url: `${SITE}/narrators`, changeFrequency: "monthly" as const }, ...d.narrators.map((n) => ({ url: `${SITE}/narrators/${n}` }))] : []),
  ];
}
