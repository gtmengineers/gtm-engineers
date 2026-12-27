"use client";
// "Your turn" on an agent's Overview: what needs you as rows right under the picture cards, each with
// the one button that does it, so both sit on the first screen. The first row's button is the page's blue button; the
// rest are plain. Shows 3, then "Show N more"; "Open board" for the whole list.
import Link from "next/link";
import { useState } from "react";
import { Icon } from "@/components/icons";
import { Glyph } from "@/components/ui";
import { useYourTurn, type TurnItem } from "@/lib/your-turn";
import type { WaitAgent } from "@/lib/waiting";
import { AgentMark } from "@/components/agent-mark";

export const AGENT_NAME: Record<WaitAgent, string> = { search: "Search & AI", social: "LinkedIn", newsletter: "Newsletter", outbound: "Outbound", creatives: "Creatives", pr: "PR & Media", abm: "ABM" };

export function useTurnItems(agent?: WaitAgent, skip?: string[]): TurnItem[] {
  return useYourTurn(agent).filter((x) => !skip?.some((k) => x.id === k || x.id.startsWith(`${k}:`)));
}

/** The one "Your turn" list: every agent's Overview passes its agent; workspace Home passes none and
 *  gets every agent's items, each with the agent's mark and name. Same items and count as the Board and the top bar. */
export function TurnList({ agent, max = 3, skip, primary = true, title = "Your turn" }: { agent?: WaitAgent; max?: number; skip?: string[]; primary?: boolean; title?: string }) {
  const items = useTurnItems(agent, skip);
  const [all, setAll] = useState(false);
  if (!items.length) return null;
  const shown = all ? items : items.slice(0, max);
  const mins = Math.max(1, Math.round(items.reduce((a, x) => a + x.mins, 0)));
  return (
    <section className="tl" aria-label={title}>
      <style>{`
.tl { background: var(--n0); border-radius: var(--r-lg); box-shadow: 0 0 0 1px var(--n200); margin: 0 0 32px; overflow: hidden; }
.tl-head { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; border-bottom: 1px solid var(--line); }
.tl-head b { font-size: 14px; font-weight: 600; }
.tl-board { display: inline-flex; align-items: center; gap: 2px; font-size: 13px; color: var(--acc); text-decoration: none; font-weight: 500; }
.tl-row { display: flex; align-items: center; gap: 12px; padding: 9px 16px; border-bottom: 1px solid var(--line); min-height: 50px; }
.tl-main { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 10px; overflow: hidden; white-space: nowrap; }
.tl-title { flex: 0 1 auto; color: var(--ink); text-decoration: none; font-size: 14px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.tl-title:hover { color: var(--acc); text-decoration: underline; } .tl-title.hot { color: #b4530a; }
.tl-sub { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; font-size: 13px; color: var(--n500); }
.tl-foot { display: flex; align-items: center; justify-content: space-between; padding: 10px 16px; }
.tl-row:last-child { border-bottom: 0; }
@media (max-width: 640px) { .tl-row { flex-wrap: wrap; } .tl-main { flex-basis: calc(100% - 40px); white-space: normal; } }
`}</style>
      <div className="tl-head"><b>{title}</b><Link href={agent ? `/board?agent=${agent}&col=you` : "/board?col=you"} className="tl-board">Open board<Icon name="chevron" size={14} /></Link></div>
      {shown.map((x, i) => (
        <div key={x.id} className="tl-row">
          {agent ? <Glyph icon={x.icon} tint={`var(--ag-${agent})`} size={26} /> : <AgentMark agent={x.agent} size={24} />}
          <span className="tl-main"><Link href={x.href} className={`tl-title ${x.urgent ? "hot" : ""}`}>{x.title}</Link>{agent ? (x.tag || x.sub) && <span className="tl-sub" title={x.sub}>{x.tag ?? x.sub}</span> : <span className="tl-sub" title={x.sub}>{AGENT_NAME[x.agent]}</span>}</span>
          <Link href={x.href} className={`btn small ${primary && i === 0 ? "primary" : ""}`}>{x.verb}</Link>
        </div>))}
      {(items.length > max || items.length > 1) && <div className="tl-foot">
        {items.length > max ? <button className="linkbtn small" aria-expanded={all} onClick={() => setAll(!all)}>{all ? "Show fewer" : `Show ${items.length - max} more`}</button> : <span />}
        <span className="small dim">About {mins} minute{mins === 1 ? "" : "s"} in all</span>
      </div>}
    </section>
  );
}
