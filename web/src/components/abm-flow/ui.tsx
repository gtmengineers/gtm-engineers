"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Small pieces every ABM screen shares, built on the app's own kit. The page header is
// components/ui PageHeader; stages are the app's status dot in the stage's color; logos are the app's Favicon; sources
// are the app's Glyph; the account header is the shared account page's (abm-account.tsx: back link, logo, name, links,
// then the chips row and underlined tabs).
import Link from "next/link";
import { usePathname } from "next/navigation";
import { createContext, useContext, type ReactNode } from "react";
import { Favicon } from "@/components/datatable";
import { Icon } from "@/components/icons";
import { Glyph, PageHeader } from "@/components/ui";
import {
  ROLES, SOURCES, STAGE_LABEL, STAGE_RULE, STAGE_TINT, daysInStage, isStuck, rolesFilled,
  type Account, type SourceKey, type Stage,
} from "@/lib/abm-flow";
import { unseen } from "@/lib/abm-flow-store";

/** A stage: the app's status dot, in the stage's color, with its rule on hover. */
export function StagePill({ s, days, warn }: { s: Stage; days?: number; warn?: boolean }) {
  return (
    <span className="status" title={tx(STAGE_RULE[s])}>
      <i style={{ background: STAGE_TINT[s] }} />{tx(STAGE_LABEL[s])}
      {days !== undefined && <span className={warn ? "warnt small" : "dim small"}>{t(" · {days} d", { days })}</span>}
    </span>
  );
}
/** Buying roles with a person: the shared committee cell (five dots, "n of 5"). */
export function Cov({ a }: { a: Account }) {
  const k = rolesFilled(a);
  return <span className="abmcov" title={t("Buying roles with a named person: {k} of {length}", { k, length: ROLES.length })}><span className="abmdots">{ROLES.map((r) => <i key={r} className={a.people.some((p) => p.role === r) ? "on" : ""} />)}</span><span className={k < 3 ? "warnt" : ""}>{t("{k} of {length}", { k, length: ROLES.length })}</span></span>;
}
export const Av = ({ name, lg, miss }: { name: string; lg?: boolean; miss?: boolean }) => <span className="ob-av" style={lg ? { width: 32, height: 32 } : undefined} title={name}>{miss ? "?" : name.replace(/\./g, "").split(/\s+/).map((x) => x[0]).join("").slice(0, 2).toUpperCase()}</span>;
export const Logo = ({ a, size = 16 }: { a: { domain: string; name: string }; size?: number }) => <Favicon domain={a.domain} name={a.name} size={size} />;
/** Where a finding or signal came from: the app's Glyph with the source's icon. */
const SRC_LOOK: Record<SourceKey, [string, string]> = { web: ["globe", "var(--n600)"], li: ["user", "#0a66c2"], person: ["user", "var(--acc)"], ig: ["image", "#c13584"], jobs: ["building", "var(--ok)"], news: ["file", "#a16207"], ads: ["megaphone", "#be185d"], reviews: ["chat", "#e5683c"], media: ["video", "#c4302b"] };
export function Src({ k, sm }: { k: SourceKey; sm?: boolean }) {
  const s = SOURCES.find((x) => x.key === k)!; const [ic, tint] = SRC_LOOK[k] ?? ["globe", "var(--n600)"];
  return <span title={tx(s.label)}><Glyph icon={ic} tint={tint} size={sm ? 22 : 28} /></span>;
}
/** Every signal checkable at its source. Nothing when there's no link. */
export const SourceLink = ({ url }: { url?: string }) => url && /^https?:\/\//.test(url) ? <a className="lnk small" href={url} target="_blank" rel="noopener noreferrer" onClick={(e) => e.stopPropagation()} style={{ whiteSpace: "nowrap" }}>{t("View source ↗")}</a> : null;
/** Who a next step belongs to: the app's tag. */
export const Who = ({ k, children }: { k: "s" | "m" | "a"; children: ReactNode }) => <span className={`tag ${k === "s" ? "good" : k === "m" ? "acc" : "mute"}`} style={{ marginRight: 8 }}>{children}</span>;

export function StuckOrDays({ a }: { a: Account }) {
  return isStuck(a) ? <span className="tag warn" title={t("30 days without moving: on the weekly review")}>{t("Stuck · {value} d", { value: daysInStage(a) })}</span> : <span className="small dim">{t("{value} d", { value: daysInStage(a) })}</span>;
}
export const Prio = ({ p }: { p?: string }) => p ? <span className={`tag ${p === "1:1" ? "acc" : "mute"}`} title={p === "1:1" ? t("Full program: own page, 1:1 ads, a plan per buyer") : p === "1:few" ? t("Own page from research, ads shared by industry") : t("Stage plays and the shared page")}>{p}</span> : <span className="dim">–</span>;

export type AcctTab = "overview" | "journey" | "research" | "buying" | "ads" | "assets" | "activity";
/** The shared account page's header (abm-account.tsx): back, logo, name, links; the chips row; the underlined tabs. */
export function AccountHead({ a, tab, onTab, actions }: { a: Account; tab: AcctTab; onTab: (itemText: AcctTab) => void; actions?: ReactNode }) {
  const n = unseen(a);
  const tabs: [AcctTab, string, ReactNode][] = [
    ["overview", t("Stage"), null], ["research", t("Research"), n ? <span className="dim"> {t("{n} new", { n })}</span> : null],
    ["buying", t("Buying group"), <span key="c" className="dim"> {rolesFilled(a)}/{ROLES.length}</span>], ["activity", t("Activity"), null], ["assets", t("Assets"), null], ["ads", t("Ads"), null],
  ];
  return (
    <>
      <PageHeader back={["/abm/accounts", t("Target accounts")]} icon={<Favicon domain={a.domain} name={a.name} size={40} />} title={a.name}
        sub={<span className="acctsub">{[a.industry, a.employees ? tn(a.employees, "{count} person", "{count} people") : "", a.place].filter((x) => x && x !== "–").join(" · ")}<span className="dim"> · </span><a href={`https://${a.domain}`} target="_blank" rel="noopener noreferrer">{a.domain}<Icon name="out" size={11} /></a></span>}
        actions={actions} />
      <div className="acctchips">
        <Prio p={a.priority} />
        <StagePill s={a.stage} days={daysInStage(a)} warn={isStuck(a)} />
        <span className="acctowner"><span className="dim small">{t("Owner")}</span> {a.owner}</span>
      </div>
      <div className="tabs" role="tablist" style={{ marginBottom: 16 }}>{tabs.map(([k, l, x]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => onTab(k)}>{tx(l)}{x}</button>)}</div>
    </>
  );
}

/** One screen: the app's page header (title, one line under it, actions on the right), then the page. */
/** Inside Settings, each tab renders without its own page header (one header, chips, the tab). */
export const BareFrame = createContext(false);
export function Frame({ title, sub, actions, children, back, tabs }: { title: string; sub?: ReactNode; actions?: ReactNode; children: ReactNode; wide?: boolean; back?: [string, string]; tabs?: keyof typeof AREAS }) {
  const bare = useContext(BareFrame);
  if (bare) return <div className="col" style={{ gap: 16 }}>{(sub || actions) && <div className="spread"><span className="small dim">{sub}</span>{actions && <span className="row">{actions}</span>}</div>}{children}</div>;
  return <div className="abmp"><PageHeader title={tx(tabs ? AREAS[tabs].title : title)} sub={sub} actions={actions} back={back ? [back[0], tx(back[1])] : undefined} />{tabs && <AreaTabs area={tabs} />}{children}</div>;
}
/** The ABM sidebar's homes: Campaigns holds Pages and Creatives; Results holds Command Center and Stage changes.
 *  Each is still its own address, so old links work; the tabs just put them under one sidebar item. */
const AREAS = {
  campaigns: { title: msg("Campaigns"), tabs: [["/abm/ads", msg("Campaigns")], ["/abm/pages", msg("Pages")], ["/abm/creatives", msg("Creatives")]] },
  results: { title: msg("Results"), tabs: [["/abm/results", msg("Overview")], ["/abm/command", msg("Command Center")], ["/abm/changes", msg("Stage changes")]] },
} as const;
export function AreaTabs({ area }: { area: keyof typeof AREAS }) {
  const path = usePathname();
  return <nav className="tabs abmarea" aria-label={tx(AREAS[area].title)}>{AREAS[area].tabs.map(([href, label]) => { const on = path === href || path.startsWith(`${href}/`); return <Link key={href} href={href} className={on ? "on" : ""} aria-current={on ? "page" : undefined}>{tx(label)}</Link>; })}</nav>;
}
/** A table in the app's table card. */
export const TCard = ({ children }: { children: ReactNode }) => <div className="tcard">{children}</div>;
export const NameCell = ({ a, href, size = 16 }: { a: Account; href?: string; size?: number }) => <span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo a={a} size={size} />{href ? <Link className="lnk" href={href}>{a.name}</Link> : <b>{a.name}</b>}</span>;
