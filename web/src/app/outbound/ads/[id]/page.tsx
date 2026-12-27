"use client";
// One LinkedIn campaign: companies (≤ 200) × titles and seniority → creative (from Creatives, or a Thought Leader Ad
// from the founder's post) → daily budget (≥ $10) and a monthly cap → audience check (300+ members; on hold with a fix
// if smaller) → approve → launch. Then results per company; LinkedIn leaves out companies with fewer than 3 events.
import { Suspense as LiveSuspense } from "react";
import { Shell as LiveShell } from "@/components/shell";
import { isLive } from "@/lib/mode";
import { LiveCampaign } from "@/components/abm-ads-live";
import Link from "next/link";
import { useParams, useSearchParams } from "next/navigation";
import { useState } from "react";
import { AbmPage, campaignState, TierTag } from "@/components/abm-ui";
import { Favicon } from "@/components/datatable";
import { CheckChips, Empty, PageHeader, Section, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { useGtm } from "@/lib/gtm";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { abm, accOf, audience, FOUNDER_POSTS, MAX_COMPANIES, MIN_AUDIENCE, MIN_DAILY, money, SENIORITY, targets, useAbm, type Campaign } from "@/lib/abm";
import { FollowUp, KindTag } from "@/components/account-ads-slot";

// Live: the same six steps on LinkedIn's API, then results per company (components/abm-ads-live.tsx).
export default function CampaignPage() { return isLive() ? <LiveShell><LiveSuspense><LiveCampaign /></LiveSuspense></LiveShell> : <AbmPage title="Campaign"><LiveSuspense><Body /></LiveSuspense></AbmPage>; }

const STEPS = ["Companies", "People", "Creative", "Budget", "Check", "Launch"] as const;
type Step = (typeof STEPS)[number];

function Body() {
  const p = useAbm(); const { id } = useParams<{ id: string }>(); const qs = useSearchParams();
  const c = p.campaigns.find((x) => x.id === id);
  const [tab, setTab] = useState<"setup" | "results">(c?.state === "live" || c?.state === "paused" ? "results" : "setup");
  const asked = qs.get("step") as Step | null;
  const [step, setStep] = useState<Step>(() => asked && STEPS.includes(asked) ? asked : !c ? "Companies" : !c.companies.length ? "Companies" : !c.titles.length ? "People" : !c.creative ? "Creative" : "Check");
  if (!c) return <Empty icon="megaphone" title="Campaign not found" action={<Link className="btn" href="/outbound/ads">Ads</Link>} />;
  const aud = audience(p, c); const [tone, label] = campaignState(c, aud);
  const launched = c.state === "live" || c.state === "paused";
  return (
    <div>
      <PageHeader back={["/outbound/ads", "Ads"]} title={<span className="row" style={{ gap: 8 }}>{c.name}<KindTag kind={c.kind} /><TierTag tier={c.tier} /></span>}
        sub={<span><Status tone={tone}>{label}</Status> · {c.companies.length} compan{c.companies.length === 1 ? "y" : "ies"} · audience {aud} · ${c.daily} a day</span>}
        actions={launched ? <button className="btn" onClick={() => abm.pauseCampaign(c.id)}>{c.state === "paused" ? "Resume campaign" : "Pause campaign"}</button> : undefined} />
      {launched && <div className="tabs" role="tablist" style={{ marginBottom: 16 }}>{([["results", "Results"], ["setup", "Setup"]] as const).map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}</div>}
      {launched && tab === "results" ? <Results c={c} /> : (
        <div className="abmwiz">
          <nav className="abmsteps" aria-label="Steps">{STEPS.map((s, i) => <button key={s} className={step === s ? "on" : ""} onClick={() => setStep(s)} disabled={launched && s === "Launch"}><span>{i + 1}</span>{s}</button>)}</nav>
          <div className="card" style={{ padding: 16, minWidth: 0 }}>
            {step === "Companies" && <Companies c={c} />}
            {step === "People" && <People c={c} />}
            {step === "Creative" && <Creative c={c} />}
            {step === "Budget" && <Budget c={c} />}
            {step === "Check" && <Check c={c} go={setStep} />}
            {step === "Launch" && <Launch c={c} />}
            {step !== "Launch" && !launched && <div className="row" style={{ justifyContent: "flex-end", marginTop: 16 }}><button className="btn" onClick={() => setStep(STEPS[STEPS.indexOf(step) + 1]!)}>Next: {STEPS[STEPS.indexOf(step) + 1]}</button></div>}
          </div>
        </div>
      )}
    </div>
  );
}

function Companies({ c }: { c: Campaign }) {
  const p = useAbm();
  const tier = targets(p).filter((a) => a.tier === c.tier && (c.kind === "one" ? c.companies.includes(a.id) : c.kind === "cluster" ? c.companies.includes(a.id) || `Tier ${a.tier} · ${a.industry}` === c.cluster : true));
  const more = targets(p).filter((a) => a.tier !== c.tier && !c.companies.includes(a.id));
  const toggle = (id: string) => abm.editCampaign(c.id, { companies: c.companies.includes(id) ? c.companies.filter((x) => x !== id) : [...c.companies, id] });
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="spread"><b>Companies</b><span className="small"><Status tone={c.companies.length > MAX_COMPANIES ? "bad" : "mute"}>{c.companies.length} of {MAX_COMPANIES} max</Status></span></div>
      <div className="abmco">{[...tier, ...more.filter((a) => c.companies.includes(a.id))].map((a) => <label key={a.id} className="checkchip-like"><input type="checkbox" checked={c.companies.includes(a.id)} onChange={() => toggle(a.id)} /><Favicon domain={a.domain} size={14} />{a.name}<span className="dim small">{a.employees}</span></label>)}</div>
      {!tier.length && <span className="small dim">No tier {c.tier} accounts yet · <Link href="/outbound/accounts">Pick accounts</Link></span>}
      <div className="row" style={{ gap: 8 }}><span className="small dim">Customers, open deals and competitors are left out</span><span className="grow" />
        {c.kind !== "one" && c.companies.length < tier.length && <button className="btn small" onClick={() => abm.editCampaign(c.id, { companies: [...new Set([...c.companies, ...tier.map((a) => a.id)])] })}>{c.kind === "cluster" ? `Add all of ${c.cluster}` : `Add all tier ${c.tier}`}</button>}</div>
      {c.kind === "cluster" && <span className="small dim" title="LinkedIn needs 300+ members; similar accounts share one campaign">1:few cluster · 8–30 similar accounts works best</span>}
    </div>
  );
}

function People({ c }: { c: Campaign }) {
  const p = useAbm(); const [t, setT] = useState("");
  const add = () => { if (t.trim() && !c.titles.includes(t.trim())) abm.editCampaign(c.id, { titles: [...c.titles, t.trim()] }); setT(""); };
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="spread"><b>Job titles and seniority</b><span className="small"><Status tone={audience(p, c) >= MIN_AUDIENCE ? "good" : "warn"}>Audience {audience(p, c)}</Status><span className="dim"> · needs {MIN_AUDIENCE}+</span></span></div>
      <div className="row" style={{ gap: 6 }}>{c.titles.map((x) => <span key={x} className="tag mute">{x}<button className="btn ghost small" style={{ padding: "0 2px", minHeight: 0 }} aria-label={`Remove ${x}`} onClick={() => abm.editCampaign(c.id, { titles: c.titles.filter((y) => y !== x) })}>✕</button></span>)}</div>
      <div className="row"><input className="input grow" aria-label="Add a job title" placeholder="Add a job title" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); }} /><button className="btn small" disabled={!t.trim()} onClick={add}>Add title</button></div>
      <div className="prfield"><span>Seniority</span><CheckChips label="Seniority" value={c.seniority} onChange={(v) => abm.editCampaign(c.id, { seniority: v })} options={SENIORITY.map((s) => ({ value: s, label: s }))} /></div>
      <div className="abmnotice" role="note"><Icon name="info" size={14} /><span><b>LinkedIn&apos;s anti-discrimination policy.</b> You may not use LinkedIn&apos;s targeting to discriminate against people based on age, gender, race, ethnicity, religion, disability, sexual orientation or other protected characteristics, including in ads for jobs, housing or credit. <a href="https://www.linkedin.com/legal/ads-policy" target="_blank" rel="noreferrer">LinkedIn Advertising Policies ↗</a></span></div>
    </div>
  );
}

function Creative({ c }: { c: Campaign }) {
  const g = useGtm();
  const imgs = g.creatives.items.filter((x) => x.state === "approved" && !x.forKind);
  const posts = g.social.posts.filter((x) => x.account === "profile" && x.state === "posted").map((x) => ({ id: x.id, text: x.title }));
  const tla = posts.length ? posts : FOUNDER_POSTS.map((x) => ({ id: x.id, text: x.text }));
  const on = (k: string, id: string) => c.creative && c.creative.kind === k && (c.creative.kind === "tla" ? c.creative.postId === id : c.creative.kind === "creative" ? c.creative.id === id : false);
  const p = useAbm(); const named = c.kind === "one" ? accOf(p, c.companies[0] ?? "") : undefined;
  const headline = c.creative?.kind === "headline" ? c.creative.label : named ? `${named.name}: contract management without the busywork` : "";
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Creative</b>
      {(c.kind === "one" || c.kind === "cluster") && (
        <Section title={named ? `Named for ${named.name}` : `For ${c.cluster ?? "this cluster"}`}>
          <label className="abmopt"><input type="radio" name="cr" checked={c.creative?.kind === "headline"} onChange={() => abm.editCampaign(c.id, { creative: { kind: "headline", label: headline, ...(named ? { accountId: named.id } : {}) } })} />
            <input className="input grow" aria-label="Headline" value={headline} onChange={(e) => abm.editCampaign(c.id, { creative: { kind: "headline", label: e.target.value, ...(named ? { accountId: named.id } : {}) } })} /></label>
        </Section>
      )}
      <Section title="Thought Leader Ad · from the founder's post">
        <div className="col" style={{ gap: 6 }}>{tla.slice(0, 4).map((x) => <label key={x.id} className="abmopt"><input type="radio" name="cr" checked={!!on("tla", x.id)} onChange={() => abm.editCampaign(c.id, { creative: { kind: "tla", postId: x.id, label: `Founder's post: “${x.text}”` } })} /><span>“{x.text}”</span></label>)}</div>
      </Section>
      <Section title="From Creatives" action={<Link href="/creatives/sets">Creative sets</Link>}>
        {imgs.length ? <div className="col" style={{ gap: 6 }}>{imgs.slice(0, 6).map((x) => <label key={x.id} className="abmopt"><input type="radio" name="cr" checked={!!on("creative", x.id)} onChange={() => abm.editCampaign(c.id, { creative: { kind: "creative", id: x.id, label: x.headline } })} /><span>{x.headline} <span className="dim small">· {x.title}</span></span></label>)}</div>
          : <span className="small dim">No approved images yet · <Link href="/creatives">Creatives</Link></span>}
      </Section>
    </div>
  );
}

function Budget({ c }: { c: Campaign }) {
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Budget</b>
      <label className="sxrow"><span title={`LinkedIn's minimum is $${MIN_DAILY} a day`}>Daily budget</span><span className="row" style={{ gap: 8 }}><input className="input" style={{ width: 120 }} type="number" min={MIN_DAILY} aria-label="Daily budget" value={c.daily} onChange={(e) => abm.editCampaign(c.id, { daily: Number(e.target.value) })} /><span className={c.daily < MIN_DAILY ? "warnt small" : "small dim"}>{c.daily < MIN_DAILY ? `At least $${MIN_DAILY}` : `about ${money(c.daily * 30)} a month`}</span></span></label>
      <label className="sxrow"><span title="Spend stops at this amount each month">Monthly cap</span><span className="row" style={{ gap: 8 }}><input className="input" style={{ width: 120 }} type="number" min={0} aria-label="Monthly cap" value={c.cap} onChange={(e) => abm.editCampaign(c.id, { cap: Number(e.target.value) })} /><span className="small dim">{c.cap < c.daily * 30 ? `stops around day ${Math.max(1, Math.floor(c.cap / Math.max(1, c.daily)))}` : ""}</span></span></label>
    </div>
  );
}

function checksOf(p: ReturnType<typeof useAbm>, c: Campaign): [boolean, string, string][] {
  const aud = audience(p, c);
  return [
    [c.companies.length > 0 && c.companies.length <= MAX_COMPANIES, `${c.companies.length} compan${c.companies.length === 1 ? "y" : "ies"}`, `1 to ${MAX_COMPANIES}`],
    [c.titles.length > 0, `${c.titles.length} job titles · ${c.seniority.length} seniority levels`, "At least one title"],
    [aud >= MIN_AUDIENCE, `Audience ${aud}`, `LinkedIn needs ${MIN_AUDIENCE}+ members`],
    [!!c.creative, c.creative ? c.creative.label : "No creative", "Pick one"],
    [c.daily >= MIN_DAILY && c.cap > 0, `$${c.daily} a day · ${money(c.cap)} cap`, `At least $${MIN_DAILY} a day`],
    [!!p.settings.linkedin, p.settings.linkedin ? `LinkedIn Ads · ${p.settings.linkedin.account}` : "LinkedIn Ads not connected", "Connect it in Settings"],
  ];
}

function Check({ c, go }: { c: Campaign; go: (s: Step) => void }) {
  const p = useAbm(); const aud = audience(p, c); const checks = checksOf(p, c);
  const mgr = !c.seniority.includes("Manager") ? audience(p, { ...c, seniority: [...c.seniority, "Manager"] }) - aud : 0;
  const nextTier = targets(p).filter((a) => a.tier === Math.min(3, c.tier + 1) && a.tier !== c.tier && !c.companies.includes(a.id)).map((a) => a.id);
  const more = nextTier.length ? audience(p, { ...c, companies: [...c.companies, ...nextTier] }) - aud : 0;
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Check</b>
      <div className="col" style={{ gap: 4 }}>{checks.map(([ok, text, need]) => <div key={need} className={`flag ${ok ? "done" : "amber"} small`}><span className="row" style={{ gap: 8 }}><Icon name={ok ? "check2" : "info"} size={13} />{text}</span>{!ok && <span className="dim">{need}</span>}</div>)}</div>
      {c.titles.length > 0 && aud < MIN_AUDIENCE && (
        <div className="col" style={{ gap: 6 }}>
          <span className="small"><Status tone="warn">On hold</Status> <span className="dim">until the audience is {MIN_AUDIENCE}+</span></span>
          <div className="row" style={{ gap: 8 }}>
            {mgr > 0 && <button className="btn small" onClick={() => abm.editCampaign(c.id, { seniority: [...c.seniority, "Manager"] })}>Add Manager seniority (+{mgr})</button>}
            {more > 0 && <button className="btn small" onClick={() => abm.editCampaign(c.id, { companies: [...c.companies, ...nextTier] })}>Add {nextTier.length} tier {Math.min(3, c.tier + 1)} companies (+{more})</button>}
            <button className="btn ghost small" onClick={() => go("People")}>Add job titles</button>
          </div>
        </div>
      )}
    </div>
  );
}

function Launch({ c }: { c: Campaign }) {
  const p = useAbm(); const s = useStore(); const ok = checksOf(p, c).every(([x]) => x);
  const may = can(s, "abm", "approve");
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Approve and launch</b>
      <dl className="abmdl"><dt>Companies</dt><dd>{c.companies.length}</dd><dt>People</dt><dd>{c.titles.join(", ") || "–"} · {c.seniority.join(", ") || "any seniority"}</dd><dt>Creative</dt><dd>{c.creative?.label ?? "–"}</dd><dt>Budget</dt><dd>${c.daily} a day · {money(c.cap)} a month cap</dd><dt>Audience</dt><dd>{audience(p, c)} members</dd></dl>
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        {c.state === "draft" && <button className="btn primary" disabled={!ok || !may} title={!ok ? "Fix the checks first" : !may ? "Ask an owner or admin to approve" : undefined} onClick={() => abm.approveCampaign(c.id)}>Approve campaign</button>}
        {c.state === "approved" && (p.settings.linkedin ? <button className="btn primary" onClick={() => abm.launch(c.id)}>Launch on LinkedIn</button> : <Link className="btn primary" href="/outbound/settings?tab=abm#linkedin">Connect LinkedIn Ads</Link>)}
      </div>
    </div>
  );
}

function Results({ c }: { c: Campaign }) {
  const p = useAbm();
  const shown = c.results.filter((r) => r.impressions + r.clicks >= 3);
  const hidden = c.results.length - shown.length;
  return (
    <div>
      <div className="small dim" style={{ marginBottom: 8 }} title="LinkedIn reports per company 12–24 h late, top 100 a day">Since {new Date(c.launchedAt ?? "").toLocaleDateString("en-US", { day: "numeric", month: "short" })} · {money(c.spend)} of {money(c.cap)} this month</div>
      {shown.length ? <div className="tcard"><table className="dt ah">
        <thead><tr><th>Company</th><th className="num">Impressions</th><th className="num">Clicks</th><th className="num">CTR</th><th>Engaged</th><th /></tr></thead>
        <tbody>{shown.sort((x, y) => y.clicks - x.clicks || y.impressions - x.impressions).map((r) => { const a = accOf(p, r.accountId); return (
          <tr key={r.accountId}><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{a && <Favicon domain={a.domain} size={16} />}<Link href={`/outbound/accounts/${r.accountId}`}>{a?.name}</Link></span></td>
            <td className="num">{r.impressions.toLocaleString("en-US")}</td><td className="num">{r.clicks}</td><td className="num">{r.impressions ? `${((r.clicks / r.impressions) * 100).toFixed(1)}%` : "–"}</td>
            <td>{r.engaged ? <Status tone="good">Engaged</Status> : <span className="dim">–</span>}</td>
            <td>{a && <FollowUp account={{ entityId: a.id, abmAccountId: a.id, name: a.name, domain: a.domain, tier: a.tier ?? null, industry: a.industry, employees: a.employees }} />}</td></tr>); })}</tbody>
      </table></div> : <Empty icon="bars" title="No results yet" text="Results per company arrive 12–24 h after launch." />}
      {hidden > 0 && <div className="small dim" style={{ marginTop: 8 }}>{hidden === 1 ? "1 company with fewer than 3 events doesn't" : `${hidden} companies with fewer than 3 events don't`} show (LinkedIn&apos;s rule).</div>}
    </div>
  );
}
