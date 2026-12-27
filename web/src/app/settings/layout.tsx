// Settings: one frame for every section, so switching sections swaps only the content (no flicker). The
// shell's sidebar becomes Settings' own menu while you're here.
import { Suspense, type ReactNode } from "react";
import { Shell } from "@/components/shell";

export default function SettingsLayout({ children }: { children: ReactNode }) {
  return <Shell><Suspense>{children}</Suspense></Shell>;
}
