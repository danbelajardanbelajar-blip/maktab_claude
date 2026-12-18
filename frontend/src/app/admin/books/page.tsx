"use client";

import { Plus } from "lucide-react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { fmtDate, Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Badge, Button, ButtonLink, PageTitle, inputCls } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";
import { fmtNumber, isArabic } from "@/lib/search-url";

interface Row {
  id: number;
  slug: string;
  title: string;
  status: string;
  verification: string;
  access_level: number;
  editions: number;
  pages: number;
  authors: string | null;
  updated_at: string;
}

const STATUS_TONE: Record<string, "brand" | "accent" | "danger" | "neutral"> = { published: "brand", draft: "accent", archived: "neutral" };

export default function AdminBooks() {
  const [q, setQ] = useState("");
  const [status, setStatus] = useState("");
  const [page, setPage] = useState(1);
  const qs = new URLSearchParams({ page: String(page) });
  if (q) qs.set("q", q);
  if (status) qs.set("status", status);
  const { data, error } = useApi<{ total: number; items: Row[]; size: number }>(`/admin/books?${qs}`);
  const router = useRouter();
  const toast = useToast();
  const [title, setTitle] = useState("");
  return (
    <div>
      <PageTitle title="Buku & edisi" subtitle="Kelola metadata, edisi, halaman, dan status publikasi." actions={<ButtonLink href="/admin/imports" variant="primary"><Plus className="h-4 w-4" /> Import buku</ButtonLink>} />
      <div className="mb-4 flex flex-wrap gap-2">
        <input value={q} onChange={(e) => { setQ(e.target.value); setPage(1); }} dir="auto" placeholder="Cari judul atau ID…" aria-label="Cari buku" className={`${inputCls} max-w-xs`} />
        <select value={status} onChange={(e) => { setStatus(e.target.value); setPage(1); }} aria-label="Status" className={`${inputCls} w-auto`}>
          <option value="">Semua status</option>
          <option value="published">Terbit</option>
          <option value="draft">Draf</option>
          <option value="archived">Arsip</option>
        </select>
        <form
          className="ms-auto flex gap-2"
          onSubmit={async (e) => {
            e.preventDefault();
            try {
              const r = await api<{ id: number }>("/admin/books", { method: "POST", body: { title } });
              router.push(`/admin/books/${r.id}`);
            } catch (err) {
              toast(errorMessage(err), "error");
            }
          }}
        >
          <input value={title} onChange={(e) => setTitle(e.target.value)} dir="auto" required placeholder="Judul buku baru (kosong)" aria-label="Judul buku baru" className={`${inputCls} w-64`} />
          <Button type="submit">Buat</Button>
        </form>
      </div>
      {!data ? <Loading error={error} /> : (
        <>
          <Table head={["ID", "Judul", "Pengarang", "Status", "Edisi", "Halaman", "Diperbarui"]}>
            {data.items.map((b) => (
              <tr key={b.id} className="hover:bg-surface-2">
                <td className="px-3 py-2 text-muted tabular-nums">{b.id}</td>
                <td className="px-3 py-2"><Link href={`/admin/books/${b.id}`} dir="auto" className={`font-medium text-brand hover:underline ${isArabic(b.title) ? "ar-tight text-base" : ""}`}>{b.title}</Link></td>
                <td className="px-3 py-2" dir="auto">{b.authors ?? "–"}</td>
                <td className="px-3 py-2"><Badge tone={STATUS_TONE[b.status]}>{b.status}</Badge> {b.access_level > 0 ? <Badge>akses {b.access_level}</Badge> : null}</td>
                <td className="px-3 py-2 tabular-nums">{b.editions}</td>
                <td className="px-3 py-2 tabular-nums">{fmtNumber(b.pages)}</td>
                <td className="whitespace-nowrap px-3 py-2 text-muted">{fmtDate(b.updated_at)}</td>
              </tr>
            ))}
          </Table>
          <div className="mt-3 flex items-center justify-between text-sm text-muted">
            <span>{fmtNumber(data.total)} buku</span>
            <span className="flex gap-2">
              <Button size="sm" disabled={page <= 1} onClick={() => setPage(page - 1)}>‹</Button>
              <span className="px-2 py-1">{page} / {Math.max(1, Math.ceil(data.total / data.size))}</span>
              <Button size="sm" disabled={page * data.size >= data.total} onClick={() => setPage(page + 1)}>›</Button>
            </span>
          </div>
        </>
      )}
    </div>
  );
}
