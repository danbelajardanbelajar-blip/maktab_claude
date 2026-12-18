"use client";

import { Bookmark, Clock, FolderHeart, Highlighter, KeyRound, Search, StickyNote, Trash2 } from "lucide-react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "@/lib/api";
import { fmtDate } from "./admin/shell";
import { isArabic, volPrefix } from "@/lib/search-url";
import { passkeysSupported, registerPasskey } from "@/lib/webauthn";
import { useToast, useUser } from "./providers";
import { Button, Empty, PageTitle, Skeleton, inputCls } from "./ui";

interface Ref {
  page_id: number;
  seq: number;
  label: string | null;
  volume: number;
  book_slug: string;
  book_title: string;
  edition_label: string;
}

const TABS = [
  { id: "bookmarks", label: "Bookmark", icon: Bookmark },
  { id: "notes", label: "Catatan", icon: StickyNote },
  { id: "highlights", label: "Highlight", icon: Highlighter },
  { id: "history", label: "Riwayat", icon: Clock },
  { id: "saved", label: "Pencarian tersimpan", icon: Search },
  { id: "collections", label: "Koleksi pribadi", icon: FolderHeart },
  { id: "security", label: "Keamanan", icon: KeyRound },
] as const;

function RefLink({ r }: { r: Ref }) {
  return (
    <Link href={`/read/${r.page_id}`} className="text-sm">
      <span dir="auto" className={`font-medium text-brand hover:underline ${isArabic(r.book_title) ? "ar-tight text-base" : ""}`}>{r.book_title}</span>
      <span className="text-muted"> · {r.edition_label} · {volPrefix(r.volume)}{r.label ? `hlm. ${r.label}` : `#${r.seq}`}</span>
    </Link>
  );
}

export function MyDashboard() {
  const { me, loading } = useUser();
  const router = useRouter();
  const params = useSearchParams();
  const tab = (params.get("tab") ?? "bookmarks") as (typeof TABS)[number]["id"];
  useEffect(() => {
    if (!loading && !me) router.replace("/login?next=/me");
  }, [loading, me, router]);
  if (!me) return <div className="mx-auto max-w-5xl px-4 py-10"><Skeleton className="h-60" /></div>;
  return (
    <div className="mx-auto max-w-5xl px-4 py-8 md:px-6">
      <PageTitle title={`Ruang ${me.display_name}`} subtitle="Bookmark, catatan, highlight, riwayat, dan koleksi pribadi Anda." />
      <div role="tablist" className="no-scrollbar mb-6 flex gap-1 overflow-x-auto border-b border-border">
        {TABS.map((t) => (
          <Link
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            href={`/me?tab=${t.id}`}
            className={`flex shrink-0 items-center gap-2 border-b-2 px-3 py-2 text-sm ${tab === t.id ? "border-brand text-text" : "border-transparent text-muted hover:text-text"}`}
          >
            <t.icon className="h-4 w-4" /> {t.label}
          </Link>
        ))}
      </div>
      {tab === "bookmarks" ? <Bookmarks /> : null}
      {tab === "notes" ? <Notes /> : null}
      {tab === "highlights" ? <Highlights /> : null}
      {tab === "history" ? <History /> : null}
      {tab === "saved" ? <Saved /> : null}
      {tab === "collections" ? <Collections /> : null}
      {tab === "security" ? <Security /> : null}
    </div>
  );
}

function useList<T>(path: string) {
  const [data, setData] = useState<T | null>(null);
  const toast = useToast();
  const reload = useCallback(() => {
    api<T>(path).then(setData).catch((e) => toast(errorMessage(e), "error"));
  }, [path, toast]);
  useEffect(reload, [reload]);
  return { data, reload };
}

async function del(path: string, reload: () => void, toast: (t: string, tone?: "info" | "error") => void) {
  if (!window.confirm("Hapus item ini?")) return;
  try {
    await api(path, { method: "DELETE" });
    reload();
  } catch (e) {
    toast(errorMessage(e), "error");
  }
}

function Bookmarks() {
  const { data, reload } = useList<{ id: number; label: string | null; created_at: string; ref: Ref }[]>("/me/bookmarks");
  const toast = useToast();
  if (!data) return <Skeleton className="h-40" />;
  if (!data.length) return <Empty title="Belum ada bookmark">Tekan ikon bookmark saat membaca atau di hasil pencarian.</Empty>;
  return (
    <ul className="divide-y divide-border rounded-xl border border-border bg-surface">
      {data.map((b) => (
        <li key={b.id} className="flex items-center justify-between gap-3 px-4 py-3">
          <RefLink r={b.ref} />
          <button onClick={() => del(`/me/bookmarks/${b.id}`, reload, toast)} className="rounded p-1.5 text-muted hover:text-danger" aria-label="Hapus bookmark"><Trash2 className="h-4 w-4" /></button>
        </li>
      ))}
    </ul>
  );
}

function Notes() {
  const { data, reload } = useList<{ id: number; quote: string | null; body: string; updated_at: string; ref: Ref }[]>("/me/notes");
  const toast = useToast();
  const [edit, setEdit] = useState<{ id: number; body: string } | null>(null);
  if (!data) return <Skeleton className="h-40" />;
  if (!data.length) return <Empty title="Belum ada catatan">Pilih teks di pembaca lalu tekan “Catatan”.</Empty>;
  return (
    <ul className="space-y-3">
      {data.map((n) => (
        <li key={n.id} className="rounded-xl border border-border bg-surface p-4">
          <RefLink r={n.ref} />
          {n.quote ? <blockquote dir="auto" className="ar-tight mt-2 border-s-2 border-accent ps-3 text-muted">{n.quote}</blockquote> : null}
          {edit?.id === n.id ? (
            <div className="mt-2 space-y-2">
              <textarea dir="auto" value={edit.body} onChange={(e) => setEdit({ id: n.id, body: e.target.value })} rows={4} className={`${inputCls} h-auto py-2`} />
              <div className="flex gap-2">
                <Button size="sm" variant="primary" onClick={async () => { try { await api(`/me/notes/${n.id}`, { method: "PUT", body: { body: edit.body } }); setEdit(null); reload(); } catch (e) { toast(errorMessage(e), "error"); } }}>Simpan</Button>
                <Button size="sm" onClick={() => setEdit(null)}>Batal</Button>
              </div>
            </div>
          ) : (
            <p dir="auto" className="mt-2 whitespace-pre-wrap">{n.body}</p>
          )}
          <div className="mt-2 flex gap-3 text-xs text-muted">
            <span>{new Date(n.updated_at).toLocaleString("id-ID")}</span>
            <button onClick={() => setEdit({ id: n.id, body: n.body })} className="hover:text-text">Ubah</button>
            <button onClick={() => del(`/me/notes/${n.id}`, reload, toast)} className="hover:text-danger">Hapus</button>
          </div>
        </li>
      ))}
    </ul>
  );
}

function Highlights() {
  const { data, reload } = useList<{ id: number; quote: string; color: string; ref: Ref }[]>("/me/highlights");
  const toast = useToast();
  if (!data) return <Skeleton className="h-40" />;
  if (!data.length) return <Empty title="Belum ada highlight">Pilih teks di pembaca lalu pilih warna.</Empty>;
  return (
    <ul className="space-y-3">
      {data.map((h) => (
        <li key={h.id} className="rounded-xl border border-border bg-surface p-4">
          <p dir="auto" className={`ar-tight user-hl-${h.color} inline rounded px-1`}>{h.quote}</p>
          <div className="mt-2 flex items-center justify-between gap-3">
            <RefLink r={h.ref} />
            <button onClick={() => del(`/me/highlights/${h.id}`, reload, toast)} className="rounded p-1.5 text-muted hover:text-danger" aria-label="Hapus highlight"><Trash2 className="h-4 w-4" /></button>
          </div>
        </li>
      ))}
    </ul>
  );
}

function History() {
  const { data, reload } = useList<{ reading: { at: string; ref: Ref }[]; searches: { id: number; query: string; results: number; at: string }[] }>("/me/history");
  const toast = useToast();
  if (!data) return <Skeleton className="h-40" />;
  return (
    <div className="grid gap-6 md:grid-cols-2">
      <section>
        <h2 className="mb-2 text-sm font-semibold text-muted">Riwayat membaca</h2>
        {data.reading.length ? (
          <ul className="space-y-2">{data.reading.map((r, i) => <li key={i} className="rounded-lg border border-border bg-surface px-3 py-2"><RefLink r={r.ref} /></li>)}</ul>
        ) : <Empty title="Belum ada riwayat membaca" />}
      </section>
      <section>
        <div className="mb-2 flex items-center justify-between">
          <h2 className="text-sm font-semibold text-muted">Riwayat pencarian</h2>
          {data.searches.length ? (
            <button className="text-xs text-muted hover:text-danger" onClick={async () => { if (!window.confirm("Hapus seluruh riwayat pencarian Anda?")) return; try { await api("/me/history/searches", { method: "DELETE" }); reload(); } catch (e) { toast(errorMessage(e), "error"); } }}>Hapus riwayat</button>
          ) : null}
        </div>
        {data.searches.length ? (
          <ul className="space-y-1">
            {data.searches.map((s) => (
              <li key={s.id} className="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 hover:bg-surface-2">
                <Link href={`/search?q=${encodeURIComponent(s.query)}`} dir="auto" className={`truncate text-brand ${isArabic(s.query) ? "ar-tight" : ""}`}>{s.query}</Link>
                <span className="shrink-0 text-xs text-muted">{s.results} hasil</span>
              </li>
            ))}
          </ul>
        ) : <Empty title="Belum ada riwayat pencarian" />}
      </section>
    </div>
  );
}

function Saved() {
  const { data, reload } = useList<{ id: number; name: string; query: string; params: Record<string, string> }[]>("/me/saved-searches");
  const toast = useToast();
  if (!data) return <Skeleton className="h-40" />;
  if (!data.length) return <Empty title="Belum ada pencarian tersimpan">Tekan “Simpan” di halaman hasil pencarian.</Empty>;
  return (
    <ul className="divide-y divide-border rounded-xl border border-border bg-surface">
      {data.map((s) => (
        <li key={s.id} className="flex items-center justify-between gap-3 px-4 py-3">
          <Link href={`/search?${new URLSearchParams({ ...s.params, q: s.query })}`} className="min-w-0">
            <span className="block font-medium text-brand">{s.name}</span>
            <code dir="auto" className="block truncate text-xs text-muted">{s.query}</code>
          </Link>
          <button onClick={() => del(`/me/saved-searches/${s.id}`, reload, toast)} className="rounded p-1.5 text-muted hover:text-danger" aria-label="Hapus"><Trash2 className="h-4 w-4" /></button>
        </li>
      ))}
    </ul>
  );
}

function Collections() {
  const { data, reload } = useList<{ id: number; name: string; description: string | null; books: number; is_public: boolean }[]>("/me/collections");
  const toast = useToast();
  const [name, setName] = useState("");
  return (
    <div className="space-y-4">
      <form
        className="flex gap-2"
        onSubmit={async (e) => {
          e.preventDefault();
          try {
            await api("/me/collections", { method: "POST", body: { name } });
            setName("");
            reload();
          } catch (err) {
            toast(errorMessage(err), "error");
          }
        }}
      >
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Nama koleksi baru" aria-label="Nama koleksi baru" className={`${inputCls} max-w-sm`} required />
        <Button type="submit" variant="primary">Buat</Button>
      </form>
      {!data ? <Skeleton className="h-32" /> : data.length ? (
        <ul className="divide-y divide-border rounded-xl border border-border bg-surface">
          {data.map((c) => (
            <li key={c.id} className="flex items-center justify-between gap-3 px-4 py-3">
              <Link href={`/collections/${c.id}`} className="font-medium text-brand">{c.name}</Link>
              <span className="flex items-center gap-3 text-sm text-muted">
                {c.books} buku
                <button onClick={() => del(`/me/collections/${c.id}`, reload, toast)} className="rounded p-1.5 hover:text-danger" aria-label="Hapus koleksi"><Trash2 className="h-4 w-4" /></button>
              </span>
            </li>
          ))}
        </ul>
      ) : <Empty title="Belum ada koleksi pribadi">Buat koleksi di atas, atau pakai tombol “Simpan ke koleksi” di halaman kitab.</Empty>}
    </div>
  );
}

function Security() {
  const { data, reload } = useList<{ enabled: boolean; items: { id: number; name: string; created_at: string; last_used_at: string | null }[] }>("/me/passkeys");
  const toast = useToast();
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  if (!data) return <Skeleton className="h-32" />;
  return (
    <section className="space-y-4" aria-labelledby="passkey-title">
      <div>
        <h2 id="passkey-title" className="font-semibold">Passkey</h2>
        <p className="text-sm text-muted">Masuk tanpa kata sandi memakai sidik jari, wajah, PIN perangkat, atau kunci keamanan.</p>
      </div>
      {!data.enabled ? (
        <p className="rounded-lg border border-border bg-surface-2 px-4 py-3 text-sm text-muted">Passkey belum aktif di server ini (alamat situs harus berupa nama host, bukan alamat IP).</p>
      ) : (
        <form
          className="flex flex-wrap gap-2"
          onSubmit={async (e) => {
            e.preventDefault();
            setBusy(true);
            try {
              await registerPasskey(name.trim() || "Passkey");
              setName("");
              toast("Passkey ditambahkan");
              reload();
            } catch (err) {
              toast(err instanceof DOMException && err.name === "NotAllowedError" ? "Pendaftaran passkey dibatalkan" : errorMessage(err), "error");
            } finally {
              setBusy(false);
            }
          }}
        >
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Nama perangkat, mis. Laptop kantor" aria-label="Nama passkey" className={`${inputCls} w-full min-w-0 sm:max-w-sm`} />
          <Button type="submit" variant="primary" loading={busy} disabled={!passkeysSupported()}>Tambah passkey</Button>
        </form>
      )}
      {data.items.length ? (
        <ul className="divide-y divide-border rounded-xl border border-border bg-surface">
          {data.items.map((p) => (
            <li key={p.id} className="flex items-center justify-between gap-3 px-4 py-3">
              <span className="min-w-0">
                <span className="block truncate font-medium">{p.name}</span>
                <span className="block text-xs text-muted">Dibuat {fmtDate(p.created_at)} · {p.last_used_at ? `terakhir dipakai ${fmtDate(p.last_used_at)}` : "belum pernah dipakai"}</span>
              </span>
              <button onClick={() => del(`/me/passkeys/${p.id}`, reload, toast)} className="rounded p-1.5 text-muted hover:text-danger" aria-label={`Hapus passkey ${p.name}`}><Trash2 className="h-4 w-4" /></button>
            </li>
          ))}
        </ul>
      ) : data.enabled ? (
        <Empty title="Belum ada passkey">Tambahkan passkey untuk masuk lebih cepat dan aman.</Empty>
      ) : null}
    </section>
  );
}
