"use client";

import { CheckCircle2, Circle, Loader2 } from "lucide-react";
import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useState } from "react";
import { useResetOnChange } from "@/lib/hooks";
import { fmtBytes, Loading, useApi } from "@/components/admin/shell";
import { useToast, useUser } from "@/components/providers";
import { Alert, Badge, Button, Card, Field, PageTitle, inputCls, textareaCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { isArabic } from "@/lib/search-url";
import { can } from "@/lib/types";

interface Meta {
  title?: string | null;
  alt_titles?: string[];
  transliteration?: string | null;
  authors?: string[];
  author_death_h?: number | null;
  language?: string | null;
  category?: string | null;
  madhhab?: string | null;
  description?: string | null;
  edition_label?: string | null;
  publisher?: string | null;
  place?: string | null;
  year_h?: number | null;
  year_ce?: number | null;
  printing?: string | null;
  muhaqqiq?: string[];
  translators?: string[];
  rights?: string | null;
  digital_source?: string | null;
  status?: string | null;
  access_level?: number | null;
  existing_book_id?: number | null;
  verification?: string | null;
}

interface Preview {
  detected_meta: Meta;
  encoding: string;
  volumes: { number: number; label: string | null; pages: number }[];
  page_count: number;
  footnote_count: number;
  heading_count: number;
  char_count: number;
  has_layers: boolean;
  arabic_ratio: number;
  sample_pages: { volume: number; label: string | null; text: string; footnotes: { marker: string | null; text: string }[]; headings: { level: number; title: string }[] }[];
  headings: { volume: number; page: string | null; level: number; title: string }[];
  duplicates: { kind: string; book_id?: number; title?: string; import_id?: number; filename?: string }[];
}

interface Job {
  id: number;
  status: string;
  format: string;
  encoding: string | null;
  filename: string;
  size: number;
  sha256: string;
  options: { auto_page_words?: number; format?: string; sqlite?: Record<string, string> };
  metadata: Meta;
  preview: Preview | null;
  warnings: string[];
  book_id: number | null;
  edition_id: number | null;
  stats: Record<string, number>;
  error: string | null;
}

const STEPS = ["Unggah", "Deteksi format & encoding", "Pratinjau & struktur", "Metadata", "Konfirmasi", "Import & indexing", "Laporan"];

export default function ImportWizard() {
  const { id } = useParams<{ id: string }>();
  const { data, error, reload } = useApi<Job>(`/admin/imports/${id}`);
  const { me } = useUser();
  const toast = useToast();
  // Formulir diisi ulang setiap kali data pekerjaan dimuat ulang.
  const [meta, setMeta] = useResetOnChange(data, (x): Meta =>
    x ? { ...(x.preview?.detected_meta ?? {}), ...Object.fromEntries(Object.entries(x.metadata ?? {}).filter(([, v]) => v !== null && v !== undefined && !(Array.isArray(v) && !v.length))) } : {},
  );
  const [opts, setOpts] = useResetOnChange(data, (x): Job["options"] => x?.options ?? {});
  const [busy, setBusy] = useState(false);

  // Pantau progres saat mengantre/mengimpor.
  useEffect(() => {
    if (!data || !["queued", "importing"].includes(data.status)) return;
    const t = setInterval(() => void reload(), 1500);
    return () => clearInterval(t);
  }, [data, reload]);

  if (!data) return <Loading error={error} />;
  const step = data.status === "imported" || data.status === "rolled_back" ? 6 : ["queued", "importing"].includes(data.status) ? 5 : data.preview ? 3 : 1;
  const set = <K extends keyof Meta>(k: K, v: Meta[K]) => setMeta({ ...meta, [k]: v });
  const list = (s: string) => s.split(/[;؛]/).map((x) => x.trim()).filter(Boolean);
  const editable = ["uploaded", "previewed", "failed"].includes(data.status);

  async function applyPreview() {
    setBusy(true);
    try {
      await api(`/admin/imports/${id}`, { method: "PUT", body: { metadata: meta, options: opts } });
      await reload();
      toast("Pratinjau diperbarui");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  }

  async function commit() {
    if (!meta.title?.trim()) return toast("Judul wajib diisi", "error");
    setBusy(true);
    try {
      await api(`/admin/imports/${id}`, { method: "PUT", body: { metadata: meta, options: opts } });
      await api(`/admin/imports/${id}/commit`, { method: "POST" });
      await reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
    }
  }

  async function rollback() {
    if (!window.confirm("Rollback akan MENGHAPUS edisi hasil import ini (dan bukunya bila tidak memiliki edisi lain), termasuk bookmark/catatan pengguna yang terkait. Lanjutkan?")) return;
    try {
      await api(`/admin/imports/${id}/rollback`, { method: "POST" });
      await reload();
      toast("Import di-rollback");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  const p = data.preview;
  return (
    <div className="space-y-6">
      <PageTitle title={`Import #${data.id}: ${data.filename}`} subtitle={`${data.format.toUpperCase()} · ${fmtBytes(data.size)} · encoding ${data.encoding ?? "?"} · SHA-256 ${data.sha256.slice(0, 16)}…`} />
      <ol className="flex flex-wrap gap-x-4 gap-y-2 text-sm" aria-label="Langkah import">
        {STEPS.map((s, i) => (
          <li key={s} className={`flex items-center gap-1.5 ${i <= step ? "text-text" : "text-subtle"}`}>
            {i < step ? <CheckCircle2 className="h-4 w-4 text-success" /> : i === step ? <Circle className="h-4 w-4 fill-brand text-brand" /> : <Circle className="h-4 w-4" />}
            {s}
          </li>
        ))}
      </ol>
      {data.error ? <Alert>{data.error}</Alert> : null}
      {data.warnings?.length ? (
        <Alert tone="info">
          <p className="font-medium">Peringatan validasi</p>
          <ul className="ms-4 list-disc">{data.warnings.map((w, i) => <li key={i}>{w}</li>)}</ul>
        </Alert>
      ) : null}
      {p?.duplicates.length ? (
        <Alert>
          <p className="font-medium">Kemungkinan duplikat</p>
          <ul className="ms-4 list-disc">
            {p.duplicates.map((d, i) => (
              <li key={i}>
                {d.kind === "same_file" ? <>Berkas identik pernah diimpor (<Link className="underline" href={`/admin/imports/${d.import_id}`}>import #{d.import_id}</Link>)</> : <>Judul sama dengan <Link className="underline" href={`/admin/books/${d.book_id}`}>buku #{d.book_id}</Link> — pertimbangkan “tambahkan sebagai edisi baru” (ID buku: {d.book_id}).</>}
              </li>
            ))}
          </ul>
        </Alert>
      ) : null}

      {p ? (
        <div className="grid gap-6 xl:grid-cols-[1fr_1fr]">
          <Card className="space-y-4 p-5">
            <h2 className="font-semibold">Struktur terdeteksi</h2>
            <dl className="grid grid-cols-2 gap-3 text-sm sm:grid-cols-3">
              <div><dt className="text-muted">Jilid</dt><dd className="text-lg font-semibold">{p.volumes.length}</dd></div>
              <div><dt className="text-muted">Halaman</dt><dd className="text-lg font-semibold">{p.page_count}</dd></div>
              <div><dt className="text-muted">Bab/judul</dt><dd className="text-lg font-semibold">{p.heading_count}</dd></div>
              <div><dt className="text-muted">Catatan kaki</dt><dd className="text-lg font-semibold">{p.footnote_count}</dd></div>
              <div><dt className="text-muted">Karakter</dt><dd className="text-lg font-semibold">{p.char_count.toLocaleString("id-ID")}</dd></div>
              <div><dt className="text-muted">Teks Arab</dt><dd className="text-lg font-semibold">{Math.round(p.arabic_ratio * 100)}%</dd></div>
            </dl>
            <p className="text-xs text-muted">Jilid: {p.volumes.map((v) => `${v.number}${v.label ? ` (${v.label})` : ""}: ${v.pages} hlm`).join(" · ")} {p.has_layers ? <Badge tone="accent">memuat matan/syarah</Badge> : null}</p>
            {p.headings.length ? (
              <details>
                <summary className="cursor-pointer text-sm font-medium">Daftar judul bab ({p.headings.length})</summary>
                <ul className="mt-2 max-h-56 space-y-0.5 overflow-auto text-sm">
                  {p.headings.map((h, i) => (
                    <li key={i} dir="auto" className="ar-tight" style={{ paddingInlineStart: `${(h.level - 1) * 0.8}rem` }}>{h.title} <span className="text-xs text-muted">(j{h.volume} · {h.page ?? "–"})</span></li>
                  ))}
                </ul>
              </details>
            ) : null}
            <h3 className="text-sm font-semibold">Contoh halaman</h3>
            {p.sample_pages.map((s, i) => (
              <div key={i} className="rounded-lg border border-border p-3">
                <p className="mb-1 text-xs text-muted">Jilid {s.volume} · label {s.label ?? "tanpa nomor"}</p>
                <p dir="auto" className={`whitespace-pre-wrap ${isArabic(s.text) ? "ar-tight text-lg" : "text-sm"}`}>{s.text}</p>
                {s.footnotes.length ? <p dir="auto" className="mt-2 border-t border-border pt-1 text-xs text-muted">{s.footnotes.map((f) => `${f.marker ?? ""} ${f.text}`).join(" · ")}</p> : null}
              </div>
            ))}
            {editable ? (
              <div className="grid gap-3 border-t border-border pt-3 sm:grid-cols-2">
                <Field label="Paksa format" htmlFor="fmt">
                  <select id="fmt" value={opts.format ?? ""} onChange={(e) => setOpts({ ...opts, format: e.target.value || undefined })} className={inputCls}>
                    <option value="">Deteksi otomatis ({data.format})</option>
                    {["txt", "markdown", "html", "xml", "json", "jsonl", "csv", "docx", "epub", "pdf", "sqlite"].map((f) => <option key={f} value={f}>{f}</option>)}
                  </select>
                </Field>
                <Field label="Kata per halaman otomatis" htmlFor="apw" hint="Dipakai bila berkas tanpa penanda halaman">
                  <input id="apw" type="number" min={50} max={5000} value={opts.auto_page_words ?? 350} onChange={(e) => setOpts({ ...opts, auto_page_words: Number(e.target.value) })} className={inputCls} />
                </Field>
                {data.format === "sqlite" || opts.format === "sqlite" ? (
                  <>
                    <p className="text-xs text-muted sm:col-span-2">
                      Pemetaan SQLite: kosongkan untuk deteksi otomatis dari nama tabel & kolom (mis. <code>text</code>/<code>nass</code>, <code>part</code>, <code>page</code>). Pemetaan yang dipakai tampil di peringatan pratinjau.
                    </p>
                    {SQLITE_FIELDS.map(([k, label]) => (
                      <Field key={k} label={label} htmlFor={k}>
                        <input id={k} value={opts.sqlite?.[k] ?? ""} onChange={(e) => setOpts({ ...opts, sqlite: { ...(opts.sqlite ?? {}), [k]: e.target.value } })} className={inputCls} />
                      </Field>
                    ))}
                  </>
                ) : null}
                <div className="sm:col-span-2"><Button loading={busy} onClick={applyPreview}>Perbarui pratinjau</Button></div>
              </div>
            ) : null}
          </Card>

          <Card className="space-y-4 p-5">
            <h2 className="font-semibold">Metadata</h2>
            <fieldset disabled={!editable} className="space-y-3">
              <Field label="Tambahkan sebagai edisi baru dari buku yang ada (ID buku, opsional)" htmlFor="eb">
                <input id="eb" inputMode="numeric" value={meta.existing_book_id ?? ""} onChange={(e) => set("existing_book_id", e.target.value ? Number(e.target.value) : null)} className={inputCls} />
              </Field>
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Judul *" htmlFor="ti"><input id="ti" dir="auto" value={meta.title ?? ""} onChange={(e) => set("title", e.target.value)} className={inputCls} /></Field>
                <Field label="Judul alternatif (pisah ;)" htmlFor="at"><input id="at" dir="auto" value={(meta.alt_titles ?? []).join("; ")} onChange={(e) => set("alt_titles", list(e.target.value))} className={inputCls} /></Field>
                <Field label="Pengarang (pisah ;)" htmlFor="au"><input id="au" dir="auto" value={(meta.authors ?? []).join("; ")} onChange={(e) => set("authors", list(e.target.value))} className={inputCls} /></Field>
                <Field label="Tahun wafat pengarang (H)" htmlFor="dh"><input id="dh" inputMode="numeric" value={meta.author_death_h ?? ""} onChange={(e) => set("author_death_h", e.target.value ? Number(e.target.value) : null)} className={inputCls} /></Field>
                <Field label="Transliterasi judul" htmlFor="tl"><input id="tl" value={meta.transliteration ?? ""} onChange={(e) => set("transliteration", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Bahasa (kode)" htmlFor="lg" hint="ar, id, en, fa, ur, ms, jv"><input id="lg" value={meta.language ?? ""} onChange={(e) => set("language", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Kategori" htmlFor="ct" hint="Nama/slug; dibuat bila belum ada"><input id="ct" dir="auto" value={meta.category ?? ""} onChange={(e) => set("category", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Mazhab (slug)" htmlFor="mz" hint="hanafi, maliki, shafii, hanbali, zahiri, umum"><input id="mz" value={meta.madhhab ?? ""} onChange={(e) => set("madhhab", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Label edisi" htmlFor="el"><input id="el" dir="auto" value={meta.edition_label ?? ""} onChange={(e) => set("edition_label", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Penerbit" htmlFor="pb"><input id="pb" dir="auto" value={meta.publisher ?? ""} onChange={(e) => set("publisher", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Tempat terbit" htmlFor="pl"><input id="pl" dir="auto" value={meta.place ?? ""} onChange={(e) => set("place", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Cetakan" htmlFor="pr"><input id="pr" value={meta.printing ?? ""} onChange={(e) => set("printing", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Tahun terbit (H)" htmlFor="yh"><input id="yh" inputMode="numeric" value={meta.year_h ?? ""} onChange={(e) => set("year_h", e.target.value ? Number(e.target.value) : null)} className={inputCls} /></Field>
                <Field label="Tahun terbit (M)" htmlFor="yc"><input id="yc" inputMode="numeric" value={meta.year_ce ?? ""} onChange={(e) => set("year_ce", e.target.value ? Number(e.target.value) : null)} className={inputCls} /></Field>
                <Field label="Muhaqqiq (pisah ;)" htmlFor="mh"><input id="mh" dir="auto" value={(meta.muhaqqiq ?? []).join("; ")} onChange={(e) => set("muhaqqiq", list(e.target.value))} className={inputCls} /></Field>
                <Field label="Penerjemah (pisah ;)" htmlFor="tr"><input id="tr" dir="auto" value={(meta.translators ?? []).join("; ")} onChange={(e) => set("translators", list(e.target.value))} className={inputCls} /></Field>
                <Field label="Sumber digital" htmlFor="sd"><input id="sd" value={meta.digital_source ?? ""} onChange={(e) => set("digital_source", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Hak penggunaan" htmlFor="rg"><input id="rg" value={meta.rights ?? ""} onChange={(e) => set("rights", e.target.value || null)} className={inputCls} /></Field>
                <Field label="Status setelah import" htmlFor="st">
                  <select id="st" value={meta.status ?? "draft"} onChange={(e) => set("status", e.target.value)} className={inputCls}>
                    <option value="draft">Draf (tinjau dulu)</option>
                    <option value="published" disabled={!can(me, "library.publish")}>Langsung terbit</option>
                  </select>
                </Field>
                <Field label="Verifikasi" htmlFor="vf">
                  <select id="vf" value={meta.verification ?? "unverified"} onChange={(e) => set("verification", e.target.value)} className={inputCls}>
                    <option value="unverified">Belum diverifikasi</option>
                    <option value="ocr_unverified">Hasil OCR (belum diverifikasi)</option>
                    <option value="in_review">Dalam peninjauan</option>
                  </select>
                </Field>
                <Field label="Hak akses" htmlFor="ac">
                  <select id="ac" value={meta.access_level ?? 0} onChange={(e) => set("access_level", Number(e.target.value))} className={inputCls}>
                    <option value={0}>Publik</option>
                    <option value={1}>Pengguna terdaftar</option>
                    <option value={2}>Terbatas</option>
                  </select>
                </Field>
              </div>
              <Field label="Deskripsi" htmlFor="ds"><textarea id="ds" dir="auto" rows={3} value={meta.description ?? ""} onChange={(e) => set("description", e.target.value || null)} className={textareaCls} /></Field>
            </fieldset>
            {editable ? (
              <div className="flex flex-wrap justify-end gap-2 border-t border-border pt-3">
                <Button onClick={applyPreview} loading={busy}>Simpan & validasi ulang</Button>
                <Button variant="primary" onClick={commit} loading={busy} disabled={!can(me, "library.edit") || data.status !== "previewed"}>Konfirmasi & import</Button>
              </div>
            ) : null}
          </Card>
        </div>
      ) : null}

      {["queued", "importing"].includes(data.status) ? (
        <Card className="flex items-center gap-3 p-5"><Loader2 className="h-5 w-5 animate-spin text-brand" /> Import berjalan di latar. Halaman ini diperbarui otomatis.</Card>
      ) : null}
      {data.status === "imported" ? (
        <Card className="space-y-3 p-5">
          <h2 className="flex items-center gap-2 font-semibold text-success"><CheckCircle2 className="h-5 w-5" /> Import berhasil</h2>
          <p className="text-sm">{data.stats.volumes} jilid · {data.stats.pages} halaman · {data.stats.chapters} bab · {data.stats.footnotes} catatan kaki · {Number(data.stats.characters).toLocaleString("id-ID")} karakter. Indexing berjalan otomatis lewat antrean indeks.</p>
          <div className="flex flex-wrap gap-2">
            <Link href={`/admin/books/${data.book_id}`} className="inline-flex h-9 items-center rounded-lg bg-brand px-3 text-sm font-medium text-brand-contrast">Buka buku di admin</Link>
            <Link href={`/admin/editions/${data.edition_id}`} className="inline-flex h-9 items-center rounded-lg border border-border-strong px-3 text-sm">Periksa halaman</Link>
            {can(me, "library.publish") ? <Button variant="danger" onClick={rollback}>Rollback import</Button> : null}
          </div>
        </Card>
      ) : null}
      {data.status === "rolled_back" ? <Alert tone="info">Import ini telah di-rollback.</Alert> : null}
    </div>
  );
}

const SQLITE_FIELDS = [
  ["table", "SQLite: tabel"],
  ["text_column", "SQLite: kolom teks"],
  ["volume_column", "SQLite: kolom jilid"],
  ["page_column", "SQLite: kolom nomor halaman"],
  ["footnote_column", "SQLite: kolom catatan kaki"],
  ["heading_column", "SQLite: kolom judul bab"],
  ["order_by", "SQLite: urutkan menurut kolom"],
] as const;
