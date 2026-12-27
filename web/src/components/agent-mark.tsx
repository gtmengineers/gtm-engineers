// One mark per agent: a gradient tile in the agent's tint with its own white glyph, or the glyph alone.
// Solid glyphs, 20px in the sidebar, 28–32px in headers and on Home.
import { AGENT_GLYPHS, type AgentKey } from "./agent-glyphs";

export const AGENT_KEYS: AgentKey[] = ["search", "social", "newsletter", "outbound", "creatives", "pr", "abm", "ads", "app"];
const isAgent = (a: string): a is AgentKey => (AGENT_KEYS as string[]).includes(a);

export function AgentMark({ agent, size = 20, variant = "tile", title, muted }: { agent: string; size?: number; variant?: "tile" | "glyph"; title?: string; muted?: boolean }) {
  const key: AgentKey = isAgent(agent) ? agent : "search";
  const tint = `var(--ag-${key})`;
  const a11y = title ? { role: "img" as const, "aria-label": title } : { "aria-hidden": true };
  if (variant === "glyph")
    return <svg className="amglyph" width={size} height={size} viewBox="0 0 24 24" style={{ color: tint }} {...a11y} dangerouslySetInnerHTML={{ __html: AGENT_GLYPHS[key] }} />;
  // The glyph fills ~60% of the tile; radius ~0.3 of the size (6px at 20).
  const g = Math.round(size * 0.6);
  return (
    <span className={`amark${muted ? " muted" : ""}`} style={{ width: size, height: size, borderRadius: Math.round(size * 0.3), ["--tint" as string]: tint }} {...a11y}>
      <svg width={g} height={g} viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: AGENT_GLYPHS[key] }} />
    </span>
  );
}
