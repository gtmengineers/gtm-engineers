"use client";
// Demo, review and design-check pages (made-up companies such as Fernway, raw contracts): never shown to a real company
//. The demo copy keeps them.
import type { ReactNode } from "react";
import { usePathname } from "next/navigation";
import { isLive } from "@/lib/mode";
import { NotFoundCard } from "@/routing";

const DEMO_ONLY = /^\/agent\/(r\/|dev-contracts|blobs|mocks|states(\/|$)|[\w-]+\/states(\/|$)|search\/(seed|first-run|email|share)(\/|$)|abm\/rep(\/|$)|linkedin\/connect(\/|$))/;

export function DemoOnlyGate({ children }: { children: ReactNode }) {
  const path = usePathname() ?? "";
  if (isLive() && DEMO_ONLY.test(path)) return <NotFoundCard />;
  return <>{children}</>;
}
