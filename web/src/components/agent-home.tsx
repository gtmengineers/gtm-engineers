"use client";
// One home for every agent: what needs you in a sentence, each waiting item as a row with the one button that does it,
// then the ways to start something as cards.
import Link from "next/link";
import { useState, type ReactNode } from "react";
import { Icon } from "@/components/icons";
import { AgentMark } from "@/components/agent-mark";
import { useYourTurn } from "@/lib/your-turn";
import type { WaitAgent } from "@/lib/waiting";
import { useFirstName } from "@/components/first-name";

/** "Ana, 3 things in Creatives need you" / "Creatives is all caught up", with how long it takes and the page's action. */
export function AgentHomeHead({ agent, name, actions, clear, extra, count, idle }: { agent: WaitAgent | "home"; name: string; actions?: ReactNode; clear?: string; extra?: ReactNode; count?: number; idle?: string }) {
  const items = useYourTurn(agent === "home" ? undefined : agent);
  const who = useFirstName();
  const n = count ?? items.length, mins = count != null ? Math.max(items.reduce((a, x) => a + x.mins, 0), count * 2) : items.reduce((a, x) => a + x.mins, 0);
  const title = n
    ? <>{who ? `${who}, ` : ""}{n} {n === 1 ? "thing" : "things"}{agent === "home" ? "" : ` in ${name}`} {n === 1 ? "needs" : "need"} you</>
    : idle ? <>{idle}</> : <>{agent === "home" ? `${who ? `${who}, n` : "N"}othing needs you right now` : `${name} is all caught up`}</>;
  return (
    <header className="ah-head">
      <div className="ah-title">
        {agent !== "home" && <AgentMark agent={agent} size={28} />}
        <div><h1>{title}</h1><p>{n ? `About ${Math.max(1, Math.round(mins))} minute${mins > 1.5 ? "s" : ""}` : clear ?? "Your agents keep working; new things show up here."}{extra ? <> · {extra}</> : null}</p></div>
      </div>
      {actions && <div className="ah-acts">{actions}</div>}
    </header>
  );
}

// "Your turn" lives in components/turn-list.tsx: one list for Home and every agent Overview.

export type StartCard = { href: string; icon: string; label: string; line: string; soon?: boolean; badge?: number; img?: string; cta?: string };
/** Labels that open a place to look rather than start something: their button says "Open". */
const LOOK = /library|viral|plan$|schedule|visibility|engage|reports|audience|drafts|journalists|listed/i;
/** The ways to start something: a picture card with one button, the same on every agent. A real picture where there is
 *  one, else the agent's color with its icon on a tile. */
export function StartCards({ items, agent, title = "Start something", max = 5 }: { items: StartCard[]; agent?: WaitAgent; title?: string; max?: number }) {
  const tint = agent ? `var(--ag-${agent})` : "var(--acc)";
  const [all, setAll] = useState(false);
  const [broken, setBroken] = useState<Record<string, boolean>>({});
  const shown = all ? items : items.slice(0, max);
  return (
    <section className="ah-sec" aria-label={title}>
      <div className="ah-lab"><h2>{title}</h2>{items.length > max && <button className="linkbtn small" aria-expanded={all} onClick={() => setAll(!all)}>{all ? "Show fewer" : `Show ${items.length - max} more`}</button>}</div>
      <ul className="ah-grid">{shown.map((a) => (
        <li key={a.href + a.label} className="ah-tc">
          <Link href={a.soon ? "#" : a.href} className={`ah-tclink ${a.soon ? "soon" : ""}`} aria-disabled={a.soon}>
            <span className="ah-tcpic ah-scpic" style={{ ["--t" as string]: tint }}>
              {a.img && !broken[a.href] ? <img src={a.img} alt="" onError={() => setBroken((b) => ({ ...b, [a.href]: true }))} /> : <span className="ah-clay"><span className="ah-claytile"><Icon name={a.icon} size={26} /></span><span className="ah-clayshadow" /></span>}
              {a.soon ? <span className="ah-tctag">Soon</span> : a.badge ? <span className="ah-tctag hot">{a.badge} new</span> : null}
            </span>
            <span className="ah-tcbody"><b>{a.label}</b><small title={a.line}>{a.line}</small><span className="ah-go">{a.cta ?? (LOOK.test(a.label) ? "Open" : "Start")}</span></span>
          </Link>
        </li>))}
      </ul>
    </section>
  );
}
