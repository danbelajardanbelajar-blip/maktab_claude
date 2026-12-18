import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { Skeleton } from "@/components/ui";
import { publicApi, serverApi } from "@/lib/server";

interface SurahData {
  surah: { id: number; name: string; ayahs: number };
  prev: { id: number; name: string } | null;
  next: { id: number; name: string } | null;
  ayahs: { id: number; no: number; text: string; page: number | null }[];
}

const arDigits = (n: number) => String(n).replace(/\d/g, (d) => "٠١٢٣٤٥٦٧٨٩"[Number(d)]);

export async function generateMetadata({ params }: PageProps<"/quran/[surah]">): Promise<Metadata> {
  const { surah } = await params;
  const d = await publicApi<SurahData>(`/quran/${encodeURIComponent(surah)}`);
  return d ? { title: `Surah ${d.surah.name}`, description: `Surah ke-${d.surah.id}, ${d.surah.ayahs} ayat.`, alternates: { canonical: `/quran/${d.surah.id}` } } : { title: "Al-Qur'an" };
}

export default function SurahPage({ params }: PageProps<"/quran/[surah]">) {
  return (
    <Suspense fallback={<div className="mx-auto max-w-3xl px-4 py-10"><Skeleton className="h-96" /></div>}>
      <Content params={params} />
    </Suspense>
  );
}

async function Content({ params }: { params: Promise<{ surah: string }> }) {
  const { surah } = await params;
  const d = await serverApi<SurahData>(`/quran/${encodeURIComponent(surah)}`);
  return (
    <article className="mx-auto max-w-3xl px-4 py-8 md:px-6">
      <nav aria-label="Breadcrumb" className="mb-4 text-sm text-muted">
        <Link href="/quran" className="hover:text-text">Al-Qur&apos;an</Link> › Surah {d.surah.id}
      </nav>
      <header className="mb-6 text-center">
        <h1 dir="rtl" lang="ar" className="ar text-4xl font-semibold">سورة {d.surah.name}</h1>
        <p className="mt-1 text-sm text-muted">Surah ke-{d.surah.id} · {d.surah.ayahs} ayat</p>
      </header>
      <ol dir="rtl" lang="ar" className="space-y-1 text-2xl leading-[2.4]">
        {d.ayahs.map((a) => (
          <li key={a.id} id={`ayah-${a.no}`} className="scroll-mt-24 rounded-lg px-2 target:bg-accent-soft">
            {a.text} <span className="font-sans text-base text-accent" aria-label={`ayat ${a.no}`}>﴿{arDigits(a.no)}﴾</span>
          </li>
        ))}
      </ol>
      <nav aria-label="Surah lain" className="mt-10 flex justify-between gap-2 text-sm">
        {d.prev ? <Link href={`/quran/${d.prev.id}`} className="rounded-lg border border-border px-3 py-2 hover:border-brand">‹ {d.prev.id}. <span dir="rtl" lang="ar">{d.prev.name}</span></Link> : <span />}
        {d.next ? <Link href={`/quran/${d.next.id}`} className="rounded-lg border border-border px-3 py-2 hover:border-brand">{d.next.id}. <span dir="rtl" lang="ar">{d.next.name}</span> ›</Link> : <span />}
      </nav>
    </article>
  );
}
