"use client";

import { useRouter } from "next/navigation";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api } from "@/lib/api";
import type { Me } from "@/lib/types";

// ---------------------------------------------------------------------------
// Pengguna & pengaturan tersinkron
// ---------------------------------------------------------------------------

export interface SiteSettings {
  site?: { name?: string; tagline?: string; logo_url?: string | null; footer?: string | null };
  auth?: { google?: boolean; registration?: boolean; passkey?: boolean };
  /** Sumber koleksi: PostgreSQL (dapat diedit) atau basis data eksternal baca-saja. */
  source?: { kind: string; name?: string; read_only?: boolean; modes?: string[] };
}

interface UserCtx {
  me: Me | null;
  loading: boolean;
  settings: Record<string, unknown>;
  site: SiteSettings;
  refresh: () => Promise<void>;
  logout: () => Promise<void>;
  saveSettings: (patch: Record<string, unknown>) => void;
}

const Ctx = createContext<UserCtx | null>(null);

export function UserProvider({ children }: { children: ReactNode }) {
  const [me, setMe] = useState<Me | null>(null);
  const [loading, setLoading] = useState(true);
  const [settings, setSettings] = useState<Record<string, unknown>>({});
  const [site, setSite] = useState<SiteSettings>({});

  const refresh = useCallback(async () => {
    try {
      const r = await api<{ user: Me | null; settings?: Record<string, unknown> }>("/auth/me");
      setMe(r.user);
      setSettings(r.settings ?? {});
    } catch {
      setMe(null);
    } finally {
      setLoading(false);
    }
  }, []);

  // Muat awal: state hanya diubah di callback respons (bukan langsung di effect).
  useEffect(() => {
    let alive = true;
    api<{ user: Me | null; settings?: Record<string, unknown> }>("/auth/me")
      .then((r) => {
        if (!alive) return;
        setMe(r.user);
        setSettings(r.settings ?? {});
      })
      .catch(() => alive && setMe(null))
      .finally(() => alive && setLoading(false));
    api<SiteSettings>("/settings")
      .then((s) => alive && setSite(s))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const router = useRouter();
  const logout = useCallback(async () => {
    await api("/auth/logout", { method: "POST" }).catch(() => {});
    setMe(null);
    setSettings({});
    router.replace("/");
    router.refresh();
  }, [router]);

  const saveSettings = useCallback(
    (patch: Record<string, unknown>) => {
      setSettings((cur) => {
        const next = { ...cur, ...patch };
        if (me) void api("/me/settings", { method: "PUT", body: next }).catch(() => {});
        return next;
      });
    },
    [me],
  );

  const value = useMemo(() => ({ me, loading, settings, site, refresh, logout, saveSettings }), [me, loading, settings, site, refresh, logout, saveSettings]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useUser(): UserCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("useUser di luar UserProvider");
  return c;
}

// ---------------------------------------------------------------------------
// Toast
// ---------------------------------------------------------------------------

interface Toast {
  id: number;
  text: string;
  tone: "info" | "error";
}

const ToastCtx = createContext<(text: string, tone?: "info" | "error") => void>(() => {});

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<Toast[]>([]);
  const push = useCallback((text: string, tone: "info" | "error" = "info") => {
    const id = Date.now() + Math.random();
    setItems((x) => [...x, { id, text, tone }]);
    setTimeout(() => setItems((x) => x.filter((t) => t.id !== id)), 3200);
  }, []);
  return (
    <ToastCtx.Provider value={push}>
      {children}
      <div aria-live="polite" className="pointer-events-none fixed inset-x-0 bottom-4 z-[100] flex flex-col items-center gap-2 px-4">
        {items.map((t) => (
          <div
            key={t.id}
            role="status"
            className={`pointer-events-auto rounded-lg px-4 py-2.5 text-sm shadow-lg ${t.tone === "error" ? "bg-danger text-white" : "bg-text text-bg"}`}
          >
            {t.text}
          </div>
        ))}
      </div>
    </ToastCtx.Provider>
  );
}

export function useToast() {
  return useContext(ToastCtx);
}

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    return ok;
  }
}
