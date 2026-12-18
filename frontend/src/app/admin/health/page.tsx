"use client";

import { useEffect } from "react";
import { fmtBytes, Loading, Stat, useApi } from "@/components/admin/shell";
import { Badge, PageTitle } from "@/components/ui";

interface H {
  status: string;
  database: { ok: boolean; latency_ms: number; pool: { size: number; idle: number } };
  search: { ok: boolean; docs: number; latency_ms: number; permits_available: number };
  jobs: { stuck: number; dead: number };
  cache: { search_entries: number; meta_entries: number };
  memory: { rss_bytes: number } | null;
  data_dir: string;
  version: string;
  uptime_s: number;
}

export default function Health() {
  const { data, error, reload } = useApi<H>("/admin/health");
  useEffect(() => {
    const t = setInterval(() => void reload(), 5000);
    return () => clearInterval(t);
  }, [reload]);
  if (!data) return <Loading error={error} />;
  return (
    <div className="space-y-6">
      <PageTitle title="Kesehatan sistem" subtitle={`MAKTAB v${data.version} · aktif ${Math.floor(data.uptime_s / 60)} menit · data: ${data.data_dir}`} actions={<Badge tone={data.status === "ok" ? "brand" : "danger"}>{data.status === "ok" ? "Sehat" : "Terganggu"}</Badge>} />
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Stat label="PostgreSQL" value={data.database.ok ? "OK" : "GAGAL"} hint={`${data.database.latency_ms.toFixed(1)} ms · pool ${data.database.pool.size} (${data.database.pool.idle} idle)`} />
        <Stat label="Mesin pencarian" value={data.search.ok ? "OK" : "GAGAL"} hint={`${data.search.docs} segmen · slot bebas ${data.search.permits_available}`} />
        <Stat label="Pekerjaan macet / dead" value={`${data.jobs.stuck} / ${data.jobs.dead}`} />
        <Stat label="Memori proses" value={data.memory ? fmtBytes(data.memory.rss_bytes) : "n/a"} hint={data.memory ? "RSS" : "hanya tersedia di Linux"} />
        <Stat label="Cache pencarian" value={data.cache.search_entries} hint="entri" />
        <Stat label="Cache metadata" value={data.cache.meta_entries} hint="entri" />
      </div>
      <p className="text-sm text-muted">Diperbarui otomatis setiap 5 detik. Endpoint publik untuk pemantauan eksternal: <code>/api/healthz</code>.</p>
    </div>
  );
}
