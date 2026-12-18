"use client";

import { useEffect, useState } from "react";
import { fmtDate, Loading, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Button, Card, Field, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

type Settings = { key: string; value: Record<string, unknown>; updated_at: string }[];

export default function SettingsAdmin() {
  const { data, error, reload } = useApi<Settings>("/admin/settings");
  const [site, setSite] = useState<Record<string, unknown>>({});
  const [search, setSearch] = useState<Record<string, unknown>>({});
  const [reg, setReg] = useState<Record<string, unknown>>({});
  const toast = useToast();
  useEffect(() => {
    if (!data) return;
    const get = (k: string) => data.find((s) => s.key === k)?.value ?? {};
    setSite(get("site"));
    setSearch(get("search"));
    setReg(get("registration"));
  }, [data]);
  if (!data) return <Loading error={error} />;
  async function put(key: string, value: Record<string, unknown>) {
    try {
      await api(`/admin/settings/${key}`, { method: "PUT", body: value });
      toast("Pengaturan disimpan");
      void reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }
  const s = (o: Record<string, unknown>, k: string) => (o[k] as string | null) ?? "";
  return (
    <div className="max-w-3xl space-y-6">
      <PageTitle title="Pengaturan aplikasi" subtitle={`Terakhir diubah: ${fmtDate(data.map((d) => d.updated_at).sort().at(-1))}`} />
      <Card className="space-y-3 p-5">
        <h2 className="font-semibold">Identitas situs</h2>
        <Field label="Nama aplikasi" htmlFor="sn"><input id="sn" value={s(site, "name")} onChange={(e) => setSite({ ...site, name: e.target.value })} className={inputCls} /></Field>
        <Field label="Tagline" htmlFor="tg"><input id="tg" value={s(site, "tagline")} onChange={(e) => setSite({ ...site, tagline: e.target.value })} className={inputCls} /></Field>
        <Field label="URL logo" htmlFor="lg" hint="https://… atau /path; kosongkan untuk logo bawaan"><input id="lg" value={s(site, "logo_url")} onChange={(e) => setSite({ ...site, logo_url: e.target.value || null })} className={inputCls} /></Field>
        <Field label="Domain" htmlFor="dm"><input id="dm" value={s(site, "domain")} onChange={(e) => setSite({ ...site, domain: e.target.value || null })} className={inputCls} /></Field>
        <Field label="Teks kaki halaman" htmlFor="ft"><input id="ft" value={s(site, "footer")} onChange={(e) => setSite({ ...site, footer: e.target.value || null })} className={inputCls} /></Field>
        <Button variant="primary" onClick={() => put("site", site)}>Simpan identitas</Button>
      </Card>
      <Card className="space-y-3 p-5">
        <h2 className="font-semibold">Pencarian</h2>
        <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={search.log_searches !== false} onChange={(e) => setSearch({ ...search, log_searches: e.target.checked })} /> Catat pencarian untuk analitik</label>
        <Field label="Jumlah hasil per halaman" htmlFor="ps"><input id="ps" type="number" min={5} max={100} value={Number(search.page_size ?? 20)} onChange={(e) => setSearch({ ...search, page_size: Number(e.target.value) })} className={inputCls} /></Field>
        <Button variant="primary" onClick={() => put("search", search)}>Simpan pencarian</Button>
      </Card>
      <Card className="space-y-3 p-5">
        <h2 className="font-semibold">Pendaftaran</h2>
        <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={reg.open !== false} onChange={(e) => setReg({ ...reg, open: e.target.checked })} /> Izinkan pendaftaran akun baru</label>
        <Button variant="primary" onClick={() => put("registration", reg)}>Simpan pendaftaran</Button>
      </Card>
    </div>
  );
}
