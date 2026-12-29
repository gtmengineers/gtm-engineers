import type { ReactNode } from "react";
import { Geist_Mono, Inter } from "next/font/google";
import "@/components/agent-ui/styles/agent.css";
import { AgentGuard } from "./guard";
import { FrameExtrasProvider } from "@/components/agent-frame/extras";
import { AgentData } from "./data-provider";
import { NoCompanyCheck } from "./no-company";
import { DemoOnlyGate } from "./dev-gate";
import { DesktopOpenListener } from "@/components/agent-frame/suggestions-panel";
import { LangSync } from "@/components/agent-frame/language";
import { InboxWatcher } from "@/components/agent-frame/inbox";
import { AgentPortal } from "@/components/agent-frame/portal";

// The chat-first agent screens. Their CSS (Tailwind + BoardUI, MIT) loads only here; links to and from the
// rest of the app are full page loads, so the two kinds of page never share a document. Same Inter as the app, under
// the variable names BoardUI's theme reads.
const inter = Inter({ subsets: ["latin"], variable: "--font-inter", axes: ["opsz"] });
const mono = Geist_Mono({ subsets: ["latin"], variable: "--font-mono-source", weight: ["400", "500"] });

export default function AgentLayout({ children }: { children: ReactNode }) {
  return <div className={`agent-root ${inter.variable} ${mono.variable}`}><AgentPortal><NoCompanyCheck /><AgentGuard /><AgentData><FrameExtrasProvider><LangSync /><DesktopOpenListener /><InboxWatcher /><DemoOnlyGate>{children}</DemoOnlyGate></FrameExtrasProvider></AgentData></AgentPortal></div>;
}
