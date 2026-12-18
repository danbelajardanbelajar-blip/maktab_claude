import Link from "next/link";

export default function NotFound() {
  return (
    <div className="mx-auto max-w-lg px-4 py-24 text-center">
      <p className="text-sm font-medium text-brand">404</p>
      <h1 className="mt-2 text-2xl font-semibold">Halaman tidak ditemukan</h1>
      <p className="mt-2 text-muted">Buku, edisi, atau halaman ini tidak ada atau tidak tersedia untuk akun Anda.</p>
      <Link href="/" className="mt-6 inline-block rounded-lg bg-brand px-4 py-2 text-sm font-medium text-brand-contrast">Kembali ke beranda</Link>
    </div>
  );
}
