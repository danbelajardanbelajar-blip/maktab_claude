"use client";

import { BookMarked, LayoutDashboard, LogIn, LogOut, Menu, Moon, Search, Sun, User, X } from "lucide-react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useSyncExternalStore } from "react";
import { useResetOnChange } from "@/lib/hooks";
import { can } from "@/lib/types";
import { useUser } from "./providers";

const NAV = [
  { href: "/books", label: "Koleksi" },
  { href: "/categories", label: "Kategori" },
  { href: "/authors", label: "Pengarang" },
  { href: "/advanced", label: "Pencarian lanjutan" },
];
// Tambahan untuk sumber Maktabah Syamilah (data Al-Qur'an & perawi tersedia).
const NAV_SHAMELA = [
  { href: "/quran", label: "Al-Qur'an" },
  { href: "/narrators", label: "Perawi" },
];

// Tema dibaca dari kelas <html> (diset skrip tema sebelum hidrasi) lewat
// useSyncExternalStore: server & hidrasi = terang, lalu nilai sebenarnya.
function subscribeTheme(cb: () => void) {
  const mo = new MutationObserver(cb);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
  return () => mo.disconnect();
}
const themeSnapshot = () => document.documentElement.classList.contains("dark");
const themeServerSnapshot = () => false;

export function ThemeToggle() {
  const dark = useSyncExternalStore(subscribeTheme, themeSnapshot, themeServerSnapshot);
  function toggle() {
    const next = !dark;
    document.documentElement.classList.toggle("dark", next);
    try {
      localStorage.setItem("mk-theme", next ? "dark" : "light");
    } catch {}
  }
  return (
    <button onClick={toggle} className="rounded-lg p-2 text-muted hover:bg-surface-2 hover:text-text" aria-label={dark ? "Mode terang" : "Mode gelap"} title={dark ? "Mode terang" : "Mode gelap"}>
      {dark ? <Sun className="h-5 w-5" /> : <Moon className="h-5 w-5" />}
    </button>
  );
}

export function Header() {
  const { me, site, logout, loading } = useUser();
  const path = usePathname();
  // Menu ditutup setiap kali halaman berpindah.
  const [menu, setMenu] = useResetOnChange(path, () => false);
  const [userMenu, setUserMenu] = useResetOnChange(path, () => false);
  const name = site.site?.name ?? "MAKTAB";
  const nav = site.source?.kind === "shamela" ? [...NAV.slice(0, 3), ...NAV_SHAMELA, NAV[3]] : NAV;
  // Menu panjang (sumber Syamilah) baru muat utuh mulai lebar lg (1024 px).
  const wide = nav.length > NAV.length;
  const isHome = path === "/";
  // Halaman baca memakai bilah pembaca sendiri (mode imersif).
  const reading = /^\/books\/[^/]+\/editions\/[^/]+\/volume\/[^/]+\/page\//.test(path);
  if (reading) return null;

  return (
    <header className="sticky top-0 z-40 border-b border-border bg-bg/90 backdrop-blur supports-[backdrop-filter]:bg-bg/75">
      <div className="mx-auto flex h-14 max-w-[1440px] items-center gap-3 px-4 md:px-6">
        <Link href="/" className="flex items-center gap-2 font-semibold tracking-tight text-text" aria-label={`${name} — beranda`}>
          {site.site?.logo_url ? (
            // eslint-disable-next-line @next/next/no-img-element
            <img src={site.site.logo_url} alt="" className="h-7 w-7 rounded-md object-contain" />
          ) : (
            <span className="grid h-7 w-7 place-items-center rounded-md bg-brand text-brand-contrast">
              <BookMarked className="h-4 w-4" aria-hidden />
            </span>
          )}
          <span className="text-[17px]">{name}</span>
        </Link>
        <nav className={`ml-4 hidden items-center gap-1 ${wide ? "lg:flex" : "md:flex"}`} aria-label="Navigasi utama">
          {nav.map((n) => (
            <Link
              key={n.href}
              href={n.href}
              className={`rounded-lg px-3 py-1.5 text-sm ${path.startsWith(n.href) ? "bg-surface-2 text-text" : "text-muted hover:text-text"}`}
            >
              {n.label}
            </Link>
          ))}
        </nav>
        <div className="ml-auto flex items-center gap-1">
          {!isHome ? (
            <Link href="/" className={`rounded-lg p-2 text-muted hover:bg-surface-2 hover:text-text ${wide ? "lg:hidden" : "md:hidden"}`} aria-label="Cari">
              <Search className="h-5 w-5" />
            </Link>
          ) : null}
          <ThemeToggle />
          {loading ? (
            <div className="h-9 w-20" />
          ) : me ? (
            <div className="relative">
              <button
                onClick={() => setUserMenu((v) => !v)}
                className="flex h-9 items-center gap-2 rounded-lg px-2 text-sm text-text hover:bg-surface-2"
                aria-haspopup="menu"
                aria-expanded={userMenu}
              >
                <span className="grid h-7 w-7 place-items-center rounded-full bg-brand-soft text-xs font-semibold text-brand-strong">
                  {me.display_name.slice(0, 1).toUpperCase()}
                </span>
                <span className="hidden max-w-32 truncate lg:inline">{me.display_name}</span>
              </button>
              {userMenu ? (
                <div role="menu" className="absolute right-0 top-full mt-2 w-56 rounded-xl border border-border bg-surface p-1.5 shadow-xl">
                  <div className="px-3 py-2 text-xs text-muted">
                    {me.email}
                    <br />
                    {me.role_name}
                  </div>
                  <Link role="menuitem" href="/me" className="flex items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-surface-2">
                    <User className="h-4 w-4" /> Ruang saya
                  </Link>
                  {can(me, "library.read_restricted") || can(me, "library.contribute") ? (
                    <Link role="menuitem" href="/admin" className="flex items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-surface-2">
                      <LayoutDashboard className="h-4 w-4" /> Panel admin
                    </Link>
                  ) : null}
                  <button role="menuitem" onClick={() => void logout()} className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-sm hover:bg-surface-2">
                    <LogOut className="h-4 w-4" /> Keluar
                  </button>
                </div>
              ) : null}
            </div>
          ) : (
            <Link href={`/login?next=${encodeURIComponent(path)}`} aria-label="Masuk" className="flex h-9 items-center gap-2 rounded-lg px-3 text-sm font-medium text-text hover:bg-surface-2">
              <LogIn className="h-4 w-4" aria-hidden /> <span className="hidden sm:inline">Masuk</span>
            </Link>
          )}
          <button onClick={() => setMenu((v) => !v)} className={`rounded-lg p-2 text-muted hover:bg-surface-2 ${wide ? "lg:hidden" : "md:hidden"}`} aria-label="Menu" aria-expanded={menu}>
            {menu ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
          </button>
        </div>
      </div>
      {menu ? (
        <nav className={`border-t border-border px-4 py-2 ${wide ? "lg:hidden" : "md:hidden"}`} aria-label="Navigasi seluler">
          {nav.map((n) => (
            <Link key={n.href} href={n.href} className="block rounded-lg px-3 py-3 text-base text-text hover:bg-surface-2">
              {n.label}
            </Link>
          ))}
          <Link href="/help/search" className="block rounded-lg px-3 py-3 text-base text-text hover:bg-surface-2">
            Panduan sintaks
          </Link>
        </nav>
      ) : null}
    </header>
  );
}

export function Footer() {
  const { site } = useUser();
  return (
    <footer className="mt-auto border-t border-border">
      <div className="mx-auto flex max-w-[1440px] flex-wrap items-center justify-between gap-3 px-4 py-6 text-sm text-muted md:px-6">
        <p>{site.site?.footer ?? `${site.site?.name ?? "MAKTAB"} — perpustakaan digital teks.`}</p>
        <nav className="flex flex-wrap gap-4" aria-label="Tautan kaki">
          <Link href="/help/search" className="hover:text-text">Panduan pencarian</Link>
          <Link href="/books" className="hover:text-text">Koleksi</Link>
          <Link href="/categories" className="hover:text-text">Kategori</Link>
        </nav>
      </div>
    </footer>
  );
}
