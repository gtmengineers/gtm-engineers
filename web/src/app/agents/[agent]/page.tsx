"use client";
// An agent that isn't built yet (Ads): what it will do, in three lines.
import { useParams } from "next/navigation";
import { AgentMark } from "@/components/agent-mark";
import { Shell } from "@/components/shell";
import { AGENT_LOOK, Empty, Glyph, Row } from "@/components/ui";

const AGENTS: Record<string, { name: string; look: string; line: string; does: [string, string][] }> = {
  ads: { name: "Ads", look: "ads", line: "Google and LinkedIn ads from what already works for you", does: [["trending", "Turns your best-ranking pages into ads"], ["target", "Bids only where you can't win organically yet"], ["pause", "Stops spend that doesn't convert"]] },
};

export default function Agent() {
  const { agent } = useParams<{ agent: string }>();
  // Ads is built now: old links land on it.
  if (agent === "ads" && typeof window !== "undefined") { window.location.replace("/ads"); return null; }
  const a = AGENTS[agent];
  if (!a) return <Shell><Empty title="Not found" /></Shell>;
  const L = AGENT_LOOK[a.look]!;
  return (
    <Shell>
      <div style={{ maxWidth: 640, margin: "48px auto 0" }}>
        <div className="col" style={{ alignItems: "flex-start", gap: 16 }}>
          <AgentMark agent={L.mark} size={32} muted />
          <div><h1 style={{ margin: 0 }}>{a.name}</h1><div className="phsub">{a.line}</div></div>
        </div>
        <div className="lst" style={{ marginTop: 28 }}>{a.does.map(([icon, t]) => <Row key={t} icon={<Glyph icon={icon} tint="var(--n600)" size={28} />} title={t} />)}</div>
        <div className="row" style={{ marginTop: 24, gap: 12 }}><button className="btn primary" disabled>Coming soon</button><span className="small dim">Your Search work already feeds it.</span></div>
      </div>
    </Shell>
  );
}
