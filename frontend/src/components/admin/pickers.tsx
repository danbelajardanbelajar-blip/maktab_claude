"use client";

import { X } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import { inputCls } from "../ui";

export interface Opt {
  id: number;
  name: string;
}

/** Pemilih tokoh (pengarang/muhaqqiq) dengan pencarian & pembuatan cepat. */
export function PersonPicker({ value, onChange, label }: { value: Opt[]; onChange: (v: Opt[]) => void; label: string }) {
  const [q, setQ] = useState("");
  const [opts, setOpts] = useState<Opt[]>([]);
  // Hasil hanya ditampilkan untuk kata kunci ≥ 2 huruf (diturunkan saat render).
  const shownOpts = q.trim().length < 2 ? [] : opts;
  useEffect(() => {
    if (q.trim().length < 2) return;
    const ctrl = new AbortController();
    const t = setTimeout(() => {
      api<Opt[]>(`/admin/persons?q=${encodeURIComponent(q)}&size=10`, { signal: ctrl.signal }).then(setOpts).catch(() => {});
    }, 200);
    return () => {
      clearTimeout(t);
      ctrl.abort();
    };
  }, [q]);
  async function create() {
    const r = await api<{ id: number }>("/admin/persons", { method: "POST", body: { name: q.trim() } });
    onChange([...value, { id: r.id, name: q.trim() }]);
    setQ("");
  }
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap gap-1.5" aria-label={label}>
        {value.map((p, i) => (
          <span key={p.id} className="inline-flex items-center gap-1 rounded-full bg-brand-soft px-2.5 py-1 text-xs text-brand-strong" dir="auto">
            {i + 1}. {p.name}
            <button type="button" onClick={() => onChange(value.filter((x) => x.id !== p.id))} aria-label={`Hapus ${p.name}`}><X className="h-3 w-3" /></button>
          </span>
        ))}
      </div>
      <div className="relative">
        <input value={q} onChange={(e) => setQ(e.target.value)} dir="auto" placeholder={`Tambah ${label.toLowerCase()}…`} aria-label={`Tambah ${label}`} className={inputCls} />
        {q.trim().length >= 2 ? (
          <ul className="absolute inset-x-0 top-full z-20 mt-1 max-h-60 overflow-auto rounded-lg border border-border bg-surface p-1 shadow-lg">
            {shownOpts.filter((o) => !value.some((v) => v.id === o.id)).map((o) => (
              <li key={o.id}>
                <button type="button" dir="auto" onClick={() => { onChange([...value, { id: o.id, name: o.name }]); setQ(""); }} className="w-full rounded px-2 py-1.5 text-start text-sm hover:bg-surface-2">{o.name}</button>
              </li>
            ))}
            <li><button type="button" onClick={create} className="w-full rounded px-2 py-1.5 text-start text-sm text-brand hover:bg-surface-2">+ Buat tokoh baru “{q.trim()}”</button></li>
          </ul>
        ) : null}
      </div>
    </div>
  );
}

export function CheckList({ options, value, onChange, max = 400 }: { options: Opt[]; value: number[]; onChange: (v: number[]) => void; max?: number }) {
  return (
    <div className="max-h-56 space-y-0.5 overflow-auto rounded-lg border border-border p-2" style={{ maxHeight: max }}>
      {options.map((o) => (
        <label key={o.id} className="flex items-center gap-2 rounded px-1 py-0.5 text-sm hover:bg-surface-2">
          <input type="checkbox" checked={value.includes(o.id)} onChange={() => onChange(value.includes(o.id) ? value.filter((x) => x !== o.id) : [...value, o.id])} className="accent-[var(--brand)]" />
          <span dir="auto">{o.name}</span>
        </label>
      ))}
      {!options.length ? <p className="text-xs text-muted">Belum ada data.</p> : null}
    </div>
  );
}
