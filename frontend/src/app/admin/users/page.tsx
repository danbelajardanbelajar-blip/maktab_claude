"use client";

import { useState } from "react";
import { fmtDate, Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Badge, Button, Card, Field, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface U {
  id: number;
  email: string;
  display_name: string;
  role_id: number;
  role: string;
  status: string;
  google: boolean;
  created_at: string;
  last_login_at: string | null;
}

export default function UsersAdmin() {
  const [q, setQ] = useState("");
  const { data, error, reload } = useApi<U[]>(`/admin/users${q ? `?q=${encodeURIComponent(q)}` : ""}`);
  const roles = useApi<{ roles: { id: number; name: string }[] }>("/admin/roles");
  const [neu, setNeu] = useState<{ email: string; password: string; display_name: string; role_id: number } | null>(null);
  const toast = useToast();
  async function update(id: number, body: Record<string, unknown>) {
    try {
      await api(`/admin/users/${id}`, { method: "PUT", body });
      void reload();
      toast("Diperbarui");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  return (
    <div className="space-y-4">
      <PageTitle title="Pengguna" actions={<Button variant="primary" onClick={() => setNeu({ email: "", password: "", display_name: "", role_id: 2 })}>Pengguna baru</Button>} />
      <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Cari email atau nama…" aria-label="Cari pengguna" className={`${inputCls} max-w-xs`} />
      {neu ? (
        <Card className="space-y-3 p-5">
          <div className="grid gap-3 md:grid-cols-4">
            <Field label="Email" htmlFor="e"><input id="e" type="email" value={neu.email} onChange={(x) => setNeu({ ...neu, email: x.target.value })} className={inputCls} /></Field>
            <Field label="Nama" htmlFor="n"><input id="n" value={neu.display_name} onChange={(x) => setNeu({ ...neu, display_name: x.target.value })} className={inputCls} /></Field>
            <Field label="Kata sandi awal" htmlFor="p" hint="Min. 10 karakter"><input id="p" type="password" autoComplete="new-password" value={neu.password} onChange={(x) => setNeu({ ...neu, password: x.target.value })} className={inputCls} /></Field>
            <Field label="Peran" htmlFor="r">
              <select id="r" value={neu.role_id} onChange={(x) => setNeu({ ...neu, role_id: Number(x.target.value) })} className={inputCls}>
                {roles.data?.roles.map((r) => <option key={r.id} value={r.id}>{r.name}</option>)}
              </select>
            </Field>
          </div>
          <div className="flex gap-2">
            <Button variant="primary" onClick={async () => { try { await api("/admin/users", { method: "POST", body: neu }); setNeu(null); void reload(); } catch (e) { toast(errorMessage(e), "error"); } }}>Buat</Button>
            <Button onClick={() => setNeu(null)}>Batal</Button>
          </div>
        </Card>
      ) : null}
      {!data ? <Loading error={error} /> : (
        <Table head={["Nama", "Email", "Peran", "Status", "Login terakhir", "Terdaftar"]}>
          {data.map((u) => (
            <tr key={u.id}>
              <td className="px-3 py-2">{u.display_name} {u.google ? <Badge>Google</Badge> : null}</td>
              <td className="px-3 py-2">{u.email}</td>
              <td className="px-3 py-2">
                <select value={u.role_id} onChange={(e) => update(u.id, { role_id: Number(e.target.value) })} aria-label={`Peran ${u.email}`} className="h-8 rounded-md border border-border bg-surface px-2 text-sm">
                  {roles.data?.roles.map((r) => <option key={r.id} value={r.id}>{r.name}</option>)}
                </select>
              </td>
              <td className="px-3 py-2">
                <button onClick={() => update(u.id, { status: u.status === "active" ? "disabled" : "active" })}>
                  <Badge tone={u.status === "active" ? "brand" : "danger"}>{u.status === "active" ? "Aktif" : "Nonaktif"}</Badge>
                </button>
              </td>
              <td className="whitespace-nowrap px-3 py-2 text-muted">{fmtDate(u.last_login_at)}</td>
              <td className="whitespace-nowrap px-3 py-2 text-muted">{fmtDate(u.created_at)}</td>
            </tr>
          ))}
        </Table>
      )}
    </div>
  );
}
