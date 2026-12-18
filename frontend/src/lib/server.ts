import "server-only";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";

const BACKEND = process.env.BACKEND_URL ?? "http://127.0.0.1:8080";

export class ServerApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string,
    public position?: number,
  ) {
    super(message);
  }
}

/**
 * Fetch dari Server Component ke backend. Cookie sesi pengguna diteruskan
 * sehingga hak akses (buku terbatas/draf) diterapkan oleh backend.
 */
export async function serverApi<T = unknown>(path: string, opts: { notFoundOn404?: boolean; anonymous?: boolean } = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: "application/json" };
  if (!opts.anonymous) {
    const jar = await cookies();
    const session = jar.get("mk_session")?.value;
    if (session) headers.Cookie = `mk_session=${session}`;
  }
  const res = await fetch(`${BACKEND}/api${path}`, { headers, cache: "no-store" });
  if (res.status === 404 && opts.notFoundOn404 !== false) notFound();
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    const e = (data as { error?: { code: string; message: string; position?: number } }).error;
    throw new ServerApiError(res.status, e?.code ?? "error", e?.message ?? `HTTP ${res.status}`, e?.position);
  }
  return data as T;
}

/** Fetch publik tanpa cookie (untuk metadata/sitemap yang dapat di-cache). */
export async function publicApi<T = unknown>(path: string): Promise<T | null> {
  try {
    const res = await fetch(`${BACKEND}/api${path}`, { headers: { Accept: "application/json" } });
    if (!res.ok) return null;
    return (await res.json()) as T;
  } catch {
    return null;
  }
}
