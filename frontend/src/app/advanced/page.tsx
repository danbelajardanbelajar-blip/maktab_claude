import type { Metadata } from "next";
import { Suspense } from "react";
import { AdvancedForm } from "@/components/advanced-form";
import { PageTitle, Skeleton } from "@/components/ui";
import { serverApi } from "@/lib/server";

export const metadata: Metadata = { title: "Pencarian lanjutan", robots: { index: false } };

interface Ref {
  id: number;
  name: string;
  parent_id?: number | null;
}

export default function AdvancedPage({ searchParams }: PageProps<"/advanced">) {
  return (
    <div className="mx-auto max-w-5xl px-4 py-8 md:px-6">
      <PageTitle title="Pencarian lanjutan" subtitle="Susun pencarian kompleks tanpa menghafal sintaks. Pratinjau query diperbarui otomatis." />
      <Suspense fallback={<Skeleton className="h-[600px]" />}>
        <Loader searchParams={searchParams} />
      </Suspense>
    </div>
  );
}

async function Loader({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const sp = await searchParams;
  const cats = await serverApi<Ref[]>("/categories");
  const initial: Record<string, string> = {};
  for (const [k, v] of Object.entries(sp)) if (typeof v === "string") initial[k] = v;
  return <AdvancedForm categories={cats.map((c) => ({ id: c.id, name: c.name }))} initial={initial} />;
}
