"use client";

import {
  ArrowLeft, Bookmark, BookmarkCheck, ChevronLeft, ChevronRight, Columns2, Copy, FileText, Highlighter, Home, Info, Keyboard, List, Loader2,
  Maximize, Minimize, Quote, Search, Settings2, StickyNote, Trash2, X,
} from "lucide-react";
import Link from "next/link";
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { api, errorMessage } from "@/lib/api";
import { type CiteFormat, type CiteSource, CITE_FORMATS, composeCopy, formatCitation } from "@/lib/citation";
import { displayText, isArabic, volPrefix } from "@/lib/search-url";
import type { PageData, SearchHit, SearchResponse, TocItem } from "@/lib/types";
import { Frags } from "../frags";
import { copyText, useToast, useUser } from "../providers";
import { ARABIC_FONTS, LATIN_FONTS, type ReaderSettings, storeReader, DEFAULT_READER, subscribeReader, readerSnapshot, readerServerSnapshot, resolveReader } from "./settings";
import { selectionOffsets, TextView } from "./text-view";
import { useResetOnChange } from "@/lib/hooks";

type Panel = null | "toc" | "search" | "settings" | "info" | "notes";

interface Props {
  initial: PageData;
  volumes: { number: number; label: string | null; first_seq: number | null; page_count: number }[];
  volumeCount: number;
  query?: string;
  searchQuery: string; // query string untuk highlight (q=…&mode=…)
}

function pageUrl(p: PageData, qs: string) {
  return `/books/${encodeURIComponent(p.book.slug)}/editions/${encodeURIComponent(p.edition.slug)}/volume/${p.volume.number}/page/${p.seq}${qs ? `?${qs}` : ""}`;
}

export function Reader({ initial, volumes, volumeCount, query, searchQuery }: Props) {
  const toast = useToast();
  const { me, settings: remote, saveSettings } = useUser();
  const [pages, setPages] = useState<PageData[]>([initial]);
  const page = pages[0];
  const [qs, setQs] = useState(searchQuery);
  const [loading, setLoading] = useState(false);
  const [panel, setPanel] = useState<Panel>(query ? "search" : null);
  const [toc, setToc] = useState<TocItem[] | null>(null);
  const [fullscreen, setFullscreen] = useState(false);
  const [showPdf, setShowPdf] = useState(false);
  const [sel, setSel] = useState<{ start: number; end: number; text: string; x: number; y: number; pageId: number } | null>(null);
  const [citeFmt, setCiteFmt] = useState<CiteFormat>("simple");
  const rootRef = useRef<HTMLDivElement>(null);
  const loadingMore = useRef(false);
  const [help, setHelp] = useState(false);
  const [fnPop, setFnPop] = useState<{ pageId: number; marker: string; x: number; y: number; below: boolean } | null>(null);
  // Cache halaman (prefetch halaman sebelum & sesudahnya) → pindah halaman instan.
  const cache = useRef(new Map<string, Promise<PageData>>());
  const fetchPage = useCallback((id: number, q: string) => {
    const key = `${id}|${q}`;
    let p = cache.current.get(key);
    if (!p) {
      p = api<PageData>(`/pages/${id}${q ? `?${q}` : ""}`);
      p.catch(() => cache.current.delete(key));
      cache.current.set(key, p);
      if (cache.current.size > 40) cache.current.delete(cache.current.keys().next().value!);
    }
    return p;
  }, []);

  const localReader = useSyncExternalStore(subscribeReader, readerSnapshot, readerServerSnapshot);
  const rs = useMemo(() => resolveReader(remote?.reader, localReader), [remote, localReader]);
  const updateRs = (patch: Partial<ReaderSettings>) => {
    const next = { ...rs, ...patch };
    storeReader(next);
    saveSettings({ reader: next });
  };

  const textAr = isArabic(page.text.slice(0, 400)) || page.book.direction === "rtl";
  const dir: "rtl" | "ltr" = rs.direction === "auto" ? (textAr ? "rtl" : "ltr") : rs.direction;

  // Simpan progres baca.
  useEffect(() => {
    if (me) void api("/me/progress", { method: "POST", body: { page_id: page.id } }).catch(() => {});
  }, [me, page.id]);

  const load = useCallback(
    async (id: number, push = true, nextQs = qs) => {
      setLoading(true);
      try {
        const p = await fetchPage(id, nextQs);
        setPages([p]);
        setSel(null);
        setFnPop(null);
        if (push) window.history.pushState({ pageId: p.id, qs: nextQs }, "", pageUrl(p, nextQs));
        window.scrollTo({ top: 0 });
      } catch (e) {
        toast(errorMessage(e), "error");
      } finally {
        setLoading(false);
      }
    },
    [qs, toast, fetchPage],
  );

  // Tombol back/forward browser: muat halaman dari state riwayat tanpa reload penuh.
  useEffect(() => {
    window.history.replaceState({ pageId: initial.id, qs: searchQuery }, "");
    const onPop = (e: PopStateEvent) => {
      const st = e.state as { pageId?: number; qs?: string } | null;
      if (st?.pageId) {
        setQs(st.qs ?? "");
        void load(st.pageId, false, st.qs ?? "");
      } else window.location.reload();
    };
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, [load, initial.id, searchQuery]);

  // Prefetch halaman sebelum & sesudahnya setelah halaman tampil.
  useEffect(() => {
    const t = setTimeout(() => {
      if (page.nav.next) void fetchPage(page.nav.next, qs).catch(() => {});
      if (page.nav.prev) void fetchPage(page.nav.prev, qs).catch(() => {});
    }, 300);
    return () => clearTimeout(t);
  }, [page.nav.next, page.nav.prev, qs, fetchPage]);

  // Hasil pencarian: gulir ke kemunculan pertama.
  useEffect(() => {
    if (!page.highlight?.count) return;
    const el = document.querySelector(`[data-page-id="${page.id}"] mark.hl`);
    el?.scrollIntoView({ block: "center" });
  }, [page.id, page.highlight?.count]);

  // Bilah alat & navigasi menyembunyikan diri saat menggulir ke bawah.
  const [barsHidden, setBarsHidden] = useState(false);
  useEffect(() => {
    let lastY = window.scrollY;
    let ticking = false;
    const onScroll = () => {
      if (ticking) return;
      ticking = true;
      requestAnimationFrame(() => {
        const y = window.scrollY;
        if (y < 80) setBarsHidden(false);
        else if (y > lastY + 6) setBarsHidden(true);
        else if (y < lastY - 6) setBarsHidden(false);
        lastY = y;
        ticking = false;
      });
    };
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  const last = pages[pages.length - 1];
  const prev = page.nav.prev;
  const next = last.nav.next;

  // Aksi terbaru untuk pintasan keyboard (diperbarui setelah render, bukan saat render).
  const actions = useRef<{ toggleBookmark: () => Promise<void>; toggleFullscreen: () => void; fontStep: (d: number) => void }>({
    toggleBookmark: async () => {},
    toggleFullscreen: () => {},
    fontStep: () => {},
  });
  useEffect(() => {
    actions.current = {
      toggleBookmark,
      toggleFullscreen,
      fontStep: (d: number) => updateRs({ fontSize: Math.min(40, Math.max(14, rs.fontSize + d)) }),
    };
  });

  // Navigasi keyboard (arah mengikuti RTL/LTR).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.closest("input, textarea, select")) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "Escape") {
        setPanel(null);
        setSel(null);
        setFnPop(null);
        setHelp(false);
        return;
      }
      const forward = dir === "rtl" ? "ArrowLeft" : "ArrowRight";
      const back = dir === "rtl" ? "ArrowRight" : "ArrowLeft";
      if (e.key === forward && next) void load(next);
      else if (e.key === back && prev) void load(prev);
      else if (e.key === "t") setPanel((p) => (p === "toc" ? null : "toc"));
      else if (e.key === "/") {
        e.preventDefault();
        setPanel("search");
      } else if (e.key === "b") void actions.current.toggleBookmark();
      else if (e.key === "f") actions.current.toggleFullscreen();
      else if (e.key === "+" || e.key === "=") actions.current.fontStep(2);
      else if (e.key === "-") actions.current.fontStep(-2);
      else if (e.key === "?") setHelp(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dir, next, prev, load]);

  // Mode gulir berkelanjutan: muat halaman berikutnya saat mendekati bawah.
  const sentinel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (rs.mode !== "continuous" || !sentinel.current) return;
    const io = new IntersectionObserver(async ([entry]) => {
      if (!entry.isIntersecting || loadingMore.current) return;
      const n = pages[pages.length - 1].nav.next;
      if (!n) return;
      loadingMore.current = true;
      try {
        const p = await api<PageData>(`/pages/${n}${qs ? `?${qs}` : ""}`);
        setPages((cur) => [...cur, p]);
      } catch {}
      loadingMore.current = false;
    }, { rootMargin: "800px" });
    io.observe(sentinel.current);
    return () => io.disconnect();
  }, [rs.mode, pages, qs]);

  useEffect(() => {
    if (panel === "toc" && !toc) {
      api<TocItem[]>(`/editions/${page.edition.id}/toc`).then(setToc).catch(() => setToc([]));
    }
  }, [panel, toc, page.edition.id]);

  useEffect(() => {
    const onFs = () => setFullscreen(!!document.fullscreenElement);
    document.addEventListener("fullscreenchange", onFs);
    return () => document.removeEventListener("fullscreenchange", onFs);
  }, []);

  const source = useCallback(
    (p: PageData): CiteSource => ({
      authors: p.authors,
      title: p.book.title,
      editionLabel: p.edition.label,
      publisher: p.edition.publisher,
      place: p.edition.place,
      yearCe: p.edition.year_ce,
      yearH: p.edition.year_h,
      printing: p.edition.printing,
      muhaqqiq: p.contributors.filter((c) => c.role === "muhaqqiq").map((c) => c.name),
      translators: p.contributors.filter((c) => c.role === "translator").map((c) => c.name),
      volume: p.volume.number,
      volumeCount,
      pageLabel: p.label,
      url: typeof window !== "undefined" ? `${window.location.origin}${pageUrl(p, "")}` : undefined,
    }),
    [volumeCount],
  );

  function onMouseUp() {
    const root = rootRef.current;
    if (!root) return;
    const textRoot = (window.getSelection()?.anchorNode?.parentElement?.closest("[data-page-id]") as HTMLElement | null) ?? null;
    if (!textRoot) return setSel(null);
    const inner = textRoot.querySelector("[data-text-root]") as HTMLElement | null;
    if (!inner) return;
    const o = selectionOffsets(inner);
    if (!o) return setSel(null);
    const rect = window.getSelection()!.getRangeAt(0).getBoundingClientRect();
    setSel({ ...o, x: rect.left + rect.width / 2, y: rect.top + window.scrollY, pageId: Number(textRoot.dataset.pageId) });
  }

  async function addHighlight(color: string) {
    if (!sel) return;
    if (!me) return toast("Masuk untuk menyimpan highlight", "error");
    try {
      const r = await api<{ id: number }>("/me/highlights", { method: "POST", body: { page_id: sel.pageId, start: sel.start, end: sel.end, color } });
      setPages((ps) =>
        ps.map((p) =>
          p.id === sel.pageId && p.user ? { ...p, user: { ...p.user, highlights: [...p.user.highlights, { id: r.id, quote: sel.text, start: sel.start, end: sel.end, color }] } } : p,
        ),
      );
      window.getSelection()?.removeAllRanges();
      setSel(null);
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function removeHighlight(pageId: number, id: number) {
    if (!window.confirm("Hapus highlight ini?")) return;
    try {
      await api(`/me/highlights/${id}`, { method: "DELETE" });
      setPages((ps) => ps.map((p) => (p.id === pageId && p.user ? { ...p, user: { ...p.user, highlights: p.user.highlights.filter((h) => h.id !== id) } } : p)));
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function addNote(text?: string) {
    if (!me) return toast("Masuk untuk menulis catatan", "error");
    const body = window.prompt("Catatan pribadi:");
    if (!body?.trim()) return;
    const target = sel?.pageId ?? page.id;
    try {
      const r = await api<{ id: number }>("/me/notes", { method: "POST", body: { page_id: target, quote: text ?? null, body } });
      setPages((ps) =>
        ps.map((p) => (p.id === target && p.user ? { ...p, user: { ...p.user, notes: [...p.user.notes, { id: r.id, quote: text ?? null, body, updated_at: new Date().toISOString() }] } } : p)),
      );
      setSel(null);
      toast("Catatan disimpan");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function toggleBookmark() {
    if (!me) return toast("Masuk untuk menyimpan bookmark", "error");
    try {
      if (page.user?.bookmark_id) {
        await api(`/me/bookmarks/${page.user.bookmark_id}`, { method: "DELETE" });
        setPages((ps) => ps.map((p, i) => (i === 0 && p.user ? { ...p, user: { ...p.user, bookmark_id: null } } : p)));
        toast("Bookmark dihapus");
      } else {
        const r = await api<{ id: number }>("/me/bookmarks", { method: "POST", body: { page_id: page.id } });
        setPages((ps) => ps.map((p, i) => (i === 0 && p.user ? { ...p, user: { ...p.user, bookmark_id: r.id } } : p)));
        toast("Bookmark disimpan");
      }
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function copySel(withRef: boolean) {
    if (!sel) return;
    const p = pages.find((x) => x.id === sel.pageId) ?? page;
    const t = withRef ? composeCopy(sel.text, source(p), citeFmt, "text_ref_link") : sel.text;
    toast((await copyText(t)) ? "Disalin" : "Gagal menyalin");
  }

  function toggleFullscreen() {
    if (document.fullscreenElement) void document.exitFullscreen();
    else void rootRef.current?.requestFullscreen?.();
  }

  // Gestur geser (layar sentuh): arah mengikuti arah baca.
  const touch = useRef<{ x: number; y: number; t: number } | null>(null);
  function onTouchStart(e: React.TouchEvent) {
    const t = e.touches[0];
    touch.current = { x: t.clientX, y: t.clientY, t: Date.now() };
  }
  function onSwipeEnd(e: React.TouchEvent) {
    const s0 = touch.current;
    touch.current = null;
    if (!s0 || window.getSelection()?.toString()) return;
    const t = e.changedTouches[0];
    const dx = t.clientX - s0.x;
    const dy = t.clientY - s0.y;
    if (Date.now() - s0.t > 800 || Math.abs(dx) < 70 || Math.abs(dx) < 2 * Math.abs(dy)) return;
    // RTL: geser ke kanan = halaman berikutnya (seperti membalik kitab Arab).
    const forward = dir === "rtl" ? dx > 0 : dx < 0;
    if (forward && next) void load(next);
    else if (!forward && prev) void load(prev);
  }

  function openFootnote(pageId: number, marker: string, el: HTMLElement) {
    const r = el.getBoundingClientRect();
    const below = r.top < window.innerHeight * 0.55;
    setFnPop({ pageId, marker, x: r.left + r.width / 2, y: below ? r.bottom : r.top, below });
  }

  // Penggeser halaman: lompat ke nomor urut halaman di kitab.
  const firstSeq = page.nav.first_seq ?? 1;
  const lastSeq = Math.max(firstSeq, page.nav.last_seq ?? page.nav.total);
  const [scrub, setScrub] = useResetOnChange(page.seq, (sq) => sq);
  async function jumpToSeq(seq: number) {
    if (seq === page.seq) return;
    try {
      const p = await api<{ id: number }>(`/editions/${page.edition.id}/page?seq=${seq}`);
      void load(p.id);
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  const pdfId = page.volume.pdf_file_id ?? page.edition.pdf_file_id;
  const fontFamily = textAr ? ARABIC_FONTS[rs.arabicFont].css : LATIN_FONTS[rs.latinFont].css;
  const themeCls = rs.theme === "sepia" ? "reader-sepia" : rs.theme === "dark" ? "reader-dark" : "reader-light";
  const progress = Math.round((page.seq / Math.max(1, page.nav.total)) * 100);

  return (
    <div ref={rootRef} className={`${themeCls} min-h-screen`} style={{ background: "var(--r-bg)", color: "var(--r-text)" }}>
      {/* Kemajuan membaca: selalu tampil di tepi atas, juga saat bilah alat tersembunyi. */}
      <div className="fixed inset-x-0 top-0 z-50 h-0.5" style={{ background: "var(--r-border)" }} role="progressbar" aria-valuenow={progress} aria-valuemin={0} aria-valuemax={100} aria-label="Kemajuan membaca">
        <div className="h-full bg-[var(--brand)] transition-all" style={{ width: `${progress}%` }} />
      </div>
      {/* Bilah alat */}
      <div
        className="reader-bar sticky top-0 z-30 border-b backdrop-blur"
        data-hidden={barsHidden && !panel && !sel ? "true" : "false"}
        style={{ borderColor: "var(--r-border)", background: "color-mix(in srgb, var(--r-bg) 88%, transparent)" }}
      >
        <div className="mx-auto flex h-12 max-w-[1440px] items-center gap-1 px-2 md:px-4">
          <Link href="/" className="hidden rounded-md p-2 hover:bg-black/5 sm:block" aria-label="Beranda MAKTAB" title="Beranda">
            <Home className="h-4 w-4" />
          </Link>
          <Link href={`/books/${encodeURIComponent(page.book.slug)}`} className="rounded-md p-2 hover:bg-black/5" aria-label="Kembali ke detail buku" title="Detail buku">
            <ArrowLeft className="h-4 w-4" />
          </Link>
          <ToolBtn on={panel === "toc"} onClick={() => setPanel(panel === "toc" ? null : "toc")} label="Daftar isi"><List className="h-4 w-4" /></ToolBtn>
          <ToolBtn on={panel === "search"} onClick={() => setPanel(panel === "search" ? null : "search")} label="Cari dalam buku"><Search className="h-4 w-4" /></ToolBtn>
          <div className="min-w-0 flex-1 px-2">
            <p dir="auto" className="truncate text-sm font-medium">{page.book.title}</p>
            <p className="truncate text-[11px]" style={{ color: "var(--r-muted)" }}>
              {page.edition.label} · {volPrefix(page.volume.number, page.volume.label)}{page.label ? `hlm. ${page.label}` : `hal. digital ${page.seq}`}
              {page.chapter ? ` · ${page.chapter.title}` : ""}
            </p>
          </div>
          <JumpTo page={page} volumes={volumes} onGo={(id) => load(id)} />
          <ToolBtn on={!!page.user?.bookmark_id} onClick={toggleBookmark} label={page.user?.bookmark_id ? "Hapus bookmark" : "Bookmark halaman"}>
            {page.user?.bookmark_id ? <BookmarkCheck className="h-4 w-4 text-[var(--brand)]" /> : <Bookmark className="h-4 w-4" />}
          </ToolBtn>
          <ToolBtn on={panel === "notes"} onClick={() => setPanel(panel === "notes" ? null : "notes")} label="Catatan & kutipan"><StickyNote className="h-4 w-4" /></ToolBtn>
          {pdfId ? <ToolBtn on={showPdf} onClick={() => setShowPdf((v) => !v)} label="Bandingkan dengan PDF"><Columns2 className="h-4 w-4" /></ToolBtn> : null}
          <ToolBtn on={panel === "info"} onClick={() => setPanel(panel === "info" ? null : "info")} label="Informasi buku"><Info className="h-4 w-4" /></ToolBtn>
          <ToolBtn on={panel === "settings"} onClick={() => setPanel(panel === "settings" ? null : "settings")} label="Pengaturan tampilan"><Settings2 className="h-4 w-4" /></ToolBtn>
          <ToolBtn onClick={toggleFullscreen} label={fullscreen ? "Keluar layar penuh" : "Layar penuh"}>{fullscreen ? <Minimize className="h-4 w-4" /> : <Maximize className="h-4 w-4" />}</ToolBtn>
          <span className="hidden md:block"><ToolBtn onClick={() => setHelp(true)} label="Pintasan keyboard (?)"><Keyboard className="h-4 w-4" /></ToolBtn></span>
        </div>
      </div>

      <div className="mx-auto flex max-w-[1440px] gap-0">
        {panel && panel !== "settings" ? (
          <button type="button" aria-label="Tutup panel" className="fixed inset-0 z-30 bg-black/30 md:hidden" onClick={() => setPanel(null)} />
        ) : null}
        {panel && panel !== "settings" ? (
          <aside
            className="fixed inset-x-0 bottom-0 z-40 max-h-[78vh] overflow-auto rounded-t-2xl border-t p-4 shadow-2xl md:sticky md:inset-auto md:top-12 md:z-20 md:h-[calc(100vh-3rem)] md:max-h-none md:w-80 md:shrink-0 md:rounded-none md:border-e md:border-t-0 md:shadow-none"
            style={{ background: "var(--r-bg)", borderColor: "var(--r-border)" }}
          >
            <div className="mx-auto mb-3 h-1 w-10 rounded-full md:hidden" style={{ background: "var(--r-border)" }} aria-hidden />
            <div className="mb-3 flex items-center justify-between">
              <h2 className="text-sm font-semibold">{{ toc: "Daftar isi", search: "Cari dalam buku", info: "Informasi buku", notes: "Catatan & kutipan" }[panel]}</h2>
              <button onClick={() => setPanel(null)} className="rounded p-1 hover:bg-black/5" aria-label="Tutup panel"><X className="h-4 w-4" /></button>
            </div>
            {panel === "toc" ? <Toc toc={toc} current={page.chapter?.id} onGo={(id) => { void load(id); if (window.innerWidth < 768) setPanel(null); }} volumes={volumes} /> : null}
            {panel === "search" ? <BookSearch page={page} initialQuery={query} onGo={(id, newQs) => { setQs(newQs); void load(id, true, newQs); }} /> : null}
            {panel === "info" ? <BookInfo page={page} cite={formatCitation(source(page), citeFmt)} fmt={citeFmt} setFmt={setCiteFmt} /> : null}
            {panel === "notes" ? <NotesPanel page={page} onRemoveHl={(id) => removeHighlight(page.id, id)} onAddNote={() => addNote()} /> : null}
          </aside>
        ) : null}

        <div className={`min-w-0 flex-1 ${showPdf && pdfId ? "grid gap-4 lg:grid-cols-2" : ""}`}>
          <div
            className="px-4 pb-28 pt-8 md:px-8"
            onMouseUp={onMouseUp}
            onTouchStart={onTouchStart}
            onTouchEnd={(e) => {
              onSwipeEnd(e);
              setTimeout(onMouseUp, 50);
            }}
          >
            {pages.map((p, idx) => (
              <article key={p.id} data-page-id={p.id} className="reader-page-in mx-auto" style={{ maxWidth: `${rs.width}ch` }} aria-label={`Halaman ${p.label ?? p.seq}`}>
                {idx > 0 ? (
                  <div className="my-8 flex items-center gap-3 text-xs" style={{ color: "var(--r-muted)" }}>
                    <span className="h-px flex-1" style={{ background: "var(--r-border)" }} />
                    {volPrefix(p.volume.number)}{p.label ? `hlm. ${p.label}` : `hal. digital ${p.seq}`}
                    <span className="h-px flex-1" style={{ background: "var(--r-border)" }} />
                  </div>
                ) : null}
                {p.breadcrumb.length || p.chapter ? (
                  <nav aria-label="Posisi bab" dir="auto" className="ar-tight mb-4 text-sm" style={{ color: "var(--r-muted)" }}>
                    {[...p.breadcrumb.map((b) => b.title), p.chapter?.title].filter(Boolean).join(" › ")}
                  </nav>
                ) : null}
                {p.related?.length ? (
                  <nav aria-label="Halaman terkait matan dan syarah" className="mb-4 flex flex-wrap items-center gap-2 font-sans text-xs" style={{ color: "var(--r-muted)" }}>
                    {p.related.map((r) => (
                      <Link
                        key={`${r.relation}-${r.page_id}`}
                        href={`/read/${r.page_id}`}
                        className="inline-flex max-w-full items-center gap-1 rounded-full border px-2.5 py-1 hover:underline"
                        style={{ borderColor: "var(--r-border)" }}
                      >
                        <span style={{ color: "var(--accent)" }}>{r.relation === "sharh" ? "Syarah:" : "Matan:"}</span>
                        <span dir="auto" className="truncate">{r.book.title}</span>
                        <span>· {volPrefix(r.volume)}hlm. {r.label}</span>
                      </Link>
                    ))}
                  </nav>
                ) : null}
                {p.highlight && idx === 0 ? (
                  <p className="mb-4 text-xs" style={{ color: "var(--r-muted)" }}>
                    {p.highlight.count + p.highlight.footnote_count} kemunculan di halaman ini ·{" "}
                    <button className="underline" onClick={() => { setQs(""); void load(page.id, true, ""); }}>sembunyikan highlight</button>
                  </p>
                ) : null}
                <div
                  className={`${textAr ? "" : "leading-relaxed"}`}
                  style={{ fontFamily, fontSize: `${rs.fontSize}px`, lineHeight: rs.lineHeight, textAlign: rs.align === "justify" ? "justify" : "start" }}
                >
                  {rs.showLayers && p.layers.length && !p.highlight ? (
                    <div dir={dir} className="space-y-4">
                      {p.layers.map((l, i) => (
                        <section key={i} className={l.layer === "matn" ? "font-semibold" : ""}>
                          <span className="mb-1 block font-sans text-[11px] uppercase tracking-wider" style={{ color: "var(--accent)" }}>
                            {{ matn: "Matan", sharh: "Syarah", hashiya: "Hasyiah" }[l.layer]}
                          </span>
                          <p className="whitespace-pre-wrap">{l.text}</p>
                        </section>
                      ))}
                    </div>
                  ) : (
                    <TextView
                      text={p.text}
                      dir={dir}
                      paraSpacing={rs.paraSpacing}
                      searchFragments={p.highlight?.fragments}
                      userHighlights={p.user?.highlights}
                      onHighlightClick={(id) => void removeHighlight(p.id, id)}
                      footnoteMarkers={p.footnotes.map((f) => f.marker).filter((m): m is string => !!m)}
                      onFootnote={(m, el) => openFootnote(p.id, m, el)}
                    />
                  )}
                </div>
                {p.footnotes.length ? (
                  <footer dir={dir} className="mt-8 border-t pt-4 text-[0.8em]" style={{ borderColor: "var(--r-border)", fontFamily, fontSize: `${Math.round(rs.fontSize * 0.78)}px`, lineHeight: Math.max(1.6, rs.lineHeight - 0.3) }}>
                    <h3 className="sr-only">Catatan kaki</h3>
                    <ol className="space-y-1.5">
                      {p.footnotes.map((f, i) => (
                        <li key={f.ord} className="flex gap-2">
                          <span style={{ color: "var(--r-muted)" }}>{f.marker ?? `(${f.ord})`}</span>
                          <span className="whitespace-pre-wrap">{p.highlight?.footnotes[i] ? <Frags fragments={p.highlight.footnotes[i]} /> : displayText(f.text)}</span>
                        </li>
                      ))}
                    </ol>
                  </footer>
                ) : null}
                {p.edition.verification !== "verified" && idx === 0 ? (
                  <p className="mt-6 text-[11px]" style={{ color: "var(--r-muted)" }}>
                    Status teks: {{ unverified: "belum diverifikasi", in_review: "dalam peninjauan", ocr_unverified: "hasil OCR, belum diverifikasi" }[p.edition.verification] ?? p.edition.verification}.
                  </p>
                ) : null}
              </article>
            ))}
            {rs.mode === "continuous" ? <div ref={sentinel} className="h-10" /> : null}
            <nav className="mx-auto mt-10 flex items-center justify-between gap-2" style={{ maxWidth: `${rs.width}ch` }} aria-label="Navigasi halaman">
              <button disabled={!prev || loading} onClick={() => prev && load(prev)} className="inline-flex h-10 shrink-0 items-center gap-1.5 rounded-lg border px-3 text-sm disabled:opacity-40" style={{ borderColor: "var(--r-border)" }}>
                {dir === "rtl" ? <ChevronRight className="h-4 w-4" /> : <ChevronLeft className="h-4 w-4" />} Sebelumnya
              </button>
              <span className="hidden min-w-0 text-xs tabular-nums sm:inline" style={{ color: "var(--r-muted)" }}>
                {loading ? <Loader2 className="inline h-4 w-4 animate-spin" /> : `${last.seq} / ${page.nav.total}`}
              </span>
              <button disabled={!next || loading} onClick={() => next && load(next)} className="inline-flex h-10 shrink-0 items-center gap-1.5 rounded-lg border px-3 text-sm disabled:opacity-40" style={{ borderColor: "var(--r-border)" }}>
                Berikutnya {dir === "rtl" ? <ChevronLeft className="h-4 w-4" /> : <ChevronRight className="h-4 w-4" />}
              </button>
            </nav>
          </div>
          {showPdf && pdfId ? (
            <div className="sticky top-12 hidden h-[calc(100vh-3rem)] border-s lg:block" style={{ borderColor: "var(--r-border)" }}>
              <iframe title="Halaman PDF sumber" src={`/api/files/${pdfId}#page=${page.pdf_page ?? page.seq}`} className="h-full w-full" />
            </div>
          ) : null}
        </div>

        {panel === "settings" ? <SettingsPanel rs={rs} update={updateRs} onClose={() => setPanel(null)} /> : null}
      </div>

      {/* Bilah navigasi mengambang: sebelumnya / penggeser halaman / berikutnya. */}
      <nav
        aria-label="Navigasi cepat halaman"
        className="reader-dock fixed bottom-4 left-1/2 z-30 flex w-[min(42rem,calc(100vw-1.5rem))] -translate-x-1/2 items-center gap-2 rounded-full border px-2 py-1.5 shadow-lg backdrop-blur"
        data-hidden={barsHidden && !sel ? "true" : "false"}
        style={{ borderColor: "var(--r-border)", background: "color-mix(in srgb, var(--r-bg) 92%, transparent)" }}
      >
        <button disabled={!prev || loading} onClick={() => prev && load(prev)} className="rounded-full p-2 hover:bg-black/5 disabled:opacity-30" aria-label="Halaman sebelumnya" title="Halaman sebelumnya">
          {dir === "rtl" ? <ChevronRight className="h-5 w-5" /> : <ChevronLeft className="h-5 w-5" />}
        </button>
        <label className="flex min-w-0 flex-1 items-center gap-2">
          <span className="sr-only">Lompat ke halaman</span>
          <input
            type="range"
            className="reader-slider min-w-0 flex-1"
            dir={dir}
            min={firstSeq}
            max={lastSeq}
            value={Math.min(lastSeq, Math.max(firstSeq, scrub))}
            onChange={(e) => setScrub(Number(e.target.value))}
            onPointerUp={() => void jumpToSeq(scrub)}
            onKeyUp={(e) => {
              if (["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"].includes(e.key)) void jumpToSeq(scrub);
            }}
            aria-valuetext={`halaman digital ${scrub} dari ${lastSeq}`}
          />
          <span className="w-24 shrink-0 text-center text-xs tabular-nums" style={{ color: "var(--r-muted)" }}>
            {loading ? <Loader2 className="inline h-4 w-4 animate-spin" /> : scrub !== page.seq ? `→ #${scrub}` : `${progress}% · ${page.label ? `hlm. ${page.label}` : `#${page.seq}`}`}
          </span>
        </label>
        <button disabled={!next || loading} onClick={() => next && load(next)} className="rounded-full p-2 hover:bg-black/5 disabled:opacity-30" aria-label="Halaman berikutnya" title="Halaman berikutnya">
          {dir === "rtl" ? <ChevronLeft className="h-5 w-5" /> : <ChevronRight className="h-5 w-5" />}
        </button>
      </nav>

      {fnPop ? <FootnotePopover pop={fnPop} pages={pages} dir={dir} fontFamily={fontFamily} onClose={() => setFnPop(null)} /> : null}
      {help ? <ShortcutHelp dir={dir} onClose={() => setHelp(false)} /> : null}

      {sel ? (
        <div
          role="toolbar"
          aria-label="Aksi teks terpilih"
          className="absolute z-40 flex -translate-x-1/2 -translate-y-full items-center gap-0.5 rounded-xl border border-border bg-surface p-1 text-text shadow-xl"
          style={{ left: sel.x, top: sel.y - 8 }}
          onMouseDown={(e) => e.preventDefault()}
        >
          <SelBtn onClick={() => copySel(false)} label="Salin"><Copy className="h-4 w-4" /></SelBtn>
          <SelBtn onClick={() => copySel(true)} label="Salin + referensi"><Quote className="h-4 w-4" /></SelBtn>
          {(["yellow", "green", "blue", "pink"] as const).map((c) => (
            <button key={c} onClick={() => addHighlight(c)} className={`user-hl-${c} m-0.5 h-6 w-6 rounded-full border border-black/10`} aria-label={`Highlight ${c}`} title="Highlight" />
          ))}
          <SelBtn onClick={() => addNote(sel.text)} label="Catatan"><StickyNote className="h-4 w-4" /></SelBtn>
        </div>
      ) : null}
    </div>
  );
}

function FootnotePopover({ pop, pages, dir, fontFamily, onClose }: {
  pop: { pageId: number; marker: string; x: number; y: number; below: boolean };
  pages: PageData[];
  dir: "rtl" | "ltr";
  fontFamily: string;
  onClose: () => void;
}) {
  const p = pages.find((x) => x.id === pop.pageId);
  const idx = p ? p.footnotes.findIndex((f) => f.marker === pop.marker) : -1;
  const f = idx >= 0 ? p!.footnotes[idx] : null;
  // Tutup saat menggulir atau mengeklik di luar.
  useEffect(() => {
    const close = () => onClose();
    window.addEventListener("scroll", close, { passive: true, once: true });
    const t = setTimeout(() => window.addEventListener("click", close, { once: true }), 0);
    return () => {
      clearTimeout(t);
      window.removeEventListener("scroll", close);
      window.removeEventListener("click", close);
    };
  }, [onClose]);
  if (!f || !p) return null;
  const w = Math.min(380, window.innerWidth - 24);
  const left = Math.min(Math.max(12, pop.x - w / 2), window.innerWidth - w - 12);
  return (
    <div
      role="dialog"
      aria-label={`Catatan kaki ${pop.marker}`}
      className="fixed z-50 max-h-[45vh] overflow-auto rounded-xl border p-4 text-[15px] leading-relaxed shadow-2xl"
      style={{
        left,
        width: w,
        ...(pop.below ? { top: pop.y + 8 } : { bottom: window.innerHeight - pop.y + 8 }),
        background: "var(--r-bg)",
        color: "var(--r-text)",
        borderColor: "var(--r-border)",
      }}
      onClick={(e) => e.stopPropagation()}
    >
      <div className="mb-1 flex items-center justify-between gap-2 font-sans text-xs" style={{ color: "var(--r-muted)" }}>
        <span>Catatan kaki {f.marker}</span>
        <button onClick={onClose} className="rounded p-0.5 hover:bg-black/5" aria-label="Tutup catatan kaki"><X className="h-3.5 w-3.5" /></button>
      </div>
      <p dir={dir} className="whitespace-pre-wrap" style={{ fontFamily }}>
        {p.highlight?.footnotes[idx] ? <Frags fragments={p.highlight.footnotes[idx]} /> : displayText(f.text)}
      </p>
    </div>
  );
}

function ShortcutHelp({ dir, onClose }: { dir: "rtl" | "ltr"; onClose: () => void }) {
  const rows: [string, string][] = [
    [dir === "rtl" ? "← / →" : "→ / ←", dir === "rtl" ? "Halaman berikutnya / sebelumnya (arah baca kanan-ke-kiri)" : "Halaman berikutnya / sebelumnya"],
    ["t", "Buka/tutup daftar isi"],
    ["/", "Cari dalam buku"],
    ["b", "Bookmark halaman"],
    ["+ / −", "Perbesar / perkecil huruf"],
    ["f", "Layar penuh"],
    ["Esc", "Tutup panel"],
    ["?", "Bantuan pintasan ini"],
  ];
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4" onClick={onClose}>
      <div role="dialog" aria-modal="true" aria-labelledby="shortcut-title" className="w-full max-w-md rounded-2xl border border-border bg-surface p-5 text-text shadow-2xl" onClick={(e) => e.stopPropagation()}>
        <div className="mb-3 flex items-center justify-between">
          <h2 id="shortcut-title" className="font-semibold">Pintasan keyboard</h2>
          <button autoFocus onClick={onClose} className="rounded p-1 hover:bg-surface-2" aria-label="Tutup"><X className="h-4 w-4" /></button>
        </div>
        <dl className="space-y-2 text-sm">
          {rows.map(([k, v]) => (
            <div key={k} className="flex items-center justify-between gap-4">
              <dt><kbd className="rounded border border-border-strong bg-surface-2 px-1.5 py-0.5 font-mono text-xs">{k}</kbd></dt>
              <dd className="text-end text-muted">{v}</dd>
            </div>
          ))}
        </dl>
        <p className="mt-4 text-xs text-muted">Di layar sentuh: geser ke kanan/kiri untuk berpindah halaman.</p>
      </div>
    </div>
  );
}

function ToolBtn({ children, onClick, label, on }: { children: React.ReactNode; onClick: () => void; label: string; on?: boolean }) {
  return (
    <button onClick={onClick} aria-label={label} title={label} aria-pressed={on} className={`rounded-md p-2 hover:bg-black/5 ${on ? "bg-black/5" : ""}`}>
      {children}
    </button>
  );
}

function SelBtn({ children, onClick, label }: { children: React.ReactNode; onClick: () => void; label: string }) {
  return (
    <button onClick={onClick} title={label} aria-label={label} className="rounded-lg p-2 hover:bg-surface-2">
      {children}
    </button>
  );
}

function JumpTo({ page, volumes, onGo }: { page: PageData; volumes: Props["volumes"]; onGo: (id: number) => void }) {
  const [v, setV] = useState("");
  // Jilid terpilih mengikuti halaman yang sedang dibuka.
  const [vol, setVol] = useResetOnChange(page.volume.number, (n) => n);
  const toast = useToast();
  return (
    <form
      className="hidden items-center gap-1 sm:flex"
      onSubmit={async (e) => {
        e.preventDefault();
        const val = v.trim();
        if (!val) return;
        try {
          const qs = val.startsWith("#") ? `seq=${encodeURIComponent(val.slice(1))}` : `label=${encodeURIComponent(val)}&volume=${vol}`;
          const p = await api<PageData>(`/editions/${page.edition.id}/page?${qs}`);
          if (p.ambiguous?.length) toast(`Label "${val}" muncul ${p.ambiguous.length}× pada jilid ini; membuka yang pertama.`);
          onGo(p.id);
          setV("");
        } catch {
          toast("Halaman tidak ditemukan", "error");
        }
      }}
    >
      {volumes.length > 1 ? (
        <select value={vol} onChange={(e) => setVol(Number(e.target.value))} aria-label="Jilid" className="h-8 rounded-md border bg-transparent px-1 text-xs" style={{ borderColor: "var(--r-border)" }}>
          {volumes.map((x) => (
            <option key={x.number} value={x.number}>{x.number ? `Jilid ${x.number}` : "Tanpa nomor jilid"}</option>
          ))}
        </select>
      ) : null}
      <input value={v} onChange={(e) => setV(e.target.value)} placeholder="Hlm." aria-label="Lompat ke halaman (label cetak, atau #urutan digital)" className="h-8 w-16 rounded-md border bg-transparent px-2 text-xs" style={{ borderColor: "var(--r-border)" }} />
    </form>
  );
}

function Toc({ toc, current, onGo, volumes }: { toc: TocItem[] | null; current?: number; onGo: (id: number) => void; volumes: Props["volumes"] }) {
  const [filter, setFilter] = useState("");
  const listRef = useRef<HTMLUListElement>(null);
  // Bab yang sedang dibaca langsung terlihat saat daftar isi dibuka.
  useEffect(() => {
    if (!toc?.length || filter) return;
    listRef.current?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: "center" });
  }, [toc, current, filter]);
  if (!toc) return <Loader2 className="h-4 w-4 animate-spin" />;
  if (!toc.length) return <p className="text-sm" style={{ color: "var(--r-muted)" }}>Edisi ini belum memiliki daftar isi.</p>;
  const norm = (s: string) => s.replace(/[\u064B-\u0652\u0670\u0640]/g, "").replace(/[أإآ]/g, "ا").replace(/ة/g, "ه").replace(/ى/g, "ي").toLowerCase();
  const f = norm(filter.trim());
  const items = f ? toc.filter((t) => norm(t.title).includes(f)) : toc;
  return (
    <div>
      {toc.length > 15 ? (
        <input
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          dir="auto"
          placeholder="Saring judul bab…"
          aria-label="Saring daftar isi"
          className="mb-3 h-9 w-full rounded-md border bg-transparent px-3 text-sm"
          style={{ borderColor: "var(--r-border)" }}
        />
      ) : null}
      {f ? <p className="mb-2 text-xs" style={{ color: "var(--r-muted)" }}>{items.length} dari {toc.length} bab</p> : null}
      <ul ref={listRef} className="space-y-0.5">
        {items.map((t) => (
          <li key={t.id}>
            <button
              disabled={!t.page_id}
              onClick={() => t.page_id && onGo(t.page_id)}
              dir="auto"
              aria-current={t.id === current ? "true" : undefined}
              className={`ar-tight flex w-full items-baseline justify-between gap-2 rounded-md px-2 py-1.5 text-start text-[15px] hover:bg-black/5 ${t.id === current ? "bg-black/5 font-semibold" : ""}`}
              style={{ paddingInlineStart: f ? "0.5rem" : `${0.5 + (t.level - 1) * 0.9}rem` }}
            >
              <span className="min-w-0 flex-1">{t.title}</span>
              <span className="shrink-0 font-sans text-[11px]" style={{ color: "var(--r-muted)" }}>
                {volumes.length > 1 && t.volume ? `${t.volume}/` : ""}
                {t.label ?? (t.seq ? `#${t.seq}` : "")}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

function searchInBook(term: string, filter: string): Promise<SearchResponse> {
  return api<SearchResponse>(`/search?q=${encodeURIComponent(term)}&${filter}&sort=position&size=100&facets=0`);
}

function BookSearch({ page, initialQuery, onGo }: { page: PageData; initialQuery?: string; onGo: (id: number, qs: string) => void }) {
  const [q, setQ] = useState(initialQuery ?? "");
  const [res, setRes] = useState<SearchResponse | null>(null);
  const [scope, setScope] = useState<"edition" | "book">("edition");
  const [loading, setLoading] = useState(!!initialQuery?.trim());
  const [err, setErr] = useState<string | null>(null);
  const filter = scope === "edition" ? `edition=${page.edition.id}` : `book=${page.book.id}`;
  // Pencarian atas permintaan pengguna (handler event).
  const run = async (term: string) => {
    if (!term.trim()) return;
    setLoading(true);
    setErr(null);
    try {
      setRes(await searchInBook(term, filter));
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setLoading(false);
    }
  };
  // Pencarian awal dari URL; state hanya diubah di callback respons.
  useEffect(() => {
    if (!initialQuery?.trim()) return;
    let alive = true;
    searchInBook(initialQuery, filter)
      .then((r) => alive && setRes(r))
      .catch((e) => alive && setErr(errorMessage(e)))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [initialQuery, filter]);
  const idx = res?.hits.findIndex((h) => h.page_id === page.id) ?? -1;
  const go = (h: SearchHit) => onGo(h.page_id, `q=${encodeURIComponent(q)}`);
  return (
    <div className="space-y-3">
      <form onSubmit={(e) => { e.preventDefault(); void run(q); }} className="space-y-2">
        <input value={q} onChange={(e) => setQ(e.target.value)} dir="auto" placeholder={'Kata atau "frasa"…'} aria-label="Kata yang dicari dalam buku" className="h-9 w-full rounded-md border bg-transparent px-3 text-sm" style={{ borderColor: "var(--r-border)" }} />
        <div className="flex items-center gap-3 text-xs">
          <label className="flex items-center gap-1"><input type="radio" checked={scope === "edition"} onChange={() => setScope("edition")} /> Edisi ini</label>
          <label className="flex items-center gap-1"><input type="radio" checked={scope === "book"} onChange={() => setScope("book")} /> Semua edisi</label>
          <button className="ms-auto rounded-md bg-[var(--brand)] px-3 py-1.5 text-xs font-medium text-[var(--brand-contrast)]">Cari</button>
        </div>
      </form>
      {loading ? <Loader2 className="h-4 w-4 animate-spin" /> : null}
      {err ? <p className="text-xs text-[var(--danger)]">{err}</p> : null}
      {res ? (
        <>
          <div className="flex items-center justify-between text-xs" style={{ color: "var(--r-muted)" }}>
            <span>{res.counts.segments} halaman cocok</span>
            <span className="flex gap-1">
              <button disabled={idx <= 0} onClick={() => go(res.hits[idx - 1])} className="rounded border px-2 py-0.5 disabled:opacity-40" style={{ borderColor: "var(--r-border)" }}>‹ Sebelumnya</button>
              <button disabled={idx >= res.hits.length - 1} onClick={() => go(res.hits[Math.max(0, idx + 1)])} className="rounded border px-2 py-0.5 disabled:opacity-40" style={{ borderColor: "var(--r-border)" }}>Berikutnya ›</button>
            </span>
          </div>
          <ul className="space-y-2">
            {res.hits.map((h) => (
              <li key={h.seg_id}>
                <button onClick={() => go(h)} className={`w-full rounded-md border p-2 text-start text-sm hover:bg-black/5 ${h.page_id === page.id ? "ring-2 ring-[var(--brand)]" : ""}`} style={{ borderColor: "var(--r-border)" }}>
                  <span className="mb-1 block font-sans text-[11px]" style={{ color: "var(--r-muted)" }}>
                    {scope === "book" ? `${h.edition.label} · ` : ""}{volPrefix(h.volume.number)}{h.page.label ? `hlm. ${h.page.label}` : `#${h.page.seq}`}
                  </span>
                  <span dir="auto" className={`line-clamp-3 ${isArabic(h.snippet?.fragments.map((f) => f.text).join("")) ? "ar-tight" : ""}`}>
                    {h.snippet ? <Frags fragments={h.snippet.fragments} /> : null}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </div>
  );
}

function BookInfo({ page, cite, fmt, setFmt }: { page: PageData; cite: string; fmt: CiteFormat; setFmt: (f: CiteFormat) => void }) {
  const toast = useToast();
  return (
    <div className="space-y-4 text-sm">
      <dl className="space-y-2">
        <Row k="Judul"><span dir="auto">{page.book.title}</span></Row>
        <Row k="Pengarang">{!page.authors.length ? <span>Tidak diketahui</span> : null}{page.authors.map((a) => (
          <Link key={a.id} href={`/authors/${encodeURIComponent(a.slug)}`} className="block underline" dir="auto">{a.name}{a.death_h ? ` (w. ${a.death_h} H)` : ""}</Link>
        ))}</Row>
        <Row k="Edisi">{page.edition.label}</Row>
        {page.edition.publisher ? <Row k="Penerbit"><span dir="auto">{page.edition.publisher}{page.edition.place ? `, ${page.edition.place}` : ""}</span></Row> : null}
        {page.edition.year_h || page.edition.year_ce ? <Row k="Tahun">{[page.edition.year_h ? `${page.edition.year_h} H` : null, page.edition.year_ce ? `${page.edition.year_ce} M` : null].filter(Boolean).join(" / ")}</Row> : null}
        {page.contributors.map((c, i) => (
          <Row key={i} k={{ muhaqqiq: "Muhaqqiq", editor: "Editor", translator: "Penerjemah" }[c.role] ?? c.role}><span dir="auto">{c.name}</span></Row>
        ))}
        <Row k="Halaman">{page.label ?? "tanpa nomor"} (digital #{page.seq}{page.pdf_page ? `, PDF ${page.pdf_page}` : ""})</Row>
        <Row k="Revisi teks">{page.revision}</Row>
      </dl>
      <div className="space-y-2">
        <select value={fmt} onChange={(e) => setFmt(e.target.value as CiteFormat)} aria-label="Format kutipan" className="h-8 w-full rounded-md border bg-transparent px-2 text-xs" style={{ borderColor: "var(--r-border)" }}>
          {CITE_FORMATS.map((f) => <option key={f.id} value={f.id}>{f.label}</option>)}
        </select>
        <pre dir="auto" className="whitespace-pre-wrap break-words rounded-md border p-2 text-xs" style={{ borderColor: "var(--r-border)" }}>{cite}</pre>
        <button onClick={async () => toast((await copyText(cite)) ? "Referensi disalin" : "Gagal menyalin")} className="inline-flex items-center gap-1 rounded-md border px-2 py-1 text-xs" style={{ borderColor: "var(--r-border)" }}>
          <Copy className="h-3 w-3" /> Salin referensi
        </button>
        <Link href={`/compare?left=${page.id}`} className="ms-2 inline-flex items-center gap-1 rounded-md border px-2 py-1 text-xs" style={{ borderColor: "var(--r-border)" }}>
          <Columns2 className="h-3 w-3" /> Bandingkan
        </Link>
      </div>
    </div>
  );
}

function Row({ k, children }: { k: string; children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-[6.5rem_1fr] gap-2">
      <dt style={{ color: "var(--r-muted)" }}>{k}</dt>
      <dd className="min-w-0">{children}</dd>
    </div>
  );
}

function NotesPanel({ page, onRemoveHl, onAddNote }: { page: PageData; onRemoveHl: (id: number) => void; onAddNote: () => void }) {
  const { me } = useUser();
  if (!me) return <p className="text-sm">Masuk untuk menyimpan highlight dan catatan pribadi.</p>;
  return (
    <div className="space-y-4 text-sm">
      <button onClick={onAddNote} className="inline-flex items-center gap-1 rounded-md bg-[var(--brand)] px-3 py-1.5 text-xs font-medium text-[var(--brand-contrast)]">
        <StickyNote className="h-3.5 w-3.5" /> Catatan untuk halaman ini
      </button>
      <p className="text-xs" style={{ color: "var(--r-muted)" }}>Pilih teks pada halaman untuk menyalin, menyorot, atau mencatat.</p>
      <section>
        <h3 className="mb-1 flex items-center gap-1 text-xs font-semibold"><Highlighter className="h-3.5 w-3.5" /> Highlight</h3>
        {page.user?.highlights.length ? (
          <ul className="space-y-1">
            {page.user.highlights.map((h) => (
              <li key={h.id} className="flex items-start gap-2">
                <span dir="auto" className={`user-hl-${h.color} ar-tight flex-1 rounded px-1`}>{h.quote}</span>
                <button onClick={() => onRemoveHl(h.id)} aria-label="Hapus highlight"><Trash2 className="h-3.5 w-3.5" /></button>
              </li>
            ))}
          </ul>
        ) : <p className="text-xs" style={{ color: "var(--r-muted)" }}>Belum ada.</p>}
      </section>
      <section>
        <h3 className="mb-1 flex items-center gap-1 text-xs font-semibold"><FileText className="h-3.5 w-3.5" /> Catatan</h3>
        {page.user?.notes.length ? (
          <ul className="space-y-2">
            {page.user.notes.map((n) => (
              <li key={n.id} className="rounded-md border p-2" style={{ borderColor: "var(--r-border)" }}>
                {n.quote ? <p dir="auto" className="ar-tight mb-1 border-s-2 ps-2 text-xs" style={{ borderColor: "var(--accent)" }}>{n.quote}</p> : null}
                <p dir="auto" className="whitespace-pre-wrap">{n.body}</p>
              </li>
            ))}
          </ul>
        ) : <p className="text-xs" style={{ color: "var(--r-muted)" }}>Belum ada.</p>}
        <Link href="/me?tab=notes" className="mt-2 inline-block text-xs underline">Semua catatan saya</Link>
      </section>
    </div>
  );
}

function SettingsPanel({ rs, update, onClose }: { rs: ReaderSettings; update: (p: Partial<ReaderSettings>) => void; onClose: () => void }) {
  const lbl = "mb-1 block text-xs font-medium";
  const seg = (on: boolean) => `flex-1 rounded-md px-2 py-1.5 text-xs ${on ? "bg-[var(--brand)] text-[var(--brand-contrast)]" : "hover:bg-black/5"}`;
  return (
    <aside className="fixed inset-x-0 bottom-0 z-30 max-h-[70vh] overflow-auto border-t p-4 md:sticky md:top-[6.5rem] md:h-[calc(100vh-6.5rem)] md:w-80 md:shrink-0 md:border-s md:border-t-0" style={{ background: "var(--r-bg)", borderColor: "var(--r-border)" }} aria-label="Pengaturan tampilan">
      <div className="mb-4 flex items-center justify-between">
        <h2 className="text-sm font-semibold">Pengaturan tampilan</h2>
        <button onClick={onClose} aria-label="Tutup"><X className="h-4 w-4" /></button>
      </div>
      <div className="space-y-4 text-sm">
        <div>
          <span className={lbl}>Tema baca</span>
          <div className="flex gap-1 rounded-lg border p-0.5" style={{ borderColor: "var(--r-border)" }}>
            {(["light", "sepia", "dark"] as const).map((t) => (
              <button key={t} onClick={() => update({ theme: t })} className={seg(rs.theme === t)}>{{ light: "Terang", sepia: "Sepia", dark: "Gelap" }[t]}</button>
            ))}
          </div>
        </div>
        <label className="block">
          <span className={lbl}>Font Arab</span>
          <select value={rs.arabicFont} onChange={(e) => update({ arabicFont: e.target.value as ReaderSettings["arabicFont"] })} className="h-9 w-full rounded-md border bg-transparent px-2" style={{ borderColor: "var(--r-border)" }}>
            {Object.entries(ARABIC_FONTS).map(([k, v]) => <option key={k} value={k}>{v.label}</option>)}
          </select>
        </label>
        <label className="block">
          <span className={lbl}>Font Latin</span>
          <select value={rs.latinFont} onChange={(e) => update({ latinFont: e.target.value as ReaderSettings["latinFont"] })} className="h-9 w-full rounded-md border bg-transparent px-2" style={{ borderColor: "var(--r-border)" }}>
            {Object.entries(LATIN_FONTS).map(([k, v]) => <option key={k} value={k}>{v.label}</option>)}
          </select>
        </label>
        <Slider label="Ukuran font" value={rs.fontSize} min={14} max={40} step={1} unit="px" onChange={(v) => update({ fontSize: v })} />
        <Slider label="Jarak antarbaris" value={rs.lineHeight} min={1.4} max={3} step={0.1} onChange={(v) => update({ lineHeight: v })} />
        <Slider label="Jarak antarparagraf" value={rs.paraSpacing} min={0} max={2.5} step={0.1} unit="em" onChange={(v) => update({ paraSpacing: v })} />
        <Slider label="Lebar area baca" value={rs.width} min={40} max={110} step={2} unit="ch" onChange={(v) => update({ width: v })} />
        <div>
          <span className={lbl}>Perataan</span>
          <div className="flex gap-1 rounded-lg border p-0.5" style={{ borderColor: "var(--r-border)" }}>
            <button onClick={() => update({ align: "start" })} className={seg(rs.align === "start")}>Rata awal</button>
            <button onClick={() => update({ align: "justify" })} className={seg(rs.align === "justify")}>Rata kiri-kanan</button>
          </div>
        </div>
        <div>
          <span className={lbl}>Arah teks</span>
          <div className="flex gap-1 rounded-lg border p-0.5" style={{ borderColor: "var(--r-border)" }}>
            {(["auto", "rtl", "ltr"] as const).map((d) => (
              <button key={d} onClick={() => update({ direction: d })} className={seg(rs.direction === d)}>{{ auto: "Otomatis", rtl: "Kanan→kiri", ltr: "Kiri→kanan" }[d]}</button>
            ))}
          </div>
        </div>
        <div>
          <span className={lbl}>Mode halaman</span>
          <div className="flex gap-1 rounded-lg border p-0.5" style={{ borderColor: "var(--r-border)" }}>
            <button onClick={() => update({ mode: "single" })} className={seg(rs.mode === "single")}>Per halaman</button>
            <button onClick={() => update({ mode: "continuous" })} className={seg(rs.mode === "continuous")}>Gulir bersambung</button>
          </div>
        </div>
        <label className="flex items-center gap-2 text-xs">
          <input type="checkbox" checked={rs.showLayers} onChange={(e) => update({ showLayers: e.target.checked })} /> Tampilkan matan/syarah/hasyiah terpisah (bila tersedia)
        </label>
        <button onClick={() => update({ ...DEFAULT_READER })} className="text-xs underline">Kembalikan bawaan</button>
      </div>
    </aside>
  );
}

function Slider({ label, value, min, max, step, unit = "", onChange }: { label: string; value: number; min: number; max: number; step: number; unit?: string; onChange: (v: number) => void }) {
  return (
    <label className="block">
      <span className="mb-1 flex justify-between text-xs font-medium">
        {label} <span className="tabular-nums" style={{ color: "var(--r-muted)" }}>{Number(value.toFixed(1))}{unit}</span>
      </span>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} className="w-full accent-[var(--brand)]" />
    </label>
  );
}
