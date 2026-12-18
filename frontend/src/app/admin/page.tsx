"use client";

import Link from "next/link";
import { fmtBytes, Loading, Stat, useApi } from "@/components/admin/shell";
import { PageTitle } from "@/components/ui";
import { fmtNumber, isArabic } from "@/lib/search-url";

interface Dash {
  counts: Record<string, number | Record<string, number>>;
  popular: { query: string; count: number }[];
  zero_results: { query: string; count: number }[];
  search_latency_24h_ms: { p50: number | null; p95: number | null; p99: number | null; note: string };
  index: { version: number; docs: number; bytes: number; rebuilding: boolean };
  uptime_s: number;
}

export default function AdminDashboard() {
  const { data, error } = useApi<Dash>("/admin/dashboard");
  if (!data) return <Loading error={error} />;
  const c = data.counts as Record<string, number>;
  const jobs = (data.counts.jobs ?? {}) as Record<string, number>;
  const ms = (v: number | null) => (v == null ? "–" : `${v.toFixed(1)} ms`);
  return (
    <div className="space-y-8">
      <PageTitle title="Dashboard" subtitle={`Server aktif ${Math.floor(data.uptime_s / 3600)} jam ${Math.floor((data.uptime_s % 3600) / 60)} menit`} />
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4 xl:grid-cols-6">
        <Stat label="Buku" value={fmtNumber(c.books)} hint={`${fmtNumber(c.books_published)} terbit`} />
        <Stat label="Edisi" value={fmtNumber(c.editions)} />
        <Stat label="Tokoh" value={fmtNumber(c.authors)} />
        <Stat label="Jilid" value={fmtNumber(c.volumes)} />
        <Stat label="Halaman" value={fmtNumber(c.pages)} />
        <Stat label="Kategori" value={fmtNumber(c.categories)} />
        <Stat label="Pengguna" value={fmtNumber(c.users)} />
        <Stat label="Pencarian" value={fmtNumber(c.searches_total)} hint={`${fmtNumber(c.searches_24h)} dalam 24 jam`} />
        <Stat label="Tanpa hasil (7 hari)" value={fmtNumber(c.zero_results_7d)} />
        <Stat label="Ukuran database" value={fmtBytes(c.db_bytes)} />
        <Stat label="Ukuran indeks" value={fmtBytes(data.index.bytes)} hint={`v${data.index.version} · ${fmtNumber(data.index.docs)} segmen${data.index.rebuilding ? " · membangun ulang" : ""}`} />
        <Stat label="Antrean indeks" value={fmtNumber(c.outbox_pending)} hint="perubahan menunggu indexing" />
      </div>
      <div className="grid gap-6 lg:grid-cols-3">
        <section className="rounded-xl border border-border bg-surface p-4">
          <h2 className="mb-3 font-semibold">Latensi pencarian (24 jam)</h2>
          <dl className="grid grid-cols-3 gap-2 text-center">
            <div><dt className="text-xs text-muted">P50</dt><dd className="text-lg font-semibold">{ms(data.search_latency_24h_ms.p50)}</dd></div>
            <div><dt className="text-xs text-muted">P95</dt><dd className="text-lg font-semibold">{ms(data.search_latency_24h_ms.p95)}</dd></div>
            <div><dt className="text-xs text-muted">P99</dt><dd className="text-lg font-semibold">{ms(data.search_latency_24h_ms.p99)}</dd></div>
          </dl>
          <p className="mt-2 text-xs text-subtle">{data.search_latency_24h_ms.note}</p>
          <h3 className="mb-1 mt-4 text-sm font-semibold">Pekerjaan latar</h3>
          <p className="text-sm text-muted">{Object.entries(jobs).map(([k, v]) => `${k}: ${v}`).join(" · ") || "Tidak ada"}</p>
          {c.imports_failed ? <Link href="/admin/imports" className="mt-2 block text-sm text-danger underline">{c.imports_failed} import gagal</Link> : null}
        </section>
        <QueryList title="Pencarian populer (30 hari)" items={data.popular} />
        <QueryList title="Pencarian tanpa hasil (30 hari)" items={data.zero_results} />
      </div>
    </div>
  );
}

function QueryList({ title, items }: { title: string; items: { query: string; count: number }[] }) {
  return (
    <section className="rounded-xl border border-border bg-surface p-4">
      <h2 className="mb-3 font-semibold">{title}</h2>
      {items.length ? (
        <ol className="space-y-1 text-sm">
          {items.map((p) => (
            <li key={p.query} className="flex justify-between gap-2">
              <Link href={`/search?q=${encodeURIComponent(p.query)}`} dir="auto" className={`truncate text-brand ${isArabic(p.query) ? "ar-tight" : ""}`}>{p.query}</Link>
              <span className="text-muted tabular-nums">{p.count}</span>
            </li>
          ))}
        </ol>
      ) : <p className="text-sm text-muted">Belum ada data.</p>}
    </section>
  );
}
