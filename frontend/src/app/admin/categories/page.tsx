"use client";

import { useState } from "react";
import { Loading, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Button, Card, Field, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface Cat {
  id: number;
  parent_id: number | null;
  slug: string;
  name: string;
  name_ar: string | null;
  description: string | null;
  books: number;
}

export default function CategoriesAdmin() {
  const { data, error, reload } = useApi<Cat[]>("/categories");
  const [edit, setEdit] = useState<Partial<Cat> & { sort_order?: number } | null>(null);
  const toast = useToast();
  async function save() {
    if (!edit) return;
    try {
      const body = { name: edit.name, name_ar: edit.name_ar, parent_id: edit.parent_id, description: edit.description, sort_order: edit.sort_order ?? 0, slug: edit.slug };
      if (edit.id) await api(`/admin/categories/${edit.id}`, { method: "PUT", body });
      else await api("/admin/categories", { method: "POST", body });
      setEdit(null);
      void reload();
      toast("Tersimpan");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  if (!data) return <Loading error={error} />;
  const roots = data.filter((c) => !c.parent_id);
  const kids = (id: number) => data.filter((c) => c.parent_id === id);
  const row = (c: Cat, depth: number): React.ReactNode => (
    <li key={c.id}>
      <div className="flex items-center justify-between gap-2 rounded-md px-2 py-1.5 hover:bg-surface-2" style={{ paddingInlineStart: `${0.5 + depth * 1.25}rem` }}>
        <span>{c.name} {c.name_ar ? <span className="ar-tight text-muted">{c.name_ar}</span> : null} <span className="text-xs text-muted">({c.books} buku · {c.slug})</span></span>
        <span className="flex gap-3 text-sm">
          <button className="text-brand" onClick={() => setEdit({ ...c })}>Ubah</button>
          <button className="text-brand" onClick={() => setEdit({ name: "", parent_id: c.id })}>+ Sub</button>
          <button className="text-danger" onClick={async () => { if (!window.confirm(`Hapus kategori ${c.name}?`)) return; try { await api(`/admin/categories/${c.id}`, { method: "DELETE" }); void reload(); } catch (e) { toast(errorMessage(e), "error"); } }}>Hapus</button>
          <button className="text-muted" onClick={async () => { try { await api("/admin/jobs", { method: "POST", body: { kind: "reindex_editions", payload: { category_id: c.id } } }); toast("Reindex kategori dijadwalkan"); } catch (e) { toast(errorMessage(e), "error"); } }}>Reindex</button>
        </span>
      </div>
      {kids(c.id).length ? <ul>{kids(c.id).map((k) => row(k, depth + 1))}</ul> : null}
    </li>
  );
  return (
    <div className="space-y-4">
      <PageTitle title="Kategori & subkategori" actions={<Button variant="primary" onClick={() => setEdit({ name: "", parent_id: null })}>Kategori baru</Button>} />
      {edit ? (
        <Card className="space-y-3 p-5">
          <div className="grid gap-3 md:grid-cols-2">
            <Field label="Nama *" htmlFor="n"><input id="n" value={edit.name ?? ""} onChange={(e) => setEdit({ ...edit, name: e.target.value })} className={inputCls} /></Field>
            <Field label="Nama Arab" htmlFor="na"><input id="na" dir="rtl" value={edit.name_ar ?? ""} onChange={(e) => setEdit({ ...edit, name_ar: e.target.value || null })} className={inputCls} /></Field>
            <Field label="Induk" htmlFor="p">
              <select id="p" value={edit.parent_id ?? ""} onChange={(e) => setEdit({ ...edit, parent_id: e.target.value ? Number(e.target.value) : null })} className={inputCls}>
                <option value="">(Tingkat teratas)</option>
                {data.filter((c) => c.id !== edit.id).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
              </select>
            </Field>
            <Field label="Urutan tampil" htmlFor="o"><input id="o" type="number" value={edit.sort_order ?? 0} onChange={(e) => setEdit({ ...edit, sort_order: Number(e.target.value) })} className={inputCls} /></Field>
            {!edit.id ? <Field label="Slug (opsional)" htmlFor="s"><input id="s" value={edit.slug ?? ""} onChange={(e) => setEdit({ ...edit, slug: e.target.value })} className={inputCls} /></Field> : null}
            <Field label="Deskripsi" htmlFor="d"><input id="d" value={edit.description ?? ""} onChange={(e) => setEdit({ ...edit, description: e.target.value || null })} className={inputCls} /></Field>
          </div>
          <div className="flex gap-2"><Button variant="primary" onClick={save}>Simpan</Button><Button onClick={() => setEdit(null)}>Batal</Button></div>
        </Card>
      ) : null}
      <ul className="rounded-xl border border-border bg-surface p-2">{roots.map((c) => row(c, 0))}</ul>
    </div>
  );
}
