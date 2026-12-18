"use client";

import { BookOpen, Clock, Hash, Loader2, Search, TrendingUp, User, X } from "lucide-react";
import { useRouter } from "next/navigation";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { api } from "@/lib/api";
import { useResetOnChange } from "@/lib/hooks";
import { isArabic } from "@/lib/search-url";

interface Suggest {
  books: { slug: string; title: string; author: string | null }[];
  authors: { slug: string; name: string; death_h: number | null }[];
  terms: { text: string; doc_freq: number }[];
  history: string[];
  popular: { text: string; count: number }[];
}

type Item =
  | { kind: "query"; text: string; icon: "history" | "term" | "popular" | "search"; meta?: string }
  | { kind: "book"; slug: string; text: string; meta?: string }
  | { kind: "author"; slug: string; text: string; meta?: string };

const RECENT_KEY = "mk-recent-searches";

function localRecent(): string[] {
  try {
    return JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
  } catch {
    return [];
  }
}

export function rememberSearch(q: string) {
  try {
    const cur = localRecent().filter((x) => x !== q);
    localStorage.setItem(RECENT_KEY, JSON.stringify([q, ...cur].slice(0, 10)));
  } catch {}
}

export function SearchBox({
  initial = "",
  size = "lg",
  autoFocus,
  extraParams,
  placeholder = "Cari dalam ribuan kitab… mis. صلاة الحاجة, \"تداخل النيات\", zakat",
}: {
  initial?: string;
  size?: "lg" | "md";
  autoFocus?: boolean;
  /** Parameter tambahan yang dipertahankan saat mencari (mis. mode, filter). */
  extraParams?: string;
  placeholder?: string;
}) {
  const router = useRouter();
  // Teks mengikuti query di URL setiap kali URL berubah.
  const [q, setQ] = useResetOnChange(initial, (x) => x);
  const [open, setOpen] = useState(false);
  const [fetched, setData] = useState<Suggest | null>(null);
  // Saran hanya relevan untuk ≥ 2 huruf (diturunkan saat render).
  const data = q.trim().length >= 2 ? fetched : null;
  const [loading, setLoading] = useState(false);
  const [active, setActive] = useState(-1);
  const inputRef = useRef<HTMLInputElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const listId = useId();


  // Ctrl/Cmd+K memfokuskan kotak pencarian; "/" juga.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      const typing = target?.closest("input, textarea, [contenteditable=true]");
      if ((e.key === "k" && (e.ctrlKey || e.metaKey)) || (e.key === "/" && !typing)) {
        e.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Autocomplete dengan debounce + pembatalan permintaan usang.
  useEffect(() => {
    const term = q.trim();
    if (term.length < 2) return;
    const ctrl = new AbortController();
    const t = setTimeout(async () => {
      setLoading(true);
      try {
        const r = await api<Suggest>(`/suggest?q=${encodeURIComponent(term)}`, { signal: ctrl.signal });
        setData(r);
        setActive(-1);
      } catch {
        /* dibatalkan atau gagal: abaikan */
      } finally {
        if (!ctrl.signal.aborted) setLoading(false);
      }
    }, 140);
    return () => {
      clearTimeout(t);
      ctrl.abort();
    };
  }, [q]);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (!boxRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, []);

  const items: Item[] = useMemo(() => {
    const out: Item[] = [];
    if (q.trim().length < 2) {
      const recent = typeof window !== "undefined" ? localRecent() : [];
      recent.slice(0, 6).forEach((t) => out.push({ kind: "query", text: t, icon: "history" }));
      return out;
    }
    if (!data) return out;
    const seen = new Set<string>();
    const addQ = (text: string, icon: "history" | "term" | "popular", meta?: string) => {
      if (seen.has(text)) return;
      seen.add(text);
      out.push({ kind: "query", text, icon, meta });
    };
    data.history.forEach((h) => addQ(h, "history"));
    data.terms.forEach((t) => addQ(t.text, "term", `${t.doc_freq} halaman`));
    data.popular.forEach((p) => addQ(p.text, "popular"));
    data.books.forEach((b) => out.push({ kind: "book", slug: b.slug, text: b.title, meta: b.author ?? undefined }));
    data.authors.forEach((a) => out.push({ kind: "author", slug: a.slug, text: a.name, meta: a.death_h ? `w. ${a.death_h} H` : undefined }));
    return out.slice(0, 14);
  }, [data, q]);

  function go(text: string) {
    const t = text.trim();
    if (!t) return;
    rememberSearch(t);
    setOpen(false);
    const extra = extraParams ? `&${extraParams}` : "";
    router.push(`/search?q=${encodeURIComponent(t)}${extra}`);
  }

  function choose(it: Item) {
    if (it.kind === "query") go(it.text);
    else if (it.kind === "book") router.push(`/books/${encodeURIComponent(it.slug)}`);
    else router.push(`/authors/${encodeURIComponent(it.slug)}`);
    setOpen(false);
  }

  function onKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setOpen(true);
      setActive((a) => Math.min(items.length - 1, a + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((a) => Math.max(-1, a - 1));
    } else if (e.key === "Escape") {
      setOpen(false);
      setActive(-1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (open && active >= 0 && items[active]) choose(items[active]);
      else go(q);
    }
  }

  const big = size === "lg";
  const dir = isArabic(q) ? "rtl" : "ltr";
  const showList = open && items.length > 0;

  return (
    <div ref={boxRef} className="relative w-full">
      <form
        role="search"
        onSubmit={(e) => {
          e.preventDefault();
          go(q);
        }}
        className={`flex items-center gap-2 rounded-2xl border border-border-strong bg-surface shadow-[var(--shadow)] transition-shadow focus-within:border-brand focus-within:ring-4 focus-within:ring-brand/15 ${big ? "h-14 px-4 md:h-16 md:px-5" : "h-11 px-3"}`}
      >
        <Search className={`shrink-0 text-subtle ${big ? "h-5 w-5" : "h-4 w-4"}`} aria-hidden />
        <input
          ref={inputRef}
          value={q}
          onChange={(e) => {
            setQ(e.target.value);
            setOpen(true);
          }}
          onFocus={() => setOpen(true)}
          onKeyDown={onKeyDown}
          autoFocus={autoFocus}
          dir={dir}
          placeholder={placeholder}
          aria-label="Kata kunci pencarian"
          role="combobox"
          aria-expanded={showList}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={active >= 0 ? `${listId}-${active}` : undefined}
          autoComplete="off"
          spellCheck={false}
          className={`min-w-0 flex-1 bg-transparent text-text outline-none placeholder:text-subtle ${big ? "text-lg md:text-xl" : "text-base"} ${dir === "rtl" ? "ar-tight" : ""}`}
        />
        {loading ? <Loader2 className="h-4 w-4 shrink-0 animate-spin text-subtle" aria-label="Memuat saran" /> : null}
        {q ? (
          <button type="button" onClick={() => { setQ(""); inputRef.current?.focus(); }} className="rounded-md p-1 text-subtle hover:text-text" aria-label="Hapus">
            <X className="h-4 w-4" />
          </button>
        ) : (
          <kbd className="hidden rounded-md border border-border px-1.5 py-0.5 text-[11px] text-subtle md:inline">Ctrl K</kbd>
        )}
        <button
          type="submit"
          className={`shrink-0 rounded-xl bg-brand font-medium text-brand-contrast hover:bg-brand-strong ${big ? "h-10 px-5 md:h-11" : "h-8 px-3 text-sm"}`}
        >
          Cari
        </button>
      </form>
      {showList ? (
        <ul id={listId} role="listbox" className="absolute inset-x-0 top-full z-50 mt-2 max-h-[60vh] overflow-auto rounded-xl border border-border bg-surface p-1.5 shadow-xl">
          {items.map((it, i) => {
            const Icon =
              it.kind === "book" ? BookOpen : it.kind === "author" ? User : it.icon === "history" ? Clock : it.icon === "popular" ? TrendingUp : Hash;
            return (
              <li
                key={`${it.kind}-${it.text}-${i}`}
                id={`${listId}-${i}`}
                role="option"
                aria-selected={i === active}
                onMouseDown={(e) => {
                  e.preventDefault();
                  choose(it);
                }}
                onMouseEnter={() => setActive(i)}
                className={`flex cursor-pointer items-center gap-3 rounded-lg px-3 py-2 ${i === active ? "bg-surface-2" : ""}`}
              >
                <Icon className="h-4 w-4 shrink-0 text-subtle" aria-hidden />
                <span dir="auto" className={`min-w-0 flex-1 truncate ${isArabic(it.text) ? "ar-tight text-lg" : ""}`}>
                  {it.text}
                </span>
                {it.meta ? <span className="shrink-0 text-xs text-subtle" dir="auto">{it.meta}</span> : null}
                <span className="shrink-0 text-[11px] uppercase tracking-wide text-subtle">
                  {it.kind === "book" ? "Kitab" : it.kind === "author" ? "Pengarang" : ""}
                </span>
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}
