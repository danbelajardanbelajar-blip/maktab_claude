import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { BookTile } from "@/components/book-tile";
import { SearchBox } from "@/components/search-box";
import { Empty, Skeleton } from "@/components/ui";
import { publicApi, serverApi } from "@/lib/server";
import type { BookCard } from "@/lib/types";

interface Cat {
  id: number;
  slug: string;
  name: string;
  name_ar: string | null;
  description: string | null;
  children: { id: number; slug: string; name: string }[];
  parents: { id: number; slug: string; name: string }[];
}

export async function generateMetadata({ params }: PageProps<"/categories/[slug]">): Promise<Metadata> {
  const { slug } = await params;
  const c = await publicApi<Cat>(`/categories/${encodeURIComponent(slug)}`);
  return c ? { title: c.name, description: c.description ?? `Buku dalam kategori ${c.name}`, alternates: { canonical: `/categories/${c.slug}` } } : { title: "Kategori" };
}

export default function CategoryPage({ params }: PageProps<"/categories/[slug]">) {
  return (
    <Suspense fallback={<div className="mx-auto max-w-5xl px-4 py-10"><Skeleton className="h-60" /></div>}>
      <Content params={params} />
    </Suspense>
  );
}

async function Content({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const c = await serverApi<Cat>(`/categories/${encodeURIComponent(slug)}`);
  const books = await serverApi<{ items: BookCard[]; total: number }>(`/books?category=${c.id}&size=60`);
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <nav aria-label="Breadcrumb" className="mb-3 text-sm text-muted">
        <Link href="/categories" className="hover:text-text">Kategori</Link>
        {c.parents.map((p) => (
          <span key={p.id}> / <Link href={`/categories/${encodeURIComponent(p.slug)}`} className="hover:text-text">{p.name}</Link></span>
        ))}
      </nav>
      <h1 className="text-3xl font-semibold">{c.name} {c.name_ar ? <span className="ar-tight ms-2 text-2xl text-muted">{c.name_ar}</span> : null}</h1>
      {c.description ? <p className="mt-2 max-w-3xl text-muted">{c.description}</p> : null}
      {c.children.length ? (
        <div className="mt-4 flex flex-wrap gap-2">
          {c.children.map((k) => (
            <Link key={k.id} href={`/categories/${encodeURIComponent(k.slug)}`} className="rounded-full border border-border bg-surface px-3 py-1 text-sm hover:border-brand">{k.name}</Link>
          ))}
        </div>
      ) : null}
      <div className="mt-6 max-w-2xl">
        <SearchBox size="md" extraParams={`category=${c.id}`} placeholder={`Cari di kategori ${c.name}…`} />
      </div>
      <h2 className="mb-3 mt-8 text-sm font-semibold uppercase tracking-wider text-muted">{books.total} judul</h2>
      {books.items.length ? <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">{books.items.map((b) => <BookTile key={b.id} b={b} />)}</div> : <Empty title="Belum ada buku di kategori ini" />}
    </div>
  );
}
