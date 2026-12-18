import Link from "next/link";
import { Card } from "@/components/ui";
import { fmtNumber, isArabic } from "@/lib/search-url";
import type { BookCard } from "@/lib/types";

export function BookTile({ b }: { b: BookCard }) {
  const ar = isArabic(b.title);
  return (
    <Card className="p-4 transition-colors hover:border-brand">
      <Link href={`/books/${encodeURIComponent(b.slug)}`} className="block">
        <h3 dir="auto" className={`line-clamp-2 font-semibold text-text ${ar ? "ar-tight text-xl" : ""}`}>{b.title}</h3>
        <p dir="auto" className="mt-1 truncate text-sm text-muted">
          {b.authors?.map((a) => a.name + (a.death_h ? ` (w. ${a.death_h} H)` : "")).join(", ") || "Pengarang tidak diketahui"}
        </p>
        <p className="mt-2 text-xs text-subtle">
          {[b.language, b.volume_count ? `${b.volume_count} jilid` : null, b.page_count ? `${fmtNumber(b.page_count)} halaman` : null].filter(Boolean).join(" · ")}
        </p>
      </Link>
    </Card>
  );
}
