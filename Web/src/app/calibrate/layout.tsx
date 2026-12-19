import type { Metadata } from "next";

export const metadata: Metadata = { title: "Taxi price test", robots: { index: false, follow: false } };

export default function CalibrateLayout({ children }: { children: React.ReactNode }) {
  return children;
}
