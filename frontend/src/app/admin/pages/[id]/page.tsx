"use client";

import { ChevronLeft, ChevronRight, History, Plus, Redo2, RotateCcw, Save, Trash2, Undo2 } from "lucide-react";
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { useResetOnChange } from "@/lib/hooks";
import { fmtDate, Loading, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Alert, Button, Card, Field, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { isArabic } from "@/lib/search-url";

interface Foot {
  marker: string | null;
  text: string;
}

interface PageRow {
  id: number;
  edition_id: number;
  seq: number;
  label: string | null;
  printed_no: number | null;
  kind: string;
  text: string;
  revision: number;
  volume: number;
  footnotes: Foot[];
  prev: number | null;
  next: number | null;
  updated_at: string;
}

interface Draft {
  text: string;
  footnotes: Foot[];
  label: string;
  printed_no: string;
  kind: string;
}

interface Rev {
  revision: number;
  editor: string | null;
  note: string | null;
  created_at: string;
  length: number;
}

function toDraft(data: PageRow): Draft {
  return { text: data.text, footnotes: data.footnotes, label: data.label ?? "", printed_no: data.printed_no?.toString() ?? "", kind: data.kind };
}

/** Draf autosave untuk revisi yang sama dan berbeda dari isi tersimpan; hanya di browser. */
function readSavedDraft(key: string, data: PageRow): Draft | null {
  if (typeof window === "undefined") return null;
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "null") as { rev: number; draft: Draft } | null;
    if (saved && saved.rev === data.revision && JSON.stringify(saved.draft) !== JSON.stringify(toDraft(data))) return saved.draft;
  } catch {}
  return null;
}

export default function PageEditor() {
  const { id } = useParams<{ id: string }>();
  const router = useRouter();
  const toast = useToast();
  const { data, error, reload } = useApi<PageRow>(`/admin/pages/${id}`);
  const revs = useApi<Rev[]>(`/admin/pages/${id}/revisions`);
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);
  const [conflict, setConflict] = useState<string | null>(null);
  const [diff, setDiff] = useState<{ revision: number; ops: { tag: string; text: string }[] } | null>(null);
  const [tab, setTab] = useState<"edit" | "preview">("edit");
  const draftKey = `mk-draft-page-${id}`;

  // Riwayat undo/redo; direset setiap kali data halaman dimuat ulang.
  const [hist, setHist] = useResetOnChange(data, (x): { stack: Draft[]; idx: number } =>
    x ? { stack: [toDraft(x)], idx: 0 } : { stack: [], idx: -1 },
  );
  const d: Draft | null = hist.stack[hist.idx] ?? null;
  // Draf autosave yang belum disimpan (ditawarkan lewat banner, bukan dialog).
  const [savedDraft, setSavedDraft] = useResetOnChange(data, (x) => (x ? readSavedDraft(draftKey, x) : null));

  // Autosave draf lokal (debounce); ditahan selama pengguna belum memutuskan draf lama.
  useEffect(() => {
    if (!d || !data || savedDraft) return;
    const t = setTimeout(() => {
      try {
        localStorage.setItem(draftKey, JSON.stringify({ rev: data.revision, draft: d }));
      } catch {}
    }, 800);
    return () => clearTimeout(t);
  }, [d, data, draftKey, savedDraft]);

  const update = useCallback(
    (patch: Partial<Draft>) => {
      setHist((h) => {
        const cur = h.stack[h.idx];
        if (!cur) return h;
        const stack = [...h.stack.slice(0, h.idx + 1), { ...cur, ...patch }].slice(-200);
        return { stack, idx: stack.length - 1 };
      });
    },
    [setHist],
  );

  const undo = () => setHist((h) => (h.idx > 0 ? { ...h, idx: h.idx - 1 } : h));
  const redo = () => setHist((h) => (h.idx < h.stack.length - 1 ? { ...h, idx: h.idx + 1 } : h));
  const restoreDraft = () => {
    if (savedDraft) update(savedDraft);
    setSavedDraft(null);
  };
  const discardDraft = () => {
    try {
      localStorage.removeItem(draftKey);
    } catch {}
    setSavedDraft(null);
  };

  const save = useCallback(async () => {
    if (!d || !data) return;
    setSaving(true);
    setConflict(null);
    try {
      await api(`/admin/pages/${id}`, {
        method: "PUT",
        body: {
          text: d.text,
          footnotes: d.footnotes.filter((f) => f.text.trim()),
          label: d.label || null,
          printed_no: d.printed_no ? Number(d.printed_no) : null,
          kind: d.kind,
          expected_revision: data.revision,
          note: note || null,
        },
      });
      localStorage.removeItem(draftKey);
      setNote("");
      toast("Disimpan sebagai revisi baru; indeks diperbarui di latar");
      await reload();
      void revs.reload();
    } catch (e) {
      const msg = errorMessage(e);
      if (msg.includes("revisi")) setConflict(msg);
      else toast(msg, "error");
    } finally {
      setSaving(false);
    }
  }, [d, data, id, note, draftKey, toast, reload, revs]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === "s") {
        e.preventDefault();
        void save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [save]);

  if (!data || !d) return <Loading error={error} />;
  const dirty = d.text !== data.text || JSON.stringify(d.footnotes) !== JSON.stringify(data.footnotes) || d.label !== (data.label ?? "") || d.kind !== data.kind || d.printed_no !== (data.printed_no?.toString() ?? "");
  const ar = isArabic(d.text.slice(0, 500));

  return (
    <div className="space-y-4">
      <PageTitle
        title={`Halaman #${data.seq} · jilid ${data.volume}`}
        subtitle={<>Revisi {data.revision} · diubah {fmtDate(data.updated_at)} · <Link href={`/admin/editions/${data.edition_id}`} className="text-brand underline">kembali ke edisi</Link> · <Link href={`/read/${data.id}`} className="text-brand underline">lihat di pembaca</Link></>}
        actions={
          <>
            <Button size="sm" disabled={!data.prev} onClick={() => router.push(`/admin/pages/${data.prev}`)} aria-label="Halaman sebelumnya"><ChevronLeft className="h-4 w-4" /></Button>
            <Button size="sm" disabled={!data.next} onClick={() => router.push(`/admin/pages/${data.next}`)} aria-label="Halaman berikutnya"><ChevronRight className="h-4 w-4" /></Button>
          </>
        }
      />
      {savedDraft ? (
        <Alert tone="info">
          Ditemukan draf yang belum disimpan untuk halaman ini.{" "}
          <button className="font-medium underline" onClick={restoreDraft}>Pulihkan draf</button>{" · "}
          <button className="underline" onClick={discardDraft}>Buang</button>
        </Alert>
      ) : null}
      {conflict ? <Alert>{conflict} <button className="underline" onClick={() => { localStorage.removeItem(draftKey); void reload(); setConflict(null); }}>Muat versi terbaru</button></Alert> : null}
      <div className="grid gap-4 xl:grid-cols-[1fr_340px]">
        <Card className="p-4">
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <div role="tablist" className="flex rounded-lg border border-border p-0.5">
              <button role="tab" aria-selected={tab === "edit"} onClick={() => setTab("edit")} className={`rounded-md px-3 py-1 text-sm ${tab === "edit" ? "bg-brand text-brand-contrast" : ""}`}>Edit</button>
              <button role="tab" aria-selected={tab === "preview"} onClick={() => setTab("preview")} className={`rounded-md px-3 py-1 text-sm ${tab === "preview" ? "bg-brand text-brand-contrast" : ""}`}>Pratinjau</button>
            </div>
            <Button size="sm" variant="ghost" onClick={undo} aria-label="Urungkan"><Undo2 className="h-4 w-4" /></Button>
            <Button size="sm" variant="ghost" onClick={redo} aria-label="Ulangi"><Redo2 className="h-4 w-4" /></Button>
            <span className="text-xs text-muted">{dirty ? "Belum disimpan · draf tersimpan otomatis di perangkat ini" : "Tidak ada perubahan"}</span>
          </div>
          {tab === "edit" ? (
            <textarea
              value={d.text}
              onChange={(e) => update({ text: e.target.value })}
              dir="auto"
              spellCheck={false}
              aria-label="Teks halaman"
              className={`min-h-[55vh] w-full rounded-lg border border-border-strong bg-surface p-4 text-text focus:border-brand focus:outline-none ${ar ? "ar text-xl" : "font-serif text-base leading-relaxed"}`}
            />
          ) : (
            <div dir="auto" className={`min-h-[55vh] whitespace-pre-wrap rounded-lg border border-border p-4 ${ar ? "ar text-xl" : "leading-relaxed"}`}>{d.text}</div>
          )}
          <h3 className="mb-2 mt-4 text-sm font-semibold">Catatan kaki</h3>
          <div className="space-y-2">
            {d.footnotes.map((f, i) => (
              <div key={i} className="flex gap-2">
                <input value={f.marker ?? ""} onChange={(e) => update({ footnotes: d.footnotes.map((x, j) => (j === i ? { ...x, marker: e.target.value || null } : x)) })} aria-label="Penanda" placeholder="(١)" className={`${inputCls} w-20`} />
                <textarea value={f.text} onChange={(e) => update({ footnotes: d.footnotes.map((x, j) => (j === i ? { ...x, text: e.target.value } : x)) })} dir="auto" rows={2} aria-label="Teks catatan kaki" className={`${inputCls} h-auto flex-1 py-2 ${isArabic(f.text) ? "ar-tight" : ""}`} />
                <button onClick={() => update({ footnotes: d.footnotes.filter((_, j) => j !== i) })} className="text-muted hover:text-danger" aria-label="Hapus catatan kaki"><Trash2 className="h-4 w-4" /></button>
              </div>
            ))}
            <Button size="sm" onClick={() => update({ footnotes: [...d.footnotes, { marker: null, text: "" }] })}><Plus className="h-4 w-4" /> Catatan kaki</Button>
          </div>
        </Card>
        <div className="space-y-4">
          <Card className="space-y-3 p-4">
            <Field label="Label halaman asli" htmlFor="lbl" hint="Teks persis seperti tercetak: ١٢, ح, xii. Kosong = tanpa nomor.">
              <input id="lbl" dir="auto" value={d.label} onChange={(e) => update({ label: e.target.value })} className={inputCls} />
            </Field>
            <Field label="Nomor halaman cetak (angka)" htmlFor="pn" hint="Kosongkan untuk diisi otomatis dari label numerik.">
              <input id="pn" inputMode="numeric" value={d.printed_no} onChange={(e) => update({ printed_no: e.target.value.replace(/\D/g, "") })} className={inputCls} />
            </Field>
            <Field label="Jenis halaman" htmlFor="kd">
              <select id="kd" value={d.kind} onChange={(e) => update({ kind: e.target.value })} className={inputCls}>
                <option value="front">Pendahuluan</option>
                <option value="body">Isi</option>
                <option value="back">Lampiran/penutup</option>
                <option value="unnumbered">Tanpa nomor</option>
              </select>
            </Field>
            <Field label="Catatan revisi" htmlFor="nt"><input id="nt" value={note} onChange={(e) => setNote(e.target.value)} placeholder="mis. koreksi harakat sesuai PDF" className={inputCls} /></Field>
            <Button variant="primary" className="w-full" loading={saving} disabled={!dirty} onClick={save}><Save className="h-4 w-4" /> Simpan (Ctrl+S)</Button>
            <p className="text-xs text-muted">Setiap penyimpanan membuat revisi baru dan dicatat di audit log. Teks lama tidak pernah ditimpa tanpa jejak.</p>
          </Card>
          <Card className="p-4">
            <h3 className="mb-2 flex items-center gap-2 text-sm font-semibold"><History className="h-4 w-4" /> Riwayat revisi</h3>
            {!revs.data ? <Loading error={revs.error} /> : revs.data.length ? (
              <ul className="space-y-1 text-sm">
                {revs.data.map((r) => (
                  <li key={r.revision} className="flex items-center justify-between gap-2">
                    <button onClick={async () => setDiff(await api(`/admin/pages/${id}/revisions/${r.revision}`))} className="text-start text-brand hover:underline">
                      Rev. {r.revision} · {r.editor ?? "sistem"}
                      <span className="block text-xs text-muted">{fmtDate(r.created_at)}{r.note ? ` · ${r.note}` : ""}</span>
                    </button>
                    <button title="Pulihkan revisi ini" aria-label={`Pulihkan revisi ${r.revision}`} onClick={async () => {
                      if (!window.confirm(`Pulihkan teks revisi ${r.revision}? Teks saat ini akan disimpan sebagai revisi sebelumnya.`)) return;
                      try { await api(`/admin/pages/${id}/revisions/${r.revision}/restore`, { method: "POST" }); localStorage.removeItem(draftKey); await reload(); void revs.reload(); toast("Revisi dipulihkan"); } catch (e) { toast(errorMessage(e), "error"); }
                    }} className="text-muted hover:text-text"><RotateCcw className="h-4 w-4" /></button>
                  </li>
                ))}
              </ul>
            ) : <p className="text-sm text-muted">Belum ada revisi sebelumnya (teks masih versi import).</p>}
          </Card>
        </div>
      </div>
      {diff ? (
        <Card className="p-4">
          <div className="mb-2 flex items-center justify-between">
            <h3 className="font-semibold">Perbandingan revisi {diff.revision} → saat ini</h3>
            <Button size="sm" onClick={() => setDiff(null)}>Tutup</Button>
          </div>
          <p className="mb-2 text-xs text-muted"><span className="rounded bg-danger-soft px-1 text-danger line-through">dihapus</span> · <span className="rounded bg-brand-soft px-1 text-brand-strong">ditambahkan</span></p>
          <div dir="auto" className={`whitespace-pre-wrap rounded-lg border border-border p-3 ${ar ? "ar text-lg" : ""}`}>
            {diff.ops.map((o, i) =>
              o.tag === "equal" ? <span key={i}>{o.text}</span> : o.tag === "insert" ? <ins key={i} className="rounded bg-brand-soft text-brand-strong no-underline">{o.text}</ins> : <del key={i} className="rounded bg-danger-soft text-danger">{o.text}</del>,
            )}
          </div>
        </Card>
      ) : null}
    </div>
  );
}
