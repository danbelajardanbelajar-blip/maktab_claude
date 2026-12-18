"use client";

import { useMemo } from "react";
import type { Fragment } from "@/lib/types";

interface Range {
  start: number; // code point (inklusif)
  end: number; // code point (eksklusif)
  cls: string;
  id?: number;
}

/**
 * Render teks asli dengan dua lapisan highlight:
 *  - hasil pencarian (fragmen dari server, dipetakan ke offset code point),
 *  - highlight pribadi pengguna (offset code point dari server).
 * Teks dibagi menjadi paragraf pada baris baru. Atribut data-cp pada setiap
 * paragraf menyimpan offset code point awal agar seleksi pengguna dapat
 * dipetakan kembali ke teks asli secara tepat.
 */
export function TextView({
  text,
  searchFragments,
  userHighlights,
  dir,
  paraSpacing,
  onHighlightClick,
}: {
  text: string;
  searchFragments?: Fragment[] | null;
  userHighlights?: { id: number; start: number; end: number; color: string }[];
  dir: "rtl" | "ltr" | "auto";
  paraSpacing: number;
  onHighlightClick?: (id: number) => void;
}) {
  const cps = useMemo(() => Array.from(text), [text]);

  const ranges: Range[] = useMemo(() => {
    const out: Range[] = [];
    if (searchFragments?.length) {
      let pos = 0;
      for (const f of searchFragments) {
        const len = Array.from(f.text).length;
        if (f.hl) out.push({ start: pos, end: pos + len, cls: "hl" });
        pos += len;
      }
    }
    for (const h of userHighlights ?? []) out.push({ start: h.start, end: h.end, cls: `user-hl-${h.color}`, id: h.id });
    return out;
  }, [searchFragments, userHighlights]);

  const paragraphs = useMemo(() => {
    const paras: { start: number; end: number }[] = [];
    let s = 0;
    for (let i = 0; i <= cps.length; i++) {
      if (i === cps.length || cps[i] === "\n") {
        paras.push({ start: s, end: i });
        s = i + 1;
      }
    }
    return paras;
  }, [cps]);

  function renderSlice(start: number, end: number) {
    // Batas potong dari semua rentang di dalam paragraf.
    const cuts = new Set<number>([start, end]);
    for (const r of ranges) {
      if (r.end <= start || r.start >= end) continue;
      cuts.add(Math.max(start, r.start));
      cuts.add(Math.min(end, r.end));
    }
    const pts = [...cuts].sort((a, b) => a - b);
    const nodes: React.ReactNode[] = [];
    for (let i = 0; i < pts.length - 1; i++) {
      const a = pts[i];
      const b = pts[i + 1];
      if (a === b) continue;
      const raw = cps.slice(a, b).join("");
      const seg = withHiddenMarks(raw, a);
      const cover = ranges.filter((r) => r.start <= a && r.end >= b);
      if (!cover.length) {
        nodes.push(<span key={`t${a}`}>{seg}</span>);
        continue;
      }
      const user = cover.find((r) => r.id !== undefined);
      const search = cover.some((r) => r.cls === "hl");
      const cls = [search ? "hl" : "", user ? user.cls : ""].join(" ").trim();
      nodes.push(
        user ? (
          <mark key={a} className={`${cls} cursor-pointer rounded-sm`} data-hid={user.id} onClick={() => onHighlightClick?.(user.id!)} title="Highlight pribadi">
            {seg}
          </mark>
        ) : (
          <mark key={a} className={cls}>
            {seg}
          </mark>
        ),
      );
    }
    return nodes;
  }

  return (
    <div dir={dir} data-text-root="1">
      {paragraphs.map((p, i) =>
        p.start === p.end ? (
          <div key={i} data-cp={p.start} style={{ height: `${paraSpacing * 0.6}em` }} aria-hidden />
        ) : (
          <p key={i} data-cp={p.start} style={{ marginBottom: `${paraSpacing}em` }} className="whitespace-pre-wrap">
            {renderSlice(p.start, p.end)}
          </p>
        ),
      )}
    </div>
  );
}

/**
 * Penanda tautan Syamilah (¬) tetap ada di DOM agar offset seleksi (Range.toString)
 * tetap sesuai teks asli, tetapi disembunyikan secara visual.
 */
function withHiddenMarks(seg: string, key: number): React.ReactNode {
  if (!seg.includes("\u00ac")) return seg;
  const parts = seg.split("\u00ac");
  return parts.flatMap((p, i) => (i === 0 ? [p] : [<span key={`m${key}-${i}`} className="hidden" aria-hidden>{"\u00ac"}</span>, p]));
}

/** Hitung offset code point (dalam teks asli) dari seleksi DOM di dalam root. */
export function selectionOffsets(root: HTMLElement): { start: number; end: number; text: string } | null {
  const sel = window.getSelection();
  if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return null;
  const range = sel.getRangeAt(0);
  if (!root.contains(range.commonAncestorContainer)) return null;
  const pos = (node: Node, offset: number): number | null => {
    const el = (node.nodeType === Node.ELEMENT_NODE ? (node as Element) : node.parentElement)?.closest("[data-cp]") as HTMLElement | null;
    if (!el || !root.contains(el)) return null;
    const base = Number(el.dataset.cp);
    const r = document.createRange();
    r.setStart(el, 0);
    r.setEnd(node, offset);
    // Panjang dalam unit UTF-16 → code point
    return base + Array.from(r.toString()).length;
  };
  const start = pos(range.startContainer, range.startOffset);
  const end = pos(range.endContainer, range.endOffset);
  if (start === null || end === null || end <= start) return null;
  return { start, end, text: sel.toString() };
}
