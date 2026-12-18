"use client";

import { AlertTriangle, CheckCircle2, Pencil, Plus, Trash2 } from "lucide-react";
import Link from "next/link";
import { useParams } from "next/navigation";
import { useState } from "react";
import { fmtDate, Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Button, Card, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import type { TocItem } from "@/lib/types";

interface PageRow {
  id: number;
  seq: number;
  label: string | null;
  printed_no: number | null;
  volume: number;
  kind: string;
  chars: number;
  revision: number;
  updated_at: string;
}

interface Validation {
  seq_gaps: { after: number; next: number }[];
  duplicate_labels: { volume: number; label: string; count: number }[];
  empty_pages: { id: number; seq: number }[];
  numbering_jumps: { volume: number; seq: number; printed_no: number; previous: number }[];
}

export default function AdminEdition() {
  const { id } = useParams<{ id: string }>();
  const [from, setFrom] = useState(0);
  const pages = useApi<PageRow[]>(`/admin/editions/${id}/pages?from=${from}&size=200`);
  const toc = useApi<TocItem[]>(`/editions/${id}/toc`);
  const [validation, setValidation] = useState<Validation | null>(null);
  const toast = useToast();
  const [newCh, setNewCh] = useState({ title: "", start: "", parent: "" });

  async function validate() {
    try {
      setValidation(await api<Validation>(`/admin/editions/${id}/validate`));
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function addChapter(e: React.FormEvent) {
    e.preventDefault();
    try {
      // start = urutan digital halaman → id halaman
      const seq = Number(newCh.start);
      const p = pages.data?.find((x) => x.seq === seq) ?? (await api<{ id: number }>(`/editions/${id}/page?seq=${seq}`));
      await api(`/admin/editions/${id}/chapters`, { method: "POST", body: { title: newCh.title, start_page_id: p.id, parent_id: newCh.parent ? Number(newCh.parent) : null } });
      setNewCh({ title: "", start: "", parent: "" });
      void toc.reload();
      toast("Bab ditambahkan");
    } catch (err) {
      toast(errorMessage(err), "error");
    }
  }

  return (
    <div className="space-y-6">
      <PageTitle title={`Edisi #${id}`} subtitle="Halaman, daftar isi bertingkat, dan validasi penomoran." actions={<Button onClick={validate}>Validasi struktur</Button>} />
      {validation ? (
        <Card className="space-y-2 p-4 text-sm">
          {[validation.seq_gaps.length, validation.duplicate_labels.length, validation.empty_pages.length, validation.numbering_jumps.length].every((n) => n === 0) ? (
            <p className="flex items-center gap-2 text-success"><CheckCircle2 className="h-4 w-4" /> Tidak ditemukan masalah struktur.</p>
          ) : null}
          {validation.seq_gaps.length ? <p className="flex gap-2"><AlertTriangle className="h-4 w-4 text-danger" /> Celah urutan digital: {validation.seq_gaps.map((g) => `${g.after}→${g.next}`).join(", ")}</p> : null}
          {validation.duplicate_labels.length ? <p className="flex gap-2"><AlertTriangle className="h-4 w-4 text-accent" /> Label berulang (boleh, mis. penomoran ulang): {validation.duplicate_labels.map((d) => `jilid ${d.volume} “${d.label}”×${d.count}`).join(", ")}</p> : null}
          {validation.empty_pages.length ? <p className="flex gap-2"><AlertTriangle className="h-4 w-4 text-accent" /> Halaman kosong: {validation.empty_pages.map((p) => `#${p.seq}`).join(", ")}</p> : null}
          {validation.numbering_jumps.length ? <p className="flex gap-2"><AlertTriangle className="h-4 w-4 text-accent" /> Lompatan nomor cetak: {validation.numbering_jumps.slice(0, 30).map((j) => `jilid ${j.volume} #${j.seq}: ${j.previous}→${j.printed_no}`).join(", ")}</p> : null}
        </Card>
      ) : null}
      <div className="grid gap-6 xl:grid-cols-[1fr_420px]">
        <section>
          <h2 className="mb-2 font-semibold">Halaman</h2>
          {!pages.data ? <Loading error={pages.error} /> : (
            <>
              <Table head={["#", "Jilid", "Label", "No. cetak", "Jenis", "Karakter", "Rev.", "Diubah", ""]}>
                {pages.data.map((p) => (
                  <tr key={p.id} className="hover:bg-surface-2">
                    <td className="px-3 py-1.5 tabular-nums">{p.seq}</td>
                    <td className="px-3 py-1.5">{p.volume}</td>
                    <td className="px-3 py-1.5" dir="auto">{p.label ?? "–"}</td>
                    <td className="px-3 py-1.5 tabular-nums">{p.printed_no ?? "–"}</td>
                    <td className="px-3 py-1.5">{p.kind}</td>
                    <td className="px-3 py-1.5 tabular-nums">{p.chars}</td>
                    <td className="px-3 py-1.5 tabular-nums">{p.revision}</td>
                    <td className="whitespace-nowrap px-3 py-1.5 text-muted">{fmtDate(p.updated_at)}</td>
                    <td className="px-3 py-1.5"><Link href={`/admin/pages/${p.id}`} className="inline-flex items-center gap-1 text-brand"><Pencil className="h-3.5 w-3.5" /> Edit</Link></td>
                  </tr>
                ))}
              </Table>
              <div className="mt-2 flex gap-2">
                <Button size="sm" disabled={from === 0} onClick={() => setFrom(Math.max(0, from - 200))}>‹ 200 sebelumnya</Button>
                <Button size="sm" disabled={(pages.data?.length ?? 0) < 200} onClick={() => setFrom((pages.data?.[pages.data.length - 1]?.seq ?? 0) + 1)}>200 berikutnya ›</Button>
              </div>
            </>
          )}
        </section>
        <section>
          <h2 className="mb-2 font-semibold">Daftar isi</h2>
          <form onSubmit={addChapter} className="mb-3 space-y-2 rounded-xl border border-border bg-surface p-3">
            <input required dir="auto" value={newCh.title} onChange={(e) => setNewCh({ ...newCh, title: e.target.value })} placeholder="Judul bab/fasal" aria-label="Judul bab" className={inputCls} />
            <div className="flex gap-2">
              <input required inputMode="numeric" value={newCh.start} onChange={(e) => setNewCh({ ...newCh, start: e.target.value })} placeholder="Mulai di halaman # (urutan)" aria-label="Halaman awal" className={inputCls} />
              <select value={newCh.parent} onChange={(e) => setNewCh({ ...newCh, parent: e.target.value })} aria-label="Induk" className={inputCls}>
                <option value="">(Tingkat teratas)</option>
                {toc.data?.map((t) => <option key={t.id} value={t.id}>{"— ".repeat(t.level - 1)}{t.title}</option>)}
              </select>
            </div>
            <Button size="sm" type="submit"><Plus className="h-4 w-4" /> Tambah bab</Button>
          </form>
          {!toc.data ? <Loading error={toc.error} /> : (
            <ul className="space-y-1 rounded-xl border border-border bg-surface p-2">
              {toc.data.map((t) => (
                <TocRow key={t.id} t={t} onChanged={toc.reload} all={toc.data!} />
              ))}
              {!toc.data.length ? <li className="p-2 text-sm text-muted">Belum ada bab.</li> : null}
            </ul>
          )}
        </section>
      </div>
    </div>
  );
}

function TocRow({ t, onChanged, all }: { t: TocItem; onChanged: () => void; all: TocItem[] }) {
  const toast = useToast();
  const [edit, setEdit] = useState(false);
  const [title, setTitle] = useState(t.title);
  const [parent, setParent] = useState(t.parent_id ? String(t.parent_id) : "");
  return (
    <li className="rounded-md px-2 py-1 hover:bg-surface-2" style={{ paddingInlineStart: `${0.5 + (t.level - 1) * 1}rem` }}>
      {edit ? (
        <div className="space-y-1">
          <input dir="auto" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Judul bab" className={inputCls} />
          <select value={parent} onChange={(e) => setParent(e.target.value)} aria-label="Induk" className={inputCls}>
            <option value="">(Tingkat teratas)</option>
            {all.filter((x) => x.id !== t.id).map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}
          </select>
          <div className="flex gap-2">
            <Button size="sm" variant="primary" onClick={async () => {
              try { await api(`/admin/chapters/${t.id}`, { method: "PUT", body: { title, parent_id: parent ? Number(parent) : null, start_page_id: t.page_id } }); setEdit(false); onChanged(); } catch (e) { toast(errorMessage(e), "error"); }
            }}>Simpan</Button>
            <Button size="sm" onClick={() => setEdit(false)}>Batal</Button>
          </div>
        </div>
      ) : (
        <div className="flex items-center justify-between gap-2 text-sm">
          <span dir="auto" className="ar-tight min-w-0 flex-1">{t.title}</span>
          <span className="shrink-0 text-xs text-muted">#{t.seq}</span>
          <button onClick={() => setEdit(true)} className="text-muted hover:text-text" aria-label="Ubah bab"><Pencil className="h-3.5 w-3.5" /></button>
          <button onClick={async () => { if (!window.confirm(`Hapus bab "${t.title}" beserta sub-babnya?`)) return; try { await api(`/admin/chapters/${t.id}`, { method: "DELETE" }); onChanged(); } catch (e) { toast(errorMessage(e), "error"); } }} className="text-muted hover:text-danger" aria-label="Hapus bab"><Trash2 className="h-3.5 w-3.5" /></button>
        </div>
      )}
    </li>
  );
}
