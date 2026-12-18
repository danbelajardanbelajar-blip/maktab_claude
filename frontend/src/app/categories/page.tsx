import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { PageTitle, Skeleton } from "@/components/ui";
import { serverApi } from "@/lib/server";

export const metadata: Metadata = { title: "Kategori", description: "Kategori dan subkategori koleksi." };

interface Cat {
  id: number;
  parent_id: number | null;
  slug: string;
  name: string;
  name_ar: string | null;
  description: string | null;
  books: number;
}

export default function CategoriesPage() {
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <PageTitle title="Kategori" subtitle="Bidang keilmuan dan jenis literatur." />
      <Suspense fallback={<Skeleton className="h-96" />}>
        <Tree />
      </Suspense>
    </div>
  );
}

async function Tree() {
  const cats = await serverApi<Cat[]>("/categories");
  const roots = cats.filter((c) => !c.parent_id);
  const kids = (id: number) => cats.filter((c) => c.parent_id === id);
  const render = (c: Cat, depth: number): React.ReactNode => (
    <li key={c.id}>
      <Link href={`/categories/${encodeURIComponent(c.slug)}`} className="flex items-center justify-between gap-3 rounded-lg px-3 py-2 hover:bg-surface-2" style={{ paddingInlineStart: `${0.75 + depth}rem` }}>
        <span>
          <span className="font-medium">{c.name}</span>
          {c.name_ar ? <span className="ar-tight ms-2 text-muted">{c.name_ar}</span> : null}
        </span>
        <span className="text-sm text-muted tabular-nums">{c.books}</span>
      </Link>
      {kids(c.id).length ? <ul>{kids(c.id).map((k) => render(k, depth + 1))}</ul> : null}
    </li>
  );
  return <ul className="divide-y divide-border rounded-xl border border-border bg-surface">{roots.map((c) => render(c, 0))}</ul>;
}
