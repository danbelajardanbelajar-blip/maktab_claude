import { AlertTriangle, BookOpen, ChevronLeft, ChevronRight, Info, SearchX, SlidersHorizontal, X } from "lucide-react";
import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { ResultCard, type View } from "@/components/result-card";
import { FilterDrawer, SaveSearch, SortSelect, WithinSearch } from "@/components/search-controls";
import { SearchBox } from "@/components/search-box";
import { Alert, Empty, Skeleton } from "@/components/ui";
import { ServerApiError, serverApi } from "@/lib/server";
import { backendQuery, first, fmtNumber, isArabic, list, toggleInList, toQuery, type SP } from "@/lib/search-url";
import type { FacetItem, SearchHit, SearchResponse } from "@/lib/types";

export const metadata: Metadata = {
  title: "Hasil pencarian",
  robots: { index: false, follow: true },
};

const MODE_LABEL: Record<string, string> = {
  normalized: "Tanpa harakat",
  exact: "Persis (peka harakat)",
  stem: "Bentuk dasar",
  root: "Akar kata (eksperimental)",
};

const FACETS: { key: string; param: string; label: string }[] = [
  { key: "categories", param: "category", label: "Kategori" },
  { key: "books", param: "book", label: "Judul buku" },
  { key: "authors", param: "author", label: "Pengarang" },
  { key: "madhhabs", param: "madhhab", label: "Mazhab" },
  { key: "languages", param: "lang", label: "Bahasa" },
  { key: "centuries", param: "century", label: "Abad Hijriah (wafat)" },
  { key: "publishers", param: "publisher", label: "Penerbit" },
  { key: "muhaqqiqs", param: "muhaqqiq", label: "Muhaqqiq" },
  { key: "collections", param: "collection", label: "Koleksi" },
  { key: "verified", param: "verified", label: "Status verifikasi" },
];

export default function SearchPage({ searchParams }: PageProps<"/search">) {
  return (
    <Suspense fallback={<ResultsSkeleton />}>
      <SearchView searchParams={searchParams} />
    </Suspense>
  );
}

function ResultsSkeleton() {
  return (
    <div className="mx-auto max-w-[1440px] px-4 py-6 md:px-6">
      <Skeleton className="h-11 w-full max-w-3xl" />
      <div className="mt-6 grid gap-6 lg:grid-cols-[260px_1fr]">
        <div className="hidden space-y-3 lg:block">
          <Skeleton className="h-40" />
          <Skeleton className="h-40" />
        </div>
        <div className="space-y-3">
          {Array.from({ length: 5 }).map((_, i) => (
            <Skeleton key={i} className="h-36" />
          ))}
        </div>
      </div>
    </div>
  );
}

async function SearchView({ searchParams }: { searchParams: Promise<SP> }) {
  const sp = await searchParams;
  const q = first(sp.q)?.trim() ?? "";
  const keep = toQuery(sp, { q: null, page: null, within: null });
  if (!q) {
    return (
      <div className="mx-auto max-w-3xl px-4 py-16">
        <SearchBox autoFocus />
        <p className="mt-6 text-center text-muted">Masukkan kata, frasa dalam tanda kutip, atau kombinasi Boolean.</p>
      </div>
    );
  }
  let data: SearchResponse | null = null;
  let error: ServerApiError | null = null;
  try {
    data = await serverApi<SearchResponse>(`/search?${backendQuery(sp)}`, { notFoundOn404: false });
  } catch (e) {
    error = e instanceof ServerApiError ? e : new ServerApiError(500, "error", "Gagal menghubungi mesin pencarian");
  }
  const view = (first(sp.view) as View | "book" | "author") ?? "comfortable";
  const mode = first(sp.mode) ?? "normalized";
  const activeFilters = FACETS.flatMap((f) => list(sp[f.param]).map((id) => ({ ...f, id })));
  const extra = [
    ...(["edition", "volume", "chapter"] as const).filter((k) => sp[k]).map((k) => ({ param: k, label: { edition: "Edisi", volume: "Jilid", chapter: "Bab" }[k] })),
    ...(["death_min", "death_max", "year_min", "year_max", "page_min", "page_max"] as const).filter((k) => sp[k]).map((k) => ({ param: k, label: `${k.replace("_", " ")}: ${first(sp[k])}` })),
  ];
  const within = ([] as string[]).concat(sp.within ?? []);

  return (
    <div className="mx-auto max-w-[1440px] px-4 py-5 md:px-6">
      <div className="flex flex-col gap-3 md:flex-row md:items-center">
        <div className="w-full max-w-3xl">
          <SearchBox size="md" initial={q} extraParams={keep} />
        </div>
        <Link href={`/advanced?${toQuery(sp)}`} className="inline-flex h-9 shrink-0 items-center gap-1.5 text-sm text-brand hover:underline">
          <SlidersHorizontal className="h-4 w-4" /> Pencarian lanjutan
        </Link>
      </div>

      {error ? (
        <div className="mt-6 max-w-3xl">
          <Alert>
            <p className="font-medium">{error.message}</p>
            {error.code === "invalid_query" && error.position !== undefined ? (
              <p dir="auto" className="mt-2 font-mono text-xs">
                {q.slice(0, error.position)}
                <span className="rounded bg-danger px-0.5 text-white">{q.slice(error.position, error.position + 1) || "␣"}</span>
                {q.slice(error.position + 1)}
              </p>
            ) : null}
            <p className="mt-2">
              Lihat <Link href="/help/search" className="underline">panduan sintaks pencarian</Link>.
            </p>
          </Alert>
        </div>
      ) : data ? (
        <div className="mt-5 grid gap-6 lg:grid-cols-[260px_minmax(0,1fr)] xl:grid-cols-[280px_minmax(0,1fr)]">
          <FilterDrawer activeCount={activeFilters.length + extra.length}>
            <Facets data={data} sp={sp} />
          </FilterDrawer>
          <section aria-label="Hasil pencarian" className="min-w-0">
            <Summary data={data} mode={mode} q={q} within={within} sp={sp} />
            {activeFilters.length || extra.length || within.length ? (
              <div className="mb-3 flex flex-wrap gap-2">
                {within.map((w, i) => (
                  <Link key={`w${i}`} href={`/search?${toQuery(sp, { within: within.filter((_, j) => j !== i), page: null })}`} className="inline-flex items-center gap-1 rounded-full bg-accent-soft px-3 py-1 text-xs text-accent">
                    dalam hasil: <span dir="auto">{w}</span> <X className="h-3 w-3" />
                  </Link>
                ))}
                {activeFilters.map((f) => {
                  const label = data.facets?.[f.key]?.find((x) => String(x.id) === f.id)?.label ?? `#${f.id}`;
                  return (
                    <Link key={`${f.param}${f.id}`} href={`/search?${toggleInList(sp, f.param, f.id)}`} className="inline-flex items-center gap-1 rounded-full bg-brand-soft px-3 py-1 text-xs text-brand-strong">
                      {f.label}: <span dir="auto">{label}</span> <X className="h-3 w-3" aria-label="Hapus filter" />
                    </Link>
                  );
                })}
                {extra.map((f) => (
                  <Link key={f.param} href={`/search?${toQuery(sp, { [f.param]: null, page: null })}`} className="inline-flex items-center gap-1 rounded-full bg-brand-soft px-3 py-1 text-xs text-brand-strong">
                    {f.label} <X className="h-3 w-3" />
                  </Link>
                ))}
                <Link href={`/search?${toQuery({ q, mode: sp.mode, fold: sp.fold, clitics: sp.clitics, fuzzy: sp.fuzzy, scope: sp.scope, whole: sp.whole, tatweel: sp.tatweel })}`} className="px-2 py-1 text-xs text-muted underline">
                  Hapus semua filter
                </Link>
              </div>
            ) : null}
            <div className="mb-4 flex flex-wrap items-center gap-2">
              <SortSelect sp={sp} />
              <ViewSwitch sp={sp} view={view} />
              <div className="ms-auto flex items-center gap-2">
                <SaveSearch q={q} sp={sp} />
              </div>
            </div>
            {data.title_matches?.length ? (
              <section aria-label="Judul kitab yang cocok" className="mb-4 rounded-lg border border-border bg-surface px-4 py-3">
                <h2 className="mb-2 flex items-center gap-2 text-sm font-medium text-muted">
                  <BookOpen className="h-4 w-4" aria-hidden /> Judul kitab yang cocok
                </h2>
                <ul className="flex flex-wrap gap-2">
                  {data.title_matches.map((b) => (
                    <li key={b.id}>
                      <Link href={`/books/${encodeURIComponent(b.slug)}`} className="block rounded-md border border-border px-3 py-1.5 hover:border-brand">
                        <span dir="auto" className={`font-medium text-brand ${isArabic(b.title) ? "ar-tight text-base" : "text-sm"}`}>{b.title}</span>
                        {b.author ? <span dir="auto" className="ms-2 text-xs text-muted">{b.author}</span> : null}
                      </Link>
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}
            {data.did_you_mean ? (
              <div className="mb-4 flex items-center gap-2 rounded-lg border border-accent/30 bg-accent-soft px-4 py-3 text-sm text-text">
                <Info className="h-4 w-4 text-accent" />
                Maksud Anda:{" "}
                <Link href={`/search?${toQuery(sp, { q: data.did_you_mean.query, page: null })}`} dir="auto" className={`font-semibold text-brand underline ${isArabic(data.did_you_mean.query) ? "ar-tight text-lg" : ""}`}>
                  {data.did_you_mean.query}
                </Link>
                ?
              </div>
            ) : null}
            {data.fuzzy ? (
              <div className="mb-4 flex items-start gap-2 rounded-lg border border-border bg-surface-2 px-4 py-3 text-sm text-muted">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-accent" />
                Toleransi salah ketik aktif: hasil dapat memuat kata yang mirip, bukan hanya kata yang persis. Hasil yang persis diberi bobot lebih tinggi.{" "}
                <Link href={`/search?${toQuery(sp, { fuzzy: null, page: null })}`} className="underline">Nonaktifkan</Link>
              </div>
            ) : null}
            {data.hits.length === 0 ? (
              <Empty icon={<SearchX className="h-8 w-8" />} title="Tidak ada hasil">
                Coba hapus filter, gunakan mode <Link className="text-brand underline" href={`/search?${toQuery(sp, { mode: null, fold: "alif,ya,waw,yahamza,ta", page: null })}`}>penyatuan huruf</Link>,{" "}
                aktifkan <Link className="text-brand underline" href={`/search?${toQuery(sp, { clitics: "1", page: null })}`}>kata bersambung (و ف ب ك ل)</Link>, atau{" "}
                <Link className="text-brand underline" href={`/search?${toQuery(sp, { fuzzy: "1", page: null })}`}>toleransi salah ketik</Link>.
              </Empty>
            ) : (
              <Results hits={data.hits} q={q} sp={sp} view={view} />
            )}
            <Pagination data={data} sp={sp} />
            {data.hits.length ? (
              <div className="mt-6">
                <WithinSearch sp={sp} />
              </div>
            ) : null}
          </section>
        </div>
      ) : null}
    </div>
  );
}

function Summary({ data, mode, q, within, sp }: { data: SearchResponse; mode: string; q: string; within: string[]; sp: SP }) {
  const c = data.counts;
  return (
    <div className="mb-3">
      <p className="text-sm text-muted">
        <span className="font-semibold text-text tabular-nums">{fmtNumber(c.segments)}</span> segmen cocok
        {c.pages != null ? (
          <>
            {" · "}
            <span className="font-semibold text-text tabular-nums">{c.pages_is_estimate ? "≥ " : ""}{fmtNumber(c.pages)}</span> halaman
          </>
        ) : null}
        {c.books != null ? (
          <>
            {" · "}
            <span className="font-semibold text-text tabular-nums">{fmtNumber(c.books)}</span> buku
          </>
        ) : null}
        {c.authors != null ? (
          <>
            {" · "}
            <span className="font-semibold text-text tabular-nums">{fmtNumber(c.authors)}</span> pengarang
          </>
        ) : null}
        {" · "}
        <span title={`Mesin: ${data.took.engine_ms.toFixed(1)} ms · highlight: ${data.took.highlight_ms.toFixed(1)} ms · metadata: ${data.took.enrich_ms.toFixed(1)} ms`}>
          {data.took.total_ms.toFixed(0)} ms{data.took.cache ? " (cache)" : ""}
        </span>
      </p>
      <p className="mt-1 text-xs text-subtle">
        Mode: {MODE_LABEL[mode] ?? mode}
        {first(sp.fold) ? ` · penyatuan huruf: ${first(sp.fold)}` : ""}
        {first(sp.clitics) === "1" ? " · termasuk kata bersambung" : ""}
        {" · "}Query: <code dir="auto" className="rounded bg-surface-2 px-1">{data.query.canonical}</code>
        {within.length ? ` · di dalam ${within.length} pencarian sebelumnya` : ""}
        {" · "}
        {c.occurrences_on_page} kemunculan pada halaman hasil ini (dihitung dari teks asli)
      </p>
      <span className="sr-only">Hasil untuk {q}</span>
    </div>
  );
}

function ViewSwitch({ sp, view }: { sp: SP; view: string }) {
  const views: [string, string][] = [
    ["compact", "Ringkas"],
    ["comfortable", "Nyaman"],
    ["expanded", "Diperluas"],
    ["book", "Per buku"],
    ["author", "Per pengarang"],
  ];
  return (
    <div role="group" aria-label="Tampilan hasil" className="flex flex-wrap rounded-lg border border-border-strong p-0.5">
      {views.map(([v, l]) => (
        <Link
          key={v}
          href={`/search?${toQuery(sp, { view: v === "comfortable" ? null : v })}`}
          aria-current={view === v ? "true" : undefined}
          scroll={false}
          className={`rounded-md px-2.5 py-1 text-xs ${view === v ? "bg-brand text-brand-contrast" : "text-muted hover:text-text"}`}
        >
          {l}
        </Link>
      ))}
    </div>
  );
}

function Results({ hits: rows, q, sp, view }: { hits: SearchHit[]; q: string; sp: SP; view: string }) {
  // seg_id dipakai sebagai key: bila kembar, React meninggalkan kartu pencarian
  // sebelumnya di layar.
  const hits = [...new Map(rows.map((h) => [h.seg_id, h])).values()];
  if (view === "book" || view === "author") {
    const groups = new Map<string, { title: string; hits: SearchHit[] }>();
    for (const h of hits) {
      const key = view === "book" ? `b${h.book.id}` : `a${h.authors[0]?.id ?? 0}`;
      const title = view === "book" ? h.book.title : h.authors[0]?.name ?? "Pengarang tidak diketahui";
      if (!groups.has(key)) groups.set(key, { title, hits: [] });
      groups.get(key)!.hits.push(h);
    }
    return (
      <div className="space-y-6">
        {[...groups.entries()].map(([k, g]) => (
          <section key={k}>
            <h2 dir="auto" className={`mb-2 border-b border-border pb-1 font-semibold ${isArabic(g.title) ? "ar-tight text-xl" : ""}`}>
              {g.title} <span className="text-sm font-normal text-muted">({g.hits.length})</span>
            </h2>
            <div className="space-y-3">
              {g.hits.map((h, i) => (
                <ResultCard key={h.seg_id} h={h} q={q} sp={sp} view="compact" index={i} />
              ))}
            </div>
          </section>
        ))}
      </div>
    );
  }
  return (
    <ol className="space-y-3">
      {hits.map((h, i) => (
        <li key={h.seg_id}>
          <ResultCard h={h} q={q} sp={sp} view={view as View} index={i} />
        </li>
      ))}
    </ol>
  );
}

function Pagination({ data, sp }: { data: SearchResponse; sp: SP }) {
  const total = data.counts.segments;
  const pages = Math.min(Math.ceil(total / data.size), data.max_page);
  if (pages <= 1) return null;
  const cur = data.page;
  const nums = Array.from(new Set([1, cur - 2, cur - 1, cur, cur + 1, cur + 2, pages])).filter((n) => n >= 1 && n <= pages).sort((a, b) => a - b);
  const href = (p: number) => `/search?${toQuery(sp, { page: p === 1 ? null : String(p) })}`;
  return (
    <nav aria-label="Halaman hasil" className="mt-6 flex flex-wrap items-center justify-center gap-1">
      {cur > 1 ? (
        <Link href={href(cur - 1)} className="inline-flex h-9 items-center gap-1 rounded-lg px-3 text-sm hover:bg-surface-2">
          <ChevronLeft className="h-4 w-4" /> Sebelumnya
        </Link>
      ) : null}
      {nums.map((n, i) => (
        <span key={n} className="flex items-center">
          {i > 0 && n - nums[i - 1] > 1 ? <span className="px-1 text-subtle">…</span> : null}
          <Link href={href(n)} aria-current={n === cur ? "page" : undefined} className={`grid h-9 min-w-9 place-items-center rounded-lg px-2 text-sm tabular-nums ${n === cur ? "bg-brand text-brand-contrast" : "hover:bg-surface-2"}`}>
            {n}
          </Link>
        </span>
      ))}
      {cur < pages ? (
        <Link href={href(cur + 1)} className="inline-flex h-9 items-center gap-1 rounded-lg px-3 text-sm hover:bg-surface-2">
          Berikutnya <ChevronRight className="h-4 w-4" />
        </Link>
      ) : null}
      {total > data.max_page * data.size ? (
        <p className="w-full pt-2 text-center text-xs text-muted">
          Hanya {fmtNumber(data.max_page * data.size)} hasil teratas yang dapat dijelajahi per halaman. Persempit dengan filter atau pencarian di dalam hasil.
        </p>
      ) : null}
    </nav>
  );
}

function Facets({ data, sp }: { data: SearchResponse; sp: SP }) {
  if (!data.facets) return null;
  return (
    <div className="space-y-5">
      {FACETS.map((f) => {
        const items: FacetItem[] = data.facets?.[f.key] ?? [];
        if (!items.length) return null;
        const selected = list(sp[f.param]);
        return (
          <details key={f.key} open={selected.length > 0 || ["categories", "books", "authors"].includes(f.key)} className="group">
            <summary className="mb-2 flex cursor-pointer list-none items-center justify-between text-xs font-semibold uppercase tracking-wider text-muted hover:text-text">
              {f.label}
              <span className="text-subtle transition-transform group-open:rotate-90" aria-hidden>›</span>
            </summary>
            <ul className="space-y-0.5">
              {items.slice(0, 12).map((it) => {
                const on = selected.includes(String(it.id));
                return (
                  <li key={it.id}>
                    <Link
                      href={`/search?${toggleInList(sp, f.param, it.id)}`}
                      scroll={false}
                      aria-current={on ? "true" : undefined}
                      data-facet="1"
                      className={`flex items-center justify-between gap-2 rounded-md px-2 py-1.5 text-sm ${on ? "bg-brand-soft text-brand-strong" : "hover:bg-surface-2"}`}
                    >
                      <span className="flex min-w-0 items-center gap-2">
                        <span className={`grid h-4 w-4 shrink-0 place-items-center rounded border ${on ? "border-brand bg-brand text-brand-contrast" : "border-border-strong"}`} aria-hidden>
                          {on ? "✓" : ""}
                        </span>
                        <span dir="auto" className={`truncate ${isArabic(it.label) ? "ar-tight text-base" : ""}`}>{it.label}</span>
                        {on ? <span className="sr-only"> (terpilih)</span> : null}
                      </span>
                      <span className="shrink-0 text-xs text-muted tabular-nums">{fmtNumber(it.count)}</span>
                    </Link>
                  </li>
                );
              })}
            </ul>
          </details>
        );
      })}
      <RangeFilter sp={sp} />
      <p className="text-[11px] leading-relaxed text-subtle">Angka faset = jumlah segmen teks (halaman × lapisan) yang cocok.</p>
    </div>
  );
}

function RangeFilter({ sp }: { sp: SP }) {
  return (
    <form action="/search" className="space-y-2">
      {Object.entries(Object.fromEntries(new URLSearchParams(toQuery(sp, { death_min: null, death_max: null, year_min: null, year_max: null, page: null })))).map(([k, v]) => (
        <input key={k} type="hidden" name={k} value={v} />
      ))}
      <p className="text-xs font-semibold uppercase tracking-wider text-muted">Rentang tahun</p>
      <div className="grid grid-cols-2 gap-2">
        <input name="death_min" defaultValue={first(sp.death_min)} inputMode="numeric" placeholder="Wafat dari (H)" aria-label="Tahun wafat minimal" className="h-9 rounded-md border border-border-strong bg-surface px-2 text-sm" />
        <input name="death_max" defaultValue={first(sp.death_max)} inputMode="numeric" placeholder="sampai (H)" aria-label="Tahun wafat maksimal" className="h-9 rounded-md border border-border-strong bg-surface px-2 text-sm" />
        <input name="year_min" defaultValue={first(sp.year_min)} inputMode="numeric" placeholder="Terbit dari (M)" aria-label="Tahun terbit minimal" className="h-9 rounded-md border border-border-strong bg-surface px-2 text-sm" />
        <input name="year_max" defaultValue={first(sp.year_max)} inputMode="numeric" placeholder="sampai (M)" aria-label="Tahun terbit maksimal" className="h-9 rounded-md border border-border-strong bg-surface px-2 text-sm" />
      </div>
      <button className="h-8 w-full rounded-md border border-border-strong text-sm hover:bg-surface-2">Terapkan</button>
    </form>
  );
}
