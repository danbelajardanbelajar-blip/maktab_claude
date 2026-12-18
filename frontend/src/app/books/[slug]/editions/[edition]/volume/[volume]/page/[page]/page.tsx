import type { Metadata } from "next";
import { Suspense } from "react";
import { Reader } from "@/components/reader/reader";
import { Skeleton } from "@/components/ui";
import { publicApi, serverApi } from "@/lib/server";
import { first, toQuery } from "@/lib/search-url";
import type { PageData } from "@/lib/types";

type Params = { slug: string; edition: string; volume: string; page: string };

interface EditionInfo {
  book: { id: number; slug: string; title: string };
  edition: { id: number; slug: string; label: string; volume_count: number };
  volumes: { number: number; label: string | null; first_seq: number | null; page_count: number }[];
}

export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const p = await params;
  const ed = await publicApi<EditionInfo>(`/books/${encodeURIComponent(p.slug)}/editions/${encodeURIComponent(p.edition)}`);
  if (!ed) return { title: "Halaman" };
  const pg = await publicApi<PageData>(`/editions/${ed.edition.id}/page?seq=${encodeURIComponent(p.page)}`);
  const title = `${ed.book.title} — ${pg?.label ? `hlm. ${pg.label}` : `halaman ${p.page}`}`;
  const desc = pg?.text.replace(/\s+/g, " ").slice(0, 180);
  const canonical = `/books/${encodeURIComponent(ed.book.slug)}/editions/${encodeURIComponent(ed.edition.slug)}/volume/${pg?.volume.number ?? p.volume}/page/${p.page}`;
  return { title, description: desc, alternates: { canonical }, openGraph: { title, description: desc, type: "article" } };
}

export default function ReaderPage({ params, searchParams }: PageProps<"/books/[slug]/editions/[edition]/volume/[volume]/page/[page]">) {
  return (
    <Suspense fallback={<ReaderSkeleton />}>
      <ReaderContent params={params} searchParams={searchParams} />
    </Suspense>
  );
}

function ReaderSkeleton() {
  return (
    <div className="mx-auto max-w-3xl space-y-4 px-4 py-10">
      <Skeleton className="h-6 w-1/2" />
      {Array.from({ length: 8 }).map((_, i) => (
        <Skeleton key={i} className="h-7" />
      ))}
    </div>
  );
}

async function ReaderContent({ params, searchParams }: { params: Promise<Params>; searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const p = await params;
  const sp = await searchParams;
  const ed = await serverApi<EditionInfo>(`/books/${encodeURIComponent(p.slug)}/editions/${encodeURIComponent(p.edition)}`);
  const q = first(sp.q);
  const hlQs = q ? toQuery({ q, mode: sp.mode, fold: sp.fold, clitics: sp.clitics, whole: sp.whole, fuzzy: sp.fuzzy, scope: sp.scope, tatweel: sp.tatweel }) : "";
  const page = await serverApi<PageData>(`/editions/${ed.edition.id}/page?seq=${encodeURIComponent(p.page)}${hlQs ? `&${hlQs}` : ""}`);
  const jsonLd = {
    "@context": "https://schema.org",
    "@type": "Book",
    name: page.book.title,
    author: page.authors.map((a) => ({ "@type": "Person", name: a.name })),
    bookEdition: page.edition.label,
    publisher: page.edition.publisher ? { "@type": "Organization", name: page.edition.publisher } : undefined,
    inLanguage: page.book.language_code ?? undefined,
  };
  return (
    <>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(jsonLd).replace(/</g, "\\u003c") }} />
      <Reader initial={page} volumes={ed.volumes} volumeCount={ed.edition.volume_count} query={q} searchQuery={hlQs} />
    </>
  );
}
