"use client";

import { CheckCircle2, AlertCircle } from "lucide-react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { api } from "@/lib/api";
import { useUser } from "./providers";
import { Button, Card, Field, inputCls } from "./ui";

interface Props {
  categories: { id: number; name: string }[];
  initial: Record<string, string>;
}

const words = (s: string) => s.trim().split(/\s+/).filter(Boolean);
const quoteIfNeeded = (w: string) => (/\s/.test(w) ? `"${w}"` : w);

/** Susun string query dari formulir. */
export function buildQuery(f: Record<string, string>): string {
  const parts: string[] = [];
  if (f.all) parts.push(...words(f.all));
  if (f.phrase?.trim()) parts.push(`"${f.phrase.trim()}"`);
  if (f.any) {
    const w = words(f.any);
    if (w.length) parts.push(w.length > 1 ? `(${w.join(" OR ")})` : w[0]);
  }
  if (f.prefix) parts.push(...words(f.prefix).map((w) => `${w}*`));
  if (f.suffix) parts.push(...words(f.suffix).map((w) => `*${w}`));
  if (f.near_a?.trim() && f.near_b?.trim()) {
    const op = f.near_ordered === "1" ? "ONEAR" : "NEAR";
    parts.push(`${f.near_a.trim()} ${op}/${f.near_dist || "5"} ${f.near_b.trim()}`);
  }
  let q = parts.map(quoteIfNeeded).join(" ");
  if (f.none) q += " " + words(f.none).map((w) => `-${w}`).join(" ");
  return q.trim();
}

export function AdvancedForm({ categories, initial }: Props) {
  const router = useRouter();
  const [f, setF] = useState<Record<string, string>>({
    all: initial.q ?? "",
    mode: initial.mode ?? "normalized",
    tatweel: initial.tatweel ?? "1",
    whole: initial.whole ?? "1",
    fold: initial.fold ?? "",
    clitics: initial.clitics ?? "",
    fuzzy: initial.fuzzy ?? "",
    scope: initial.scope ?? "body,foot",
    layers: initial.layers ?? "",
    cross: initial.cross ?? "",
    category: initial.category ?? "",
    death_min: initial.death_min ?? "",
    death_max: initial.death_max ?? "",
    year_min: initial.year_min ?? "",
    year_max: initial.year_max ?? "",
    page_min: initial.page_min ?? "",
    page_max: initial.page_max ?? "",
    near_dist: "5",
  });
  const [title, setTitle] = useState("");
  const [author, setAuthor] = useState("");
  const [preview, setPreview] = useState<{ valid: boolean; canonical?: string; error?: string } | null>(null);
  const set = (k: string, v: string) => setF((x) => ({ ...x, [k]: v }));
  const q = useMemo(() => buildQuery(f), [f]);
  // Pratinjau validasi hanya relevan bila query tidak kosong (diturunkan saat render).
  const shownPreview = q ? preview : null;
  const folds = f.fold.split(",").filter(Boolean);
  const toggleFold = (k: string) => set("fold", (folds.includes(k) ? folds.filter((x) => x !== k) : [...folds, k]).join(","));
  const scope = f.scope.split(",").filter(Boolean);
  const toggleScope = (k: string) => set("scope", (scope.includes(k) ? scope.filter((x) => x !== k) : [...scope, k]).join(","));
  // Cakupan yang diindeks per mode: stem & akar hanya isi halaman; judul bab hanya mode Normal.
  const bodyOnly = f.mode === "stem" || f.mode === "root";
  const scopeOk = (k: string) => (bodyOnly ? k === "body" : k !== "head" || f.mode === "normalized");
  const inScope = (k: string) => (bodyOnly ? k === "body" : scopeOk(k) && scope.includes(k));
  const layers = f.layers.split(",").filter(Boolean);
  const toggleLayer = (k: string) => set("layers", (layers.includes(k) ? layers.filter((x) => x !== k) : [...layers, k]).join(","));

  useEffect(() => {
    if (!q) return;
    const ctrl = new AbortController();
    const t = setTimeout(() => {
      api<{ valid: boolean; canonical?: string; error?: string }>(`/search/validate?q=${encodeURIComponent(q)}`, { signal: ctrl.signal }).then(setPreview).catch(() => {});
    }, 200);
    return () => {
      clearTimeout(t);
      ctrl.abort();
    };
  }, [q]);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!q) return;
    const u = new URLSearchParams({ q });
    for (const k of ["mode", "fold", "clitics", "fuzzy", "scope", "layers", "cross", "category", "death_min", "death_max", "year_min", "year_max", "page_min", "page_max"]) {
      const v = k === "scope" ? ["body", "foot", "head"].filter(inScope).join(",") : f[k];
      if (v) u.set(k, v);
    }
    if (f.tatweel !== "1") u.set("tatweel", "0");
    if (f.whole !== "1") u.set("whole", "0");
    // Judul/pengarang tertentu → id filter lewat autocomplete backend
    if (title.trim()) {
      const r = await api<{ items: { id: number }[] }>(`/books?q=${encodeURIComponent(title)}&size=50`);
      if (r.items.length) u.set("book", r.items.map((b) => b.id).join(","));
    }
    if (author.trim()) {
      const r = await api<{ items: { id: number }[] }>(`/authors?q=${encodeURIComponent(author)}&size=50`);
      if (r.items.length) u.set("author", r.items.map((a) => a.id).join(","));
    }
    router.push(`/search?${u}`);
  }

  const chk = (label: string, on: boolean, onChange: () => void, hint?: string, disabled?: boolean) => (
    <label className={`flex items-start gap-2 text-sm ${disabled ? "opacity-50" : ""}`}>
      <input type="checkbox" checked={on} onChange={onChange} disabled={disabled} className="mt-1 accent-[var(--brand)]" />
      <span>
        {label}
        {hint ? <span className="block text-xs text-muted">{hint}</span> : null}
      </span>
    </label>
  );
  const isNorm = f.mode === "normalized";
  // Mode yang didukung indeks aktif (koleksi besar memakai indeks ramping: hanya Normal).
  const { site } = useUser();
  const modes = site.source?.modes;

  return (
    <form onSubmit={submit} className="space-y-6">
      <Card className="space-y-4 p-5">
        <h2 className="font-semibold">Kata yang dicari</h2>
        <div className="grid gap-4 md:grid-cols-2">
          <Field label="Semua kata berikut" htmlFor="all"><input id="all" dir="auto" value={f.all} onChange={(e) => set("all", e.target.value)} className={inputCls} placeholder="الصلاة النية" /></Field>
          <Field label="Frasa persis" htmlFor="phrase"><input id="phrase" dir="auto" value={f.phrase ?? ""} onChange={(e) => set("phrase", e.target.value)} className={inputCls} placeholder="تداخل النيات" /></Field>
          <Field label="Salah satu kata berikut" htmlFor="any"><input id="any" dir="auto" value={f.any ?? ""} onChange={(e) => set("any", e.target.value)} className={inputCls} placeholder="البيع التجارة" /></Field>
          <Field label="Tidak mengandung kata berikut" htmlFor="none"><input id="none" dir="auto" value={f.none ?? ""} onChange={(e) => set("none", e.target.value)} className={inputCls} placeholder="الجمعة" /></Field>
          <Field label="Awalan kata" htmlFor="prefix" hint="Contoh: علم → علم*"><input id="prefix" dir="auto" value={f.prefix ?? ""} onChange={(e) => set("prefix", e.target.value)} className={inputCls} /></Field>
          <Field label="Akhiran kata" htmlFor="suffix" hint="Contoh: التعليم → *التعليم"><input id="suffix" dir="auto" value={f.suffix ?? ""} onChange={(e) => set("suffix", e.target.value)} className={inputCls} /></Field>
        </div>
        <fieldset className="grid gap-3 rounded-lg border border-border p-3 md:grid-cols-[1fr_1fr_120px_auto] md:items-end">
          <legend className="px-1 text-sm font-medium">Jarak antarkata</legend>
          <input aria-label="Kata pertama" dir="auto" value={f.near_a ?? ""} onChange={(e) => set("near_a", e.target.value)} className={inputCls} placeholder="Kata pertama" />
          <input aria-label="Kata kedua" dir="auto" value={f.near_b ?? ""} onChange={(e) => set("near_b", e.target.value)} className={inputCls} placeholder="Kata kedua" />
          <input aria-label="Maksimal jarak kata" type="number" min={0} max={20} value={f.near_dist} onChange={(e) => set("near_dist", e.target.value)} className={inputCls} />
          {chk("Harus berurutan", f.near_ordered === "1", () => set("near_ordered", f.near_ordered === "1" ? "" : "1"))}
        </fieldset>
      </Card>

      <Card id="arab" className="space-y-4 p-5">
        <h2 className="font-semibold">Pencocokan & bahasa Arab</h2>
        <div role="radiogroup" aria-label="Mode pencocokan" className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {[
            ["normalized", "Abaikan harakat", "الصلاة = الصَّلَاةُ"],
            ["exact", "Persis teks asli", "Peka harakat & bentuk huruf"],
            ["stem", "Bentuk dasar", "والصلاة, بالصلاة → صلاه"],
            ["root", "Akar kata", "Eksperimental: كتب → كتاب, مكتبة"],
          ].filter(([v]) => !modes || modes.includes(v)).map(([v, l, h]) => (
            <label key={v} className={`cursor-pointer rounded-lg border p-3 text-sm ${f.mode === v ? "border-brand bg-brand-soft" : "border-border"}`}>
              <input type="radio" name="mode" value={v} checked={f.mode === v} onChange={() => set("mode", v)} className="sr-only" />
              <span className="font-medium">{l}</span>
              <span dir="auto" className="block text-xs text-muted">{h}</span>
            </label>
          ))}
        </div>
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {chk("Abaikan tatwil (ـ)", f.tatweel === "1", () => set("tatweel", f.tatweel === "1" ? "0" : "1"), "Selalu aktif pada mode tanpa harakat", isNorm)}
          {chk("Samakan variasi alif (أ إ آ ٱ ا)", folds.includes("alif"), () => toggleFold("alif"), undefined, !isNorm)}
          {chk("Samakan alif maqsurah & ya (ى ي)", folds.includes("ya"), () => toggleFold("ya"), undefined, !isNorm)}
          {chk("Samakan hamzah di atas waw (ؤ و)", folds.includes("waw"), () => toggleFold("waw"), undefined, !isNorm)}
          {chk("Samakan hamzah di atas ya (ئ ي)", folds.includes("yahamza"), () => toggleFold("yahamza"), undefined, !isNorm)}
          {chk("Samakan ta marbutah & ha (ة ه)", folds.includes("ta"), () => toggleFold("ta"), undefined, !isNorm)}
          {chk("Sertakan kata bersambung (و ف ب ك ل)", f.clitics === "1", () => set("clitics", f.clitics === "1" ? "" : "1"), "والصلاة, بالصلاة, للصلاة", !isNorm)}
          {chk("Cocokkan seluruh kata", f.whole === "1", () => set("whole", f.whole === "1" ? "0" : "1"), "Nonaktifkan untuk mencari bagian kata")}
          {chk("Toleransi salah ketik", f.fuzzy === "1", () => set("fuzzy", f.fuzzy === "1" ? "" : "1"), "Hasil fuzzy ditandai terpisah")}
          {chk("Abaikan tanda baca", true, () => {}, "Tanda baca selalu diabaikan oleh tokenizer", true)}
        </div>
        <p className="text-xs text-muted">Penyatuan huruf berpotensi mengubah makna, sehingga nonaktif secara bawaan. Mode “Persis” tidak pernah menyamakan bentuk huruf.</p>
      </Card>

      <Card className="space-y-4 p-5">
        <h2 className="font-semibold">Cakupan teks</h2>
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {chk("Isi halaman", inScope("body"), () => toggleScope("body"), undefined, bodyOnly)}
          {chk("Catatan kaki", inScope("foot"), () => toggleScope("foot"), bodyOnly ? "Tidak tersedia untuk mode bentuk dasar & akar kata" : undefined, !scopeOk("foot"))}
          {chk("Judul bab", inScope("head"), () => toggleScope("head"), "Hanya mode tanpa harakat", !scopeOk("head"))}
          {chk("Frasa lintas halaman", f.cross === "1", () => set("cross", f.cross === "1" ? "" : "1"), "Frasa yang terpotong batas halaman")}
          {chk("Matan saja", layers.includes("matn"), () => toggleLayer("matn"), "Hanya kitab dengan struktur matan/syarah")}
          {chk("Syarah saja", layers.includes("sharh"), () => toggleLayer("sharh"))}
          {chk("Hasyiah saja", layers.includes("hashiya"), () => toggleLayer("hashiya"))}
        </div>
      </Card>

      <Card className="space-y-4 p-5">
        <h2 className="font-semibold">Batasi pada</h2>
        <div className="grid gap-4 md:grid-cols-3">
          <Field label="Judul tertentu" htmlFor="title"><input id="title" dir="auto" value={title} onChange={(e) => setTitle(e.target.value)} className={inputCls} /></Field>
          <Field label="Pengarang tertentu" htmlFor="author"><input id="author" dir="auto" value={author} onChange={(e) => setAuthor(e.target.value)} className={inputCls} /></Field>
          <Field label="Kategori" htmlFor="category">
            <select id="category" value={f.category} onChange={(e) => set("category", e.target.value)} className={inputCls}>
              <option value="">Semua kategori</option>
              {categories.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
          </Field>
          <Field label="Tahun wafat pengarang (H)" htmlFor="dmin">
            <div className="flex gap-2">
              <input id="dmin" inputMode="numeric" value={f.death_min} onChange={(e) => set("death_min", e.target.value)} placeholder="dari" className={inputCls} />
              <input aria-label="sampai" inputMode="numeric" value={f.death_max} onChange={(e) => set("death_max", e.target.value)} placeholder="sampai" className={inputCls} />
            </div>
          </Field>
          <Field label="Tahun terbit (M)" htmlFor="ymin">
            <div className="flex gap-2">
              <input id="ymin" inputMode="numeric" value={f.year_min} onChange={(e) => set("year_min", e.target.value)} placeholder="dari" className={inputCls} />
              <input aria-label="sampai" inputMode="numeric" value={f.year_max} onChange={(e) => set("year_max", e.target.value)} placeholder="sampai" className={inputCls} />
            </div>
          </Field>
          <Field label="Rentang halaman (urutan digital)" htmlFor="pmin">
            <div className="flex gap-2">
              <input id="pmin" inputMode="numeric" value={f.page_min} onChange={(e) => set("page_min", e.target.value)} placeholder="dari" className={inputCls} />
              <input aria-label="sampai" inputMode="numeric" value={f.page_max} onChange={(e) => set("page_max", e.target.value)} placeholder="sampai" className={inputCls} />
            </div>
          </Field>
        </div>
      </Card>

      <div className="sticky bottom-0 z-10 -mx-4 border-t border-border bg-bg/95 px-4 py-3 backdrop-blur md:mx-0 md:rounded-xl md:border">
        <div className="flex flex-wrap items-center gap-3">
          <div className="min-w-0 flex-1">
            <p className="text-xs text-muted">Pratinjau query</p>
            <code dir="auto" className="block truncate text-sm">{q || "—"}</code>
            {shownPreview ? (
              shownPreview.valid ? (
                <p className="flex items-center gap-1 text-xs text-success"><CheckCircle2 className="h-3.5 w-3.5" /> Sintaks valid: <span dir="auto">{shownPreview.canonical}</span></p>
              ) : (
                <p className="flex items-center gap-1 text-xs text-danger"><AlertCircle className="h-3.5 w-3.5" /> {shownPreview.error}</p>
              )
            ) : null}
          </div>
          <Link href="/help/search" className="text-sm text-brand hover:underline">Dokumentasi sintaks</Link>
          <Button type="submit" variant="primary" size="lg" disabled={!q || shownPreview?.valid === false}>Cari</Button>
        </div>
      </div>
    </form>
  );
}
