"use client";
// Personalized pages, done through the tag on the customer's own page (no new domain). A version per tier or
// industry, and per account for tier 1. Blueprint: H1, a logo strip of same-industry customers, one case study card
// (from the Brain, never invented), CTA. Their AI drafts, a person approves, it's live via the tag. Preview: the
// default page and the personalized one side by side.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { AbmPage, TierTag } from "@/components/abm-ui";
import { Empty, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { Modal, Shell } from "@/components/shell";
import { isLive } from "@/lib/mode";
import { PagesLive } from "./live";
import { useStore } from "@/lib/store";
import { abm, accOf, agoLabel, CUSTOMERS, fill, targets, useAbm, type PageVersion } from "@/lib/abm";
import { PLACEHOLDER } from "@/lib/search-kit";
import { Hero } from "@/components/abm-page-preview";
import { VersionVisits } from "@/components/account-assets-slot";

// Live: versions on the server, drafted on their AI, served through the tag, in ./live.tsx.
export default function Pages() { return isLive() ? <Shell><Suspense><PagesLive /></Suspense></Shell> : <AbmPage title="Pages"><Suspense><Body /></Suspense></AbmPage>; }

const STATE: Record<PageVersion["state"], ["good" | "warn" | "acc" | "mute", string]> = { live: ["good", "Live"], review: ["warn", "Needs you"], writing: ["acc", "Claude is writing"], waiting_claude: ["mute", "Waits for your Claude"], paused: ["mute", "Paused"] };
const SCOPE: Record<PageVersion["scope"], string> = { account: "Tier 1 · per account", industry: "By industry", tier: "By tier" };

function Body() {
  const p = useAbm(); const s = useStore(); const qs = useSearchParams(); const router = useRouter();
  const [adding, setAdding] = useState(false);
  const v = p.pages.find((x) => x.id === qs.get("v")) ?? p.pages.find((x) => x.state === "review") ?? p.pages[0];
  const site = p.settings.pageUrl || s.context?.site || "your site";
  const tagOn = !!p.tag.seenAt;
  return (
    <div>
      <PageHeader title="Pages" sub={`${p.pages.filter((x) => x.state === "live").length} live on ${site} via the tag · same URL, default for everyone else`}
        actions={<button className="btn" onClick={() => setAdding(true)}>New version</button>} />
      {!tagOn && <div className="flag amber small" style={{ marginBottom: 12 }}><span>The tag isn&apos;t on {site} yet, so nothing goes live.</span><Link className="btn small" href="/connections/website">Install the tag</Link></div>}
      {!v ? <Empty icon="file" title="No versions yet" text="One per tier or industry, and one per tier 1 account." action={<button className="btn primary" onClick={() => setAdding(true)}>New version</button>} /> : (
        <div className="abmpg">
          <div className="col" style={{ gap: 0, minWidth: 0 }}>
            {(["account", "industry", "tier"] as const).map((sc) => { const list = p.pages.filter((x) => x.scope === sc); return list.length ? (
              <Section key={sc} title={SCOPE[sc]}>
                <List>{list.map((x) => { const [tone, label] = STATE[x.state]; return (
                  <div key={x.id} className={`abmsel${x.id === v.id ? " on" : ""}`}><Row onClick={() => router.replace(`/outbound/pages?v=${x.id}`)} title={x.label}
                    meta={<span><Status tone={tone}>{label}</Status><span className="dim"> · {x.scope === "account" ? "1 account" : `${inScope(p, x).length} accounts`}</span>{x.views ? <span className="dim"> · {x.views} visits · {Math.round((x.clicks / x.views) * 100)}% CTA</span> : null}</span>} /></div>); })}</List>
              </Section>) : null; })}
          </div>
          <Editor v={v} site={site} tagOn={tagOn} />
        </div>
      )}
      {adding && <NewVersion onClose={() => setAdding(false)} onMade={(id) => { setAdding(false); router.replace(`/outbound/pages?v=${id}`); }} />}
    </div>
  );
}

/** The target accounts a version shows to. */
const inScope = (p: ReturnType<typeof useAbm>, v: PageVersion) => targets(p).filter((a) => (v.scope === "account" ? a.id === v.key : v.scope === "industry" ? a.tier === 2 && a.industry === v.key : String(a.tier) === v.key));

function Editor({ v, site, tagOn }: { v: PageVersion; site: string; tagOn: boolean }) {
  const p = useAbm();
  const a = v.scope === "account" ? accOf(p, v.key) : undefined;
  const proof = fill(v.proof); const noProof = proof.includes(PLACEHOLDER);
  const busy = v.state === "writing" || v.state === "waiting_claude";
  const base = { h1: "Contract management for small teams", sub: "Every contract in one place, with a reminder before anything renews.", logos: CUSTOMERS.slice(0, 3).map((c) => c.name), proof: "", cta: "Book a demo" };
  return (
    <div className="col" style={{ gap: 16, minWidth: 0 }}>
      <div className="card" style={{ padding: 16 }}>
        <div className="spread" style={{ marginBottom: 12 }}>
          <span className="row" style={{ gap: 8 }}><b>{v.label}</b>{a && <TierTag tier={a.tier} />}<span className="small dim">· {agoLabel(v.updatedAt)}</span>{a && <Link className="small" href={`/outbound/accounts/${a.id}?tab=assets`}>Open account</Link>}</span>
          <span className="row" style={{ gap: 8 }}>
            {(v.state === "live" || v.state === "paused") && <button className="btn ghost small" onClick={() => abm.pausePage(v.id)}>{v.state === "paused" ? "Turn on page" : "Pause page"}</button>}
            {v.state === "review" && <button className="btn primary" disabled={!tagOn || noProof || !v.h1.trim()} title={!tagOn ? "Install the tag first" : noProof ? "Needs a real customer result · add one in Brain" : "Shows to this audience on your page"} onClick={() => abm.approvePage(v.id)}>Approve page</button>}
            {v.state === "live" && <Status tone="good">Live on {site} via the tag</Status>}
          </span>
        </div>
        {busy ? (v.state === "writing" ? <div className="working"><span className="spin" />Your Claude is writing it</div> : <div className="row" style={{ gap: 8 }}><span className="small dim">Waits for your Claude</span><Link className="btn small" href="/settings#your-ai">Connect your AI</Link></div>) : (
          <div className="col" style={{ gap: 12 }}>
            <label className="prfield"><span>Headline (H1)</span><input className="input" aria-label="Headline" value={v.h1} onChange={(e) => abm.editPage(v.id, { h1: e.target.value })} /></label>
            <label className="prfield"><span>Line under it</span><input className="input" aria-label="Line under it" value={v.sub} onChange={(e) => abm.editPage(v.id, { sub: e.target.value })} /></label>
            <div className="prfield"><span title="Your customers in the same industry">Logo strip</span><div className="row" style={{ gap: 6 }}>{v.logos.map((l) => <span key={l} className="tag mute">{l}</span>)}</div></div>
            <div className="prfield"><span>Case study <Link href="/company/brain" className="small">From Brain</Link></span><div className={`flag ${noProof ? "red" : "done"} small`}><span>{noProof ? "Needs a real customer result · add one in Brain" : proof}</span></div></div>
            <label className="prfield"><span>Button</span><input className="input" aria-label="Button" value={v.cta} onChange={(e) => abm.editPage(v.id, { cta: e.target.value })} /></label>
          </div>
        )}
      </div>
      <div className="abmprev">
        <div><div className="small dim">Default · everyone else</div><Hero site={site} {...base} /></div>
        <div><div className="small dim">Personalized · {v.label}</div><Hero site={site} h1={v.h1 || "…"} sub={v.sub} logos={v.logos} proof={noProof ? "" : proof} cta={v.cta} on /></div>
      </div>
      {v.scope !== "account" && <div className="row" style={{ gap: 6, flexWrap: "wrap" }}><span className="small dim">Shows to</span>{inScope(p, v).slice(0, 10).map((x) => <Link key={x.id} className="tag mute" href={`/outbound/accounts/${x.id}?tab=assets`}>{x.name}</Link>)}{inScope(p, v).length > 10 && <span className="small dim">+{inScope(p, v).length - 10}</span>}</div>}
      <Section title="Visits by person"><VersionVisits id={v.id} /></Section>
    </div>
  );
}

function NewVersion({ onClose, onMade }: { onClose: () => void; onMade: (id: string) => void }) {
  const p = useAbm();
  const t1 = targets(p).filter((a) => a.tier === 1 && !p.pages.some((x) => x.scope === "account" && x.key === a.id));
  const inds = [...new Set(targets(p).filter((a) => a.tier === 2).map((a) => a.industry))].filter((i) => !p.pages.some((x) => x.scope === "industry" && x.key === i));
  const tiers = (["1", "2", "3"] as const).filter((t) => !p.pages.some((x) => x.scope === "tier" && x.key === t));
  const opts: [PageVersion["scope"], string, string][] = [...t1.map((a) => ["account", a.id, a.name] as [PageVersion["scope"], string, string]), ...inds.map((i) => ["industry", i, `${i} · tier 2`] as [PageVersion["scope"], string, string]), ...tiers.map((t) => ["tier", t, `All tier ${t}`] as [PageVersion["scope"], string, string])];
  const [pick, setPick] = useState(opts[0] ? `${opts[0][0]}|${opts[0][1]}` : "");
  const o = opts.find((x) => `${x[0]}|${x[1]}` === pick);
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>New version</h2>
      {opts.length ? <>
        <label className="prfield"><span>For</span><select className="input" aria-label="For" value={pick} onChange={(e) => setPick(e.target.value)}>
          {(["account", "industry", "tier"] as const).map((sc) => <optgroup key={sc} label={SCOPE[sc]}>{opts.filter((x) => x[0] === sc).map((x) => <option key={x[1]} value={`${x[0]}|${x[1]}`}>{x[2]}</option>)}</optgroup>)}
        </select></label>
        <div className="small dim">Your Claude drafts the headline and line; logos and the case study come from your customers and Brain.</div>
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!o} onClick={() => o && onMade(abm.newPage(o[0], o[1], o[2]))}>Draft page</button></div>
      </> : <Empty icon="file" title="Every tier 1 account, tier 2 industry and tier has a version" />}
    </Modal>
  );
}
