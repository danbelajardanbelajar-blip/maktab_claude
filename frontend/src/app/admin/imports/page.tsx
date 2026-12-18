"use client";

import { FileUp, Loader2, UploadCloud } from "lucide-react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useRef, useState } from "react";
import { fmtBytes, fmtDate, Loading, Table, useApi } from "@/components/admin/shell";
import { useToast } from "@/components/providers";
import { Badge, PageTitle } from "@/components/ui";
import { api, errorMessage } from "@/lib/api";

interface Row {
  id: number;
  status: string;
  format: string;
  filename: string;
  size: number;
  book_id: number | null;
  edition_id: number | null;
  stats: Record<string, number>;
  error: string | null;
  created_at: string;
  user: string | null;
  title: string | null;
}

const TONE: Record<string, "brand" | "accent" | "danger" | "neutral"> = { imported: "brand", previewed: "accent", queued: "accent", importing: "accent", failed: "danger", rolled_back: "neutral", uploaded: "neutral" };
const STATUS: Record<string, string> = { uploaded: "Diunggah", previewed: "Menunggu konfirmasi", queued: "Mengantre", importing: "Mengimpor", imported: "Berhasil", failed: "Gagal", rolled_back: "Di-rollback" };
const ACCEPT = ".txt,.md,.markdown,.html,.htm,.xhtml,.xml,.json,.jsonl,.ndjson,.csv,.tsv,.docx,.epub,.pdf,.sqlite,.db";

export default function ImportsPage() {
  const { data, error, reload } = useApi<Row[]>("/admin/imports");
  const [drag, setDrag] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const toast = useToast();
  const router = useRouter();

  async function upload(files: FileList | File[]) {
    const list = Array.from(files);
    if (!list.length) return;
    setBusy(true);
    try {
      const created: { id: number }[] = [];
      for (const [i, f] of list.entries()) {
        setProgress(`Mengunggah ${i + 1}/${list.length}: ${f.name}`);
        const form = new FormData();
        form.append("file", f);
        const r = await api<{ imports: { id: number }[] }>("/admin/imports", { method: "POST", form });
        created.push(...r.imports);
      }
      toast(`${created.length} berkas diunggah`);
      if (created.length === 1) router.push(`/admin/imports/${created[0].id}`);
      else void reload();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  return (
    <div className="space-y-6">
      <PageTitle title="Import & ekspor" subtitle="Format: TXT, Markdown, HTML, XML/TEI, JSON, JSONL, CSV, DOCX, EPUB, PDF berbasis teks, SQLite. Ekspor tersedia per edisi di halaman buku." />
      <div
        onDragOver={(e) => { e.preventDefault(); setDrag(true); }}
        onDragLeave={() => setDrag(false)}
        onDrop={(e) => { e.preventDefault(); setDrag(false); void upload(e.dataTransfer.files); }}
        className={`flex flex-col items-center justify-center rounded-2xl border-2 border-dashed px-6 py-12 text-center transition-colors ${drag ? "border-brand bg-brand-soft" : "border-border-strong bg-surface"}`}
      >
        {busy ? <Loader2 className="h-10 w-10 animate-spin text-brand" /> : <UploadCloud className="h-10 w-10 text-subtle" />}
        <p className="mt-3 font-medium">{progress ?? "Seret & lepas berkas di sini (boleh beberapa sekaligus)"}</p>
        <p className="mt-1 text-sm text-muted">Berkas diperiksa (format, encoding, struktur, duplikasi) sebelum diimpor. Tidak ada yang diterbitkan tanpa konfirmasi.</p>
        <input ref={input} type="file" multiple accept={ACCEPT} className="hidden" onChange={(e) => e.target.files && upload(e.target.files)} />
        <button disabled={busy} onClick={() => input.current?.click()} className="mt-4 inline-flex h-10 items-center gap-2 rounded-lg bg-brand px-4 text-sm font-medium text-brand-contrast"><FileUp className="h-4 w-4" /> Pilih berkas</button>
        <Link href="/admin/imports/format" className="mt-3 text-sm text-brand underline">Format & penanda yang didukung</Link>
      </div>
      <section>
        <h2 className="mb-2 font-semibold">Riwayat import</h2>
        {!data ? <Loading error={error} /> : (
          <Table head={["ID", "Berkas", "Judul", "Format", "Status", "Hasil", "Oleh", "Waktu"]}>
            {data.map((r) => (
              <tr key={r.id} className="hover:bg-surface-2">
                <td className="px-3 py-2 tabular-nums">{r.id}</td>
                <td className="px-3 py-2"><Link href={`/admin/imports/${r.id}`} className="text-brand hover:underline">{r.filename}</Link> <span className="text-xs text-muted">{fmtBytes(r.size)}</span></td>
                <td className="px-3 py-2" dir="auto">{r.title ?? "–"}</td>
                <td className="px-3 py-2 uppercase">{r.format}</td>
                <td className="px-3 py-2"><Badge tone={TONE[r.status]}>{STATUS[r.status] ?? r.status}</Badge></td>
                <td className="px-3 py-2 text-xs text-muted">{r.status === "imported" ? `${r.stats.pages ?? 0} hlm · ${r.stats.chapters ?? 0} bab` : r.error ? <span className="text-danger">{r.error.slice(0, 80)}</span> : "–"}</td>
                <td className="px-3 py-2">{r.user ?? "CLI"}</td>
                <td className="whitespace-nowrap px-3 py-2 text-muted">{fmtDate(r.created_at)}</td>
              </tr>
            ))}
          </Table>
        )}
      </section>
    </div>
  );
}
