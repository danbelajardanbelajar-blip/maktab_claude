import { ArrowRight, BookOpen, Clock, FolderTree, Library, Sparkles, TrendingUp } from "lucide-react";
import Link from "next/link";
import { Suspense } from "react";
import { SearchBox } from "@/components/search-box";
import { BookTile } from "@/components/book-tile";
import { Skeleton } from "@/components/ui";
import { serverApi } from "@/lib/server";
import { fmtNumber, isArabic, volPrefix } from "@/lib/search-url";
import type { BookCard } from "@/lib/types";

interface Home {
  stats: { books: number; editions: number; authors: number; volumes: number | null; pages: number | null; categories: number };
  categories: { id: number; slug: string; name: string; name_ar: string | null; books: number }[];
  latest: BookCard[];
  popular: { query: string; count: number }[];
  collections: { id: number; slug: string; name: string; description: string | null }[];
  recent_reading?: { slug: string; title: string; page_id: number; seq: number; label: string | null; volume: number; at: string }[];
  recent_searches?: string[];
}

const EXAMPLES = ["صلاة الحاجة", '"تداخل النيات"', "بيع العينة", "pendidikan Islam", "الصلاة NEAR/5 النية", "(الطهارة OR الوضوء) AND الماء"];

export default function HomePage() {
  return (
    <div className="mx-auto max-w-[1180px] px-4 md:px-6">
      <section className="flex flex-col items-center pb-10 pt-14 text-center md:pb-14 md:pt-24">
        <p className="mb-4 inline-flex items-center gap-2 rounded-full border border-border bg-surface px-3 py-1 text-xs text-muted">
          <Sparkles className="h-3.5 w-3.5 text-accent" aria-hidden /> Pencarian teks lengkap · peka bahasa Arab
        </p>
        <h1 className="max-w-3xl text-balance text-3xl font-semibold tracking-tight text-text md:text-5xl">
          Telusuri isi kitab dan buku, <span className="text-brand">sampai ke halamannya.</span>
        </h1>
        <p className="mt-4 max-w-2xl text-pretty text-muted md:text-lg">
          Cari kata, frasa, dan kombinasi Boolean di seluruh koleksi—dengan atau tanpa harakat—lalu baca langsung pada teks aslinya.
        </p>
        <div className="mt-8 w-full max-w-3xl">
          <SearchBox autoFocus />
          <div className="mt-4 flex flex-wrap items-center justify-center gap-2 text-sm">
            <span className="text-subtle">Contoh:</span>
            {EXAMPLES.map((e) => (
              <Link
                key={e}
                href={`/search?q=${encodeURIComponent(e)}`}
                dir="auto"
                className={`rounded-full border border-border bg-surface px-3 py-1 text-muted hover:border-brand hover:text-brand ${isArabic(e) ? "ar-tight" : ""}`}
              >
                {e}
              </Link>
            ))}
          </div>
          <div className="mt-4 flex justify-center gap-4 text-sm">
            <Link href="/advanced" className="text-brand hover:underline">Pencarian lanjutan</Link>
            <span className="text-border-strong">·</span>
            <Link href="/help/search" className="text-brand hover:underline">Panduan sintaks</Link>
            <span className="text-border-strong">·</span>
            <Link href="/advanced#arab" className="text-brand hover:underline">Pengaturan bahasa Arab</Link>
          </div>
        </div>
      </section>
      <Suspense fallback={<HomeSkeleton />}>
        <HomeContent />
      </Suspense>
    </div>
  );
}

function HomeSkeleton() {
  return (
    <div className="space-y-8 pb-16">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
        {Array.from({ length: 5 }).map((_, i) => (
          <Skeleton key={i} className="h-20" />
        ))}
      </div>
      <Skeleton className="h-48" />
    </div>
  );
}

async function HomeContent() {
  const d = await serverApi<Home>("/home");
  const stats = [
    { label: "Judul", value: d.stats.books },
    { label: "Edisi", value: d.stats.editions },
    { label: "Jilid", value: d.stats.volumes },
    { label: "Halaman", value: d.stats.pages },
    { label: "Pengarang", value: d.stats.authors },
  ].filter((s): s is { label: string; value: number } => typeof s.value === "number");
  return (
    <div className="space-y-12 pb-20">
      <section aria-label="Statistik koleksi" className={`grid grid-cols-2 gap-3 sm:grid-cols-3 ${stats.length >= 5 ? "md:grid-cols-5" : "md:grid-cols-4"}`}>
        {stats.map((s) => (
          <div key={s.label} className="rounded-xl border border-border bg-surface px-4 py-3">
            <div className="text-2xl font-semibold tabular-nums text-text">{fmtNumber(s.value)}</div>
            <div className="text-sm text-muted">{s.label}</div>
          </div>
        ))}
      </section>

      {d.recent_reading?.length || d.recent_searches?.length ? (
        <section className="grid gap-6 md:grid-cols-2">
          {d.recent_reading?.length ? (
            <div>
              <SectionTitle icon={<BookOpen className="h-4 w-4" />} title="Lanjutkan membaca" />
              <ul className="space-y-2">
                {d.recent_reading.map((r) => (
                  <li key={r.page_id}>
                    <Link href={`/read/${r.page_id}`} className="flex items-center justify-between gap-3 rounded-lg border border-border bg-surface px-4 py-3 hover:border-brand">
                      <span dir="auto" className={`truncate ${isArabic(r.title) ? "ar-tight text-lg" : ""}`}>{r.title}</span>
                      <span className="shrink-0 text-sm text-muted">{volPrefix(r.volume)}hlm. {r.label ?? `#${r.seq}`}</span>
                    </Link>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
          {d.recent_searches?.length ? (
            <div>
              <SectionTitle icon={<Clock className="h-4 w-4" />} title="Pencarian terakhir" />
              <div className="flex flex-wrap gap-2">
                {d.recent_searches.map((q) => (
                  <Link key={q} href={`/search?q=${encodeURIComponent(q)}`} dir="auto" className={`rounded-full border border-border bg-surface px-3 py-1.5 text-sm hover:border-brand ${isArabic(q) ? "ar-tight" : ""}`}>
                    {q}
                  </Link>
                ))}
              </div>
            </div>
          ) : null}
        </section>
      ) : null}

      <section>
        <SectionTitle icon={<FolderTree className="h-4 w-4" />} title="Kategori" href="/categories" />
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {d.categories.map((c) => (
            <Link key={c.id} href={`/categories/${encodeURIComponent(c.slug)}`} className="group flex items-center justify-between rounded-xl border border-border bg-surface px-4 py-3.5 hover:border-brand">
              <span className="min-w-0">
                <span className="block truncate font-medium text-text" dir="auto">{c.name}</span>
                {c.name_ar ? <span className="ar-tight block truncate text-muted">{c.name_ar}</span> : null}
              </span>
              <span className="shrink-0 text-sm text-muted tabular-nums">{fmtNumber(c.books)}</span>
            </Link>
          ))}
        </div>
      </section>

      <div className="grid gap-10 lg:grid-cols-[1fr_320px]">
        <section>
          <SectionTitle icon={<Library className="h-4 w-4" />} title="Baru ditambahkan" href="/books?sort=newest" />
          <div className="grid gap-3 sm:grid-cols-2">
            {d.latest.map((b) => (
              <BookTile key={b.id} b={b} />
            ))}
          </div>
        </section>
        <aside className="space-y-8">
          {d.popular.length ? (
            <section>
              <SectionTitle icon={<TrendingUp className="h-4 w-4" />} title="Pencarian populer" />
              <ol className="space-y-1">
                {d.popular.map((p, i) => (
                  <li key={p.query}>
                    <Link href={`/search?q=${encodeURIComponent(p.query)}`} className="flex items-center gap-3 rounded-lg px-2 py-1.5 hover:bg-surface-2">
                      <span className="w-5 text-right text-xs text-subtle tabular-nums">{i + 1}</span>
                      <span dir="auto" className={`truncate ${isArabic(p.query) ? "ar-tight" : ""}`}>{p.query}</span>
                    </Link>
                  </li>
                ))}
              </ol>
            </section>
          ) : null}
          {d.collections.length ? (
            <section>
              <SectionTitle icon={<Library className="h-4 w-4" />} title="Koleksi kurasi" />
              <ul className="space-y-2">
                {d.collections.map((c) => (
                  <li key={c.id}>
                    <Link href={`/collections/${encodeURIComponent(c.slug)}`} className="block rounded-lg border border-border bg-surface px-3 py-2 hover:border-brand">
                      <span className="font-medium">{c.name}</span>
                      {c.description ? <span className="block truncate text-sm text-muted">{c.description}</span> : null}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
        </aside>
      </div>
    </div>
  );
}

function SectionTitle({ title, icon, href }: { title: string; icon: React.ReactNode; href?: string }) {
  return (
    <div className="mb-3 flex items-center justify-between">
      <h2 className="flex items-center gap-2 text-sm font-semibold uppercase tracking-wider text-muted">
        <span className="text-brand">{icon}</span>
        {title}
      </h2>
      {href ? (
        <Link href={href} className="flex items-center gap-1 text-sm text-brand hover:underline">
          Lihat semua <ArrowRight className="h-3.5 w-3.5" />
        </Link>
      ) : null}
    </div>
  );
}
