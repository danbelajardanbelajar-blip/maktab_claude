"use client";

import Link from "next/link";
import { useState } from "react";
import { Loading, Table, useApi } from "@/components/admin/shell";
import { PageTitle } from "@/components/ui";
import { isArabic } from "@/lib/search-url";

interface A {
  days: number;
  by_day: { date: string; searches: number; zero: number; p95_ms: number | null }[];
  top: { query: string; count: number; avg_results: number }[];
  zero_results: { query: string; count: number }[];
  modes: { mode: string; count: number }[];
}

export default function Analytics() {
  const [days, setDays] = useState(30);
  const { data, error } = useApi<A>(`/admin/analytics?days=${days}`);
  if (!data) return <Loading error={error} />;
  const max = Math.max(1, ...data.by_day.map((d) => d.searches));
  return (
    <div className="space-y-6">
      <PageTitle title="Analitik pencarian" actions={
        <select value={days} onChange={(e) => setDays(Number(e.target.value))} aria-label="Periode" className="h-10 rounded-lg border border-border-strong bg-surface px-3 text-sm">
          {[7, 30, 90, 365].map((d) => <option key={d} value={d}>{d} hari</option>)}
        </select>
      } />
      <section className="rounded-xl border border-border bg-surface p-4">
        <h2 className="mb-3 font-semibold">Pencarian per hari</h2>
        {data.by_day.length ? (
          <div className="flex h-40 items-end gap-1" role="img" aria-label="Grafik jumlah pencarian per hari">
            {data.by_day.map((d) => (
              <div key={d.date} className="group relative flex flex-1 flex-col justify-end" title={`${d.date}: ${d.searches} pencarian, ${d.zero} tanpa hasil, P95 ${d.p95_ms?.toFixed(1) ?? "–"} ms`}>
                <div className="rounded-t bg-brand" style={{ height: `${(d.searches / max) * 100}%` }} />
                <div className="bg-danger/70" style={{ height: `${(d.zero / max) * 100}%` }} />
              </div>
            ))}
          </div>
        ) : <p className="text-sm text-muted">Belum ada data.</p>}
        <p className="mt-2 text-xs text-muted">Hijau: pencarian · merah: tanpa hasil. Arahkan kursor untuk rincian.</p>
      </section>
      <div className="grid gap-6 lg:grid-cols-2">
        <section>
          <h2 className="mb-2 font-semibold">Query teratas</h2>
          <Table head={["Query", "Jumlah", "Rata-rata hasil"]}>
            {data.top.map((t) => (
              <tr key={t.query}><td className="px-3 py-1.5"><Link href={`/search?q=${encodeURIComponent(t.query)}`} dir="auto" className={`text-brand ${isArabic(t.query) ? "ar-tight" : ""}`}>{t.query}</Link></td><td className="px-3 py-1.5 tabular-nums">{t.count}</td><td className="px-3 py-1.5 tabular-nums">{t.avg_results.toFixed(1)}</td></tr>
            ))}
          </Table>
        </section>
        <section>
          <h2 className="mb-2 font-semibold">Tanpa hasil (peluang koleksi baru)</h2>
          <Table head={["Query", "Jumlah"]}>
            {data.zero_results.map((t) => (
              <tr key={t.query}><td className="px-3 py-1.5" dir="auto">{t.query}</td><td className="px-3 py-1.5 tabular-nums">{t.count}</td></tr>
            ))}
          </Table>
          <h2 className="mb-2 mt-6 font-semibold">Mode pencarian</h2>
          <p className="text-sm text-muted">{data.modes.map((m) => `${m.mode}: ${m.count}`).join(" · ") || "–"}</p>
        </section>
      </div>
    </div>
  );
}
