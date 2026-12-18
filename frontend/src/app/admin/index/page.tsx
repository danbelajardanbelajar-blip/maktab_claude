"use client";

import Link from "next/link";
import { useEffect } from "react";
import { fmtBytes, fmtDate, Loading, Stat, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Alert, Button, PageTitle } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { fmtNumber } from "@/lib/search-url";

interface Idx {
  active_version: number;
  schema_version: number;
  docs: number;
  bytes: number;
  segments: number;
  path: string;
  rebuilding: boolean;
  outbox_pending: number;
  editions_unindexed: number;
  generation: number;
  versions: { version: number; schema_version: number; status: string; doc_count: number; created_at: string; activated_at: string | null }[];
  /** Pekerjaan pengindeksan yang sedang berjalan (bila ada). */
  job?: { id: number; kind: string; progress: number; text: string | null } | null;
  source?: {
    kind: string; path: string; read_only: boolean; books: number; pages_total: number | null;
    indexed_pages: number; last_rowid: number; max_rowid: number; done: boolean; lean: boolean;
    extended?: boolean;
    pending?: { dir: string; extended: boolean } | null;
  } | null;
}

export default function IndexAdmin() {
  const { data, error, reload } = useApi<Idx>("/admin/index");
  // Selama ada pekerjaan pengindeksan, perbarui panel setiap 10 detik.
  const active = !!data?.job;
  useEffect(() => {
    if (!active) return;
    const t = setInterval(() => void reload(), 10_000);
    return () => clearInterval(t);
  }, [active, reload]);
  const toast = useToast();
  async function job(kind: string, payload: Record<string, unknown> = {}) {
    try {
      const r = await api<{ id: number }>("/admin/jobs", { method: "POST", body: { kind, payload } });
      toast(`Pekerjaan #${r.id} dijadwalkan`);
      void reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  if (!data) return <Loading error={error} />;
  if (data.source) return <SourceIndex data={data} src={data.source} job={job} />;
  return (
    <div className="space-y-6">
      <PageTitle title="Indeks pencarian" subtitle={`Tantivy (embedded) · ${data.path}`} actions={
        <>
          <Button onClick={() => job("index_check")}>Periksa integritas</Button>
          <Button onClick={() => job("index_optimize")}>Optimasi segmen</Button>
          <Button onClick={() => job("index_check", { repair: true })}>Periksa & perbaiki</Button>
          <Button variant="primary" onClick={() => { if (window.confirm("Bangun ulang seluruh indeks ke versi baru? Pencarian tetap melayani indeks lama sampai selesai (zero-downtime).")) void job("reindex_all"); }}>Reindex seluruh koleksi</Button>
        </>
      } />
      {data.rebuilding ? <Alert tone="info">Reindex penuh sedang berjalan. Pantau di <Link href="/admin/jobs" className="underline">Pekerjaan latar</Link> (dapat dijeda/dibatalkan).</Alert> : null}
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Stat label="Versi aktif" value={`v${data.active_version}`} hint={`skema ${data.schema_version}`} />
        <Stat label="Segmen terindeks" value={fmtNumber(data.docs)} hint={`${data.segments} segmen Tantivy`} />
        <Stat label="Ukuran indeks" value={fmtBytes(data.bytes)} />
        <Stat label="Antrean perubahan" value={fmtNumber(data.outbox_pending)} hint={`${data.editions_unindexed} edisi belum terindeks`} />
      </div>
      <section>
        <h2 className="mb-2 font-semibold">Riwayat versi indeks</h2>
        <Table head={["Versi", "Skema", "Status", "Dokumen", "Dibuat", "Diaktifkan"]}>
          {data.versions.map((v) => (
            <tr key={v.version}>
              <td className="px-3 py-2">v{v.version}</td>
              <td className="px-3 py-2">{v.schema_version}</td>
              <td className="px-3 py-2">{v.status}</td>
              <td className="px-3 py-2 tabular-nums">{fmtNumber(v.doc_count)}</td>
              <td className="px-3 py-2 text-muted">{fmtDate(v.created_at)}</td>
              <td className="px-3 py-2 text-muted">{fmtDate(v.activated_at)}</td>
            </tr>
          ))}
        </Table>
      </section>
      <p className="text-sm text-muted">Reindex per buku/kategori tersedia di halaman buku dan kategori. Perubahan teks/metadata diindeks otomatis dalam hitungan detik melalui outbox transaksional.</p>
    </div>
  );
}

function SourceIndex({ data, src, job }: { data: Idx; src: NonNullable<Idx["source"]>; job: (kind: string, payload?: Record<string, unknown>) => Promise<void> }) {
  const pct = src.max_rowid ? Math.min(100, (src.last_rowid / src.max_rowid) * 100) : 0;
  return (
    <div className="space-y-6">
      <PageTitle title="Indeks pencarian" subtitle={`Sumber: Maktabah Syamilah (baca-saja) · ${src.path}`} actions={
        <>
          <Button onClick={() => job("shamela_index")}>Lanjutkan pengindeksan</Button>
          {!src.extended && !src.pending ? (
            <Button onClick={() => { if (window.confirm("Bangun indeks diperluas (harakat persis, stem, akar)? Ukurannya ±35 GB dan butuh beberapa jam; indeks lama tetap melayani pencarian sampai selesai.")) void job("shamela_rebuild", { extended: true }); }}>
              Bangun indeks diperluas
            </Button>
          ) : null}
          <Button onClick={() => job("index_optimize")}>Optimasi segmen</Button>
          <Button variant="primary" onClick={() => { if (window.confirm("Hapus indeks dan bangun ulang dari awal? Selama proses, pencarian hanya mencakup halaman yang sudah terindeks.")) void job("shamela_index", { reset: true }); }}>Bangun ulang dari awal</Button>
        </>
      } />
      {data.job ? (
        <div className="space-y-2 rounded-xl border border-border bg-surface p-4">
          <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
            <span className="font-medium">{data.job.kind === "shamela_rebuild" ? "Membangun indeks baru" : "Mengindeks"} · pekerjaan #{data.job.id}</span>
            <span className="tabular-nums text-muted">{(data.job.progress * 100).toFixed(1)}%</span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-surface-2" role="progressbar" aria-label="Kemajuan pekerjaan pengindeksan" aria-valuenow={Math.round(data.job.progress * 100)} aria-valuemin={0} aria-valuemax={100}>
            <div className="h-full bg-brand transition-[width]" style={{ width: `${data.job.progress * 100}%` }} />
          </div>
          {data.job.text ? <p className="text-sm text-muted">{data.job.text}</p> : null}
        </div>
      ) : null}
      {src.pending ? (
        <Alert tone="info">
          Indeks {src.pending.extended ? "diperluas (harakat persis, stem, akar)" : "baru"} sedang dibangun di <code>{src.pending.dir}</code>. Indeks aktif tetap
          melayani pencarian; setelah selesai, indeks baru otomatis dipakai. Pantau di <Link href="/admin/jobs" className="underline">Pekerjaan latar</Link>.
        </Alert>
      ) : null}
      {!src.done ? (
        <Alert tone="info">
          Pengindeksan belum selesai: {pct.toFixed(1)}% ({fmtNumber(src.indexed_pages)} halaman). Kitab yang sudah terindeks langsung dapat dicari.
          Pantau, jeda, atau lanjutkan di <Link href="/admin/jobs" className="underline">Pekerjaan latar</Link>.
        </Alert>
      ) : null}
      <div className="h-2 w-full overflow-hidden rounded-full bg-surface-2" role="progressbar" aria-label="Kemajuan pengindeksan" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}>
        <div className="h-full bg-brand" style={{ width: `${pct}%` }} />
      </div>
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Stat label="Halaman terindeks" value={fmtNumber(src.indexed_pages)} hint={src.pages_total ? `dari ${fmtNumber(src.pages_total)}` : undefined} />
        <Stat label="Kitab di sumber" value={fmtNumber(src.books)} />
        <Stat label="Ukuran indeks" value={fmtBytes(data.bytes)} hint={`${data.segments} segmen Tantivy`} />
        <Stat
          label="Profil indeks"
          value={src.extended ? "Diperluas" : src.lean ? "Ramping" : "Lengkap"}
          hint={src.extended ? "Normal, harakat persis, stem, akar" : src.lean ? "Mode Normal; teks dibaca dari sumber" : undefined}
        />
      </div>
      <p className="text-sm text-muted">
        Basis data sumber dibuka baca-saja dan tidak pernah diubah. Indeks dapat dibangun ulang kapan saja dari sumber;
        kemajuan tersimpan atomik di setiap commit sehingga pengindeksan berlanjut setelah server dimulai ulang.
      </p>
    </div>
  );
}
