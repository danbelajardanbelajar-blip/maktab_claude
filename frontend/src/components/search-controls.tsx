"use client";

import { Filter, Save, Search, X } from "lucide-react";
import { useRouter } from "next/navigation";
import { useEffect, useState, type ReactNode } from "react";
import { api, errorMessage } from "@/lib/api";
import { toQuery, type SP } from "@/lib/search-url";
import { useToast, useUser } from "./providers";

export function SortSelect({ sp }: { sp: SP }) {
  const router = useRouter();
  const value = `${(sp.sort as string) ?? "relevance"}:${(sp.order as string) ?? "asc"}`;
  const opts: [string, string][] = [
    ["relevance:asc", "Paling relevan"],
    ["title:asc", "Judul buku (A–Z)"],
    ["author:asc", "Nama pengarang (A–Z)"],
    ["death:asc", "Tahun wafat (terlama)"],
    ["death:desc", "Tahun wafat (terbaru)"],
    ["year:desc", "Tahun terbit (terbaru)"],
    ["year:asc", "Tahun terbit (terlama)"],
    ["position:asc", "Jilid & halaman"],
    ["newest:asc", "Terbaru ditambahkan"],
  ];
  return (
    <select
      aria-label="Urutkan hasil"
      value={value}
      onChange={(e) => {
        const [sort, order] = e.target.value.split(":");
        router.push(`/search?${toQuery(sp, { sort: sort === "relevance" ? null : sort, order: order === "asc" ? null : order, page: null })}`);
      }}
      className="h-9 rounded-lg border border-border-strong bg-surface px-2 text-sm"
    >
      {opts.map(([v, l]) => (
        <option key={v} value={v}>{l}</option>
      ))}
    </select>
  );
}

/** Pencarian di dalam hasil: query baru digabung (AND) dengan query sebelumnya. */
export function WithinSearch({ sp }: { sp: SP }) {
  const router = useRouter();
  const [v, setV] = useState("");
  const within = ([] as string[]).concat((sp.within as string[] | string | undefined) ?? []);
  return (
    <form
      className="flex items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (!v.trim()) return;
        router.push(`/search?${toQuery(sp, { within: [...within, sp.q as string], q: v.trim(), page: null })}`);
      }}
    >
      <div className="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-lg border border-border-strong bg-surface px-3">
        <Search className="h-4 w-4 text-subtle" aria-hidden />
        <input value={v} onChange={(e) => setV(e.target.value)} dir="auto" placeholder="Cari di dalam hasil ini…" aria-label="Cari di dalam hasil" className="min-w-0 flex-1 bg-transparent text-sm outline-none" />
      </div>
      <button className="h-9 shrink-0 rounded-lg border border-border-strong px-3 text-sm hover:bg-surface-2">Persempit</button>
    </form>
  );
}

export function SaveSearch({ q, sp }: { q: string; sp: SP }) {
  const { me } = useUser();
  const toast = useToast();
  if (!me) return null;
  return (
    <button
      onClick={async () => {
        const name = window.prompt("Nama pencarian tersimpan:", q);
        if (!name) return;
        try {
          await api("/me/saved-searches", { method: "POST", body: { name, query: q, params: Object.fromEntries(new URLSearchParams(toQuery(sp))) } });
          toast("Pencarian disimpan");
        } catch (e) {
          toast(errorMessage(e), "error");
        }
      }}
      className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-border-strong px-3 text-sm hover:bg-surface-2"
    >
      <Save className="h-4 w-4" /> Simpan
    </button>
  );
}

/** Panel filter: sidebar di desktop, drawer bawah di seluler. */
export function FilterDrawer({ children, activeCount }: { children: ReactNode; activeCount: number }) {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return (
    <>
      <button onClick={() => setOpen(true)} className="inline-flex h-9 items-center gap-2 rounded-lg border border-border-strong px-3 text-sm lg:hidden" aria-haspopup="dialog">
        <Filter className="h-4 w-4" /> Filter{activeCount ? ` (${activeCount})` : ""}
      </button>
      <aside className="hidden lg:block" aria-label="Filter hasil">{children}</aside>
      {open ? (
        <div className="fixed inset-0 z-50 lg:hidden" role="dialog" aria-modal="true" aria-label="Filter hasil">
          <div className="absolute inset-0 bg-black/40" onClick={() => setOpen(false)} />
          <div className="absolute inset-x-0 bottom-0 max-h-[85vh] overflow-auto rounded-t-2xl bg-bg p-4 pb-8 shadow-2xl">
            <div className="mb-3 flex items-center justify-between">
              <h2 className="font-semibold">Filter</h2>
              <button onClick={() => setOpen(false)} className="rounded-lg p-2 hover:bg-surface-2" aria-label="Tutup filter">
                <X className="h-5 w-5" />
              </button>
            </div>
            <div onClick={(e) => ((e.target as HTMLElement).closest("a") ? setOpen(false) : null)}>{children}</div>
          </div>
        </div>
      ) : null}
    </>
  );
}
