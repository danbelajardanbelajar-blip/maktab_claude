import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { SnippetView } from "@/components/frags";
import { Empty, PageTitle, Skeleton, inputCls } from "@/components/ui";
import { serverApi } from "@/lib/server";
import { first, fmtNumber } from "@/lib/search-url";
import type { Snippet } from "@/lib/types";

export const metadata: Metadata = { title: "Perawi hadis", description: "Biografi perawi hadis: tingkatan (Ibnu Hajar & Adz-Dzahabi), wafat, guru, dan murid." };

interface Narrator {
  id: number;
  name: string;
  rank: string;
  dhahabi: string;
  death: string;
  teachers: number;
  students: number;
  snippet?: Snippet | null;
  related_snippet?: Snippet | null;
}

export default function NarratorsPage({ searchParams }: PageProps<"/narrators">) {
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <PageTitle title="Perawi hadis" subtitle="Cari nama perawi, guru, atau murid. Tingkatan menurut Ibnu Hajar (Taqrib) dan Adz-Dzahabi." />
      <Suspense fallback={<Skeleton className="h-96" />}>
        <List searchParams={searchParams} />
      </Suspense>
    </div>
  );
}

async function List({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const sp = await searchParams;
  const qs = new URLSearchParams();
  for (const k of ["q", "rank", "page"]) {
    const v = first(sp[k]);
    if (v) qs.set(k, v);
  }
  const d = await serverApi<{ total: number; page: number; size: number; items: Narrator[]; ranks?: { rank: string; count: number }[] }>(`/narrators?${qs}`);
  const pages = Math.min(Math.ceil(d.total / d.size), 25);
  const link = (patch: Record<string, string | null>) => {
    const u = new URLSearchParams(qs);
    for (const [k, v] of Object.entries(patch)) {
      if (v === null) u.delete(k);
      else u.set(k, v);
    }
    return `/narrators?${u}`;
  };
  const rank = first(sp.rank);
  return (
    <>
      <form className="mb-4 flex flex-wrap gap-2" action="/narrators" role="search">
        <input name="q" defaultValue={first(sp.q)} dir="auto" placeholder="Nama perawi, guru, atau murid… mis. الزهري" aria-label="Cari perawi" className={`${inputCls} w-full min-w-0 sm:max-w-md`} />
        <button className="h-10 rounded-lg bg-brand px-4 text-sm font-medium text-brand-contrast">Cari</button>
      </form>
      {d.ranks?.length ? (
        <nav aria-label="Saring menurut tingkatan" className="mb-6 flex flex-wrap gap-2">
          <Link href={link({ rank: null, page: null })} aria-current={!rank ? "page" : undefined} className={`rounded-full border px-3 py-1 text-sm ${!rank ? "border-brand bg-brand-soft text-brand-strong" : "border-border"}`}>Semua</Link>
          {d.ranks.slice(0, 10).map((r) => (
            <Link key={r.rank} href={link({ rank: r.rank, page: null })} aria-current={rank === r.rank ? "page" : undefined} className={`rounded-full border px-3 py-1 text-sm ${rank === r.rank ? "border-brand bg-brand-soft text-brand-strong" : "border-border"}`}>
              <span dir="rtl" lang="ar">{r.rank}</span> <span className="text-muted">{fmtNumber(r.count)}</span>
            </Link>
          ))}
        </nav>
      ) : null}
      <p className="mb-3 text-sm text-muted">{fmtNumber(d.total)} perawi</p>
      {d.items.length ? (
        <ul className="grid gap-2 md:grid-cols-2">
          {d.items.map((n) => (
            <li key={n.id}>
              <Link href={`/narrators/${n.id}`} className="block rounded-xl border border-border bg-surface px-4 py-3 hover:border-brand">
                <span dir="rtl" lang="ar" className="ar-tight block text-lg">{n.name || "—"}</span>
                <span className="mt-1 block text-xs text-muted">
                  {n.rank ? <span dir="rtl" lang="ar">{n.rank}</span> : "Tingkatan tidak tercatat"}
                  {n.death ? <> · w. <span dir="rtl">{n.death}</span></> : null} · {n.teachers} guru · {n.students} murid
                </span>
                {n.related_snippet && !n.snippet?.fragments.some((f) => f.hl) ? (
                  <span dir="rtl" lang="ar" className="mt-1 block truncate text-sm text-muted">guru/murid: <SnippetView snippet={n.related_snippet} /></span>
                ) : null}
              </Link>
            </li>
          ))}
        </ul>
      ) : (
        <Empty title="Tidak ada perawi yang cocok" />
      )}
      {pages > 1 ? (
        <nav aria-label="Halaman" className="mt-6 flex justify-center gap-2">
          {d.page > 1 ? <Link className="rounded-lg border border-border px-3 py-1.5 text-sm" href={link({ page: String(d.page - 1) })}>Sebelumnya</Link> : null}
          <span className="px-3 py-1.5 text-sm text-muted">Halaman {d.page} dari {pages}</span>
          {d.page < pages ? <Link className="rounded-lg border border-border px-3 py-1.5 text-sm" href={link({ page: String(d.page + 1) })}>Berikutnya</Link> : null}
        </nav>
      ) : null}
    </>
  );
}
