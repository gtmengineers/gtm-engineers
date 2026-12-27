"use client";
import { newSearchOn } from "@/lib/new-search";
import { helpers as storeHelpers } from "@/lib/store";
// The setup chat: one screen of fixed questions with chips and free text, in place of the form screens.
// Website → what we read → who you sell to (one or more ICPs, editable cards) → competitors → agents → your AI. Nothing
// here asks an AI to write (the customer's AI may not be connected yet): the ICP split is plain code (lib/icp-split.ts).
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import { isLive, walletOn } from "@/lib/mode";
import { flushState } from "@/lib/state-sync";
import { act, useStore } from "@/lib/store";
import { changeMarket, followSiteRead } from "@/lib/site-read-client";
import { COUNTRY_NAMES, languageOf } from "@/lib/countries";
import { normalizeSiteUrl, safeHttpUrl, stepLine } from "@/lib/site-read";
import { ICP_COUNTRIES, ICP_INDUSTRIES, ICP_SIZES, shortIcpName, sizeLabel, splitIcps } from "@/lib/icp-split";
import type { AgentId, Onboard } from "@/lib/types";
import { Favicon } from "@/components/datatable";
import { logoSrc } from "@/components/brand-logo";
import { AGENT_LOOK } from "@/components/ui";
import { AgentMark } from "@/components/agent-mark";
import { Icon } from "@/components/icons";
import { AIConnect, aiLater } from "@/components/ai-connect";
import { useAI } from "@/lib/ai-connections";
import { gtm, useGtm } from "@/lib/gtm";
import { track } from "@/lib/analytics";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

export type Setup = "search" | "social" | "newsletter" | "outbound" | "creatives" | "pr" | "abm";
// PR & Media is demo only, so live onboarding doesn't offer it.
export const SETUP_AGENTS: Setup[] = isLive() ? ["outbound", "abm", "search", "social", "newsletter", "creatives"] : ["outbound", "abm", "search", "social", "newsletter", "creatives", "pr"];
export const WHAT: Record<Setup, string> = {
  search: "Pages that rank on Google and get named in AI answers",
  social: "Posts for your founder, team and company page",
  newsletter: "An issue to your list on a schedule",
  outbound: "Finds accounts that fit and drafts the first message",
  creatives: "On-brand images for posts, emails and ads",
  pr: "Pitches journalists and podcasts, and gets you listed",
  abm: "Works your target accounts: signals, plays, pages and LinkedIn ads",
};
export const DEFAULTS: NonNullable<Onboard["answers"]> = {
  search: { pace: 9 }, social: { who: ["founder", "page"], perWeek: 3 }, newsletter: { every: "Every 2 weeks", list: "Your customer list" },
  outbound: { icp: "", perWeek: 50 }, creatives: { where: ["linkedin", "meta"] }, pr: { aims: ["press", "listings"] }, abm: { accounts: 30, plays: ["pricing", "champion", "multi", "ads"] },
};

/** One clear line when the website read can't run: the wallet, not connected, or the site itself. */
export function readFailLine(error: string | undefined, domain: string | undefined) {
  if (error && /credit|wallet/i.test(error)) return "Reading your site needs money in your wallet ($49 to start, used at cost). Add money, then read it again, or fill these in yourself.";
  if (error && /isn't connected/i.test(error)) return "Reading websites isn't switched on yet. Fill these in yourself.";
  return `We couldn't read ${domain ?? "your site"}. Check the address, or fill these in yourself.`;
}

/** The read's steps with real counts ("Reading 9 of 14 pages…"), shown until everything has landed. */
export function ReadSteps() {
  const s = useStore(); const r = s.siteRead;
  if (!r) return s.readingSite ? <span className="row small dim" style={{ gap: 8 }}><span className="spin" />Reading your site…</span> : null;
  if (r.status === "done") return null;
  return (
    <div className="obsteps" aria-live="polite">
      {r.steps.map((x) => <span key={x.key} className={`obstep ${x.state}`}>
        {x.state === "running" ? <span className="spin" /> : x.state === "done" ? <Icon name="check2" size={12} /> : x.state === "failed" ? <Icon name="x" size={12} /> : <span className="obdot" />}
        {stepLine(x)}
      </span>)}
    </div>
  );
}

/** Finish onboarding: every picked agent starts on its defaults. If the site is still being read, they go in anyway
 * and the read carries on (no reload, so it keeps filling in).
 */
export function finishOnboarding(o: Onboard, read: boolean, push: (href: string) => void) {
  const picked = (o.agents ?? []).filter((a): a is Setup => (SETUP_AGENTS as AgentId[]).includes(a));
  for (const a of picked) if (!o.answers?.[a]) act.setOnboardAnswer(a, (a === "outbound" ? { ...DEFAULTS.outbound!, icp: o.buyersText ?? "" } : DEFAULTS[a]) as never);
  track("onboarding_done", { agents: picked.length, site_read: read, icps: o.icps?.length ?? 0 });
  act.finishOnboarding(); if (read) gtm.finishFirstRun();
  // Save first, or the reload loads the old copy. Still reading: move in-app so the read keeps going.
  // Search picked and New Search on: the first stop is the Search agent's chat (a full load: its own look).
  const toSearch = picked.includes("search" as Setup) && newSearchOn(storeHelpers.state());
  void flushState().then(() => (toSearch ? location.assign("/agent/search") : read ? location.assign("/home") : push("/home")));
}

type Stage = NonNullable<Onboard["chat"]>;
const ORDER: Stage[] = ["website", "company", "buyers", "icps", "competitors", "agents", "ai"];
export const CHAT_PHASES: [string, Stage[]][] = [["Website", ["website"]], ["Company", ["company"]], ["Buyers", ["buyers", "icps"]], ["Competitors", ["competitors"]], ["Agents", ["agents"]], ["Your AI", ["ai"]]];
/** Where the chat is: saved, else worked out from what's there (older setups land on the right question). */
export function chatStage(s: ReturnType<typeof useStore>): Stage {
  const o = s.onboard ?? {};
  if (o.chat) return o.chat;
  return s.siteRead || s.context ? "company" : "website";
}
/** Move the chat; the old setup step follows so the demo's found competitors and prompts still arrive. */
export function goChat(stage: Stage) {
  act.setOnboard({ chat: stage });
  act.goSetup(stage === "website" ? "website" : stage === "competitors" ? "competitors" : stage === "agents" ? "agents" : stage === "ai" ? "ai" : "found");
}

const Us = ({ children }: { children: ReactNode }) => <div className="obus">{children}</div>;
const Me = ({ children, onChange }: { children: ReactNode; onChange?: () => void }) => (
  <div className="obme"><span>{children}</span>{onChange && <button type="button" className="obchange" onClick={onChange} title="Change this answer">Change</button>}</div>
);

export function SetupChat() {
  const s = useStore(); const g = useGtm(); const o = s.onboard ?? {}; const c = s.context;
  const stage = chatStage(s); const at = ORDER.indexOf(stage);
  const past = (x: Stage) => ORDER.indexOf(x) < at;
  // The brand (logo, colors, tone) and the first plan's starters are built from the site as soon as it's read.
  useEffect(() => { if (c && g.firstRun.stage === "idle") gtm.makeFirstRun(); }, [c, g.firstRun.stage]);
  useEffect(() => { track("onboarding_step", { step: stage }); }, [stage]);   // where people stop
  // The newest question in view.
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => { if (at > 0) end.current?.scrollIntoView({ behavior: "smooth", block: "start" }); }, [at]);
  const domain = c?.site ?? s.siteRead?.domain ?? "";
  const agents = (o.agents ?? []).filter((a): a is Setup => (SETUP_AGENTS as AgentId[]).includes(a));
  const comps = s.competitors.filter((x) => x.on);
  const box = (x: Stage, node: ReactNode) => <div key={x} ref={x === stage ? end : undefined} className="obturn">{node}</div>;
  return (
    <div className="obchat" aria-live="polite">
      {box("website", <>
        <Us>Hi! What&apos;s your website? We&apos;ll read it while we talk.</Us>
        {past("website") ? <Me onChange={() => goChat("website")}>{domain}</Me> : <WebsiteAsk />}
      </>)}
      {at >= 1 && box("company", <>
        <Us>{c ? <>We read <b>{domain}</b>. Here&apos;s what we found; change anything that&apos;s off.</> : <>Reading <b>{domain}</b>…</>}</Us>
        {past("company") && c ? <Me onChange={() => goChat("company")}>{[c.company, c.offerings.slice(0, 3).join(", "), c.country].filter(Boolean).join(" · ")}</Me> : <CompanyAsk />}
      </>)}
      {at >= 2 && box("buyers", <>
        <Us>Who do you sell to? Several kinds of buyer is fine.</Us>
        {past("buyers") ? <Me onChange={() => goChat("buyers")}>{o.buyersText ?? c?.buyers}</Me> : <BuyersAsk />}
      </>)}
      {at >= 3 && box("icps", <>
        <Us>{(o.icps?.length ?? 0) === 1 ? "That's one ICP." : `That's ${o.icps?.length ?? 0} ICPs.`} Check each one; change anything that&apos;s off.</Us>
        {past("icps") ? <Me onChange={() => goChat("icps")}>{(o.icps ?? []).map((x) => x.name).join(" · ")}</Me> : <IcpsAsk />}
      </>)}
      {at >= 4 && box("competitors", <>
        <Us>Who do you compete with? Tick the ones we found, or add any.</Us>
        {past("competitors") ? <Me onChange={() => goChat("competitors")}>{comps.length ? comps.map((x) => x.domain).join(", ") : "None yet"}</Me> : <CompetitorsAsk />}
      </>)}
      {at >= 5 && box("agents", <>
        <Us>What should we start with? Nothing that costs money is picked for you.</Us>
        {past("agents") ? <Me onChange={() => goChat("agents")}>{agents.map((a) => AGENT_LOOK[a]?.name ?? a).join(", ")}</Me> : <AgentsAsk />}
      </>)}
      {at >= 6 && box("ai", <>
        <Us>Last one: connect your AI? It writes drafts on your own Claude or ChatGPT. Research and checks run without it.</Us>
        <AIAsk />
      </>)}
    </div>
  );
}

/** Read the website and move on to the company step; returns the error to show, or "". Used by both setup screens. */
export function startSetupSite(url: string): string {
  const v = normalizeSiteUrl(url); if (!v.ok) return v.error;
  track("website_entered", { domain: v.domain });
  // Concierge customers arrive with ?managed=1: their team already set things up, so they only review and connect their AI.
  const managed = new URLSearchParams(location.search).get("managed") === "1";
  act.startWithWebsite(v.domain, managed); void followSiteRead(v.domain);
  if (!managed) act.setOnboard({ chat: "company" });
  return "";
}

function WebsiteAsk() {
  const s = useStore();
  const [url, setUrl] = useState(isLive() ? "" : s.siteRead?.domain ?? "fernway.io");
  const [err, setErr] = useState("");
  // A company made in Admin already has its website; start with it when the box is empty.
  useEffect(() => {
    if (!isLive()) return;
    let on = true;
    fetch("/api/account", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { const d = typeof j?.domain === "string" ? j.domain.trim() : ""; if (on && d) setUrl((u) => u.trim() ? u : d); }).catch(() => {});
    return () => { on = false; };
  }, []);
  const go = () => { const e = startSetupSite(url); setErr(e); };
  return (
    <div className="obreply">
      <div className="addrow">
        <input className="input" value={url} onChange={(e) => { setUrl(e.target.value); setErr(""); }} placeholder="yourcompany.com" aria-label="Your website" aria-invalid={!!err} onKeyDown={(e) => e.key === "Enter" && go()} autoFocus />
        <button className="btn primary" disabled={!url.trim()} onClick={go}>Read my site</button>
      </div>
      {err && <span className="small" style={{ color: "var(--bad)" }} role="alert">{err}</span>}
    </div>
  );
}

function CompanyAsk() {
  const s = useStore(); const g = useGtm(); const c = s.context;
  const b = g.creatives.brand; const logo = (b ? logoSrc(b) : null) ?? safeHttpUrl(b?.logoUrl);
  const domain = c?.site ?? s.siteRead?.domain ?? "";
  const failed = s.siteRead?.status === "failed";
  if (!c) return <div className="obreply"><ReadSteps /></div>;
  return (
    <div className="obreply">
      <LiveStatus className="sr-only">{failed ? readFailLine(s.siteRead?.error, s.siteRead?.domain) : ""}</LiveStatus>
      {failed && <div className="obreadfail"><span aria-hidden="true">{readFailLine(s.siteRead?.error, s.siteRead?.domain)}</span>
        {walletOn() && /credit|wallet/i.test(s.siteRead?.error ?? "") && <span className="row" style={{ gap: 8, marginTop: 8 }}><a className="btn small primary" href="/settings/plan?add=1" target="_blank" rel="noopener">Add money</a>
          <button className="btn small" onClick={() => { const d = s.siteRead?.domain ?? domain; if (!d) return; act.rereadSite(d); void followSiteRead(d); }}>Read my site again</button></span>}</div>}
      <section className="obcard obco" aria-label="Your company">
        <div className="row" style={{ gap: 12 }}>
          {logo ? <img src={logo} alt="" referrerPolicy="no-referrer" className="oblogo" /> : domain ? <Favicon domain={domain} size={28} /> : null}
          <input className="input" aria-label="Company name" title="Your company's name, as agents write it" style={{ fontSize: 16, fontWeight: 600 }} value={c.company} placeholder="Company name" onChange={(e) => act.editContext({ company: e.target.value })} />
        </div>
        <label className="obline"><span>What you do</span><input className="input" value={c.pitch ?? ""} placeholder="What your company does, in one line" onChange={(e) => act.editContext({ pitch: e.target.value })} /></label>
        <div className="obline"><span>What you sell</span><TagEdit label="What you sell" value={c.offerings.filter((x) => x.trim())} onChange={(offerings) => act.editContext({ offerings })} placeholder="A product or service" /></div>
        <label className="obline"><span title={s.siteRead?.market?.signals?.length ? `From your site: ${s.siteRead.market.signals.slice(0, 3).join(", ")}` : "Competitors are looked up here"}>Main market</span>
          <select className="input" value={c.country} aria-label="Main market" onChange={(e) => void changeMarket(c.site, e.target.value, languageOf(e.target.value))}>
            {[...new Set([c.country, ...COUNTRY_NAMES])].map((x) => <option key={x}>{x}</option>)}
          </select></label>
      </section>
      <div className="obnext">{s.readingSite && <span className="small dim">Still reading · the rest fills in by itself</span>}<button className="btn primary" disabled={!c.company.trim()} onClick={() => goChat("buyers")}>Looks right</button></div>
    </div>
  );
}

/** Chips with × and a box to add more (Enter or comma adds; leaving the box adds what's typed). */
function TagEdit({ label, value, onChange, placeholder, options, empty }: { label: string; value: string[]; onChange: (v: string[]) => void; placeholder: string; options?: string[]; empty?: string }) {
  const [t, setT] = useState("");
  const listId = options ? `dl-${label.replace(/\W+/g, "-").toLowerCase()}` : undefined;
  const add = (raw = t) => { const vs = raw.split(",").map((x) => x.trim()).filter((x) => x && !value.some((y) => y.toLowerCase() === x.toLowerCase())); if (vs.length) onChange([...value, ...vs]); setT(""); };
  return (
    <div className="obtags">
      {value.length === 0 && empty && <span className="chip">{empty}</span>}
      {value.map((x) => <span key={x} className="chip">{x}<button type="button" className="linkbtn" aria-label={`Remove ${x}`} title="Remove" onClick={() => onChange(value.filter((y) => y !== x))}><Icon name="x" size={10} /></button></span>)}
      <input className="obtagin" aria-label={`Add to ${label}`} placeholder={placeholder} value={t} list={listId}
        onChange={(e) => { const v = e.target.value; if (v.endsWith(",")) add(v); else setT(v); }}
        onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); add(); } else if (e.key === "Backspace" && !t && value.length) onChange(value.slice(0, -1)); }}
        onBlur={() => t.trim() && add()} />
      {options && <datalist id={listId}>{options.filter((x) => !value.includes(x)).map((x) => <option key={x} value={x} />)}</datalist>}
    </div>
  );
}

/** Who you sell to → one or more ICP cards (plain code, lib/icp-split.ts), then the ICP step. */
export function sendSetupBuyers(raw: string, o: Onboard, country?: string) {
  const text = raw.trim(); if (!text) return;
  const drafts = splitIcps(text, { country });
  const cards = (drafts.length ? drafts : [{ name: text, titles: [] }]).map((d) => ({ ...d, name: shortIcpName(d as never) || d.name }));
  // Keep the ids of cards already saved, in order, so sending again updates them instead of adding more.
  const ids = (o.icps ?? []).map((x) => x.id);
  act.editContext({ buyers: text });
  act.setOnboard({ buyersText: text, icps: cards.map((x, i) => ({ ...x, ...(ids[i] ? { id: ids[i] } : {}) })) });
  goChat("icps");
}

function BuyersAsk() {
  const s = useStore(); const o = s.onboard ?? {}; const c = s.context;
  const [t, setT] = useState(o.buyersText ?? "");
  const guess = (c?.buyers ?? "").trim();
  const send = () => sendSetupBuyers(t, o, c?.country);
  return (
    <div className="obreply">
      {guess && guess !== t.trim() && <div className="row wrap" style={{ gap: 6 }}><span className="small dim">From your site</span><button type="button" className="chip obsuggest" onClick={() => setT(guess)} title="Use this, then edit it">{guess}</button></div>}
      <div className="addrow" style={{ alignItems: "flex-end" }}>
        <textarea className="input" rows={2} aria-label="Who you sell to" placeholder="e.g. Legal ops at mid-market companies, and founders of small startups in the US" value={t} onChange={(e) => setT(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); } }} autoFocus />
        <button className="btn primary" disabled={!t.trim()} onClick={send}>Send</button>
      </div>
    </div>
  );
}

type Card = NonNullable<Onboard["icps"]>[number];
export type SetupIcp = Card;
/** Each card saved as an ICP; returns the error to show, or "". If the server can't be reached the cards stay in setup,
 *  and Outbound makes them when it first opens (pipeline/outbound/icps.ts ensureIcps). */
export async function saveSetupIcps(cards: Card[], c: { offerings?: string[]; pitch?: string } | null | undefined): Promise<string> {
  const named = cards.map((x) => ({ ...x, name: x.name.trim() || shortIcpName(x) }));
  try {
    const r = await fetch("/api/outbound/icps", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "setup_icps", icps: named, offer: (c?.offerings ?? []).slice(0, 3).join(", ") || c?.pitch || undefined }) });
    const j = await r.json().catch(() => ({}));
    if (r.ok && Array.isArray(j.ids)) act.setOnboard({ icps: named.map((x, i) => ({ ...x, id: j.ids[i] })) });
    else if (r.status === 400) return j.error ?? "That didn't save · try again";
    else act.setOnboard({ icps: named });
  } catch { act.setOnboard({ icps: named }); }
  return "";
}
function IcpsAsk() {
  const s = useStore(); const o = s.onboard ?? {}; const c = s.context;
  const cards = o.icps ?? [];
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const set = (i: number, patch: Partial<Card>) => act.setOnboard({ icps: cards.map((x, j) => (j === i ? { ...x, ...patch } : x)) });
  const remove = (i: number) => act.setOnboard({ icps: cards.filter((_, j) => j !== i) });
  const add = () => act.setOnboard({ icps: [...cards, { name: "", titles: [], countries: c?.country ? [c.country] : [] }] });
  const ok = cards.length > 0 && cards.every((x) => x.titles.length || x.name.trim());
  // Each card saved as an ICP. If the server can't be reached the cards stay in setup, and Outbound makes them when it
  // first opens (pipeline/outbound/icps.ts ensureIcps).
  const save = async () => {
    setBusy(true); setErr("");
    const e = await saveSetupIcps(cards, c); setBusy(false);
    if (e) setErr(e); else goChat("competitors");
  };
  return (
    <div className="obreply">
      <div className="obicps">
        {cards.map((x, i) => (
          <section key={i} className="obicp" aria-label={`ICP ${i + 1}`}>
            <div className="row" style={{ gap: 6 }}>
              <input className="obicpname" aria-label="ICP name" placeholder={shortIcpName(x) || "Name this ICP"} value={x.name} onChange={(e) => set(i, { name: e.target.value })} />
              {cards.length > 1 && <button type="button" className="linkbtn" aria-label="Remove this ICP" title="Remove this ICP" onClick={() => remove(i)}><Icon name="x" size={12} /></button>}
            </div>
            <div className="obicprow"><span>Titles</span><TagEdit label={`Titles ${i + 1}`} value={x.titles} onChange={(titles) => set(i, { titles })} placeholder="+ add" /></div>
            <div className="obicprow"><span>Size</span>
              <select className="obsel" aria-label={`Company size ${i + 1}`} value={x.employees_min === undefined ? "" : `${x.employees_min}-${x.employees_max ?? ""}`}
                onChange={(e) => { const [a, b] = e.target.value.split("-").map(Number); set(i, e.target.value ? { employees_min: a, employees_max: b } : { employees_min: undefined, employees_max: undefined }); }}>
                <option value="">Any size</option>
                {ICP_SIZES.map(([l, a, b]) => <option key={l} value={`${a}-${b}`}>{l}</option>)}
                {x.employees_min !== undefined && !ICP_SIZES.some(([, a, b]) => a === x.employees_min && b === x.employees_max) && <option value={`${x.employees_min}-${x.employees_max ?? ""}`}>{sizeLabel(x.employees_min, x.employees_max)}</option>}
              </select></div>
            <div className="obicprow"><span>Where</span><TagEdit label={`Where ${i + 1}`} value={x.countries ?? []} onChange={(countries) => set(i, { countries })} placeholder="+ add" options={ICP_COUNTRIES} empty="Anywhere" /></div>
            <div className="obicprow"><span>Industry</span><TagEdit label={`Industry ${i + 1}`} value={x.industries ?? []} onChange={(industries) => set(i, { industries })} placeholder="+ add" options={ICP_INDUSTRIES} empty="Any" /></div>
          </section>))}
      </div>
      {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="obnext" style={{ justifyContent: "space-between" }}>
        <button type="button" className="btn ghost" onClick={add}>+ Another ICP</button>
        <button className="btn primary" disabled={!ok || busy} title={!ok ? "Give each ICP a name or a title" : "Saves each one; change them later in Outbound › ICPs"} onClick={save}>{busy ? "Saving…" : "Looks right"}</button>
      </div>
    </div>
  );
}

function CompetitorsAsk() {
  const s = useStore();
  const [d, setD] = useState(""); const [err, setErr] = useState("");
  const add = () => { const e = act.addCompetitor(d); setErr(e); if (!e) setD(""); };
  const looking = s.readingSite && s.siteRead?.steps.find((x) => x.key === "competitors")?.state !== "done";
  const picked = s.competitors.filter((x) => x.on).length;
  return (
    <div className="obreply">
      <div className="row wrap" style={{ gap: 6 }}>
        {s.competitors.map((x) => <button key={x.domain} type="button" role="checkbox" aria-checked={x.on} className={`chip obpick${x.on ? " on" : ""}`} title={x.mine ? "Added by you" : x.why} onClick={() => act.toggleCompetitor(x.domain)}>
          {x.on ? <Icon name="check2" size={11} /> : <Favicon domain={x.domain} size={14} />}{x.domain}</button>)}
        {!s.competitors.length && <span className="small dim">{looking ? "Still looking…" : "None found · add any you know"}</span>}
      </div>
      <div className="addrow"><input aria-label="Competitor website" className="input" placeholder="competitor.com" value={d} onChange={(e) => { setD(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter") add(); }} /><button className="btn" onClick={add} disabled={!d.includes(".")}>Add competitor</button></div>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="obnext"><button className="btn primary" onClick={() => goChat("agents")}>{picked ? `Track ${picked} competitor${picked === 1 ? "" : "s"}` : "Skip for now"}</button></div>
    </div>
  );
}

/** Tick or untick an agent, kept in SETUP_AGENTS order. */
export const toggleSetupAgent = (a: Setup, agents: Setup[]) => act.setOnboard({ agents: agents.includes(a) ? agents.filter((x) => x !== a) : SETUP_AGENTS.filter((x) => x === a || agents.includes(x)) });

function AgentsAsk() {
  const s = useStore(); const o = s.onboard ?? {};
  // Nothing is ticked for them (old setups started with Search, which spends on keywords).
  const agents = (o.agents ?? []).filter((a): a is Setup => (SETUP_AGENTS as AgentId[]).includes(a));
  const toggle = (a: Setup) => toggleSetupAgent(a, agents);
  return (
    <div className="obreply">
      <div className="obagents">
        {SETUP_AGENTS.map((a) => { const on = agents.includes(a); const L = AGENT_LOOK[a]!; return (
          <button key={a} type="button" role="checkbox" aria-checked={on} className={`obagent${on ? " on" : ""}`} onClick={() => toggle(a)}>
            <span className="checkbox" aria-hidden>{on && <Icon name="check2" size={11} />}</span>
            <AgentMark agent={a} size={28} muted={!on} />
            <span className="col" style={{ gap: 1, minWidth: 0, textAlign: "left" }}><b className="small">{L.name}</b><span className="small dim">{WHAT[a]}</span></span>
          </button>); })}
      </div>
      <div className="obnext">{!agents.length && <span className="small dim">Pick at least one</span>}<button className="btn primary" disabled={!agents.length} onClick={() => goChat("ai")}>{agents.length ? `Start ${agents.length === 1 ? AGENT_LOOK[agents[0]!]!.name : `${agents.length} agents`}` : "Start agents"}</button></div>
    </div>
  );
}

function AIAsk() {
  const s = useStore(); const o = s.onboard ?? {}; const router = useRouter();
  const ai = useAI(); const writer = ai.view?.writer ?? null;
  // Remember which AI is writing, so the first plan knows drafts can start.
  useEffect(() => { if (writer && o.ai !== writer) act.setOnboard({ ai: writer }); }, [writer, o.ai]);
  const done = () => finishOnboarding(s.onboard ?? {}, !!s.context, router.push);
  return (
    <div className="obreply">
      <AIConnect compact />
      <div className="obnext">
        {!writer && <button type="button" className="btn" onClick={() => { aiLater(); done(); }} title="Connect it any time in Settings › Your AI. Drafts wait until it's connected.">Do it later</button>}
        <button className="btn primary" onClick={done}>Open my workspace</button>
      </div>
    </div>
  );
}
