import type { Metadata } from "next";
import Link from "next/link";
import { Suspense } from "react";
import { Card, Skeleton } from "@/components/ui";
import { publicApi, serverApi } from "@/lib/server";

interface Narrator {
  id: number;
  name: string;
  kunya: string;
  nasab: string;
  rank: string;
  dhahabi: string;
  birth: string;
  death: string;
  teachers: string[];
  students: string[];
}

/** Nama tanpa kode kitab "( خ ت س )" untuk tautan pencarian. */
const bareName = (s: string) => s.replace(/\([^)]*\)/g, "").trim();

export async function generateMetadata({ params }: PageProps<"/narrators/[id]">): Promise<Metadata> {
  const { id } = await params;
  const n = await publicApi<Narrator>(`/narrators/${encodeURIComponent(id)}`);
  return n ? { title: n.name, description: [n.rank, n.death].filter(Boolean).join(" · ") || "Biografi perawi hadis", alternates: { canonical: `/narrators/${n.id}` } } : { title: "Perawi" };
}

export default function NarratorPage({ params }: PageProps<"/narrators/[id]">) {
  return (
    <Suspense fallback={<div className="mx-auto max-w-4xl px-4 py-10"><Skeleton className="h-64" /></div>}>
      <Content params={params} />
    </Suspense>
  );
}

function People({ title, list }: { title: string; list: string[] }) {
  return (
    <section>
      <h2 className="mb-2 text-sm font-semibold uppercase tracking-wider text-muted">{title} ({list.length})</h2>
      {list.length ? (
        <ul dir="rtl" lang="ar" className="ar-tight flex flex-wrap gap-2">
          {list.map((p, i) => (
            <li key={i}>
              <Link href={`/narrators?q=${encodeURIComponent(bareName(p))}`} className="inline-block rounded-full border border-border px-3 py-1 text-base hover:border-brand">{p}</Link>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-sm text-muted">Tidak tercatat.</p>
      )}
    </section>
  );
}

async function Content({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  const n = await serverApi<Narrator>(`/narrators/${encodeURIComponent(id)}`);
  const rows: [string, string][] = [
    ["Kunyah", n.kunya],
    ["Nasab", n.nasab],
    ["Tingkatan (Ibnu Hajar)", n.rank],
    ["Penilaian Adz-Dzahabi", n.dhahabi],
    ["Lahir", n.birth],
    ["Wafat", n.death],
  ];
  return (
    <article className="mx-auto max-w-4xl px-4 py-8 md:px-6">
      <nav aria-label="Breadcrumb" className="mb-4 text-sm text-muted"><Link href="/narrators" className="hover:text-text">Perawi hadis</Link></nav>
      <h1 dir="rtl" lang="ar" className="ar text-3xl font-semibold">{n.name || "—"}</h1>
      <Card className="mt-6 p-5">
        <dl className="grid gap-3 sm:grid-cols-2">
          {rows.filter(([, v]) => v).map(([k, v]) => (
            <div key={k}>
              <dt className="text-xs uppercase tracking-wider text-muted">{k}</dt>
              <dd dir="rtl" lang="ar" className="ar-tight text-lg">{v}</dd>
            </div>
          ))}
        </dl>
      </Card>
      <div className="mt-8 space-y-8">
        <People title="Guru" list={n.teachers} />
        <People title="Murid" list={n.students} />
      </div>
      <p className="mt-8 text-xs text-muted">Sumber: tabel perawi Maktabah Syamilah. Kode dalam kurung adalah rumus kitab hadis (mis. خ = Al-Bukhari).</p>
    </article>
  );
}
