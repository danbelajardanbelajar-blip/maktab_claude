"use client";

import { Check, FolderPlus, Loader2, Plus, X } from "lucide-react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { api, errorMessage } from "@/lib/api";
import { useToast, useUser } from "./providers";
import { Button, inputCls } from "./ui";

interface MyCollection {
  id: number;
  slug: string;
  name: string;
  books: number;
  has_book: boolean;
}

/** Simpan kitab ke koleksi pribadi (centang/hapus centang per koleksi, atau buat baru). */
export function AddToCollection({ bookId, bookTitle }: { bookId: number; bookTitle: string }) {
  const { me, loading } = useUser();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [list, setList] = useState<MyCollection[] | null>(null);
  const [busy, setBusy] = useState<number | null>(null);
  const [name, setName] = useState("");

  async function load() {
    try {
      setList(await api<MyCollection[]>(`/me/collections?book=${bookId}`));
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  }

  async function toggle(c: MyCollection) {
    setBusy(c.id);
    try {
      if (c.has_book) await api(`/me/collections/${c.id}/books/${bookId}`, { method: "DELETE" });
      else await api(`/me/collections/${c.id}/books`, { method: "POST", body: { book_id: bookId } });
      setList((cur) => cur?.map((x) => (x.id === c.id ? { ...x, has_book: !c.has_book, books: x.books + (c.has_book ? -1 : 1) } : x)) ?? null);
      toast(c.has_book ? `Dihapus dari "${c.name}"` : `Disimpan ke "${c.name}"`);
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(null);
    }
  }

  async function create() {
    const n = name.trim();
    if (!n) return;
    setBusy(-1);
    try {
      const r = await api<{ id: number }>("/me/collections", { method: "POST", body: { name: n } });
      await api(`/me/collections/${r.id}/books`, { method: "POST", body: { book_id: bookId } });
      setName("");
      toast(`Disimpan ke koleksi baru "${n}"`);
      await load();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setBusy(null);
    }
  }

  if (loading) return null;
  if (!me) {
    return (
      <Link href="/login" className="inline-flex h-11 items-center gap-2 rounded-lg border border-border-strong px-4 text-sm text-text hover:bg-surface-2">
        <FolderPlus className="h-4 w-4" aria-hidden /> Masuk untuk menyimpan ke koleksi
      </Link>
    );
  }
  return (
    <div className="relative">
      <Button
        size="lg"
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => {
          const next = !open;
          setOpen(next);
          if (next) void load();
        }}
      >
        <FolderPlus className="h-4 w-4" aria-hidden /> Simpan ke koleksi
      </Button>
      {open ? (
        <div role="dialog" aria-label={`Simpan ${bookTitle} ke koleksi`} className="absolute z-30 mt-2 w-72 max-w-[calc(100vw-2rem)] rounded-xl border border-border bg-surface p-3 shadow-lg">
          <div className="mb-2 flex items-center justify-between">
            <span className="text-sm font-medium">Koleksi pribadi</span>
            <button onClick={() => setOpen(false)} className="rounded p-1 text-muted hover:bg-surface-2" aria-label="Tutup"><X className="h-4 w-4" /></button>
          </div>
          {!list ? (
            <p className="flex items-center gap-2 py-2 text-sm text-muted"><Loader2 className="h-4 w-4 animate-spin" aria-hidden /> Memuat…</p>
          ) : list.length ? (
            <ul className="mb-3 max-h-56 space-y-1 overflow-auto">
              {list.map((c) => (
                <li key={c.id}>
                  <button
                    onClick={() => void toggle(c)}
                    disabled={busy !== null}
                    aria-pressed={c.has_book}
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-start text-sm hover:bg-surface-2 disabled:opacity-60"
                  >
                    <span className={`flex h-4 w-4 shrink-0 items-center justify-center rounded border ${c.has_book ? "border-brand bg-brand text-white" : "border-border-strong"}`} aria-hidden>
                      {busy === c.id ? <Loader2 className="h-3 w-3 animate-spin" /> : c.has_book ? <Check className="h-3 w-3" /> : null}
                    </span>
                    <span className="min-w-0 flex-1 truncate">{c.name}</span>
                    <span className="text-xs text-muted">{c.books}</span>
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="mb-3 text-sm text-muted">Belum ada koleksi. Buat yang pertama:</p>
          )}
          <form
            className="flex gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              void create();
            }}
          >
            <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Koleksi baru" aria-label="Nama koleksi baru" className={`${inputCls} h-9`} />
            <Button type="submit" size="sm" variant="primary" disabled={busy !== null || !name.trim()} aria-label="Buat koleksi dan simpan">
              <Plus className="h-4 w-4" aria-hidden />
            </Button>
          </form>
        </div>
      ) : null}
    </div>
  );
}

/** Tombol hapus kitab dari koleksi (hanya untuk pemilik, di halaman koleksi). */
export function RemoveFromCollection({ collectionId, bookId, title }: { collectionId: number; bookId: number; title: string }) {
  const router = useRouter();
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  return (
    <button
      disabled={busy}
      onClick={async () => {
        setBusy(true);
        try {
          await api(`/me/collections/${collectionId}/books/${bookId}`, { method: "DELETE" });
          toast("Dihapus dari koleksi");
          router.refresh();
        } catch (e) {
          toast(errorMessage(e), "error");
          setBusy(false);
        }
      }}
      className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs text-muted hover:bg-surface-2 hover:text-danger disabled:opacity-60"
      aria-label={`Hapus ${title} dari koleksi`}
    >
      <X className="h-3.5 w-3.5" aria-hidden /> Hapus dari koleksi
    </button>
  );
}
