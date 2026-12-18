import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { BookTile } from "@/components/book-tile";
import { Empty, PageTitle, Skeleton, inputCls } from "@/components/ui";
import { serverApi } from "@/lib/server";
import { first, fmtNumber } from "@/lib/search-url";
import type { BookCard } from "@/lib/types";

export const metadata: Metadata = { title: "Koleksi", description: "Daftar seluruh kitab dan buku dalam koleksi." };

export default function BooksPage({ searchParams }: PageProps<"/books">) {
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <PageTitle title="Koleksi" subtitle="Telusuri judul berdasarkan nama, kategori, atau pengarang." />
      <Suspense fallback={<div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">{Array.from({ length: 9 }).map((_, i) => <Skeleton key={i} className="h-28" />)}</div>}>
        <List searchParams={searchParams} />
      </Suspense>
    </div>
  );
}

async function List({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const sp = await searchParams;
  const qs = new URLSearchParams();
  for (const k of ["q", "category", "author", "language", "collection", "sort", "page"]) {
    const v = first(sp[k]);
    if (v) qs.set(k, v);
  }
  const d = await serverApi<{ total: number; page: number; size: number; items: BookCard[] }>(`/books?${qs}`);
  const pages = Math.ceil(d.total / d.size);
  const link = (patch: Record<string, string | null>) => {
    const u = new URLSearchParams(qs);
    for (const [k, v] of Object.entries(patch)) {
      if (v === null) u.delete(k);
      else u.set(k, v);
    }
    return `/books?${u}`;
  };
  return (
    <>
      <form className="mb-6 flex flex-wrap gap-2" action="/books">
        <input name="q" defaultValue={first(sp.q)} dir="auto" placeholder="Judul, penerbit, muhaqqiq…" aria-label="Filter judul atau kartu kitab" className={`${inputCls} max-w-sm`} />
        <select name="sort" defaultValue={first(sp.sort) ?? ""} aria-label="Urutan" className={`${inputCls} w-auto`}>
          <option value="">Judul (A–Z)</option>
          <option value="newest">Terbaru ditambahkan</option>
          <option value="death">Tahun wafat pengarang</option>
        </select>
        <button className="h-10 rounded-lg bg-brand px-4 text-sm font-medium text-brand-contrast">Terapkan</button>
      </form>
      <p className="mb-3 text-sm text-muted">{fmtNumber(d.total)} judul</p>
      {d.items.length ? (
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {d.items.map((b) => <BookTile key={b.id} b={b} />)}
        </div>
      ) : (
        <Empty title="Tidak ada buku yang cocok" />
      )}
      {pages > 1 ? (
        <nav className="mt-8 flex justify-center gap-2" aria-label="Halaman">
          {d.page > 1 ? <Link className="rounded-lg border border-border px-3 py-1.5 text-sm" href={link({ page: String(d.page - 1) })}>‹ Sebelumnya</Link> : null}
          <span className="px-3 py-1.5 text-sm text-muted">{d.page} / {pages}</span>
          {d.page < pages ? <Link className="rounded-lg border border-border px-3 py-1.5 text-sm" href={link({ page: String(d.page + 1) })}>Berikutnya ›</Link> : null}
        </nav>
      ) : null}
    </>
  );
}
