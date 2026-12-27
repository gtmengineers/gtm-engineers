import type { ReactNode } from "react";
import { Geist_Mono, Inter } from "next/font/google";
import "@/components/agent-ui/styles/agent.css";

// The sign-in pages use the new app's look (BoardUI tokens and type), same fonts as /agent.
const inter = Inter({ subsets: ["latin"], variable: "--font-inter", axes: ["opsz"] });
const mono = Geist_Mono({ subsets: ["latin"], variable: "--font-mono-source", weight: ["400", "500"] });

export default function AuthLayout({ children }: { children: ReactNode }) {
  return <div className={`agent-root ${inter.variable} ${mono.variable}`}>{children}</div>;
}
