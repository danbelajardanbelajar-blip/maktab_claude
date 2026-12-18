import type { Metadata } from "next";
import { Suspense } from "react";
import { MyDashboard } from "@/components/my-dashboard";

export const metadata: Metadata = { title: "Ruang saya", robots: { index: false } };

export default function MePage() {
  return (
    <Suspense fallback={null}>
      <MyDashboard />
    </Suspense>
  );
}
