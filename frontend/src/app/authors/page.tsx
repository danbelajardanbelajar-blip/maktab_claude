import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { Empty, PageTitle, Skeleton, inputCls } from "@/components/ui";
import { serverApi } from "@/lib/server";
import { first, isArabic } from "@/lib/search-url";

export const metadata: Metadata = { title: "Pengarang", description: "Daftar pengarang, muhaqqiq, dan penerjemah." };

interface Author {
  id: number;
  slug: string;
  name: string;
  name_ar: string | null;
  death_h: number | null;
  death_ce: number | null;
  books: number;
}

export default function AuthorsPage({ searchParams }: PageProps<"/authors">) {
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <PageTitle title="Pengarang" subtitle="Pengarang, muhaqqiq, penerjemah, dan editor dalam koleksi." />
      <Suspense fallback={<Skeleton className="h-96" />}>
        <List searchParams={searchParams} />
      </Suspense>
    </div>
  );
}

async function List({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const sp = await searchParams;
  const qs = new URLSearchParams();
  for (const k of ["q", "sort", "page"]) {
    const v = first(sp[k]);
    if (v) qs.set(k, v);
  }
  const d = await serverApi<{ total: number; items: Author[] }>(`/authors?${qs}`);
  return (
    <>
      <form className="mb-6 flex flex-wrap gap-2" action="/authors">
        <input name="q" defaultValue={first(sp.q)} dir="auto" placeholder="Nama atau biografi…" aria-label="Cari nama atau biografi pengarang" className={`${inputCls} max-w-sm`} />
        <select name="sort" defaultValue={first(sp.sort) ?? ""} aria-label="Urutan" className={`${inputCls} w-auto`}>
          <option value="">Nama</option>
          <option value="death">Tahun wafat</option>
        </select>
        <button className="h-10 rounded-lg bg-brand px-4 text-sm font-medium text-brand-contrast">Terapkan</button>
      </form>
      {d.items.length ? (
        <ul className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {d.items.map((a) => (
            <li key={a.id}>
              <Link href={`/authors/${encodeURIComponent(a.slug)}`} className="flex items-center justify-between gap-3 rounded-xl border border-border bg-surface px-4 py-3 hover:border-brand">
                <span className="min-w-0">
                  <span dir="auto" className={`block truncate font-medium ${isArabic(a.name) ? "ar-tight text-lg" : ""}`}>{a.name}</span>
                  <span className="block text-xs text-muted">{a.death_h ? `w. ${a.death_h} H` : a.death_ce ? `w. ${a.death_ce} M` : "Tahun wafat tidak diketahui"}</span>
                </span>
                <span className="shrink-0 text-sm text-muted">{a.books} buku</span>
              </Link>
            </li>
          ))}
        </ul>
      ) : (
        <Empty title="Tidak ada pengarang yang cocok" />
      )}
    </>
  );
}
