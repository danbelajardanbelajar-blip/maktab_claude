"use client";

export default function ErrorPage({ error, reset }: { error: Error & { digest?: string }; reset: () => void }) {
  return (
    <div className="mx-auto max-w-lg px-4 py-24 text-center">
      <h1 className="text-2xl font-semibold">Terjadi kesalahan</h1>
      <p className="mt-2 text-muted">{error.message || "Gagal memuat halaman."}</p>
      {error.digest ? <p className="mt-1 text-xs text-subtle">Kode: {error.digest}</p> : null}
      <button onClick={reset} className="mt-6 rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-contrast">Coba lagi</button>
    </div>
  );
}
