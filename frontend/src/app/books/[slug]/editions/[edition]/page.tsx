import { redirect } from "next/navigation";
import { Suspense } from "react";
import { serverApi } from "@/lib/server";

interface EditionInfo {
  book: { slug: string };
  edition: { slug: string };
  volumes: { number: number; first_seq: number | null }[];
}

export default function EditionPage({ params }: PageProps<"/books/[slug]/editions/[edition]">) {
  return (
    <Suspense fallback={null}>
      <Go params={params} />
    </Suspense>
  );
}

async function Go({ params }: { params: Promise<{ slug: string; edition: string }> }): Promise<null> {
  const p = await params;
  const ed = await serverApi<EditionInfo>(`/books/${encodeURIComponent(p.slug)}/editions/${encodeURIComponent(p.edition)}`);
  const v = ed.volumes.find((x) => x.first_seq != null) ?? ed.volumes[0];
  redirect(`/books/${encodeURIComponent(ed.book.slug)}/editions/${encodeURIComponent(ed.edition.slug)}/volume/${v?.number ?? 1}/page/${v?.first_seq ?? 1}`);
}
