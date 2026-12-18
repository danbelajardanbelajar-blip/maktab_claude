"use client";

import { useEffect, useState } from "react";
import { fmtDate, Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Badge, Button, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface Job {
  id: number;
  kind: string;
  payload: Record<string, unknown>;
  status: string;
  attempts: number;
  max_attempts: number;
  progress: number;
  progress_text: string | null;
  result: unknown;
  last_error: string | null;
  user: string | null;
  created_at: string;
  updated_at: string;
}

const TONE: Record<string, "brand" | "accent" | "danger" | "neutral"> = { done: "brand", running: "accent", queued: "neutral", paused: "accent", failed: "danger", dead: "danger", cancelled: "neutral" };

export default function JobsAdmin() {
  const [status, setStatus] = useState("");
  const { data, error, reload } = useApi<Job[]>(`/admin/jobs${status ? `?status=${status}` : ""}`);
  const toast = useToast();
  useEffect(() => {
    const t = setInterval(() => void reload(), 3000);
    return () => clearInterval(t);
  }, [reload]);
  async function act(id: number, action: string) {
    try {
      await api(`/admin/jobs/${id}/${action}`, { method: "POST" });
      void reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  return (
    <div className="space-y-4">
      <PageTitle title="Pekerjaan latar" subtitle="Import, reindex, dan pemeriksaan integritas. Status 'dead' = dead letter queue (gagal setelah percobaan maksimum)." />
      <select value={status} onChange={(e) => setStatus(e.target.value)} aria-label="Filter status" className={`${inputCls} w-auto`}>
        <option value="">Semua status</option>
        {["queued", "running", "paused", "done", "failed", "dead", "cancelled"].map((s) => <option key={s}>{s}</option>)}
      </select>
      {!data ? <Loading error={error} /> : (
        <Table head={["ID", "Jenis", "Status", "Progres", "Percobaan", "Hasil / galat", "Dibuat", "Aksi"]}>
          {data.map((j) => (
            <tr key={j.id} className="align-top">
              <td className="px-3 py-2 tabular-nums">{j.id}</td>
              <td className="px-3 py-2"><code className="text-xs">{j.kind}</code><span className="block text-xs text-muted">{JSON.stringify(j.payload)}</span></td>
              <td className="px-3 py-2"><Badge tone={TONE[j.status]}>{j.status}</Badge></td>
              <td className="min-w-40 px-3 py-2">
                <div className="h-1.5 rounded bg-surface-2"><div className="h-full rounded bg-brand" style={{ width: `${Math.round(j.progress * 100)}%` }} /></div>
                <span className="text-xs text-muted">{Math.round(j.progress * 100)}% {j.progress_text ?? ""}</span>
              </td>
              <td className="px-3 py-2 tabular-nums">{j.attempts}/{j.max_attempts}</td>
              <td className="max-w-xs px-3 py-2 text-xs">{j.last_error ? <span className="text-danger">{j.last_error.slice(0, 200)}</span> : j.result ? <code className="break-all text-muted">{JSON.stringify(j.result).slice(0, 200)}</code> : "–"}</td>
              <td className="whitespace-nowrap px-3 py-2 text-muted">{fmtDate(j.created_at)}<span className="block text-xs">{j.user ?? "sistem"}</span></td>
              <td className="whitespace-nowrap px-3 py-2">
                {["queued", "running"].includes(j.status) ? <Button size="sm" onClick={() => act(j.id, "pause")}>Jeda</Button> : null}
                {j.status === "paused" ? <Button size="sm" onClick={() => act(j.id, "resume")}>Lanjutkan</Button> : null}
                {["queued", "running", "paused"].includes(j.status) ? <Button size="sm" variant="ghost" onClick={() => act(j.id, "cancel")}>Batalkan</Button> : null}
                {["failed", "dead", "cancelled"].includes(j.status) ? <Button size="sm" onClick={() => act(j.id, "retry")}>Ulangi</Button> : null}
              </td>
            </tr>
          ))}
        </Table>
      )}
    </div>
  );
}
