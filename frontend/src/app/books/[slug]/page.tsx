import { BookOpen, FileText, Search } from "lucide-react";
import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { AddToCollection } from "@/components/add-to-collection";
import { SearchBox } from "@/components/search-box";
import { Badge, ButtonLink, Card, Skeleton } from "@/components/ui";
import { publicApi, serverApi } from "@/lib/server";
import { fmtNumber, isArabic } from "@/lib/search-url";

interface BookDetail {
  id: number;
  slug: string;
  title: string;
  alt_titles: string[];
  short_title: string | null;
  transliteration: string | null;
  popular_name: string | null;
  description: string | null;
  field: string | null;
  language: string | null;
  language_code: string | null;
  madhhab: string | null;
  status: string;
  verification: string;
  rights: string | null;
  digital_source: string | null;
  cover_file_id: number | null;
  authors: { id: number; slug: string; name: string; name_ar: string | null; death_h: number | null; death_ce: number | null }[];
  categories: { id: number; slug: string; name: string }[];
  tags: { slug: string; name: string }[];
  /** Kartu kitab dari sumber (mis. betaka Syamilah: penerbit, tahqiq, cetakan). */
  card?: string | null;
  editions: {
    id: number;
    slug: string;
    label: string;
    publisher: string | null;
    place: string | null;
    year_h: number | null;
    year_ce: number | null;
    printing: string | null;
    volume_count: number;
    page_count: number;
    is_default: boolean;
    has_layers: boolean;
    verification: string;
    pdf_file_id: number | null;
    contributors: { id: number; slug: string; name: string; role: string }[] | null;
  }[];
}

const VERIF: Record<string, string> = { unverified: "Belum diverifikasi", in_review: "Dalam peninjauan", verified: "Terverifikasi", ocr_unverified: "OCR belum diverifikasi" };
const ROLE: Record<string, string> = { muhaqqiq: "Tahqiq", editor: "Editor", translator: "Penerjemah" };

export async function generateMetadata({ params }: PageProps<"/books/[slug]">): Promise<Metadata> {
  const { slug } = await params;
  const b = await publicApi<BookDetail>(`/books/${encodeURIComponent(slug)}`);
  if (!b) return { title: "Buku" };
  const desc = b.description ?? `${b.title} — ${b.authors.map((a) => a.name).join(", ")}`;
  return { title: b.title, description: desc, alternates: { canonical: `/books/${b.slug}` }, openGraph: { title: b.title, description: desc, type: "book" } };
}

export default function BookPage({ params }: PageProps<"/books/[slug]">) {
  return (
    <Suspense fallback={<div className="mx-auto max-w-5xl space-y-4 px-4 py-10"><Skeleton className="h-10 w-2/3" /><Skeleton className="h-40" /></div>}>
      <BookContent params={params} />
    </Suspense>
  );
}

async function BookContent({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const b = await serverApi<BookDetail>(`/books/${encodeURIComponent(slug)}`);
  const ar = isArabic(b.title);
  const def = b.editions.find((e) => e.is_default) ?? b.editions[0];
  const jsonLd = {
    "@context": "https://schema.org",
    "@type": "Book",
    name: b.title,
    alternateName: b.alt_titles,
    author: b.authors.map((a) => ({ "@type": "Person", name: a.name, deathDate: a.death_ce ? String(a.death_ce) : undefined })),
    inLanguage: b.language_code ?? undefined,
    genre: b.categories.map((c) => c.name),
    workExample: b.editions.map((e) => ({ "@type": "Book", bookEdition: e.label, numberOfPages: e.page_count, publisher: e.publisher ?? undefined })),
  };
  const crumbs = {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      { "@type": "ListItem", position: 1, name: "Koleksi", item: "/books" },
      { "@type": "ListItem", position: 2, name: b.title },
    ],
  };
  return (
    <div className="mx-auto max-w-5xl px-4 py-8 md:px-6 md:py-12">
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify([jsonLd, crumbs]).replace(/</g, "\\u003c") }} />
      <nav aria-label="Breadcrumb" className="mb-4 text-sm text-muted">
        <Link href="/books" className="hover:text-text">Koleksi</Link>
        {b.categories[0] ? (
          <>
            {" / "}
            <Link href={`/categories/${encodeURIComponent(b.categories[0].slug)}`} className="hover:text-text">{b.categories[0].name}</Link>
          </>
        ) : null}
      </nav>
      <div className="grid gap-8 md:grid-cols-[1fr_280px]">
        <div className="min-w-0">
          <h1 dir="auto" className={`font-semibold tracking-tight text-text ${ar ? "ar text-4xl leading-[1.6]" : "text-3xl"}`}>{b.title}</h1>
          {b.alt_titles.length || b.popular_name || b.transliteration ? (
            <p dir="auto" className="mt-1 text-muted">{[b.popular_name, b.transliteration, ...b.alt_titles].filter(Boolean).join(" · ")}</p>
          ) : null}
          <p className="mt-3 text-lg">
            {!b.authors.length ? <span className="text-muted">Pengarang tidak diketahui</span> : null}
            {b.authors.map((a, i) => (
              <span key={a.id}>
                {i > 0 ? ", " : ""}
                <Link href={`/authors/${encodeURIComponent(a.slug)}`} dir="auto" className="text-brand hover:underline">{a.name}</Link>
                {a.death_h || a.death_ce ? <span className="text-sm text-muted"> (w. {[a.death_h ? `${a.death_h} H` : null, a.death_ce ? `${a.death_ce} M` : null].filter(Boolean).join("/")})</span> : null}
              </span>
            ))}
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            {b.categories.map((c) => (
              <Link key={c.id} href={`/categories/${encodeURIComponent(c.slug)}`}><Badge tone="brand">{c.name}</Badge></Link>
            ))}
            {b.madhhab ? <Badge>{b.madhhab}</Badge> : null}
            {b.language ? <Badge>{b.language}</Badge> : null}
            <Badge tone={b.verification === "verified" ? "brand" : "accent"}>{VERIF[b.verification] ?? b.verification}</Badge>
            {b.status !== "published" ? <Badge tone="danger">{b.status}</Badge> : null}
            {b.tags.map((t) => <Badge key={t.slug}>#{t.name}</Badge>)}
          </div>
          {b.description ? <p dir="auto" className="mt-6 whitespace-pre-line leading-relaxed text-text">{b.description}</p> : null}
          {b.card ? (
            <details className="mt-6 rounded-xl border border-border bg-surface p-4" open>
              <summary className="cursor-pointer text-sm font-medium text-muted">Kartu kitab</summary>
              <p dir="rtl" lang="ar" className="mt-3 whitespace-pre-line text-text">{b.card}</p>
            </details>
          ) : null}
          <div className="mt-6 flex flex-wrap gap-2">
            {def ? (
              <ButtonLink variant="primary" size="lg" href={`/books/${encodeURIComponent(b.slug)}/editions/${encodeURIComponent(def.slug)}`}>
                <BookOpen className="h-4 w-4" /> Mulai membaca
              </ButtonLink>
            ) : null}
            <AddToCollection bookId={b.id} bookTitle={b.title} />
          </div>
          <div className="mt-8">
            <h2 className="mb-2 flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-muted"><Search className="h-4 w-4" /> Cari dalam buku ini</h2>
            <SearchBox size="md" extraParams={`book=${b.id}`} placeholder="Kata atau frasa di dalam buku ini…" />
          </div>
          <section className="mt-10">
            <h2 className="mb-3 text-sm font-semibold uppercase tracking-wider text-muted">Edisi & versi tahqiq ({b.editions.length})</h2>
            <div className="space-y-3">
              {b.editions.map((e) => (
                <Card key={e.id} className="p-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                      <p className="font-medium">{e.label} {e.is_default ? <Badge tone="brand" className="ms-1">Utama</Badge> : null}</p>
                      <p dir="auto" className="mt-1 text-sm text-muted">
                        {[e.publisher, e.place, e.printing ? `cet. ${e.printing}` : null, e.year_h ? `${e.year_h} H` : null, e.year_ce ? `${e.year_ce} M` : null].filter(Boolean).join(" · ") || "Data penerbitan tidak tersedia"}
                      </p>
                      {e.contributors?.length ? (
                        <p dir="auto" className="mt-1 text-sm text-muted">{e.contributors.map((c) => `${ROLE[c.role] ?? c.role}: ${c.name}`).join(" · ")}</p>
                      ) : null}
                      <p className="mt-1 text-xs text-subtle">
                        {e.volume_count} jilid · {fmtNumber(e.page_count)} halaman · {VERIF[e.verification] ?? e.verification}
                        {e.has_layers ? " · memuat matan/syarah" : ""}
                      </p>
                    </div>
                    <div className="flex gap-2">
                      {e.pdf_file_id ? (
                        <a href={`/api/files/${e.pdf_file_id}`} className="inline-flex h-9 items-center gap-1 rounded-lg border border-border-strong px-3 text-sm hover:bg-surface-2">
                          <FileText className="h-4 w-4" /> PDF
                        </a>
                      ) : null}
                      <ButtonLink size="sm" href={`/books/${encodeURIComponent(b.slug)}/editions/${encodeURIComponent(e.slug)}`}>Baca edisi ini</ButtonLink>
                    </div>
                  </div>
                </Card>
              ))}
            </div>
          </section>
        </div>
        <aside className="space-y-4">
          {b.cover_file_id ? (
            // eslint-disable-next-line @next/next/no-img-element
            <img src={`/api/files/${b.cover_file_id}`} alt={`Sampul ${b.title}`} className="w-full rounded-xl border border-border" loading="lazy" />
          ) : null}
          <Card className="p-4 text-sm">
            <dl className="space-y-2">
              {b.field ? <Meta k="Bidang">{b.field}</Meta> : null}
              {b.digital_source ? <Meta k="Sumber digital">{b.digital_source}</Meta> : null}
              {b.rights ? <Meta k="Hak penggunaan">{b.rights}</Meta> : null}
            </dl>
          </Card>
        </aside>
      </div>
    </div>
  );
}

function Meta({ k, children }: { k: string; children: React.ReactNode }) {
  return (
    <div>
      <dt className="text-xs text-muted">{k}</dt>
      <dd dir="auto">{children}</dd>
    </div>
  );
}
