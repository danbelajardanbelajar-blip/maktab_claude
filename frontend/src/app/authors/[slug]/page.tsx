import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { BookTile } from "@/components/book-tile";
import { SearchBox } from "@/components/search-box";
import { Skeleton } from "@/components/ui";
import { publicApi, serverApi } from "@/lib/server";
import { isArabic } from "@/lib/search-url";
import type { BookCard } from "@/lib/types";

interface Author {
  id: number;
  slug: string;
  name: string;
  full_name: string | null;
  name_ar: string | null;
  transliteration: string | null;
  birth_h: number | null;
  death_h: number | null;
  birth_ce: number | null;
  death_ce: number | null;
  madhhab: string | null;
  bio: string | null;
  books: BookCard[];
  contributions: { book_slug: string; book_title: string; edition: string; role: string }[];
}

export async function generateMetadata({ params }: PageProps<"/authors/[slug]">): Promise<Metadata> {
  const { slug } = await params;
  const a = await publicApi<Author>(`/authors/${encodeURIComponent(slug)}`);
  return a ? { title: a.name, description: a.bio?.slice(0, 180) ?? `Karya ${a.name} dalam koleksi.`, alternates: { canonical: `/authors/${a.slug}` } } : { title: "Pengarang" };
}

export default function AuthorPage({ params }: PageProps<"/authors/[slug]">) {
  return (
    <Suspense fallback={<div className="mx-auto max-w-5xl px-4 py-10"><Skeleton className="h-40" /></div>}>
      <Content params={params} />
    </Suspense>
  );
}

async function Content({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const a = await serverApi<Author>(`/authors/${encodeURIComponent(slug)}`);
  const life = [
    a.birth_h || a.death_h ? `${a.birth_h ?? "?"}–${a.death_h ?? "?"} H` : null,
    a.birth_ce || a.death_ce ? `${a.birth_ce ?? "?"}–${a.death_ce ?? "?"} M` : null,
  ].filter(Boolean);
  const ld = { "@context": "https://schema.org", "@type": "Person", name: a.name, alternateName: [a.full_name, a.name_ar, a.transliteration].filter(Boolean), deathDate: a.death_ce ? String(a.death_ce) : undefined, description: a.bio ?? undefined };
  return (
    <div className="mx-auto max-w-5xl px-4 py-8 md:px-6 md:py-12">
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(ld).replace(/</g, "\\u003c") }} />
      <nav aria-label="Breadcrumb" className="mb-4 text-sm text-muted"><Link href="/authors" className="hover:text-text">Pengarang</Link></nav>
      <h1 dir="auto" className={`font-semibold ${isArabic(a.name) ? "ar text-4xl" : "text-3xl"}`}>{a.name}</h1>
      {a.full_name || a.name_ar ? <p dir="auto" className="ar-tight mt-1 text-lg text-muted">{[a.full_name, a.name_ar].filter(Boolean).join(" · ")}</p> : null}
      <p className="mt-2 text-sm text-muted">{[...life, a.madhhab].filter(Boolean).join(" · ")}</p>
      {a.bio ? <p dir="auto" className="mt-4 max-w-3xl whitespace-pre-line leading-relaxed">{a.bio}</p> : null}
      <div className="mt-6 max-w-2xl">
        <SearchBox size="md" extraParams={`author=${a.id}`} placeholder={`Cari di seluruh karya ${a.name}…`} />
      </div>
      <h2 className="mb-3 mt-10 text-sm font-semibold uppercase tracking-wider text-muted">Karya ({a.books.length})</h2>
      <div className="grid gap-3 sm:grid-cols-2">{a.books.map((b) => <BookTile key={b.id} b={b} />)}</div>
      {a.contributions.length ? (
        <>
          <h2 className="mb-3 mt-10 text-sm font-semibold uppercase tracking-wider text-muted">Kontribusi (tahqiq, terjemah, editor)</h2>
          <ul className="space-y-2">
            {a.contributions.map((c, i) => (
              <li key={i}>
                <Link href={`/books/${encodeURIComponent(c.book_slug)}`} className="text-brand hover:underline" dir="auto">{c.book_title}</Link>
                <span className="text-sm text-muted"> — {c.edition} ({c.role})</span>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </div>
  );
}
