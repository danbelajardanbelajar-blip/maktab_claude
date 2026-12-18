import { redirect } from "next/navigation";
import { Suspense } from "react";
import { serverApi } from "@/lib/server";
import type { PageData } from "@/lib/types";

/** Tautan permanen berbasis ID halaman internal → URL kanonis pembaca. */
export default function ReadById({ params, searchParams }: PageProps<"/read/[pageId]">) {
  return (
    <Suspense fallback={null}>
      <Go params={params} searchParams={searchParams} />
    </Suspense>
  );
}

async function Go({ params, searchParams }: { params: Promise<{ pageId: string }>; searchParams: Promise<Record<string, string | string[] | undefined>> }): Promise<null> {
  const { pageId } = await params;
  const sp = await searchParams;
  const p = await serverApi<PageData>(`/pages/${Number(pageId) || 0}`);
  const q = typeof sp.q === "string" ? `?q=${encodeURIComponent(sp.q)}` : "";
  redirect(`/books/${encodeURIComponent(p.book.slug)}/editions/${encodeURIComponent(p.edition.slug)}/volume/${p.volume.number}/page/${p.seq}${q}`);
}
