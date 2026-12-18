import type { Metadata } from "next";
import { Suspense } from "react";
import { AdminShell } from "@/components/admin/shell";

export const metadata: Metadata = { title: { default: "Panel admin", template: "%s · Admin MAKTAB" }, robots: { index: false } };

export default function AdminLayout({ children }: LayoutProps<"/admin">) {
  return (
    <Suspense fallback={null}>
      <AdminShell>
        <Suspense fallback={null}>{children}</Suspense>
      </AdminShell>
    </Suspense>
  );
}
