"use client";

import { useParams } from "next/navigation";
import { useState } from "react";
import { Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Button, Card, Field, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface Row {
  id: number;
  name: string;
  slug?: string;
  city?: string | null;
  country?: string | null;
  description?: string | null;
  is_public?: boolean;
  sort_order?: number;
  editions?: number;
  books?: number;
  book_ids?: number[];
}

const TITLES: Record<string, string> = { publishers: "Penerbit", tags: "Tag", collections: "Koleksi kurasi publik" };

export default function RefAdmin() {
  const { kind } = useParams<{ kind: string }>();
  const { data, error, reload } = useApi<Row[]>(`/admin/ref/${kind}`);
  const [edit, setEdit] = useState<Partial<Row> & { book_ids_text?: string } | null>(null);
  const toast = useToast();
  async function save() {
    if (!edit) return;
    const body = {
      ...edit,
      book_ids: kind === "collections" ? (edit.book_ids_text ?? (edit.book_ids ?? []).join(",")).split(",").map((s) => Number(s.trim())).filter(Boolean) : undefined,
    };
    try {
      if (edit.id) await api(`/admin/ref/${kind}/${edit.id}`, { method: "PUT", body });
      else await api(`/admin/ref/${kind}`, { method: "POST", body });
      setEdit(null);
      void reload();
      toast("Tersimpan");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  return (
    <div className="space-y-4">
      <PageTitle title={TITLES[kind] ?? kind} actions={<Button variant="primary" onClick={() => setEdit({ name: "" })}>Tambah</Button>} />
      {edit ? (
        <Card className="space-y-3 p-5">
          <div className="grid gap-3 md:grid-cols-2">
            <Field label="Nama *" htmlFor="n"><input id="n" dir="auto" value={edit.name ?? ""} onChange={(e) => setEdit({ ...edit, name: e.target.value })} className={inputCls} /></Field>
            {kind === "publishers" ? (
              <>
                <Field label="Kota" htmlFor="c"><input id="c" dir="auto" value={edit.city ?? ""} onChange={(e) => setEdit({ ...edit, city: e.target.value || null })} className={inputCls} /></Field>
                <Field label="Negara" htmlFor="co"><input id="co" value={edit.country ?? ""} onChange={(e) => setEdit({ ...edit, country: e.target.value || null })} className={inputCls} /></Field>
              </>
            ) : null}
            {kind === "collections" ? (
              <>
                <Field label="Deskripsi" htmlFor="d"><input id="d" value={edit.description ?? ""} onChange={(e) => setEdit({ ...edit, description: e.target.value || null })} className={inputCls} /></Field>
                <Field label="ID buku (pisah koma, berurutan)" htmlFor="b"><input id="b" value={edit.book_ids_text ?? (edit.book_ids ?? []).join(",")} onChange={(e) => setEdit({ ...edit, book_ids_text: e.target.value })} className={inputCls} /></Field>
                <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={edit.is_public ?? true} onChange={(e) => setEdit({ ...edit, is_public: e.target.checked })} /> Tampil publik</label>
              </>
            ) : null}
          </div>
          <div className="flex gap-2"><Button variant="primary" onClick={save}>Simpan</Button><Button onClick={() => setEdit(null)}>Batal</Button></div>
        </Card>
      ) : null}
      {!data ? <Loading error={error} /> : (
        <Table head={["ID", "Nama", kind === "publishers" ? "Kota" : kind === "collections" ? "Buku" : "Dipakai", ""]}>
          {data.map((r) => (
            <tr key={r.id} className="hover:bg-surface-2">
              <td className="px-3 py-2 tabular-nums">{r.id}</td>
              <td className="px-3 py-2" dir="auto">{r.name}</td>
              <td className="px-3 py-2">{kind === "publishers" ? `${r.city ?? "–"} (${r.editions ?? 0} edisi)` : kind === "collections" ? (r.book_ids?.length ?? 0) : r.books ?? 0}</td>
              <td className="whitespace-nowrap px-3 py-2">
                <button className="text-brand" onClick={() => setEdit({ ...r })}>Ubah</button>
                <button className="ms-3 text-danger" onClick={async () => { if (!window.confirm(`Hapus ${r.name}?`)) return; try { await api(`/admin/ref/${kind}/${r.id}`, { method: "DELETE" }); void reload(); } catch (e) { toast(errorMessage(e), "error"); } }}>Hapus</button>
              </td>
            </tr>
          ))}
        </Table>
      )}
    </div>
  );
}
