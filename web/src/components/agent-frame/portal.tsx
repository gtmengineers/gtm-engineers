"use client";
import type { ReactNode } from "react";
import { UNSAFE_PortalProvider } from "react-aria";

/** Windows and menus opened outside the frame go inside .agent-root too: on the page body our colours and button styles
 *  don't reach them (the booking window showed with a see-through header and plain browser buttons). */
export function AgentPortal({ children }: { children: ReactNode }) {
  return <UNSAFE_PortalProvider getContainer={() => document.querySelector<HTMLElement>(".agent-root") ?? document.body}>{children}</UNSAFE_PortalProvider>;
}
