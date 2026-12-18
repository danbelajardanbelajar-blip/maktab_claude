"use client";

import { ChevronLeft, ChevronRight } from "lucide-react";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useState } from "react";
import { api, errorMessage } from "@/lib/api";
import { isArabic, volPrefix } from "@/lib/search-url";
import type { PageData } from "@/lib/types";
import { Alert, inputCls } from "./ui";

/** Split view: dua halaman (dua kitab/dua edisi) berdampingan. */
export function CompareView() {
  const params = useSearchParams();
  const router = useRouter();
  const left = Number(params.get("left")) || null;
  const right = Number(params.get("right")) || null;
  const set = (side: "left" | "right", id: number | null) => {
    const u = new URLSearchParams(params.toString());
    if (id) u.set(side, String(id));
    else u.delete(side);
    router.replace(`/compare?${u}`);
  };
  return (
    <div className="mx-auto max-w-[1600px] px-4 py-6">
      <h1 className="mb-4 text-xl font-semibold">Bandingkan dua teks</h1>
      <div className="grid gap-4 lg:grid-cols-2">
        <Pane id={left} onChange={(id) => set("left", id)} />
        <Pane id={right} onChange={(id) => set("right", id)} />
      </div>
    </div>
  );
}

function Pane({ id, onChange }: { id: number | null; onChange: (id: number | null) => void }) {
  const [loaded, setP] = useState<PageData | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [pick, setPick] = useState("");
  const [results, setResults] = useState<{ title: string; slug: string }[]>([]);
  useEffect(() => {
    if (!id) return;
    api<PageData>(`/pages/${id}`).then(setP).catch((e) => setErr(errorMessage(e)));
  }, [id]);
  // Halaman yang ditampilkan harus sesuai id terpilih (diturunkan saat render).
  const p = id && loaded?.id === id ? loaded : null;

  async function choose(slug: string) {
    try {
      const b = await api<{ editions: { slug: string; id: number }[] }>(`/books/${encodeURIComponent(slug)}`);
      const first = await api<PageData>(`/editions/${b.editions[0].id}/page`);
      onChange(first.id);
      setResults([]);
    } catch (e) {
      setErr(errorMessage(e));
    }
  }

  return (
    <section className="rounded-xl border border-border bg-surface">
      <div className="flex flex-wrap items-center gap-2 border-b border-border p-3">
        <form
          className="flex flex-1 gap-2"
          onSubmit={async (e) => {
            e.preventDefault();
            const r = await api<{ items: { title: string; slug: string }[] }>(`/books?q=${encodeURIComponent(pick)}&size=8`);
            setResults(r.items);
          }}
        >
          <input value={pick} onChange={(e) => setPick(e.target.value)} dir="auto" placeholder="Pilih kitab/edisi…" aria-label="Cari kitab untuk dibandingkan" className={inputCls} />
        </form>
        {p ? (
          <div className="flex items-center gap-1">
            <button disabled={!p.nav.prev} onClick={() => onChange(p.nav.prev)} className="rounded-md p-2 hover:bg-surface-2 disabled:opacity-40" aria-label="Halaman sebelumnya"><ChevronLeft className="h-4 w-4" /></button>
            <span className="text-xs text-muted">{p.label ?? `#${p.seq}`}</span>
            <button disabled={!p.nav.next} onClick={() => onChange(p.nav.next)} className="rounded-md p-2 hover:bg-surface-2 disabled:opacity-40" aria-label="Halaman berikutnya"><ChevronRight className="h-4 w-4" /></button>
          </div>
        ) : null}
      </div>
      {results.length ? (
        <ul className="border-b border-border p-2">
          {results.map((r) => (
            <li key={r.slug}><button onClick={() => choose(r.slug)} dir="auto" className="w-full rounded-md px-2 py-1.5 text-start hover:bg-surface-2">{r.title}</button></li>
          ))}
        </ul>
      ) : null}
      {err ? <div className="p-3"><Alert>{err}</Alert></div> : null}
      {p ? (
        <div className="p-5">
          <p dir="auto" className="mb-1 font-semibold">{p.book.title}</p>
          <p className="mb-4 text-xs text-muted">{p.edition.label} · {volPrefix(p.volume.number)}{p.label ? `hlm. ${p.label}` : `#${p.seq}`}</p>
          <div dir={isArabic(p.text) ? "rtl" : "ltr"} className={`whitespace-pre-wrap ${isArabic(p.text) ? "ar text-xl" : "leading-relaxed"}`}>{p.text}</div>
        </div>
      ) : (
        <p className="p-6 text-sm text-muted">Pilih kitab untuk ditampilkan di panel ini.</p>
      )}
    </section>
  );
}
