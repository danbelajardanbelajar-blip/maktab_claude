"use client";

import { Bookmark, BookOpen, ChevronDown, Copy, Link2, Loader2, Quote, Share2, StickyNote } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { api, errorMessage } from "@/lib/api";
import { type CiteFormat, type CiteSource, CITE_FORMATS, composeCopy, formatCitation } from "@/lib/citation";
import { isArabic, readerHref, type SP } from "@/lib/search-url";
import type { Fragment, SearchHit } from "@/lib/types";
import { Frags, SnippetView, snippetText } from "./frags";
import { copyText, useToast, useUser } from "./providers";

const LAYER_LABEL: Record<string, string> = { matn: "Matan", sharh: "Syarah", hashiya: "Hasyiah" };

export function hitSource(h: SearchHit, origin: string): CiteSource {
  return {
    authors: h.authors,
    title: h.book.title,
    editionLabel: h.edition.label,
    publisher: h.edition.publisher,
    yearCe: h.edition.year_ce,
    yearH: h.edition.year_h,
    volume: h.volume.number,
    pageLabel: h.page.label ?? null,
    url: `${origin}${readerHref(h)}`,
  };
}

export type View = "compact" | "comfortable" | "expanded";

export function ResultCard({ h, q, sp, view, index }: { h: SearchHit; q: string; sp: SP; view: View; index: number }) {
  const toast = useToast();
  const { me } = useUser();
  const [full, setFull] = useState<Fragment[] | null>(null);
  const [loadingCtx, setLoadingCtx] = useState(false);
  const [menu, setMenu] = useState<null | "cite" | "note">(null);
  const [fmt, setFmt] = useState<CiteFormat>("simple");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const href = readerHref(h, q, sp);
  const titleAr = isArabic(h.book.title);
  const textAr = isArabic(snippetText(h.snippet));

  const origin = typeof window !== "undefined" ? window.location.origin : "";
  const src = hitSource(h, origin);
  const plain = full ? full.map((f) => f.text).join("") : snippetText(h.snippet);

  async function expand() {
    if (full) {
      setFull(null);
      return;
    }
    setLoadingCtx(true);
    try {
      const p = new URLSearchParams({ q });
      for (const k of ["mode", "fold", "clitics", "whole", "fuzzy", "scope", "tatweel"]) {
        const v = sp[k];
        if (typeof v === "string") p.set(k, v);
      }
      const r = await api<{ highlight: { fragments: Fragment[] } | null; text: string }>(`/pages/${h.page_id}?${p}`);
      setFull(r.highlight?.fragments ?? [{ text: r.text }]);
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setLoadingCtx(false);
    }
  }

  async function copy(mode: "text" | "ref" | "text_ref" | "link") {
    const t = mode === "link" ? src.url ?? "" : composeCopy(plain, src, fmt, mode === "text_ref" ? "text_ref_link" : mode);
    toast((await copyText(t)) ? "Disalin ke papan klip" : "Gagal menyalin", "info");
  }

  async function bookmark() {
    if (!me) return toast("Masuk untuk menyimpan bookmark", "error");
    try {
      await api("/me/bookmarks", { method: "POST", body: { page_id: h.page_id } });
      toast("Bookmark disimpan");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function saveNote() {
    if (!note.trim()) return;
    setBusy(true);
    try {
      await api("/me/notes", { method: "POST", body: { page_id: h.page_id, quote: plain.slice(0, 1000), body: note } });
      toast("Catatan disimpan");
      setNote("");
      setMenu(null);
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  }

  async function share() {
    if (navigator.share) {
      try {
        await navigator.share({ title: h.book.title, text: formatCitation(src, "simple"), url: src.url });
        return;
      } catch {
        return;
      }
    }
    await copy("link");
  }

  const compact = view === "compact";
  const iconBtn = "inline-flex h-8 items-center gap-1.5 rounded-md px-2 text-xs text-muted hover:bg-surface-2 hover:text-text";

  return (
    <article className={`rounded-[var(--radius-card)] border border-border bg-surface ${compact ? "px-4 py-3" : "p-4 md:p-5"}`} aria-labelledby={`hit-${index}`}>
      <header className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
        <Link id={`hit-${index}`} href={href} dir="auto" className={`font-semibold text-brand hover:underline ${titleAr ? "ar-tight text-xl" : "text-base"}`}>
          {h.book.title}
        </Link>
        <span dir="auto" className="text-sm text-muted">
          {h.authors.map((a) => a.name + (a.death_h ? ` (w. ${a.death_h} H)` : "")).join(", ") || "Pengarang tidak diketahui"}
        </span>
      </header>
      <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
        <span title="Edisi">{h.edition.label}</span>
        <span aria-hidden className="text-border-strong">•</span>
        {h.volume.label || h.volume.number ? (
          <>
            <span>Jilid {h.volume.label ?? h.volume.number}</span>
            <span aria-hidden className="text-border-strong">•</span>
          </>
        ) : null}
        <span>{h.page.label ? `hlm. ${h.page.label}` : `halaman digital #${h.page.seq}`}</span>
        {h.chapter ? (
          <>
            <span aria-hidden className="text-border-strong">•</span>
            <span dir="auto" className="ar-tight max-w-[22rem] truncate text-sm">{h.chapter}</span>
          </>
        ) : null}
        {h.layer !== "body" ? <span className="rounded bg-accent-soft px-1.5 py-0.5 text-accent">{LAYER_LABEL[h.layer]}</span> : null}
        {h.cross_page ? <span className="rounded bg-accent-soft px-1.5 py-0.5 text-accent">Lintas halaman</span> : null}
        {h.occurrences > 0 ? <span className="tabular-nums">{h.occurrences} kemunculan</span> : null}
        {h.book.status !== "published" ? <span className="rounded bg-danger-soft px-1.5 py-0.5 text-danger">Draf</span> : null}
      </div>
      {!compact || full ? (
        <div
          dir={textAr ? "rtl" : "auto"}
          className={`mt-3 whitespace-pre-line text-text ${textAr ? "ar text-[1.05rem]" : "leading-relaxed"} ${view === "expanded" || full ? "" : "line-clamp-4"}`}
        >
          {full ? <Frags fragments={full} /> : h.snippet ? <SnippetView snippet={h.snippet} /> : null}
        </div>
      ) : h.snippet ? (
        <p dir={textAr ? "rtl" : "auto"} className={`mt-1.5 line-clamp-1 text-sm text-text ${textAr ? "ar-tight" : ""}`}>
          <SnippetView snippet={h.snippet} />
        </p>
      ) : null}
      {h.foot_snippet && !compact ? (
        <div dir="auto" className={`mt-2 border-s-2 border-accent/40 ps-3 text-sm text-muted ${isArabic(snippetText(h.foot_snippet)) ? "ar-tight" : ""}`}>
          <span className="me-1 text-xs font-medium text-accent">Catatan kaki:</span>
          <SnippetView snippet={h.foot_snippet} />
        </div>
      ) : null}
      <div className="mt-3 flex flex-wrap items-center gap-0.5 border-t border-border pt-2">
        <Link href={href} className={iconBtn}>
          <BookOpen className="h-3.5 w-3.5" /> Buka halaman
        </Link>
        <button onClick={expand} className={iconBtn} aria-expanded={!!full}>
          {loadingCtx ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <ChevronDown className={`h-3.5 w-3.5 transition-transform ${full ? "rotate-180" : ""}`} />}
          {full ? "Ringkas" : "Baca konteks"}
        </button>
        <button onClick={() => copy("text")} className={iconBtn}>
          <Copy className="h-3.5 w-3.5" /> Salin teks
        </button>
        <button onClick={() => setMenu(menu === "cite" ? null : "cite")} className={iconBtn} aria-expanded={menu === "cite"}>
          <Quote className="h-3.5 w-3.5" /> Kutip
        </button>
        <button onClick={() => copy("link")} className={iconBtn}>
          <Link2 className="h-3.5 w-3.5" /> Tautan
        </button>
        <button onClick={bookmark} className={iconBtn}>
          <Bookmark className="h-3.5 w-3.5" /> Bookmark
        </button>
        <button onClick={() => (me ? setMenu(menu === "note" ? null : "note") : toast("Masuk untuk menulis catatan", "error"))} className={iconBtn}>
          <StickyNote className="h-3.5 w-3.5" /> Catatan
        </button>
        <button onClick={share} className={iconBtn}>
          <Share2 className="h-3.5 w-3.5" /> Bagikan
        </button>
      </div>
      {menu === "cite" ? (
        <div className="mt-2 space-y-2 rounded-lg bg-surface-2 p-3">
          <div className="flex flex-wrap items-center gap-2">
            <label className="text-xs text-muted" htmlFor={`fmt-${index}`}>Format</label>
            <select id={`fmt-${index}`} value={fmt} onChange={(e) => setFmt(e.target.value as CiteFormat)} className="h-8 rounded-md border border-border bg-surface px-2 text-sm">
              {CITE_FORMATS.map((f) => (
                <option key={f.id} value={f.id}>{f.label}</option>
              ))}
            </select>
            <button onClick={() => copy("ref")} className="h-8 rounded-md bg-brand px-3 text-xs font-medium text-brand-contrast">Salin referensi</button>
            <button onClick={() => copy("text_ref")} className="h-8 rounded-md border border-border bg-surface px-3 text-xs">Salin teks + referensi + tautan</button>
          </div>
          <pre dir="auto" className="whitespace-pre-wrap break-words rounded-md bg-surface p-2 text-xs text-text">{formatCitation(src, fmt)}</pre>
          <p className="text-[11px] text-subtle">Unsur yang tidak tersedia di metadata tidak ditampilkan—tidak ada data yang dikarang.</p>
        </div>
      ) : null}
      {menu === "note" ? (
        <div className="mt-2 space-y-2 rounded-lg bg-surface-2 p-3">
          <textarea value={note} onChange={(e) => setNote(e.target.value)} rows={3} dir="auto" placeholder="Tulis catatan pribadi untuk halaman ini…" className="w-full rounded-md border border-border bg-surface p-2 text-sm" />
          <div className="flex justify-end gap-2">
            <button onClick={() => setMenu(null)} className="h-8 rounded-md px-3 text-xs text-muted">Batal</button>
            <button onClick={saveNote} disabled={busy} className="h-8 rounded-md bg-brand px-3 text-xs font-medium text-brand-contrast">Simpan catatan</button>
          </div>
        </div>
      ) : null}
    </article>
  );
}
