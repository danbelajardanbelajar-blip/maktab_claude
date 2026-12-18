import { Suspense } from "react";
import { BookTile } from "@/components/book-tile";
import { Empty, PageTitle, Skeleton } from "@/components/ui";
import { serverApi } from "@/lib/server";
import type { BookCard } from "@/lib/types";

export default function CollectionPage({ params }: PageProps<"/collections/[slug]">) {
  return (
    <Suspense fallback={<div className="mx-auto max-w-5xl px-4 py-10"><Skeleton className="h-60" /></div>}>
      <Content params={params} />
    </Suspense>
  );
}

async function Content({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const c = await serverApi<{ id: number; name: string; description: string | null; books: BookCard[] }>(`/collections/${encodeURIComponent(slug)}`);
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <PageTitle title={c.name} subtitle={c.description ?? undefined} />
      {c.books.length ? <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">{c.books.map((b) => <BookTile key={b.id} b={b} />)}</div> : <Empty title="Koleksi ini masih kosong" />}
    </div>
  );
}
