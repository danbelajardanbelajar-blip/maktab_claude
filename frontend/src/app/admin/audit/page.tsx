"use client";

import { useState } from "react";
import { fmtDate, Loading, Table, useApi } from "@/components/admin/shell";
import { Button, PageTitle, inputCls } from "@/components/ui";

interface Log {
  id: number;
  action: string;
  entity: string;
  entity_id: string | null;
  data: Record<string, unknown>;
  actor: string | null;
  created_at: string;
}

export default function Audit() {
  const [entity, setEntity] = useState("");
  const [action, setAction] = useState("");
  const [page, setPage] = useState(1);
  const qs = new URLSearchParams({ page: String(page) });
  if (entity) qs.set("entity", entity);
  if (action) qs.set("action", action);
  const { data, error } = useApi<Log[]>(`/admin/audit?${qs}`);
  return (
    <div className="space-y-4">
      <PageTitle title="Audit log" subtitle="Setiap perubahan teks, metadata, pengguna, dan pengaturan tercatat di sini." />
      <div className="flex flex-wrap gap-2">
        <select value={entity} onChange={(e) => { setEntity(e.target.value); setPage(1); }} aria-label="Entitas" className={`${inputCls} w-auto`}>
          <option value="">Semua entitas</option>
          {["page", "book", "edition", "chapter", "person", "category", "import", "user", "role", "settings", "job"].map((x) => <option key={x}>{x}</option>)}
        </select>
        <input value={action} onChange={(e) => { setAction(e.target.value); setPage(1); }} placeholder="Awalan aksi, mis. page." aria-label="Aksi" className={`${inputCls} max-w-xs`} />
      </div>
      {!data ? <Loading error={error} /> : (
        <>
          <Table head={["Waktu", "Pelaku", "Aksi", "Entitas", "Data"]}>
            {data.map((l) => (
              <tr key={l.id} className="align-top">
                <td className="whitespace-nowrap px-3 py-2 text-muted">{fmtDate(l.created_at)}</td>
                <td className="px-3 py-2">{l.actor ?? "sistem"}</td>
                <td className="px-3 py-2"><code className="text-xs">{l.action}</code></td>
                <td className="px-3 py-2">{l.entity}#{l.entity_id}</td>
                <td className="px-3 py-2"><pre dir="auto" className="max-h-28 max-w-xl overflow-auto whitespace-pre-wrap text-xs text-muted">{JSON.stringify(l.data, null, 1)}</pre></td>
              </tr>
            ))}
          </Table>
          <div className="flex gap-2">
            <Button size="sm" disabled={page <= 1} onClick={() => setPage(page - 1)}>‹ Lebih baru</Button>
            <Button size="sm" disabled={data.length < 100} onClick={() => setPage(page + 1)}>Lebih lama ›</Button>
          </div>
        </>
      )}
    </div>
  );
}
