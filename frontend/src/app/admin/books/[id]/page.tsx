"use client";

import { Download, ExternalLink, FileUp, ListTree, RefreshCcw, Trash2 } from "lucide-react";
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useState } from "react";
import { useResetOnChange } from "@/lib/hooks";
import { CheckList, PersonPicker, type Opt } from "@/components/admin/pickers";
import { fmtDate, Loading, useApi } from "@/components/admin/shell";
import { useToast, useUser } from "@/components/providers";
import { Alert, Badge, Button, Card, Field, PageTitle, inputCls, textareaCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { can } from "@/lib/types";

interface Edition {
  id: number;
  slug: string;
  label: string;
  is_default: boolean;
  volume_count: number;
  page_count: number;
  verification: string;
  year_ce: number | null;
  year_h: number | null;
  publisher_id: number | null;
  place: string | null;
  printing: string | null;
  edition_no: string | null;
  isbn: string | null;
  notes: string | null;
  has_layers: boolean;
  pdf_file_id: number | null;
  contributors: { person_id: number; name: string; role: string }[];
  indexed: { segments: number; at: string } | null;
}

interface Book {
  id: number;
  slug: string;
  title: string;
  alt_titles: string[];
  short_title: string | null;
  transliteration: string | null;
  popular_name: string | null;
  description: string | null;
  field: string | null;
  language_id: number | null;
  madhhab_id: number | null;
  status: string;
  verification: string;
  access_level: number;
  rights: string | null;
  digital_source: string | null;
  cover_file_id: number | null;
  authors: Opt[];
  category_ids: number[];
  tag_ids: number[];
  editions: Edition[];
  updated_at: string;
}

export default function AdminBook() {
  const { id } = useParams<{ id: string }>();
  const { data, error, reload } = useApi<Book>(`/admin/books/${id}`);
  const cats = useApi<{ id: number; name: string; parent_id: number | null }[]>("/categories");
  const tags = useApi<{ id: number; name: string }[]>("/admin/ref/tags");
  const langs = useApi<{ id: number; name: string }[]>("/admin/ref/languages");
  const mads = useApi<{ id: number; name: string }[]>("/admin/ref/madhhabs");
  const pubs = useApi<{ id: number; name: string }[]>("/admin/ref/publishers");
  const { me } = useUser();
  const toast = useToast();
  const router = useRouter();
  const [f, setF] = useResetOnChange(data, (x): Book | null => x);
  const [saving, setSaving] = useState(false);
  if (!data || !f) return <Loading error={error} />;
  const set = <K extends keyof Book>(k: K, v: Book[K]) => setF({ ...f, [k]: v });

  async function save() {
    if (!f) return;
    setSaving(true);
    try {
      await api(`/admin/books/${id}`, {
        method: "PUT",
        body: { ...f, author_ids: f.authors.map((a) => a.id), status: f.status, verification: can(me, "library.verify") ? f.verification : undefined },
      });
      toast("Tersimpan; indeks diperbarui di latar");
      void reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setSaving(false);
    }
  }

  async function upload(path: string, accept: string) {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = async () => {
      const file = input.files?.[0];
      if (!file) return;
      const form = new FormData();
      form.append("file", file);
      try {
        await api(path, { method: "POST", form });
        toast("Berkas diunggah");
        void reload();
      } catch (e) {
        toast(errorMessage(e), "error");
      }
    };
    input.click();
  }

  return (
    <div className="space-y-6">
      <PageTitle
        title={<span dir="auto">{data.title}</span>}
        subtitle={`ID ${data.id} · diperbarui ${fmtDate(data.updated_at)}`}
        actions={
          <>
            <Link href={`/books/${data.slug}`} className="inline-flex h-10 items-center gap-2 rounded-lg border border-border-strong px-3 text-sm"><ExternalLink className="h-4 w-4" /> Lihat publik</Link>
            <Button onClick={() => upload(`/admin/books/${id}/cover`, "image/png,image/jpeg,image/webp")}><FileUp className="h-4 w-4" /> Sampul</Button>
            {can(me, "library.publish") ? (
              <Button variant="danger" onClick={async () => {
                if (!window.confirm(`Hapus permanen buku "${data.title}" beserta seluruh edisi, halaman, dan catatan pengguna terkait? Tindakan ini tidak dapat dibatalkan.`)) return;
                try { await api(`/admin/books/${id}`, { method: "DELETE" }); router.push("/admin/books"); } catch (e) { toast(errorMessage(e), "error"); }
              }}><Trash2 className="h-4 w-4" /> Hapus</Button>
            ) : null}
          </>
        }
      />
      <Card className="space-y-4 p-5">
        <h2 className="font-semibold">Metadata buku</h2>
        <div className="grid gap-4 md:grid-cols-2">
          <Field label="Judul asli" htmlFor="t"><input id="t" dir="auto" value={f.title} onChange={(e) => set("title", e.target.value)} className={inputCls} /></Field>
          <Field label="Judul alternatif" htmlFor="alt" hint="Pisahkan dengan titik koma (;)"><input id="alt" dir="auto" value={f.alt_titles.join("; ")} onChange={(e) => set("alt_titles", e.target.value.split(";").map((s) => s.trim()).filter(Boolean))} className={inputCls} /></Field>
          <Field label="Judul singkat" htmlFor="st"><input id="st" dir="auto" value={f.short_title ?? ""} onChange={(e) => set("short_title", e.target.value || null)} className={inputCls} /></Field>
          <Field label="Transliterasi" htmlFor="tr"><input id="tr" value={f.transliteration ?? ""} onChange={(e) => set("transliteration", e.target.value || null)} className={inputCls} /></Field>
          <Field label="Nama populer" htmlFor="pn"><input id="pn" dir="auto" value={f.popular_name ?? ""} onChange={(e) => set("popular_name", e.target.value || null)} className={inputCls} /></Field>
          <Field label="Bidang keilmuan" htmlFor="fd"><input id="fd" value={f.field ?? ""} onChange={(e) => set("field", e.target.value || null)} className={inputCls} /></Field>
          <Field label="Bahasa" htmlFor="lg">
            <select id="lg" value={f.language_id ?? ""} onChange={(e) => set("language_id", e.target.value ? Number(e.target.value) : null)} className={inputCls}>
              <option value="">—</option>
              {langs.data?.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
            </select>
          </Field>
          <Field label="Mazhab" htmlFor="md">
            <select id="md" value={f.madhhab_id ?? ""} onChange={(e) => set("madhhab_id", e.target.value ? Number(e.target.value) : null)} className={inputCls}>
              <option value="">—</option>
              {mads.data?.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
            </select>
          </Field>
          <Field label="Status publikasi" htmlFor="ss">
            <select id="ss" value={f.status} onChange={(e) => set("status", e.target.value)} className={inputCls}>
              <option value="draft">Draf (hanya editor)</option>
              <option value="published" disabled={!can(me, "library.publish")}>Terbit</option>
              <option value="archived">Arsip</option>
            </select>
          </Field>
          <Field label="Status verifikasi" htmlFor="vf">
            <select id="vf" value={f.verification} onChange={(e) => set("verification", e.target.value)} disabled={!can(me, "library.verify")} className={inputCls}>
              <option value="unverified">Belum diverifikasi</option>
              <option value="in_review">Dalam peninjauan</option>
              <option value="verified">Terverifikasi</option>
              <option value="ocr_unverified">OCR belum diverifikasi</option>
            </select>
          </Field>
          <Field label="Hak akses" htmlFor="ac">
            <select id="ac" value={f.access_level} onChange={(e) => set("access_level", Number(e.target.value))} className={inputCls}>
              <option value={0}>Publik</option>
              <option value={1}>Pengguna terdaftar</option>
              <option value={2}>Terbatas (verifikator/editor ke atas)</option>
            </select>
          </Field>
          <Field label="Sumber digital" htmlFor="ds"><input id="ds" value={f.digital_source ?? ""} onChange={(e) => set("digital_source", e.target.value || null)} className={inputCls} /></Field>
          <Field label="Informasi hak penggunaan" htmlFor="rt"><input id="rt" value={f.rights ?? ""} onChange={(e) => set("rights", e.target.value || null)} className={inputCls} /></Field>
        </div>
        <Field label="Deskripsi" htmlFor="ds2"><textarea id="ds2" dir="auto" rows={4} value={f.description ?? ""} onChange={(e) => set("description", e.target.value || null)} className={textareaCls} /></Field>
        <div className="grid gap-4 md:grid-cols-3">
          <Field label="Pengarang (berurutan)"><PersonPicker label="Pengarang" value={f.authors} onChange={(v) => set("authors", v)} /></Field>
          <Field label="Kategori"><CheckList options={(cats.data ?? []).map((c) => ({ id: c.id, name: c.name }))} value={f.category_ids} onChange={(v) => set("category_ids", v)} /></Field>
          <Field label="Tag"><CheckList options={tags.data ?? []} value={f.tag_ids} onChange={(v) => set("tag_ids", v)} /></Field>
        </div>
        <div className="flex justify-end"><Button variant="primary" loading={saving} onClick={save}>Simpan metadata</Button></div>
      </Card>

      <section className="space-y-3">
        <h2 className="font-semibold">Edisi ({data.editions.length})</h2>
        {data.editions.map((e) => <EditionCard key={e.id} e={e} publishers={pubs.data ?? []} onChanged={reload} upload={upload} />)}
        {!data.editions.length ? <Alert tone="info">Buku ini belum memiliki edisi. Tambahkan edisi melalui <Link href="/admin/imports" className="underline">import</Link> (pilih “tambahkan ke buku yang ada”).</Alert> : null}
      </section>
    </div>
  );
}

function EditionCard({ e, publishers, onChanged, upload }: { e: Edition; publishers: { id: number; name: string }[]; onChanged: () => void; upload: (path: string, accept: string) => void }) {
  const toast = useToast();
  const { me } = useUser();
  const [f, setF] = useState(e);
  const [muhaqqiq, setMuhaqqiq] = useState<Opt[]>(e.contributors.filter((c) => c.role === "muhaqqiq").map((c) => ({ id: c.person_id, name: c.name })));
  const [translators, setTranslators] = useState<Opt[]>(e.contributors.filter((c) => c.role === "translator").map((c) => ({ id: c.person_id, name: c.name })));
  const [editors, setEditors] = useState<Opt[]>(e.contributors.filter((c) => c.role === "editor").map((c) => ({ id: c.person_id, name: c.name })));
  const [open, setOpen] = useState(false);
  const set = <K extends keyof Edition>(k: K, v: Edition[K]) => setF({ ...f, [k]: v });
  async function save() {
    try {
      await api(`/admin/editions/${e.id}`, {
        method: "PUT",
        body: {
          ...f,
          verification: can(me, "library.verify") ? f.verification : undefined,
          contributors: [
            ...muhaqqiq.map((p) => ({ person_id: p.id, role: "muhaqqiq" })),
            ...translators.map((p) => ({ person_id: p.id, role: "translator" })),
            ...editors.map((p) => ({ person_id: p.id, role: "editor" })),
          ],
        },
      });
      toast("Edisi disimpan");
      onChanged();
    } catch (err) {
      toast(errorMessage(err), "error");
    }
  }
  return (
    <Card className="p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="font-medium">{e.label} {e.is_default ? <Badge tone="brand">Utama</Badge> : null} <Badge>{e.verification}</Badge></p>
          <p className="text-xs text-muted">
            ID {e.id} · {e.volume_count} jilid · {e.page_count} halaman{e.has_layers ? " · berlapis" : ""} ·{" "}
            {e.indexed ? `terindeks ${e.indexed.segments} segmen (${fmtDate(e.indexed.at)})` : <span className="text-danger">belum terindeks</span>}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Link href={`/admin/editions/${e.id}`} className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border-strong px-3 text-sm"><ListTree className="h-4 w-4" /> Halaman & bab</Link>
          <Button size="sm" onClick={() => upload(`/admin/editions/${e.id}/pdf`, "application/pdf")}><FileUp className="h-4 w-4" /> PDF</Button>
          <a href={`/api/admin/editions/${e.id}/export?format=jsonl`} className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border-strong px-3 text-sm"><Download className="h-4 w-4" /> JSONL</a>
          <a href={`/api/admin/editions/${e.id}/export?format=txt`} className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border-strong px-3 text-sm"><Download className="h-4 w-4" /> TXT</a>
          <Button size="sm" onClick={async () => { try { await api("/admin/jobs", { method: "POST", body: { kind: "reindex_editions", payload: { edition_ids: [e.id] } } }); toast("Reindex dijadwalkan"); } catch (err) { toast(errorMessage(err), "error"); } }}><RefreshCcw className="h-4 w-4" /> Reindex</Button>
          <Button size="sm" onClick={() => setOpen(!open)}>{open ? "Tutup" : "Ubah"}</Button>
          {can(me, "library.publish") ? (
            <Button size="sm" variant="danger" onClick={async () => {
              if (!window.confirm(`Hapus permanen edisi "${e.label}" (${e.page_count} halaman)? Tidak dapat dibatalkan.`)) return;
              try { await api(`/admin/editions/${e.id}`, { method: "DELETE" }); onChanged(); } catch (err) { toast(errorMessage(err), "error"); }
            }} aria-label="Hapus edisi"><Trash2 className="h-4 w-4" /></Button>
          ) : null}
        </div>
      </div>
      {open ? (
        <div className="mt-4 space-y-4 border-t border-border pt-4">
          <div className="grid gap-3 md:grid-cols-3">
            <Field label="Label edisi" htmlFor={`l${e.id}`}><input id={`l${e.id}`} value={f.label} onChange={(x) => set("label", x.target.value)} className={inputCls} /></Field>
            <Field label="Penerbit" htmlFor={`p${e.id}`}>
              <select id={`p${e.id}`} value={f.publisher_id ?? ""} onChange={(x) => set("publisher_id", x.target.value ? Number(x.target.value) : null)} className={inputCls}>
                <option value="">—</option>
                {publishers.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
              </select>
            </Field>
            <Field label="Tempat terbit" htmlFor={`pl${e.id}`}><input id={`pl${e.id}`} dir="auto" value={f.place ?? ""} onChange={(x) => set("place", x.target.value || null)} className={inputCls} /></Field>
            <Field label="Tahun (H)" htmlFor={`yh${e.id}`}><input id={`yh${e.id}`} inputMode="numeric" value={f.year_h ?? ""} onChange={(x) => set("year_h", x.target.value ? Number(x.target.value) : null)} className={inputCls} /></Field>
            <Field label="Tahun (M)" htmlFor={`yc${e.id}`}><input id={`yc${e.id}`} inputMode="numeric" value={f.year_ce ?? ""} onChange={(x) => set("year_ce", x.target.value ? Number(x.target.value) : null)} className={inputCls} /></Field>
            <Field label="Cetakan" htmlFor={`pr${e.id}`}><input id={`pr${e.id}`} value={f.printing ?? ""} onChange={(x) => set("printing", x.target.value || null)} className={inputCls} /></Field>
            <Field label="Nomor edisi" htmlFor={`en${e.id}`}><input id={`en${e.id}`} value={f.edition_no ?? ""} onChange={(x) => set("edition_no", x.target.value || null)} className={inputCls} /></Field>
            <Field label="ISBN" htmlFor={`is${e.id}`}><input id={`is${e.id}`} value={f.isbn ?? ""} onChange={(x) => set("isbn", x.target.value || null)} className={inputCls} /></Field>
            <Field label="Verifikasi" htmlFor={`vf${e.id}`}>
              <select id={`vf${e.id}`} value={f.verification} disabled={!can(me, "library.verify")} onChange={(x) => set("verification", x.target.value)} className={inputCls}>
                <option value="unverified">Belum diverifikasi</option>
                <option value="in_review">Dalam peninjauan</option>
                <option value="verified">Terverifikasi</option>
                <option value="ocr_unverified">OCR belum diverifikasi</option>
              </select>
            </Field>
          </div>
          <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={f.is_default} onChange={(x) => set("is_default", x.target.checked)} /> Edisi utama</label>
          <div className="grid gap-3 md:grid-cols-3">
            <Field label="Muhaqqiq"><PersonPicker label="Muhaqqiq" value={muhaqqiq} onChange={setMuhaqqiq} /></Field>
            <Field label="Penerjemah"><PersonPicker label="Penerjemah" value={translators} onChange={setTranslators} /></Field>
            <Field label="Editor"><PersonPicker label="Editor" value={editors} onChange={setEditors} /></Field>
          </div>
          <Field label="Catatan edisi" htmlFor={`n${e.id}`}><textarea id={`n${e.id}`} rows={2} value={f.notes ?? ""} onChange={(x) => set("notes", x.target.value || null)} className={textareaCls} /></Field>
          <div className="flex justify-end"><Button variant="primary" onClick={save}>Simpan edisi</Button></div>
        </div>
      ) : null}
    </Card>
  );
}
