"use client";

import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useState } from "react";
import { api, errorMessage } from "@/lib/api";
import { loginWithPasskey, passkeysSupported } from "@/lib/webauthn";
import { useUser } from "./providers";
import { Alert, Button, Card, Field, inputCls } from "./ui";

export function AuthForm({ mode }: { mode: "login" | "register" }) {
  const router = useRouter();
  const params = useSearchParams();
  const { refresh, site } = useUser();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const next = params.get("next");
  const safeNext = next && next.startsWith("/") && !next.startsWith("//") ? next : "/";

  async function passkey() {
    setErr(null);
    setBusy(true);
    try {
      await loginWithPasskey();
      await refresh();
      router.push(safeNext);
      router.refresh();
    } catch (e) {
      // Dibatalkan pengguna (NotAllowedError) tidak perlu ditampilkan sebagai galat teknis.
      setErr(e instanceof DOMException && e.name === "NotAllowedError" ? "Login passkey dibatalkan atau tidak ada passkey untuk situs ini." : errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setErr(null);
    setBusy(true);
    try {
      if (mode === "login") await api("/auth/login", { method: "POST", body: { email, password } });
      else await api("/auth/register", { method: "POST", body: { email, password, display_name: name } });
      await refresh();
      router.push(safeNext);
      router.refresh();
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="mx-auto max-w-md px-4 py-12 md:py-20">
      <Card className="p-6 md:p-8">
        <h1 className="text-2xl font-semibold">{mode === "login" ? "Masuk" : "Buat akun"}</h1>
        <p className="mt-1 text-sm text-muted">
          {mode === "login" ? "Simpan bookmark, catatan, highlight, dan riwayat bacaan." : "Gratis. Pencarian dan membaca koleksi publik tetap dapat dilakukan tanpa akun."}
        </p>
        <form onSubmit={submit} className="mt-6 space-y-4">
          {mode === "register" ? (
            <Field label="Nama" htmlFor="name">
              <input id="name" required maxLength={100} value={name} onChange={(e) => setName(e.target.value)} className={inputCls} autoComplete="name" />
            </Field>
          ) : null}
          <Field label="Email" htmlFor="email">
            <input id="email" type="email" required value={email} onChange={(e) => setEmail(e.target.value)} className={inputCls} autoComplete="email" />
          </Field>
          <Field label="Kata sandi" htmlFor="password" hint={mode === "register" ? "Minimal 10 karakter." : undefined}>
            <input
              id="password"
              type="password"
              required
              minLength={mode === "register" ? 10 : 1}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className={inputCls}
              autoComplete={mode === "login" ? "current-password" : "new-password"}
            />
          </Field>
          {err ? <Alert>{err}</Alert> : null}
          <Button type="submit" variant="primary" className="w-full" loading={busy}>
            {mode === "login" ? "Masuk" : "Daftar"}
          </Button>
        </form>
        {mode === "login" && site.auth?.passkey ? (
          <Button type="button" className="mt-3 w-full" onClick={() => void passkey()} disabled={busy || !passkeysSupported()}>
            Masuk dengan passkey
          </Button>
        ) : null}
        {site.auth?.google ? (
          <a href="/api/auth/google/start" className="mt-3 flex h-10 w-full items-center justify-center gap-2 rounded-lg border border-border-strong text-sm font-medium hover:bg-surface-2">
            Lanjutkan dengan Google
          </a>
        ) : null}
        <p className="mt-6 text-center text-sm text-muted">
          {mode === "login" ? (
            <>Belum punya akun? <Link href={`/register${next ? `?next=${encodeURIComponent(next)}` : ""}`} className="text-brand hover:underline">Daftar</Link></>
          ) : (
            <>Sudah punya akun? <Link href="/login" className="text-brand hover:underline">Masuk</Link></>
          )}
        </p>
      </Card>
    </div>
  );
}
