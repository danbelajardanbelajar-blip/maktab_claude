import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { SnippetView } from "@/components/frags";
import { Empty, PageTitle, Skeleton, inputCls } from "@/components/ui";
import { serverApi } from "@/lib/server";
import { first, fmtNumber } from "@/lib/search-url";
import type { Snippet } from "@/lib/types";

export const metadata: Metadata = { title: "Al-Qur'an", description: "Baca dan cari ayat Al-Qur'an: dengan atau tanpa harakat, frasa, Boolean, dan akar kata." };

interface Surah {
  id: number;
  name: string;
  ayahs: number;
}
interface Hit {
  id: number;
  surah: { id: number; name: string };
  no: number;
  page: number | null;
  snippet: Snippet | null;
}

export default function QuranPage({ searchParams }: PageProps<"/quran">) {
  return (
    <div className="mx-auto max-w-[1180px] px-4 py-8 md:px-6">
      <PageTitle title="Al-Qur'an" subtitle="114 surah, 6.236 ayat. Cari dengan atau tanpa harakat, frasa persis, Boolean, NEAR, atau akar kata." />
      <Suspense fallback={<Skeleton className="h-96" />}>
        <Content searchParams={searchParams} />
      </Suspense>
    </div>
  );
}

async function Content({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const sp = await searchParams;
  const q = first(sp.q)?.trim() ?? "";
  const mode = first(sp.mode) ?? "";
  const index = await serverApi<{ surahs: Surah[] }>("/quran");
  const form = (
    <form className="mb-6 flex flex-wrap gap-2" action="/quran" role="search">
      <input name="q" defaultValue={q} dir="auto" placeholder="Kata, frasa, atau Boolean… mis. الصراط المستقيم" aria-label="Cari ayat" className={`${inputCls} w-full min-w-0 sm:max-w-md`} />
      <select name="mode" defaultValue={mode} aria-label="Mode pencocokan" className={`${inputCls} w-full min-w-0 sm:w-auto`}>
        <option value="">Abaikan harakat</option>
        <option value="exact">Harakat persis</option>
        <option value="stem">Bentuk dasar</option>
        <option value="root">Akar kata</option>
      </select>
      <select name="surah" defaultValue={first(sp.surah) ?? ""} aria-label="Batasi ke surah" className={`${inputCls} w-full min-w-0 sm:w-auto sm:max-w-56`}>
        <option value="">Semua surah</option>
        {index.surahs.map((s) => (
          <option key={s.id} value={s.id}>{s.id}. {s.name}</option>
        ))}
      </select>
      <button className="h-10 rounded-lg bg-brand px-4 text-sm font-medium text-brand-contrast">Cari</button>
    </form>
  );
  if (!q) {
    return (
      <>
        {form}
        <ul className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {index.surahs.map((s) => (
            <li key={s.id}>
              <Link href={`/quran/${s.id}`} className="flex items-center justify-between gap-3 rounded-xl border border-border bg-surface px-4 py-3 hover:border-brand">
                <span className="flex items-center gap-3">
                  <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-brand-soft text-xs font-semibold text-brand-strong">{s.id}</span>
                  <span dir="rtl" lang="ar" className="ar-tight text-lg">{s.name}</span>
                </span>
                <span className="text-sm text-muted">{s.ayahs} ayat</span>
              </Link>
            </li>
          ))}
        </ul>
      </>
    );
  }
  const qs = new URLSearchParams({ q });
  for (const k of ["mode", "surah", "page", "fold", "clitics"]) {
    const v = first(sp[k]);
    if (v) qs.set(k, v);
  }
  const d = await serverApi<{ total: number; page: number; size: number; items: Hit[] }>(`/quran/search?${qs}`);
  const pages = Math.min(Math.ceil(d.total / d.size), 34);
  const link = (p: number) => {
    const u = new URLSearchParams(qs);
    u.set("page", String(p));
    return `/quran?${u}`;
  };
  return (
    <>
      {form}
      <p className="mb-4 text-sm text-muted">{fmtNumber(d.total)} ayat cocok</p>
      {d.items.length ? (
        <ol className="space-y-3">
          {d.items.map((h) => (
            <li key={h.id} className="rounded-xl border border-border bg-surface px-4 py-3">
              <Link href={`/quran/${h.surah.id}#ayah-${h.no}`} className="mb-2 inline-block text-sm text-brand hover:underline">
                <span dir="rtl" lang="ar">{h.surah.name}</span> · ayat {h.no}
              </Link>
              {h.snippet ? <p dir="rtl" lang="ar" className="text-xl leading-loose"><SnippetView snippet={h.snippet} /></p> : null}
            </li>
          ))}
        </ol>
      ) : (
        <Empty title="Tidak ada ayat yang cocok">Coba mode &ldquo;Abaikan harakat&rdquo;, atau kurangi kata.</Empty>
      )}
      {pages > 1 ? (
        <nav aria-label="Halaman hasil" className="mt-6 flex justify-center gap-2">
          {d.page > 1 ? <Link className="rounded-lg border border-border px-3 py-1.5 text-sm" href={link(d.page - 1)}>Sebelumnya</Link> : null}
          <span className="px-3 py-1.5 text-sm text-muted">Halaman {d.page} dari {pages}</span>
          {d.page < pages ? <Link className="rounded-lg border border-border px-3 py-1.5 text-sm" href={link(d.page + 1)}>Berikutnya</Link> : null}
        </nav>
      ) : null}
    </>
  );
}
