"use client";

import { useState } from "react";
import { Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Button, Card, Field, PageTitle, inputCls, textareaCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface Person {
  id: number;
  slug: string;
  name: string;
  full_name: string | null;
  name_ar: string | null;
  transliteration: string | null;
  birth_h: number | null;
  death_h: number | null;
  birth_ce: number | null;
  death_ce: number | null;
  madhhab_id: number | null;
  bio: string | null;
  books: number;
  roles: string[];
}

const EMPTY: Partial<Person> = { name: "" };

export default function PersonsAdmin() {
  const [q, setQ] = useState("");
  const [role, setRole] = useState("");
  const qs = new URLSearchParams({ size: "200" });
  if (q) qs.set("q", q);
  if (role) qs.set("status", role);
  const { data, error, reload } = useApi<Person[]>(`/admin/persons?${qs}`);
  const mads = useApi<{ id: number; name: string }[]>("/admin/ref/madhhabs");
  const [edit, setEdit] = useState<Partial<Person> | null>(null);
  const toast = useToast();

  async function save() {
    if (!edit) return;
    try {
      if (edit.id) await api(`/admin/persons/${edit.id}`, { method: "PUT", body: edit });
      else await api("/admin/persons", { method: "POST", body: edit });
      setEdit(null);
      void reload();
      toast("Tersimpan");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  const num = (v: string) => (v ? Number(v) : null);

  return (
    <div className="space-y-4">
      <PageTitle title="Pengarang, muhaqqiq, penerjemah" subtitle="Satu data tokoh dipakai untuk semua peran." actions={<Button variant="primary" onClick={() => setEdit({ ...EMPTY })}>Tokoh baru</Button>} />
      <div className="flex flex-wrap gap-2">
        <input value={q} onChange={(e) => setQ(e.target.value)} dir="auto" placeholder="Cari nama…" aria-label="Cari tokoh" className={`${inputCls} max-w-xs`} />
        <select value={role} onChange={(e) => setRole(e.target.value)} aria-label="Peran" className={`${inputCls} w-auto`}>
          <option value="">Semua peran</option>
          <option value="author">Pengarang</option>
          <option value="muhaqqiq">Muhaqqiq</option>
          <option value="translator">Penerjemah</option>
          <option value="editor">Editor</option>
        </select>
      </div>
      {edit ? (
        <Card className="space-y-3 p-5">
          <h2 className="font-semibold">{edit.id ? `Ubah ${edit.name}` : "Tokoh baru"}</h2>
          <div className="grid gap-3 md:grid-cols-3">
            <Field label="Nama populer *" htmlFor="n"><input id="n" dir="auto" value={edit.name ?? ""} onChange={(e) => setEdit({ ...edit, name: e.target.value })} className={inputCls} /></Field>
            <Field label="Nama lengkap" htmlFor="fn"><input id="fn" dir="auto" value={edit.full_name ?? ""} onChange={(e) => setEdit({ ...edit, full_name: e.target.value || null })} className={inputCls} /></Field>
            <Field label="Nama Arab" htmlFor="na"><input id="na" dir="rtl" value={edit.name_ar ?? ""} onChange={(e) => setEdit({ ...edit, name_ar: e.target.value || null })} className={inputCls} /></Field>
            <Field label="Transliterasi" htmlFor="tl"><input id="tl" value={edit.transliteration ?? ""} onChange={(e) => setEdit({ ...edit, transliteration: e.target.value || null })} className={inputCls} /></Field>
            <Field label="Lahir (H / M)" htmlFor="bh"><div className="flex gap-2"><input id="bh" inputMode="numeric" value={edit.birth_h ?? ""} onChange={(e) => setEdit({ ...edit, birth_h: num(e.target.value) })} className={inputCls} /><input aria-label="Lahir M" inputMode="numeric" value={edit.birth_ce ?? ""} onChange={(e) => setEdit({ ...edit, birth_ce: num(e.target.value) })} className={inputCls} /></div></Field>
            <Field label="Wafat (H / M)" htmlFor="dh"><div className="flex gap-2"><input id="dh" inputMode="numeric" value={edit.death_h ?? ""} onChange={(e) => setEdit({ ...edit, death_h: num(e.target.value) })} className={inputCls} /><input aria-label="Wafat M" inputMode="numeric" value={edit.death_ce ?? ""} onChange={(e) => setEdit({ ...edit, death_ce: num(e.target.value) })} className={inputCls} /></div></Field>
            <Field label="Mazhab" htmlFor="md">
              <select id="md" value={edit.madhhab_id ?? ""} onChange={(e) => setEdit({ ...edit, madhhab_id: num(e.target.value) })} className={inputCls}>
                <option value="">—</option>
                {mads.data?.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
              </select>
            </Field>
          </div>
          <Field label="Biografi" htmlFor="bio"><textarea id="bio" dir="auto" rows={3} value={edit.bio ?? ""} onChange={(e) => setEdit({ ...edit, bio: e.target.value || null })} className={textareaCls} /></Field>
          <div className="flex gap-2"><Button variant="primary" onClick={save}>Simpan</Button><Button onClick={() => setEdit(null)}>Batal</Button></div>
        </Card>
      ) : null}
      {!data ? <Loading error={error} /> : (
        <Table head={["Nama", "Nama Arab", "Wafat", "Buku", "Peran", ""]}>
          {data.map((p) => (
            <tr key={p.id} className="hover:bg-surface-2">
              <td className="px-3 py-2 font-medium" dir="auto">{p.name}</td>
              <td className="ar-tight px-3 py-2" dir="rtl">{p.name_ar ?? "–"}</td>
              <td className="px-3 py-2">{p.death_h ? `${p.death_h} H` : "–"}</td>
              <td className="px-3 py-2 tabular-nums">{p.books}</td>
              <td className="px-3 py-2 text-xs">{[p.books ? "pengarang" : null, ...p.roles].filter(Boolean).join(", ")}</td>
              <td className="whitespace-nowrap px-3 py-2">
                <button onClick={() => setEdit(p)} className="text-brand">Ubah</button>
                <button onClick={async () => { if (!window.confirm(`Hapus ${p.name}?`)) return; try { await api(`/admin/persons/${p.id}`, { method: "DELETE" }); void reload(); } catch (e) { toast(errorMessage(e), "error"); } }} className="ms-3 text-danger">Hapus</button>
              </td>
            </tr>
          ))}
        </Table>
      )}
    </div>
  );
}
