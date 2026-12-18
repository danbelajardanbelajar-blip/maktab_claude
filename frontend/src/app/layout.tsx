import type { Metadata, Viewport } from "next";
import { connection } from "next/server";
import { Suspense } from "react";
import { Amiri, Inter, Noto_Naskh_Arabic, Scheherazade_New, Source_Sans_3, Source_Serif_4 } from "next/font/google";
import { Footer, Header } from "@/components/header";
import { ToastProvider, UserProvider } from "@/components/providers";
import { themeScript } from "@/lib/theme-script";
import "./globals.css";

// "optional": tanpa pertukaran font setelah tampil (CLS), font asli dipakai dari cache pada kunjungan berikutnya.
const inter = Inter({ subsets: ["latin"], variable: "--font-inter", display: "optional" });
const naskh = Noto_Naskh_Arabic({ subsets: ["arabic"], variable: "--font-naskh", display: "swap", weight: ["400", "600"] });
const amiri = Amiri({ subsets: ["arabic"], variable: "--font-amiri", display: "swap", weight: ["400", "700"], preload: false });
const scheherazade = Scheherazade_New({ subsets: ["arabic"], variable: "--font-scheherazade", display: "swap", weight: ["400", "700"], preload: false });
const serif = Source_Serif_4({ subsets: ["latin"], variable: "--font-source-serif", display: "swap", preload: false });
const sans3 = Source_Sans_3({ subsets: ["latin"], variable: "--font-source-sans", display: "swap", preload: false });

const SITE = process.env.NEXT_PUBLIC_SITE_URL ?? "http://localhost:3000";

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title: { default: "MAKTAB — Perpustakaan Digital Teks", template: "%s · MAKTAB" },
  description: "Perpustakaan digital berbasis teks dengan mesin pencarian cepat dan akurat untuk kitab Arab klasik, buku, jurnal, dan dokumen referensi.",
  openGraph: { type: "website", siteName: "MAKTAB", locale: "id_ID" },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#fbfaf7" },
    { media: "(prefers-color-scheme: dark)", color: "#0f1513" },
  ],
};


export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="id"
      suppressHydrationWarning
      className={`${inter.variable} ${naskh.variable} ${amiri.variable} ${scheherazade.variable} ${serif.variable} ${sans3.variable} h-full antialiased`}
    >
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body className="flex min-h-full flex-col">
        <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[200] focus:rounded-lg focus:bg-brand focus:px-4 focus:py-2 focus:text-brand-contrast">
          Lewati ke konten
        </a>
        <UserProvider>
          <ToastProvider>
            <Suspense fallback={<div className="h-14 border-b border-border" aria-hidden />}>
              <Header />
            </Suspense>
            <main id="main" className="flex-1">
              {children}
            </main>
            <Footer />
            <Suspense fallback={null}>
              <RequestTime />
            </Suspense>
          </ToastProvider>
        </UserProvider>
      </body>
    </html>
  );
}

/**
 * Lubang dinamis kosong: menjadikan setiap rute prerender parsial, sehingga data
 * RSC inline dialirkan saat permintaan dan diberi nonce CSP (lihat src/proxy.ts).
 * Tanpa ini, rute statis penuh membawa skrip inline tanpa nonce yang diblokir CSP.
 */
async function RequestTime() {
  await connection();
  return null;
}
