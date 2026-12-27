"use client";
// The page kit. Every page is built from these, so pages read the same way:
// a header (title, one short line, actions), sections with a small heading, lists of rows, stat tiles and empty states.
// Words: a title says what the thing is; a row says what it is and its state; detail goes in a hover or the next page.
import Link from "next/link";
import { useRouter } from "next/navigation";
import type { ReactNode } from "react";
import { Icon } from "./icons";

export function PageHeader({ title, sub, actions, back, icon }: { title: ReactNode; sub?: ReactNode; actions?: ReactNode; back?: [string, string]; icon?: ReactNode }) {
  return (
    <header className="ph">
      {back && <Link className="phback" href={back[0]}><Icon name="back" size={14} />{back[1]}</Link>}
      <div className="phrow">
        <div className="row" style={{ gap: 12, flexWrap: "nowrap", minWidth: 0 }}>{icon}<div style={{ minWidth: 0 }}><h1>{title}</h1>{sub && <div className="phsub">{sub}</div>}</div></div>
        {actions && <div className="row phact">{actions}</div>}
      </div>
    </header>
  );
}

export function Section({ title, action, children, flush }: { title?: ReactNode; action?: ReactNode; children: ReactNode; flush?: boolean }) {
  return (
    <section className={`sec ${flush ? "flush" : ""}`}>
      {(title || action) && <div className="sechead"><h2>{title}</h2>{action}</div>}
      {children}
    </section>
  );
}

/** A list in a bordered box; each Row is one line: icon, title, meta under it, then whatever sits on the right. */
export function List({ children }: { children: ReactNode }) { return <div className="lst">{children}</div>; }
export function Row({ icon, title, meta, right, href, onClick, muted, newTab }: { icon?: ReactNode; title: ReactNode; meta?: ReactNode; right?: ReactNode; href?: string; onClick?: () => void; muted?: boolean; newTab?: boolean }) {
  const body = <>{icon && <span className="lic">{icon}</span>}<span className="lmain"><span className="ltitle">{title}</span>{meta && <span className="lmeta">{meta}</span>}</span>{right && <span className="lright" onClick={(e) => e.stopPropagation()}>{right}</span>}</>;
  const router = useRouter();
  const cls = `lrow ${href || onClick ? "click" : ""} ${muted ? "muted" : ""}`;
  // A div, not a link: rows hold their own buttons and links, and links can't nest.
  return <div className={cls} role={href ? "link" : undefined} tabIndex={href ? 0 : undefined} onClick={href ? () => (newTab ? window.open(href, "_blank") : router.push(href)) : onClick} onKeyDown={href ? (e) => { if (e.key === "Enter") (newTab ? window.open(href, "_blank") : router.push(href)); } : undefined}>{body}</div>;
}

export function Stat({ label, value, note, tone, href }: { label: string; value: ReactNode; note?: ReactNode; tone?: "good" | "bad"; href?: string }) {
  const body = <><span className="stl">{label}</span><span className="stv">{value}</span>{note && <span className={`stn ${tone ?? ""}`}>{note}</span>}</>;
  return href ? <Link href={href} className="stat click">{body}</Link> : <div className="stat">{body}</div>;
}
export const Stats = ({ children }: { children: ReactNode }) => <div className="stats">{children}</div>;

export function Empty({ icon = "inbox", title, text, action }: { icon?: string; title: string; text?: ReactNode; action?: ReactNode }) {
  return <div className="empty"><span className="emicon"><Icon name={icon} size={20} /></span><b>{title}</b>{text && <span className="dim small">{text}</span>}{action && <div style={{ marginTop: 8 }}>{action}</div>}</div>;
}

/** A small tinted square with an icon: agents, play types, kinds of work. */
export function Glyph({ icon, tint = "var(--acc)", size = 28 }: { icon: string; tint?: string; size?: number }) {
  return <span className="glyph" style={{ width: size, height: size, color: tint, background: `color-mix(in srgb, ${tint} 12%, white)` }}><Icon name={icon} size={Math.round(size * .55)} /></span>;
}

/** Status as a dot and a word, not a filled pill. */
export function Status({ tone, children }: { tone: "good" | "warn" | "bad" | "acc" | "mute"; children: ReactNode }) {
  return <span className={`status ${tone}`}><i />{children}</span>;
}

/** Agent tints as hex, only for places CSS variables can't reach (the browser-tab icon SVG). Mirrors --ag-* in globals.css. */
export { AGENT_TINT_HEX as AGENT_HEX } from "./agent-glyphs";
/** Each agent's name, tint and mark. `icon` names the agent's own glyph in the icon set; for the agent's
 *  identity (headers, tiles, sidebar) render <AgentMark agent={key} />. */
export const AGENT_LOOK: Record<string, { icon: string; tint: string; name: string; mark: string }> = {
  search: { icon: "agent-search", tint: "var(--ag-search)", name: "Search & AI", mark: "search" },
  social: { icon: "agent-social", tint: "var(--ag-social)", name: "LinkedIn", mark: "social" },
  newsletter: { icon: "agent-newsletter", tint: "var(--ag-newsletter)", name: "Newsletter", mark: "newsletter" },
  outbound: { icon: "agent-outbound", tint: "var(--ag-outbound)", name: "Outbound", mark: "outbound" },
  creatives: { icon: "agent-creatives", tint: "var(--ag-creatives)", name: "Creatives", mark: "creatives" },
  pr: { icon: "agent-pr", tint: "var(--ag-pr)", name: "PR & Media", mark: "pr" },
  abm: { icon: "agent-abm", tint: "var(--ag-abm)", name: "ABM", mark: "abm" },
  ads: { icon: "agent-ads", tint: "var(--ag-ads)", name: "Ads", mark: "ads" },
  app: { icon: "agent-app", tint: "var(--ag-app)", name: "App growth", mark: "app" },
};

/** Everything an agent can do, one tile per action, each opening its own page. Icon, verb, one short line. */
export type Action = { href: string; icon: string; label: string; line: string; badge?: ReactNode; soon?: boolean };
export function Actions({ items, tint = "var(--acc)" }: { items: Action[]; tint?: string }) {
  return (
    <div className="actgrid">{items.map((a) => (
      <Link key={a.href + a.label} href={a.soon ? "#" : a.href} className={`act ${a.soon ? "soon" : ""}`} aria-disabled={a.soon}>
        <span className="spread" style={{ alignItems: "flex-start" }}><Glyph icon={a.icon} tint={tint} size={30} />{a.soon ? <span className="tag mute">Soon</span> : a.badge ? <span className="tag acc">{a.badge}</span> : null}</span>
        <b>{a.label}</b><span className="small dim">{a.line}</span>
      </Link>
    ))}</div>
  );
}

/** One slim line at the top of Home and every agent overview: "4 waiting on you · Posts 2 · Issues 1 · Open board",
 *  or a quiet "Nothing waiting". */
export function WaitingBar({ total, parts, href, noun = "waiting on you", go = "Open board", none = "Nothing waiting on you" }: { total: number; parts: { label: string; n: number; tint?: string }[]; href: string; noun?: string; go?: string; none?: string }) {
  if (!total) return <Link href={href} className="waitbar calm"><Icon name="check2" size={14} /><span>{none}</span><span className="grow" /><span className="waitgo">{go}<Icon name="chevron" size={12} /></span></Link>;
  return (
    <Link href={href} className="waitbar">
      <span className="waitn">{total}</span><b>{noun}</b>
      {parts.length > 1 && parts.map((p) => <span key={p.label} className="waitpart">{p.tint && <i style={{ background: p.tint }} />}{p.label} {p.n}</span>)}
      <span className="grow" /><span className="waitgo">{go}<Icon name="chevron" size={12} /></span>
    </Link>
  );
}

/** The agent's main actions as one compact row, right under the WaitingBar on every overview. */
export function ActionRow({ items, tint = "var(--acc)" }: { items: Action[]; tint?: string }) {
  return (
    <nav className="actrow" aria-label="Actions">{items.map((a) => (
      <Link key={a.href + a.label} href={a.soon ? "#" : a.href} className={`actchip ${a.soon ? "soon" : ""}`} aria-disabled={a.soon} title={a.line}>
        <span className="actic" style={{ color: tint }}><Icon name={a.icon} size={15} /></span>{a.label}{a.soon ? <span className="tag mute">Soon</span> : a.badge ? <span className="tag acc">{a.badge}</span> : null}
      </Link>
    ))}</nav>
  );
}

// ---- loading, progress and errors: one look everywhere -----------------------------------------------------------
/** A gray shimmer block. */
export const Skel = ({ w = "100%", h = 12, r = 6 }: { w?: number | string; h?: number; r?: number }) => <span className="skelb" style={{ width: w, height: h, borderRadius: r }} />;
/** A metrics strip while loading. */
export function SkelStrip({ n = 4 }: { n?: number }) {
  return <div className="mstrip">{Array.from({ length: n }, (_, i) => <div key={i} className="mcell"><Skel w={70} h={10} /><Skel w={90} h={22} /><Skel w={60} h={10} /></div>)}</div>;
}
/** A table while loading: a header and gray rows. */
export function SkelTable({ rows = 5, cols = 5 }: { rows?: number; cols?: number }) {
  return (
    <div className="tcard"><table className="dt ah"><thead><tr>{Array.from({ length: cols }, (_, i) => <th key={i}><Skel w={i ? 50 : 90} h={10} /></th>)}</tr></thead>
      <tbody>{Array.from({ length: rows }, (_, r) => <tr key={r}>{Array.from({ length: cols }, (_, c) => <td key={c}><Skel w={c ? 40 + ((r * 7 + c * 13) % 30) : 140 + ((r * 31) % 80)} h={11} /></td>)}</tr>)}</tbody></table></div>
  );
}
/** A chart while loading. */
export const SkelChart = ({ h = 200 }: { h?: number }) => <div className="card skelchart" style={{ height: h }}><Skel w="100%" h={h - 48} r={8} /></div>;
/** What's happening while it loads, and roughly how long. */
export const Working = ({ children }: { children: ReactNode }) => <div className="working"><span className="spin" />{children}</div>;
/** Steps of a background job, each pending / running / done / failed. */
export function StepLine({ steps }: { steps: [string, "wait" | "run" | "done" | "fail"][] }) {
  return <span className="stepline">{steps.map(([l, st]) => <span key={l} className={st}>{st === "done" ? <Icon name="check2" size={11} /> : st === "run" ? <span className="spin" /> : st === "fail" ? <Icon name="x" size={11} /> : <i />}{l}</span>)}</span>;
}
/** Something failed: one red line under the part that failed, and a way to try again. */
export function ErrorLine({ children, onRetry }: { children: ReactNode; onRetry?: () => void }) {
  return <div className="errline"><Icon name="info" size={14} /><span className="grow">{children}</span>{onRetry && <button className="btn small" onClick={onRetry}>Try again</button>}</div>;
}

/** Multi-select as chips that look like checkboxes: segmented chips read as "pick one"; these show a tick box so
 *  "pick any" is obvious. */
export function CheckChips<T extends string>({ options, value, onChange, label }: { options: { value: T; label: ReactNode; icon?: ReactNode; hint?: string }[]; value: T[]; onChange: (v: T[]) => void; label?: string }) {
  return (
    <div className="checkchips" role="group" aria-label={label}>
      {options.map((o) => {
        const on = value.includes(o.value);
        return (
          <button key={o.value} type="button" role="checkbox" aria-checked={on} title={o.hint} className={`checkchip${on ? " on" : ""}`} onClick={() => onChange(on ? value.filter((x) => x !== o.value) : [...value, o.value])}>
            <span className="checkbox" aria-hidden>{on && <Icon name="check2" size={11} />}</span>{o.icon}<span>{o.label}</span>
          </button>
        );
      })}
    </div>
  );
}
