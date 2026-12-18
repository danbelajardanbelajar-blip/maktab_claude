export interface ReaderSettings {
  arabicFont: "naskh" | "amiri" | "scheherazade";
  latinFont: "inter" | "sourcesans" | "sourceserif";
  fontSize: number; // px
  lineHeight: number;
  paraSpacing: number; // em
  width: number; // ch
  theme: "light" | "sepia" | "dark";
  align: "start" | "justify";
  direction: "auto" | "rtl" | "ltr";
  mode: "single" | "continuous";
  showLayers: boolean;
}

export const DEFAULT_READER: ReaderSettings = {
  arabicFont: "naskh",
  latinFont: "sourceserif",
  fontSize: 22,
  lineHeight: 2.1,
  paraSpacing: 0.9,
  width: 70,
  theme: "light",
  align: "start",
  direction: "auto",
  mode: "single",
  showLayers: true,
};

export const ARABIC_FONTS = {
  naskh: { label: "Noto Naskh Arabic", css: "var(--font-naskh), 'Noto Naskh Arabic', serif" },
  amiri: { label: "Amiri", css: "var(--font-amiri), Amiri, serif" },
  scheherazade: { label: "Scheherazade New", css: "var(--font-scheherazade), 'Scheherazade New', serif" },
} as const;

export const LATIN_FONTS = {
  inter: { label: "Inter", css: "var(--font-inter), Inter, sans-serif" },
  sourcesans: { label: "Source Sans 3", css: "var(--font-source-sans), 'Source Sans 3', sans-serif" },
  sourceserif: { label: "Source Serif 4", css: "var(--font-source-serif), 'Source Serif 4', Georgia, serif" },
} as const;

const KEY = "mk-reader";

export function loadReader(remote?: unknown): ReaderSettings {
  let local: Partial<ReaderSettings> = {};
  try {
    local = JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {}
  const r = (remote && typeof remote === "object" ? remote : {}) as Partial<ReaderSettings>;
  // Tanpa preferensi tersimpan, tema pembaca mengikuti tema aplikasi.
  const appDark = typeof document !== "undefined" && document.documentElement.classList.contains("dark");
  const base = { ...DEFAULT_READER, theme: appDark ? "dark" : "light" } as ReaderSettings;
  return { ...base, ...r, ...local };
}

export function storeReader(s: ReaderSettings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {}
}
