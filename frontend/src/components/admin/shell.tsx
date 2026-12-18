"use client";

import {
  Activity, BarChart3, BookCopy, Building2, Cpu, FileClock, FolderTree, Gauge, HeartPulse, KeyRound, Library, Settings,
  Tags, Upload, Users, UserSquare2,
} from "lucide-react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { api, errorMessage } from "@/lib/api";
import { can } from "@/lib/types";
import { useUser } from "../providers";
import { Alert, Skeleton } from "../ui";

// `content`: menu pengelolaan isi PostgreSQL — disembunyikan bila koleksi
// bersumber dari basis data eksternal baca-saja.
const NAV: { href: string; label: string; icon: typeof Gauge; perm: string; content?: boolean }[] = [
  { href: "/admin", label: "Dashboard", icon: Gauge, perm: "library.read_restricted" },
  { href: "/admin/books", label: "Buku & edisi", icon: Library, perm: "library.read_restricted", content: true },
  { href: "/admin/persons", label: "Pengarang & muhaqqiq", icon: UserSquare2, perm: "library.read_restricted", content: true },
  { href: "/admin/categories", label: "Kategori", icon: FolderTree, perm: "library.read_restricted", content: true },
  { href: "/admin/ref/publishers", label: "Penerbit", icon: Building2, perm: "library.read_restricted", content: true },
  { href: "/admin/ref/tags", label: "Tag", icon: Tags, perm: "library.read_restricted", content: true },
  { href: "/admin/ref/collections", label: "Koleksi", icon: BookCopy, perm: "library.read_restricted", content: true },
  { href: "/admin/imports", label: "Import & ekspor", icon: Upload, perm: "library.contribute", content: true },
  { href: "/admin/users", label: "Pengguna", icon: Users, perm: "users.manage" },
  { href: "/admin/roles", label: "Peran & izin", icon: KeyRound, perm: "users.manage" },
  { href: "/admin/analytics", label: "Analitik pencarian", icon: BarChart3, perm: "audit.read" },
  { href: "/admin/index", label: "Indeks pencarian", icon: Cpu, perm: "index.manage" },
  { href: "/admin/jobs", label: "Pekerjaan latar", icon: Activity, perm: "index.manage" },
  { href: "/admin/audit", label: "Audit log", icon: FileClock, perm: "audit.read" },
  { href: "/admin/settings", label: "Pengaturan", icon: Settings, perm: "settings.manage" },
  { href: "/admin/health", label: "Kesehatan sistem", icon: HeartPulse, perm: "index.manage" },
];

export function AdminShell({ children }: { children: ReactNode }) {
  const { me, loading, site } = useUser();
  const path = usePathname();
  const router = useRouter();
  useEffect(() => {
    if (!loading && !me) router.replace(`/login?next=${encodeURIComponent(path)}`);
  }, [loading, me, path, router]);
  // Halaman anak selalu dirender (tidak di-drop) agar validasi navigasi Next
  // tetap berjalan; izin sesungguhnya ditegakkan oleh backend pada setiap API.
  const denied = !loading && me && !can(me, "library.read_restricted") && !can(me, "library.contribute");
  if (denied) {
    return <div className="mx-auto max-w-lg p-8"><Alert>Akun Anda tidak memiliki akses ke panel administrator.</Alert></div>;
  }
  const readOnly = !!site.source?.read_only;
  const items = me ? NAV.filter((n) => can(me, n.perm) && !(readOnly && n.content)) : [];
  return (
    <div className="mx-auto flex max-w-[1600px] flex-col md:flex-row">
      <nav aria-label="Menu administrator" className="no-scrollbar flex shrink-0 gap-1 overflow-x-auto border-b border-border p-2 md:sticky md:top-14 md:h-[calc(100vh-3.5rem)] md:w-60 md:flex-col md:overflow-y-auto md:border-b-0 md:border-e md:p-3">
        {!me ? <Skeleton className="h-64 w-full" /> : null}
        {items.map((n) => {
          const on = n.href === "/admin" ? path === "/admin" : path.startsWith(n.href);
          return (
            <Link key={n.href} href={n.href} aria-current={on ? "page" : undefined} className={`flex shrink-0 items-center gap-2 rounded-lg px-3 py-2 text-sm ${on ? "bg-brand-soft font-medium text-brand-strong" : "text-muted hover:bg-surface-2 hover:text-text"}`}>
              <n.icon className="h-4 w-4" /> {n.label}
            </Link>
          );
        })}
      </nav>
      <div className="min-w-0 flex-1 p-4 md:p-8">{children}</div>
    </div>
  );
}

/** Ambil data JSON admin dengan status loading/error dan fungsi reload. */
export function useApi<T>(path: string | null) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(!!path);
  // Muat ulang manual (tombol/aksi): boleh mengubah state secara langsung.
  const reload = useCallback(async () => {
    if (!path) return;
    setLoading(true);
    try {
      setData(await api<T>(path));
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [path]);
  // Muat otomatis saat path berubah: state hanya diubah di callback respons.
  useEffect(() => {
    if (!path) return;
    let alive = true;
    api<T>(path)
      .then((d) => {
        if (!alive) return;
        setData(d);
        setError(null);
      })
      .catch((e) => alive && setError(errorMessage(e)))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [path]);
  return { data, error, loading, reload, setData };
}

export function Loading({ error }: { error?: string | null }) {
  return error ? <Alert>{error}</Alert> : <Skeleton className="h-48" />;
}

export function Stat({ label, value, hint }: { label: string; value: ReactNode; hint?: string }) {
  return (
    <div className="rounded-xl border border-border bg-surface p-4">
      <div className="text-xs uppercase tracking-wider text-muted">{label}</div>
      <div className="mt-1 text-2xl font-semibold tabular-nums">{value}</div>
      {hint ? <div className="mt-0.5 text-xs text-subtle">{hint}</div> : null}
    </div>
  );
}

export function Table({ head, children }: { head: ReactNode[]; children: ReactNode }) {
  return (
    <div className="overflow-x-auto rounded-xl border border-border bg-surface">
      <table className="w-full text-sm">
        <thead className="bg-surface-2 text-left text-xs uppercase tracking-wider text-muted">
          <tr>{head.map((h, i) => <th key={i} className="whitespace-nowrap px-3 py-2.5 font-medium">{h}</th>)}</tr>
        </thead>
        <tbody className="divide-y divide-border">{children}</tbody>
      </table>
    </div>
  );
}

export function fmtBytes(n: number | null | undefined): string {
  if (n == null) return "–";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v < 10 && i > 0 ? 1 : 0)} ${u[i]}`;
}

export function fmtDate(s: string | null | undefined): string {
  return s ? new Date(s).toLocaleString("id-ID", { dateStyle: "medium", timeStyle: "short" }) : "–";
}
