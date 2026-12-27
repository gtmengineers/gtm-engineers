"use client";
import { everyVisible } from "@/lib/poll";
// Plan a list: start from what you sell. The offer broken down, the market sized with a mode, then the places
// these buyers are listed, each with its count and credits before anything is pulled. Everything lands in one table.
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { post } from "@/components/outbound-agent";
import { ErrorLine, PageHeader, Section, SkelTable } from "@/components/ui";
import { PlanSteps, stepsRunning, type StepsData } from "@/components/outbound-plan-steps";
import { OthersLikeYou, type Bench } from "@/components/outbound-shared";
import { cents } from "@/lib/money";

type Src = { id: string; kind: "directory" | "maps" | "database"; name: string; url?: string; places?: string[]; why: string; uniq: "few" | "some" | "most"; unit: "page" | "search" | "row"; unit_credits: number; est: number | null; est_note?: string; status: "new" | "previewed" | "pulled" | "error"; preview?: { company: string; domain: string; city?: string | null }[]; pulled?: number; credits_used?: number; note?: string;
  shared?: { real: boolean; users: number; senders: number; pcpl: number | null; site_pct: number | null; tip: string; pcpl_tip: string | null } };
type Plan = { id: string; offer: string; breakdown: { who: string; niche: string; pain: string; why_now: string; words: string[]; too_broad: string | null; local: boolean }; market: { about: number; mode: "wide" | "focused" | "few"; why: string; signals: boolean; per_day: number; segment: string }; sources: Src[]; table_id: string | null;
  shared?: { market: string; senders: number; suggested: { url: string; name: string; users: number; pcpl: number | null; tip: string }[]; benchmark: Bench | null } };
const MODE = { wide: "Large market", focused: "Mid-size market", few: "Small market" } as const;
const UNIQ = { few: "Few senders use this", some: "Some senders use this", most: "Most senders use this" } as const;
const n = (x: number) => x.toLocaleString("en-US");
/** What other senders in this market got from a source (3+ of them emailed from it). */
function OthersPcpl({ v, tip }: { v: number; tip: string | null }) {
  const [cls, word] = v < 500 ? ["good", "Good for others"] : v <= 1000 ? ["warn", "Others"] : ["bad", "Weak for others"];
  return <span className={`tag ${cls}`} title={tip ?? undefined}>{word}: 1 lead per {n(v)}</span>;
}

// Plan a list starts in a table (Add rows › Plan a list); this is a plan's own page.
export function PlanView({ id, embed, onPulled }: { id: string; embed?: boolean; onPulled?: () => void }) {
  const [p, setP] = useState<Plan | null>(null); const [missing, setMissing] = useState(0);
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState<string | null>(null);
  const [url, setUrl] = useState(""); const [dbN, setDbN] = useState(100);
  const [note, setNote] = useState<string | null>(null);
  const [steps, setSteps] = useState<StepsData | null>(null);
  const load = useCallback(() => fetch(`/api/outbound/plan?id=${id}`, { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j.error) setErr(j.error); else { setP(j.plan); setMissing(j.missing_domains ?? 0); setSteps(j.steps ?? null); } }), [id]);
  useEffect(() => { load(); }, [load]);
  // Scoring, facts and people run on the table; refresh until they settle.
  const running = stepsRunning(steps);
  useEffect(() => { if (!running) return; return everyVisible(load, 2000); }, [running, load]);
  async function act(key: string, body: any) {
    setBusy(key); setErr(null); setNote(null);
    const { ok, j } = await post("/api/outbound/plan", { id, ...body });
    setBusy(null);
    if (!ok) return setErr(j.error);
    if (j.plan) setP(j.plan);
    if (j.missing_domains !== undefined) setMissing(j.missing_domains);
    if (body.action === "pull") setNote(j.added ? `Added ${n(j.added)} ${j.added === 1 ? "company" : "companies"}${j.found > j.added ? ` (${n(j.found - j.added)} already there)` : ""}.` : j.found ? "All of these were already in the list." : "Nothing came back from this source.");
    if (body.action === "domains") { setNote(j.ran ? `Finding websites for ${n(j.ran)} rows. They fill in on the list.` : "Every row has a website."); setMissing(0); }
    if (body.action === "pull" || body.action === "domains") { load(); onPulled?.(); }
  }
  if (err && !p) return embed ? <ErrorLine>{err}</ErrorLine> : <div className="page"><ErrorLine>{err}</ErrorLine></div>;
  if (!p) return embed ? <SkelTable rows={4} /> : <div className="page"><SkelTable rows={6} /></div>;
  const b = p.breakdown, m = p.market;
  const rows = p.sources.reduce((a, s) => a + (s.pulled ?? 0), 0);
  if (embed) return <PlanPanel p={p} rows={rows} missing={missing} busy={busy} err={err} note={note} url={url} setUrl={setUrl} dbN={dbN} setDbN={setDbN} act={act} />;
  return (
    <div className={embed ? "col ob-planembed" : "page"} style={embed ? { gap: 12 } : { maxWidth: 1080 }}>
      {embed ? <div className="col" style={{ gap: 2 }}><b>{b.niche}</b><span className="small dim">{p.offer}</span><Link className="small" href={`/outbound/plan/${p.id}`}>Open the whole plan</Link></div>
        : <PageHeader title={b.niche} sub={p.offer} back={p.table_id ? [`/outbound/t/${p.table_id}`, "The list"] : ["/outbound", "Home"]}
        actions={p.table_id ? <Link className="btn primary" href={`/outbound/t/${p.table_id}`}>Open the list · {n(rows)}</Link> : undefined} />}
      <div className="ob-plan">
        <div className="card col" style={{ gap: 10 }}>
          <span className="tiny dim ob-k">Who</span>
          <b>{b.who}</b>
          <div className="ob-kv small"><span className="dim">Pain</span><span>{b.pain}</span><span className="dim">Why now</span><span>{b.why_now}</span>{b.words.length > 0 && <><span className="dim">Their words</span><span className="row" style={{ gap: 6, flexWrap: "wrap" }}>{b.words.map((w) => <span key={w} className="tag">{w}</span>)}</span></>}</div>
          {b.too_broad && <div className="pl-report small">{b.too_broad}</div>}
        </div>
        <div className="card col" style={{ gap: 10 }}>
          <span className="tiny dim ob-k">Market</span>
          <div className="row" style={{ gap: 10, alignItems: "baseline", flexWrap: "wrap" }}><span style={{ fontSize: "var(--t-2xl)", fontWeight: 600 }}>About {n(m.about)}</span><span className="small dim">companies</span><span className={`tag ${m.mode === "few" ? "warn" : "acc"}`} title={m.why}>{MODE[m.mode]}</span></div>
          <span className="small dim">{m.why}</span>
          <span className="tiny dim">{m.signals ? "Signals on" : "Signals off"} · up to {n(m.per_day)} emails a day · segments of {m.segment}</span>
        </div>
      </div>
      {p.shared?.benchmark && <OthersLikeYou b={p.shared.benchmark} />}
      <Section title={<>Where they&apos;re listed <span className="dim" style={{ fontWeight: 400 }}>{p.sources.length}</span></>}>
        <div className="ob-srcs">
          {p.sources.map((s) => {
            const cost = s.unit === "page" ? cents(s.unit_credits, "page") : s.unit === "search" ? `up to ${cents(s.unit_credits * (s.places?.length ?? 1))}` : `up to ${cents(s.unit_credits * dbN)}`;
            const est = s.est !== null && s.est !== undefined ? `about ${n(s.est)}` : s.est_note ?? (s.kind === "directory" ? "Preview to count" : "");
            return (
              <div key={s.id} className={`ob-src ${s.kind}`}>
                <div className="col" style={{ gap: 3, minWidth: 0 }}>
                  <span className="row" style={{ gap: 8, flexWrap: "wrap", alignItems: "baseline" }}>
                    {s.url ? <a className="lnk" href={s.url} target="_blank" rel="noreferrer"><b>{tidyName(s.name)}</b></a> : <b>{tidyName(s.name)}</b>}
                    <span className={`tag ${s.uniq === "few" ? "good" : s.uniq === "most" ? "mute" : "acc"}`} title={s.shared?.tip}>{UNIQ[s.uniq]}</span>
                    {s.shared?.pcpl ? <OthersPcpl v={s.shared.pcpl} tip={s.shared.pcpl_tip} /> : null}
                  </span>
                  <span className="small dim">{s.why}</span>
                  {s.preview?.length ? <span className="tiny dim ob-prev">{s.preview.map((x) => x.company).join(" · ")}</span> : null}
                  {s.note && <span className="tiny" style={{ color: s.status === "error" ? "var(--bad)" : "var(--ink2)" }}>{s.note}</span>}
                  {(s as any).categories?.length ? <select className="input in" style={{ maxWidth: 320 }} value="" aria-label="Add a category page" disabled={!!busy}
                    onChange={(e) => { if (e.target.value) void act("add", { action: "add_source", url: e.target.value }); }}>
                    <option value="">Add a category from this directory…</option>{(s as any).categories.map((c: any) => <option key={c.url} value={c.url}>{c.name}</option>)}</select> : null}
                </div>
                <div className="col ob-srcnum"><span className="small">{s.status === "pulled" ? `${n(s.pulled ?? 0)} pulled` : est}</span><span className="tiny dim">{s.status === "pulled" && s.credits_used ? `${cents(s.credits_used)} spent` : cost}</span></div>
                <div className="row ob-srcact" style={{ gap: 6 }}>
                  {s.kind === "directory" && s.status === "new" && <button className="btn small" disabled={!!busy} onClick={() => act(s.id + "p", { action: "preview", source: s.id })}>{busy === s.id + "p" ? "Reading…" : "Preview page 1"}</button>}
                  {s.kind === "directory" && (s.status !== "pulled" || s.note) && !(s as any).categories?.length && <button className={`btn small ${s.status === "previewed" ? "primary" : ""}`} disabled={!!busy} onClick={() => act(s.id, { action: "pull", source: s.id, pages: 10 })}>{busy === s.id ? "Pulling…" : s.status === "pulled" ? "Pull 10 more pages" : "Pull 10 pages"}</button>}
                  {s.kind === "maps" && s.status !== "pulled" && <button className="btn small" disabled={!!busy} onClick={() => act(s.id, { action: "pull", source: s.id })}>{busy === s.id ? "Pulling…" : `Pull ${s.places?.length ?? 0} cities`}</button>}
                  {s.kind === "database" && <><select className="input ob-select" style={{ width: "auto" }} aria-label="How many" value={dbN} onChange={(e) => setDbN(Number(e.target.value))}>{[100, 500, 1000].map((x) => <option key={x} value={x}>{n(x)}</option>)}</select><button className="btn small" disabled={!!busy} onClick={() => act(s.id, { action: "pull", source: s.id, limit: dbN })}>{busy === s.id ? "Pulling…" : `Pull ${n(dbN)}`}</button></>}
                </div>
              </div>
            );
          })}
          {p.shared?.suggested?.length ? <div className="ob-src suggest"><div className="ob-sugg small">
            <span className="dim" title={`Pages 3+ other senders in ${p.shared.market} pulled that this plan didn't find`}>Others in this market also use:</span>
            {p.shared.suggested.map((g) => <span key={g.url} className="row" style={{ gap: 6 }} title={g.tip}>
              <a className="lnk" href={g.url} target="_blank" rel="noreferrer">{g.name}</a>{g.pcpl ? <span className="tiny dim">1 lead per {n(g.pcpl)}</span> : null}
              <button className="btn ghost small" disabled={!!busy} onClick={() => act("add", { action: "add_source", url: g.url, name: g.name })}>Add page</button></span>)}
          </div></div> : null}
          <div className="ob-src add">
            <input className="input" placeholder="Know a directory or member list? Paste its link" value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && url.trim()) act("add", { action: "add_source", url }).then(() => setUrl("")); }} />
            <button className="btn small" disabled={!url.trim() || !!busy} onClick={() => act("add", { action: "add_source", url }).then(() => setUrl(""))}>Add page</button>
          </div>
        </div>
        {err && <ErrorLine>{err}</ErrorLine>}
        {note && <div className="pl-report small">{note}</div>}
      </Section>
      {p.table_id && rows > 0 && <div className="card ob-next">
        {missing > 0 ? <><span className="small"><b>{n(missing)}</b> {missing === 1 ? "row came" : "rows came"} without a website. Directories often list the name only.</span><button className="btn" disabled={!!busy} onClick={() => act("dom", { action: "domains" })}>{busy === "dom" ? "Starting…" : `Find ${n(missing)} websites`}</button></> : <span className="small">{n(rows)} companies in the list.</span>}
        <span className="grow" />
        {!embed && <Link className="btn" href={`/outbound/t/${p.table_id}`}>Open the list</Link>}
      </div>}
      {!embed && p.table_id && rows > 0 && steps && <Section title="Next steps"><PlanSteps planId={p.id} tableId={p.table_id} steps={steps} onSteps={setSteps} /></Section>}
    </div>
  );
}

// ---- Plan a list in a table's side panel ------------------------------------------------------------------------
// One card per source: its name, one plain line, one tag, the count and one button; the panel's one blue button is the
// next pull. Credits sit in the button's hover, not on every card.
const ACRONYM: Record<string, string> = { it: "IT", hr: "HR", saas: "SaaS", usa: "USA", us: "US", ai: "AI", msp: "MSP", msps: "MSPs", cpa: "CPA", cpas: "CPAs", b2b: "B2B", llc: "LLC", rv: "RV", hvac: "HVAC" };
/** "It Guild" → "IT Guild": names made from a web address read like names. */
export const tidyName = (x: string) => String(x ?? "").split(/(\s+)/).map((w) => ACRONYM[w.toLowerCase()] ?? w).join("");
function fitTag(s: Src): [string, string, string] {
  if (s.shared?.pcpl) {
    const v = s.shared.pcpl;
    return v < 500 ? ["good", "Works well", `Others got 1 lead per ${n(v)} people contacted`] : v <= 1000 ? ["warn", "Mixed results", `Others got 1 lead per ${n(v)} people contacted`] : ["mute", "Weak for others", `Others got 1 lead per ${n(v)} people contacted. ${s.shared.pcpl_tip ?? ""}`.trim()];
  }
  return s.uniq === "few" ? ["good", "Few use it", s.shared?.tip ?? "Few other senders pull from here, so these people get less email"] : s.uniq === "most" ? ["mute", "Widely used", s.shared?.tip ?? "Most senders already pull from here"] : ["mute", "Some use it", s.shared?.tip ?? "Some other senders pull from here"];
}
function PlanPanel({ p, rows, missing, busy, err, note, url, setUrl, dbN, setDbN, act }: { p: Plan; rows: number; missing: number; busy: string | null; err: string | null; note: string | null; url: string; setUrl: (v: string) => void; dbN: number; setDbN: (v: number) => void; act: (key: string, body: any) => Promise<void> }) {
  const b = p.breakdown, m = p.market;
  // The next thing to pull: a previewed directory first, then any source not pulled yet.
  const next = p.sources.find((s) => s.status === "previewed") ?? p.sources.find((s) => s.status === "new" && s.kind !== "directory") ?? p.sources.find((s) => s.status === "new") ?? null;
  return (
    <div className="pp">
      <div className="pp-head">
        <b>{b.niche}</b>
        <span className="small dim">{p.offer}</span>
        <span className="small"><b>About {n(m.about)}</b> companies · <span title={m.why}>{MODE[m.mode].toLowerCase()}</span> · <Link className="lnk" href={`/outbound/plan/${p.id}`}>Open the whole plan</Link></span>
      </div>
      <div className="pp-sec">Where they&apos;re listed <span className="dim">{p.sources.length}</span></div>
      <div className="pp-list">
        {p.sources.map((s) => {
          const [tone, tag, tip] = fitTag(s);
          const cost = s.unit === "page" ? `${cents(s.unit_credits)} a page` : s.unit === "search" ? `Up to ${cents(s.unit_credits * (s.places?.length ?? 1))}` : `Up to ${cents(s.unit_credits * dbN)}`;
          const count = s.status === "pulled" ? `${n(s.pulled ?? 0)} added` : s.est !== null && s.est !== undefined ? `About ${n(s.est)}` : s.kind === "directory" ? "Count after preview" : s.est_note ?? "";
          const primary = next?.id === s.id;
          const btn = (label: string, body: any, key = s.id) => <button className={`btn small ${primary ? "primary" : ""}`} disabled={!!busy} title={cost} onClick={() => act(key, body)}>{busy === key ? "Working…" : label}</button>;
          let action: React.ReactNode = null;
          if ((s as any).categories?.length) action = <select className="input ob-select pp-sel" value="" aria-label="Add a category page" disabled={!!busy} onChange={(e) => { if (e.target.value) void act("add", { action: "add_source", url: e.target.value }); }}><option value="">Pick a category</option>{(s as any).categories.map((c: any) => <option key={c.url} value={c.url}>{c.name}</option>)}</select>;
          else if (s.kind === "directory") action = s.status === "new" ? btn("Preview", { action: "preview", source: s.id }, s.id + "p") : btn(s.status === "pulled" ? "Pull 10 more" : "Pull 10 pages", { action: "pull", source: s.id, pages: 10 });
          else if (s.kind === "maps") action = s.status !== "pulled" ? btn(`Pull ${s.places?.length ?? 0} cities`, { action: "pull", source: s.id }) : null;
          else action = <span className="row" style={{ gap: 6 }}><select className="input ob-select pp-sel" aria-label="How many" value={dbN} onChange={(e) => setDbN(Number(e.target.value))}>{[100, 500, 1000].map((x) => <option key={x} value={x}>{n(x)}</option>)}</select>{btn("Pull", { action: "pull", source: s.id, limit: dbN })}</span>;
          return (
            <div key={s.id} className={`pp-card ${s.status === "pulled" ? "done" : ""}`}>
              <div className="pp-top">
                {s.url ? <a className="pp-name" href={s.url} target="_blank" rel="noreferrer" title={s.url}>{tidyName(s.name)}</a> : <span className="pp-name">{tidyName(s.name)}</span>}
                <span className={`tag ${tone}`} title={tip}>{tag}</span>
              </div>
              <span className="pp-why" title={s.why}>{s.why}</span>
              {s.status === "error" && s.note && <span className="tiny" style={{ color: "var(--er)" }}>{s.note}</span>}
              <div className="pp-bot"><span className="small dim">{count}</span>{action}</div>
            </div>
          );
        })}
        {p.shared?.suggested?.map((g) => (
          <div key={g.url} className="pp-card">
            <div className="pp-top"><a className="pp-name" href={g.url} target="_blank" rel="noreferrer">{tidyName(g.name)}</a><span className="tag mute" title={g.tip}>Others use it</span></div>
            <div className="pp-bot"><span className="small dim">{g.pcpl ? `1 lead per ${n(g.pcpl)}` : ""}</span><button className="btn small" disabled={!!busy} onClick={() => act("add", { action: "add_source", url: g.url, name: g.name })}>Add</button></div>
          </div>
        ))}
      </div>
      <div className="pp-add">
        <input className="input" placeholder="Paste a directory or member list link" value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && url.trim()) act("add", { action: "add_source", url }).then(() => setUrl("")); }} />
        <button className="btn small" disabled={!url.trim() || !!busy} onClick={() => act("add", { action: "add_source", url }).then(() => setUrl(""))}>Add</button>
      </div>
      {err && <ErrorLine>{err}</ErrorLine>}
      {note && <div className="pl-report small">{note}</div>}
      {rows > 0 && <div className="pp-done">
        <span className="small"><b>{n(rows)}</b> companies in this table{missing > 0 ? `, ${n(missing)} without a website` : ""}</span>
        {missing > 0 && <button className="btn small" disabled={!!busy} onClick={() => act("dom", { action: "domains" })}>{busy === "dom" ? "Starting…" : `Find ${n(missing)} websites`}</button>}
      </div>}
    </div>
  );
}
