// Pembuat kutipan & referensi. Prinsip: JANGAN mengarang metadata. Unsur
// yang tidak tersedia dihilangkan (atau ditandai "t.t."/"t.p." sesuai
// konvensi kutipan akademik Indonesia/Arab bila format mensyaratkannya).

export interface CiteSource {
  authors: { name: string; full_name?: string | null; death_h?: number | null }[];
  title: string;
  editionLabel?: string | null;
  publisher?: string | null;
  place?: string | null;
  yearCe?: number | null;
  yearH?: number | null;
  printing?: string | null;
  muhaqqiq?: string[];
  translators?: string[];
  volume?: number | null;
  volumeCount?: number;
  pageLabel?: string | null;
  url?: string;
  accessed?: Date;
}

export type CiteFormat = "simple" | "academic" | "chicago" | "apa" | "turabian" | "arabic" | "bibtex" | "ris";

export const CITE_FORMATS: { id: CiteFormat; label: string }[] = [
  { id: "simple", label: "Referensi sederhana" },
  { id: "academic", label: "Akademik (catatan kaki)" },
  { id: "chicago", label: "Chicago" },
  { id: "apa", label: "APA" },
  { id: "turabian", label: "Turabian" },
  { id: "arabic", label: "Format Arab" },
  { id: "bibtex", label: "BibTeX" },
  { id: "ris", label: "RIS" },
];

const AR_DIGITS = "٠١٢٣٤٥٦٧٨٩";
const toAr = (s: string | number) => String(s).replace(/[0-9]/g, (d) => AR_DIGITS[Number(d)]);

function authorName(s: CiteSource): string {
  return s.authors.map((a) => a.name).join(", ");
}

function year(s: CiteSource): string | null {
  if (s.yearCe && s.yearH) return `${s.yearH} H/${s.yearCe}`;
  if (s.yearCe) return String(s.yearCe);
  if (s.yearH) return `${s.yearH} H`;
  return null;
}

function volPage(s: CiteSource, volWord = "Jilid", pageWord = "hlm."): string {
  const parts: string[] = [];
  if (s.volume && (s.volumeCount ?? 2) > 1) parts.push(`${volWord} ${s.volume}`);
  if (s.pageLabel) parts.push(`${pageWord} ${s.pageLabel}`);
  return parts.join(", ");
}

function join(parts: (string | null | undefined | false)[], sep = ", "): string {
  return parts.filter((p): p is string => !!p && p.trim() !== "").join(sep);
}

function slugKey(s: CiteSource): string {
  const a = (s.authors[0]?.name ?? "anon").replace(/[^\p{L}\p{N}]+/gu, "").slice(0, 12);
  return `${a}${s.yearCe ?? s.yearH ?? ""}`.toLowerCase() || "ref";
}

export function formatCitation(s: CiteSource, f: CiteFormat): string {
  const author = authorName(s);
  const y = year(s);
  const pub = join([s.place, s.publisher], ": ");
  const tahqiq = s.muhaqqiq?.length ? `tahqiq ${s.muhaqqiq.join(", ")}` : null;
  switch (f) {
    case "simple":
      return join([author, s.title, volPage(s)]);
    case "academic":
      return join([author, s.title, tahqiq, s.printing ? `cet. ${s.printing}` : null, join([pub || "t.t.p.", y ?? "t.t."], ", "), volPage(s)]) + ".";
    case "chicago":
      return `${join([author, `${s.title}`, tahqiq, pub && y ? `(${pub}, ${y})` : pub ? `(${pub})` : y ? `(${y})` : null], ", ")}${volPage(s, "", "") ? `, ${[s.volume && (s.volumeCount ?? 2) > 1 ? s.volume : null, s.pageLabel].filter(Boolean).join(":")}` : ""}.`;
    case "apa":
      return `${author || s.title}${y ? ` (${y})` : " (t.t.)"}. ${author ? `${s.title}. ` : ""}${s.publisher ? `${s.publisher}.` : ""}${s.pageLabel ? ` ${s.volume && (s.volumeCount ?? 2) > 1 ? `Vol. ${s.volume}, ` : ""}hlm. ${s.pageLabel}.` : ""}${s.url ? ` ${s.url}` : ""}`.trim();
    case "turabian":
      return join([author, s.title, tahqiq, pub && y ? `(${pub}, ${y})` : pub || y, volPage(s, "vol.", "")]) + ".";
    case "arabic": {
      const d = s.authors[0]?.death_h ? ` (ت ${toAr(s.authors[0].death_h)}هـ)` : "";
      const parts = [
        `${author}${d}`,
        s.title,
        s.muhaqqiq?.length ? `تحقيق: ${s.muhaqqiq.join("، ")}` : null,
        s.publisher ?? null,
        s.place ?? null,
        s.printing ? `الطبعة: ${s.printing}` : null,
        s.yearH ? `${toAr(s.yearH)}هـ` : s.yearCe ? `${toAr(s.yearCe)}م` : null,
        s.volume && (s.volumeCount ?? 2) > 1 ? `ج${toAr(s.volume)}` : null,
        s.pageLabel ? `ص${toAr(s.pageLabel)}` : null,
      ];
      return parts.filter(Boolean).join("، ") + ".";
    }
    case "bibtex": {
      const fields: [string, string | null | undefined][] = [
        ["author", s.authors.map((a) => a.name).join(" and ")],
        ["title", s.title],
        ["editor", s.muhaqqiq?.join(" and ")],
        ["publisher", s.publisher],
        ["address", s.place],
        ["year", s.yearCe ? String(s.yearCe) : s.yearH ? `${s.yearH} H` : null],
        ["edition", s.printing],
        ["volume", s.volume ? String(s.volume) : null],
        ["pages", s.pageLabel],
        ["url", s.url],
      ];
      const body = fields
        .filter(([, v]) => v)
        .map(([k, v]) => `  ${k} = {${String(v).replace(/[{}]/g, "")}}`)
        .join(",\n");
      return `@book{${slugKey(s)},\n${body}\n}`;
    }
    case "ris": {
      const lines = ["TY  - BOOK"];
      s.authors.forEach((a) => lines.push(`AU  - ${a.name}`));
      lines.push(`TI  - ${s.title}`);
      s.muhaqqiq?.forEach((m) => lines.push(`ED  - ${m}`));
      if (s.publisher) lines.push(`PB  - ${s.publisher}`);
      if (s.place) lines.push(`CY  - ${s.place}`);
      if (s.yearCe) lines.push(`PY  - ${s.yearCe}`);
      if (s.printing) lines.push(`ET  - ${s.printing}`);
      if (s.volume) lines.push(`VL  - ${s.volume}`);
      if (s.pageLabel) lines.push(`SP  - ${s.pageLabel}`);
      if (s.url) lines.push(`UR  - ${s.url}`);
      lines.push("ER  - ");
      return lines.join("\n");
    }
  }
}

export type CopyMode = "text" | "ref" | "text_ref" | "text_ref_link";

export function composeCopy(text: string, s: CiteSource, f: CiteFormat, mode: CopyMode): string {
  const ref = formatCitation(s, f);
  switch (mode) {
    case "text":
      return text;
    case "ref":
      return ref;
    case "text_ref":
      return `${text}\n\n${ref}`;
    case "text_ref_link":
      return `${text}\n\n${ref}${s.url ? `\n${s.url}` : ""}`;
  }
}
