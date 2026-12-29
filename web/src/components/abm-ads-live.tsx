"use client";
// ABM LinkedIn Ads, live: Ads list, the campaign wizard (Companies · People · Creative · Budget · Check · Launch) with
// results per company, and Settings › LinkedIn Ads, on /api/abm/linkedin. No supplier, cost or credit is shown.
import { fitPicture } from "@/lib/fit-picture";
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { TierTag } from "./abm-ui";
import { Favicon, MetricStrip } from "./datatable";
import { Icon } from "./icons";
import { Empty, ErrorLine, List, PageHeader, Row, Section, Skel, SkelTable, Status } from "./ui";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { FollowUp, KindTag, NewCampaignDialog } from "./account-ads-slot";
import { LandsOn } from "./lands-on";

type Urn = { urn: string; name: string };
type LiStatus = { configured: boolean; connected: boolean; state: "not_connected" | "reconnect" | "pick_account" | "ready"; adAccount: { id: string; name: string; role: string; currency: string; page: string | null } | null;
  expiresSoon: boolean; connectedBy: string | null; error: string | null; accounts?: { id: string; name: string; role: string; canWrite: boolean; currency: string; test: boolean }[]; tier: { name: "development" | "standard"; limit: number | null; used?: number | null } };
type Row_ = { id: string; name: string; tier: number; kind?: "tier" | "one" | "cluster"; status: string; companies: number; audience: number | null; daily: number; total: number; creative: "image" | "tla" | null; tlaState: string | null; spend: number; impressions: number; clicks: number; launchedAt: string | null; error: string | null };
type Acc = { id: string; name: string; domain: string; tier: number; li_org_urn: string | null; li_org_name?: string | null; li_status: string | null };
type Check = { key: string; ok: boolean; text: string; need: string };
type View = {
  campaign: { id: string; name: string; tier: number; status: string; accountIds: string[]; titles: Urn[]; seniorities: string[]; locations: Urn[]; objective: string; daily: number; total: number; startAt: string | null; endAt: string | null;
    landingUrl: string; creative: { kind?: "image" | "tla"; imageUrn?: string; fileName?: string; headline?: string; text?: string; postUrn?: string; author?: string }; notPolitical: boolean; audience: number | null;
    onLinkedIn: boolean; creativeOnLinkedIn: boolean; tlaState: string | null; error: string | null; approvedBy: string | null; launchedAt: string | null; spend: number; impressions: number; clicks: number; lastSyncAt: string | null };
  accounts: Acc[]; checks: Check[]; results: { org_urn: string; account_id: string | null; entity_id?: string | null; name: string | null; domain: string | null; impressions: number; clicks: number; landing_clicks: number; engagements: number; cost: number }[]; note: string; leftOut?: number;
};

// LinkedIn's required wording, verbatim (pipeline/abm/linkedin/campaigns.ts has the sources).
const DISCRIMINATION = "LinkedIn tools may not be used to discriminate based on personal characteristics like gender, age, race, or ethnicity.";
const POLITICAL = "I confirm this is not political advertising. None of my ads qualify as political advertising under the law of the targeted countries, including EU law for ads targeted to the EU. Advertisers must comply with Linkedin's policies and regulatory requirements.";
const SENIORITIES: Urn[] = [["1", "Unpaid"], ["2", "Training"], ["3", "Entry"], ["4", "Senior"], ["5", "Manager"], ["6", "Director"], ["7", "VP"], ["8", "CXO"], ["9", "Partner"], ["10", "Owner"]].map(([n, name]) => ({ urn: `urn:li:seniority:${n}`, name: name! }));
const STATE: Record<string, [string, "good" | "warn" | "bad" | "acc" | "mute"]> = {
  draft: ["Draft", "mute"], on_hold: ["On hold: audience under 300", "warn"], pushed: ["Draft on LinkedIn", "acc"], active: ["Live", "good"], paused: ["Paused", "mute"], failed: ["Needs attention", "bad"],
};
const money = (n: number) => `$${Math.round(n).toLocaleString("en-US")}`;

async function api<T>(path: string, body?: unknown, method = "POST"): Promise<T> {
  const r = await fetch(path, body === undefined && method === "POST" ? { cache: "no-store" } : { method, headers: { "content-type": "application/json" }, body: method === "DELETE" ? undefined : JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw Object.assign(new Error(j?.error ?? "That didn't work. Try again."), { code: j?.code });
  return j as T;
}
function useLoad<T>(path: string): [T | null, string, () => void, (v: T) => void] {
  const [v, setV] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => { setErr(""); api<T>(path).then(setV).catch((e) => setErr(e.message)); }, [path]);
  useEffect(load, [load]);
  return [v, err, load, setV];
}
const Loading = () => <div className="col" style={{ gap: 16 }}><Skel w={240} h={28} /><SkelTable rows={4} cols={6} /></div>;

function Connect({ s }: { s: LiStatus }) {
  if (s.state === "ready") return null;
  const label = s.state === "reconnect" ? "Reconnect LinkedIn" : s.state === "pick_account" ? "Pick an ad account" : "Connect LinkedIn Ads";
  return s.state === "pick_account" ? <Link className="btn primary" href="/outbound/settings?tab=abm#linkedin">{label}</Link>
    : <a className="btn primary" href="/api/abm/linkedin/start" aria-disabled={!s.configured} title={s.configured ? undefined : "Not available yet · ask your GTM Engineers team"}>{label}</a>;
}

// ---- Ads list ---------------------------------------------------------------------------------------------------------------
export function LiveAds() {
  const router = useRouter();
  const [d, err, load] = useLoad<{ campaigns: Row_[]; linkedin: LiStatus }>("/api/abm/linkedin/campaigns");
  const [msg, setMsg] = useState(""); const [making, setMaking] = useState(false);
  if (!d) return err ? <div><PageHeader title="Ads" /><ErrorLine onRetry={load}>{err}</ErrorLine></div> : <Loading />;
  const s = d.linkedin; const live = d.campaigns.filter((c) => c.launchedAt);
  const imp = live.reduce((a, c) => a + c.impressions, 0), clicks = live.reduce((a, c) => a + c.clicks, 0);
  const start = async (tier: number) => { setMsg(""); try { const v = await api<View>("/api/abm/linkedin/campaigns", { tier }); router.push(`/outbound/ads/${v.campaign.id}`); } catch (e) { setMsg((e as Error).message); } };
  return (
    <div>
      <PageHeader title="Ads" sub={s.adAccount ? `LinkedIn Ads · ${s.adAccount.name}` : "LinkedIn Ads not connected"}
        actions={s.state !== "ready" ? <Connect s={s} /> : <span className="row" style={{ gap: 6 }}><select className="input" aria-label="Whole tier" value="" onChange={(e) => e.target.value && start(Number(e.target.value))} title="One campaign for every account in a tier">
          <option value="">Whole tier…</option>{[1, 2, 3].map((t) => <option key={t} value={t}>Tier {t} campaign</option>)}</select><button className="btn primary" onClick={() => setMaking(true)}>New campaign</button></span>} />
      {s.state === "reconnect" && <ErrorLine>LinkedIn signed us out. Reconnect to keep campaigns and results going.</ErrorLine>}
      {msg && <ErrorLine>{msg}</ErrorLine>}
      {live.length > 0 && <MetricStrip items={[
        { label: "Spend", value: money(live.reduce((a, c) => a + c.spend, 0)), sub: "on your LinkedIn ad account" },
        { label: "Impressions", value: imp.toLocaleString("en-US") },
        { label: "Clicks", value: clicks, sub: imp ? `${((clicks / imp) * 100).toFixed(2)}% CTR` : undefined },
      ]} />}
      <div style={{ height: 16 }} />
      {!d.campaigns.length ? <Empty icon="megaphone" title="No campaigns yet" text="1:1 for accounts with 300+ members on LinkedIn, 1:few clusters for the rest." /> : ([["1:1", d.campaigns.filter((c) => c.kind === "one")], ["1:few", d.campaigns.filter((c) => c.kind !== "one")]] as const).map(([title, list]) => list.length ? (
        <Section key={title} title={<span>{title} <span className="dim small">· {list.length}</span></span>}><div className="tcard"><table className="dt ah">
          <thead><tr><th>Campaign</th><th>Tier</th><th className="num" title="Up to 200 companies per campaign">Companies</th><th className="num" title="LinkedIn needs 300+ members">Audience</th><th>Creative</th><th className="num">Daily</th><th className="num">CTR</th><th>Status</th></tr></thead>
          <tbody>{list.map((c) => <LiveRow key={c.id} c={c} />)}</tbody>
        </table></div></Section>) : null)}
      {making && <NewCampaignDialog onClose={() => setMaking(false)} />}
    </div>
  );
}

function LiveRow({ c }: { c: Row_ }) {
  const [open, setOpen] = useState(false); const [v, setV] = useState<View | null>(null);
  useEffect(() => { if (open && !v) api<View>(`/api/abm/linkedin/campaigns/${c.id}`).then(setV).catch(() => {}); }, [open, v, c.id]);
  const [label, tone] = c.tlaState === "needs_approval" ? ["Needs LinkedIn approval", "warn" as const] : STATE[c.status] ?? [c.status, "mute" as const];
  const rows = (v?.results ?? []).filter((r) => r.account_id);
  return <>
            <tr>
              <td><span className="row" style={{ gap: 6, flexWrap: "nowrap" }}><button className="btn ghost small" style={{ padding: "0 4px" }} aria-expanded={open} aria-label={open ? "Hide companies" : "Show companies"} onClick={() => setOpen(!open)}><span style={{ display: "inline-flex", transform: open ? "none" : "rotate(-90deg)" }}><Icon name="down" size={12} /></span></button><Link href={`/outbound/ads/${c.id}`}><b>{c.name}</b></Link><KindTag kind={c.kind} /></span></td>
              <td><TierTag tier={c.tier} /></td>
              <td className="num">{c.companies}</td>
              <td className="num">{c.audience === null ? <span className="dim">–</span> : <span className={c.audience < 300 ? "warnt" : ""}>{c.audience < 300 ? "under 300" : c.audience.toLocaleString("en-US")}</span>}</td>
              <td>{c.creative === "tla" ? <span className="tag mute">Thought Leader</span> : c.creative === "image" ? "Image" : <span className="dim">–</span>}</td>
              <td className="num">${c.daily}</td>
              <td className="num">{c.impressions ? `${((c.clicks / c.impressions) * 100).toFixed(2)}%` : "–"}</td>
              <td><Status tone={tone}>{label}</Status></td>
            </tr>
            {open && (!v ? <tr><td colSpan={8} className="small dim" style={{ paddingLeft: 36 }}>Loading…</td></tr> : rows.length ? rows.map((r) => (
              <tr key={r.org_urn}><td style={{ paddingLeft: 36 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{r.domain && <Favicon domain={r.domain} name={r.name ?? ""} size={16} />}<Link href={`/outbound/accounts/${r.entity_id ?? r.account_id}?tab=ads`}>{r.name}</Link></span></td>
                <td colSpan={2} className="small dim">{r.impressions.toLocaleString("en-US")} impressions</td><td className="num small">{r.clicks} clicks</td><td colSpan={3} />
                <td><FollowUp account={{ entityId: r.entity_id ?? r.account_id!, abmAccountId: r.account_id, name: r.name ?? "", domain: r.domain ?? "", tier: c.tier as 1 | 2 | 3, industry: null, employees: null }} /></td></tr>))
              : <tr><td colSpan={8} className="small dim" style={{ paddingLeft: 36 }}>{c.launchedAt ? "No company has 3+ events yet (LinkedIn's rule)" : "Results per company show once it's live"}</td></tr>)}
  </>;
}

// ---- One campaign -----------------------------------------------------------------------------------------------------------
const STEPS = ["Companies", "People", "Creative", "Budget", "Check", "Launch"] as const;
type Step = (typeof STEPS)[number];

export function LiveCampaign() {
  const { id } = useParams<{ id: string }>(); const qs = useSearchParams();
  const [v, err, load, setV] = useLoad<View>(`/api/abm/linkedin/campaigns/${id}`);
  const [step, setStep] = useState<Step>(() => (STEPS as readonly string[]).includes(qs.get("step") ?? "") ? qs.get("step") as Step : "Companies"); const [tab, setTab] = useState<"results" | "setup">("results");
  const [msg, setMsg] = useState(""); const [busy, setBusy] = useState("");
  if (!v) return err ? <div><PageHeader back={["/outbound/ads", "Ads"]} title="Campaign" /><ErrorLine onRetry={load}>{err}</ErrorLine></div> : <Loading />;
  const c = v.campaign; const launched = !!c.launchedAt;
  const run = async (what: string, body: Record<string, unknown>, path = `/api/abm/linkedin/campaigns/${c.id}`) => {
    setBusy(what); setMsg("");
    try { const r = await api<View & { view?: View }>(path, body); setV({ ...(r.view ?? r), note: v.note }); return r; } catch (e) { setMsg((e as Error).message); return null; } finally { setBusy(""); }
  };
  const save = (patch: Record<string, unknown>) => run("save", { do: "save", ...patch });
  const [label, tone] = c.tlaState === "needs_approval" ? ["Needs LinkedIn approval", "warn" as const] : STATE[c.status] ?? [c.status, "mute" as const];
  return (
    <div>
      <PageHeader back={["/outbound/ads", "Ads"]} title={<span className="row" style={{ gap: 8 }}>{c.name}<KindTag kind={(c as any).kind} /><TierTag tier={c.tier} /></span>}
        sub={<span><Status tone={tone}>{label}</Status> · {c.accountIds.length} companies · {c.audience === null ? "audience not checked" : c.audience < 300 ? "audience under 300" : `audience ${c.audience.toLocaleString("en-US")}`} · ${c.daily} a day</span>}
        actions={launched ? <button className="btn" disabled={!!busy} onClick={() => run("pause", { do: c.status === "paused" ? "resume" : "pause" })}>{c.status === "paused" ? "Resume campaign" : "Pause campaign"}</button> : undefined} />
      {msg && <ErrorLine>{msg}</ErrorLine>}
      {c.error && !msg && <ErrorLine>{c.error}</ErrorLine>}
      {launched && <div className="tabs" role="tablist" style={{ marginBottom: 16 }}>{([["results", "Results"], ["setup", "Setup"]] as const).map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}</div>}
      {launched && tab === "results" ? <Results v={v} onSync={() => run("sync", {}, "/api/abm/linkedin/sync").then(load)} busy={busy} /> : (
        <div className="abmwiz">
          <nav className="abmsteps" aria-label="Steps">{STEPS.map((s, i) => <button key={s} className={step === s ? "on" : ""} onClick={() => setStep(s)}><span>{i + 1}</span>{s}</button>)}</nav>
          <div className="card" style={{ padding: 16, minWidth: 0 }}>
            {step === "Companies" && <Companies v={v} save={save} reload={load} />}
            {step === "People" && <People v={v} save={save} />}
            {step === "Creative" && <Creative v={v} save={save} setV={(x) => setV({ ...x, note: v.note })} setMsg={setMsg} />}
            {step === "Budget" && <Budget v={v} save={save} run={run} />}
            {step === "Check" && <CheckStep v={v} run={run} save={save} busy={busy} go={setStep} />}
            {step === "Launch" && <Launch v={v} run={run} busy={busy} />}
            {step !== "Launch" && <div className="row" style={{ justifyContent: "flex-end", marginTop: 16 }}><button className="btn" onClick={() => setStep(STEPS[STEPS.indexOf(step) + 1]!)}>Next: {STEPS[STEPS.indexOf(step) + 1]}</button></div>}
          </div>
        </div>
      )}
    </div>
  );
}

function Companies({ v, save, reload }: { v: View; save: (p: Record<string, unknown>) => Promise<unknown>; reload: () => void }) {
  const [all, , loadAll] = useLoad<{ accounts: Acc[] }>("/api/abm/linkedin/accounts");
  const [finding, setFinding] = useState<string | null>(null); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState("");
  const c = v.campaign;
  if (!all) return <Skel w={300} h={20} />;
  const accs = all.accounts.filter((a) => a.tier === c.tier || c.accountIds.includes(a.id));
  const unresolved = accs.filter((a) => !a.li_org_urn || a.li_status === "not_found");
  const unchecked = accs.filter((a) => a.li_status === null || a.li_status === "unconfirmed").length;
  const toggle = (id: string) => save({ accountIds: c.accountIds.includes(id) ? c.accountIds.filter((x) => x !== id) : [...c.accountIds, id] });
  const find = async () => { setBusy(true); setMsg(""); try { await api("/api/abm/linkedin/accounts", { resolve: true }); loadAll(); reload(); } catch (e) { setMsg((e as Error).message); } finally { setBusy(false); } };
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="spread"><b>Companies</b><span className="small"><Status tone={c.accountIds.length > 200 ? "bad" : "mute"}>{c.accountIds.length} of 200 max</Status></span></div>
      {msg && <ErrorLine>{msg}</ErrorLine>}
      {unchecked > 0 && <div className="row" style={{ gap: 8 }}><span className="small">{unchecked} not looked up on LinkedIn yet</span><button className="btn small" disabled={busy} onClick={find}>{busy ? "Finding…" : "Find them on LinkedIn"}</button></div>}
      <div className="abmco">{accs.map((a) => (
        <label key={a.id} className="checkchip-like" title={a.li_org_name ? `On LinkedIn: ${a.li_org_name}` : undefined}>
          <input type="checkbox" checked={c.accountIds.includes(a.id)} onChange={() => toggle(a.id)} /><Favicon domain={a.domain} size={14} />{a.name}
          {(!a.li_org_urn || a.li_status === "not_found") && <span className="warnt small">not found</span>}
        </label>))}</div>
      {unresolved.length > 0 && (
        <Section title="Not found on LinkedIn">
          <List>{unresolved.map((a) => <Row key={a.id} icon={<Favicon domain={a.domain} size={18} />} title={a.name} meta={a.domain}
            right={<button className="btn small" onClick={() => setFinding(finding === a.id ? null : a.id)}>Find on LinkedIn</button>} />)}</List>
          {finding && <Typeahead facet="employers" placeholder="Company name on LinkedIn" initial={accs.find((a) => a.id === finding)?.name ?? ""}
            onPick={async (x) => { try { await api("/api/abm/linkedin/accounts", { accountId: finding, urn: x.urn, name: x.name }); setFinding(null); loadAll(); reload(); } catch (e) { setMsg((e as Error).message); } }} />}
        </Section>
      )}
      {(v.leftOut ?? 0) > 0 && <span className="small warnt">LinkedIn takes up to 200 companies in one campaign: {v.leftOut} more in this tier aren't in it. Make a second campaign for them.</span>}
      <span className="small dim">Customers, open deals and competitors stay out · companies not found on LinkedIn can't be targeted</span>
    </div>
  );
}

function Typeahead({ facet, placeholder, onPick, initial = "" }: { facet: "employers" | "titles" | "locations"; placeholder: string; onPick: (x: Urn) => void; initial?: string }) {
  const [t, setT] = useState(initial); const [items, setItems] = useState<Urn[]>([]); const [err, setErr] = useState("");
  useEffect(() => {
    if (t.trim().length < 2) { setItems([]); return; }
    const h = setTimeout(() => { api<{ items: Urn[] }>(`/api/abm/linkedin/typeahead?facet=${facet}&q=${encodeURIComponent(t.trim())}`).then((r) => { setItems(r.items); setErr(""); }).catch((e) => setErr(e.message)); }, 250);
    return () => clearTimeout(h);
  }, [t, facet]);
  return (
    <div className="col" style={{ gap: 4 }}>
      <input className="input" aria-label={placeholder} placeholder={placeholder} value={t} onChange={(e) => setT(e.target.value)} />
      {err && <span className="small warnt">{err}</span>}
      {items.length > 0 && <div className="row" style={{ gap: 6 }}>{items.map((x) => <button key={x.urn} className="btn small ghost" onClick={() => { onPick(x); setT(""); setItems([]); }}>{x.name}</button>)}</div>}
    </div>
  );
}

function People({ v, save }: { v: View; save: (p: Record<string, unknown>) => Promise<unknown> }) {
  const c = v.campaign;
  const chip = (x: Urn, key: "titles" | "locations") => <span key={x.urn} className="tag mute">{x.name}<button className="btn ghost small" style={{ padding: "0 2px", minHeight: 0 }} aria-label={`Remove ${x.name}`} onClick={() => save({ [key]: c[key].filter((y) => y.urn !== x.urn) })}>✕</button></span>;
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Job titles and seniority</b>
      <div className="row" style={{ gap: 6 }}>{c.titles.map((x) => chip(x, "titles"))}</div>
      <Typeahead facet="titles" placeholder="Add a job title" onPick={(x) => { if (!c.titles.some((y) => y.urn === x.urn)) save({ titles: [...c.titles, x] }); }} />
      <div className="prfield"><span title="Shown to these titles OR these seniority levels">Seniority</span>
        <div className="chips">{SENIORITIES.map((s) => <button key={s.urn} className={c.seniorities.includes(s.urn) ? "on" : ""} onClick={() => save({ seniorities: c.seniorities.includes(s.urn) ? c.seniorities.filter((u) => u !== s.urn) : [...c.seniorities, s.urn] })}>{s.name}</button>)}</div></div>
      <b>Locations</b>
      <div className="row" style={{ gap: 6 }}>{c.locations.map((x) => chip(x, "locations"))}</div>
      <Typeahead facet="locations" placeholder="Add a country or region" onPick={(x) => { if (!c.locations.some((y) => y.urn === x.urn)) save({ locations: [...c.locations, x] }); }} />
      <div className="abmnotice" role="note"><Icon name="info" size={14} /><span>{DISCRIMINATION} <a href="https://www.linkedin.com/help/lms/answer/86856" target="_blank" rel="noreferrer">Learn more ↗</a></span></div>
    </div>
  );
}

function Creative({ v, save, setV, setMsg }: { v: View; save: (p: Record<string, unknown>) => Promise<unknown>; setV: (v: View) => void; setMsg: (m: string) => void }) {
  const c = v.campaign; const cr = c.creative ?? {};
  const [kind, setKind] = useState<"image" | "tla">(cr.kind ?? "image");
  const [headline, setHeadline] = useState(cr.headline ?? ""); const [text, setText] = useState(cr.text ?? "");
  const [post, setPost] = useState(cr.postUrn ?? ""); const [author, setAuthor] = useState(cr.author ?? ""); const [up, setUp] = useState(false); const [landing, setLanding] = useState(false);
  const upload = async (f: File) => {
    setUp(true); setMsg("");
    try { const fd = new FormData(); fd.set("file", await fitPicture(f, 4_800_000)); const r = await fetch(`/api/abm/linkedin/campaigns/${c.id}/image`, { method: "POST", body: fd }); const j = await r.json(); if (!r.ok) throw new Error(j?.error ?? "That didn't work"); setV(j); }
    catch (e) { setMsg((e as Error).message); } finally { setUp(false); }
  };
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Creative</b>
      <div className="chips">{([["image", "Single image"], ["tla", "Thought Leader Ad"]] as const).map(([k, l]) => <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{l}</button>)}</div>
      {kind === "image" ? (<>
        <label className="sxrow"><span>Image</span><span className="row" style={{ gap: 8 }}><input type="file" accept="image/png,image/jpeg,image/gif" aria-label="Image" disabled={up} onChange={(e) => { const f = e.target.files?.[0]; if (f) upload(f); }} />{cr.imageUrn ? <span className="small">{cr.fileName}</span> : <span className="small dim" title="1200 × 627 works best">PNG or JPG</span>}</span></label>
        <label className="sxrow"><span>Headline</span><input className="input" aria-label="Headline" value={headline} maxLength={200} onChange={(e) => setHeadline(e.target.value)} /></label>
        <label className="sxrow"><span>Text</span><textarea className="input" rows={3} aria-label="Text" value={text} maxLength={600} onChange={(e) => setText(e.target.value)} /></label>
        <span className="small dim">Posted on your Company Page without showing in its feed (a direct sponsored post) · <Link href="/creatives">Creatives</Link></span>
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small" onClick={() => save({ creative: { kind: "image", headline, text } })}>Save creative</button></div>
      </>) : (<>
        <label className="sxrow"><span title="Use “Embed this post” on LinkedIn and paste it, or the post link">Post</span><input className="input" aria-label="Post" placeholder="Paste the embed code or post link" value={post} onChange={(e) => setPost(e.target.value)} /></label>
        <label className="sxrow"><span>Whose post</span><input className="input" aria-label="Whose post" placeholder="Name and role" value={author} onChange={(e) => setAuthor(e.target.value)} /></label>
        <span className="small dim">The author approves sponsoring it on LinkedIn before it can run</span>
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small" onClick={() => save({ creative: { kind: "tla", post, author } })}>Save creative</button></div>
      </>)}
      {kind === "image" && <div className="sxrow"><span title="One link per ad: Ads → pages shows and changes the same one">Lands on</span>
        <LandsOn value={c.landingUrl} accountId={(c as any).kind === "one" ? c.accountIds[0] : null} industry={(c as any).kind === "cluster" ? String((c as any).clusterKey ?? "").split("|")[1] : null}
          live={c.status === "active" || c.status === "paused"} busy={landing}
          onPick={async (target) => {
            setLanding(true); setMsg("");
            try { await api("/api/abm/lp/landing", { campaign: { kind: "linkedin", id: c.id }, target }); setV(await api<View>(`/api/abm/linkedin/campaigns/${c.id}`)); }
            catch (e) { setMsg((e as Error).message); } finally { setLanding(false); }
          }} /></div>}
    </div>
  );
}

function Budget({ v, save, run }: { v: View; save: (p: Record<string, unknown>) => Promise<unknown>; run: (w: string, b: Record<string, unknown>) => Promise<unknown> }) {
  const c = v.campaign; const [daily, setDaily] = useState(c.daily); const [total, setTotal] = useState(c.total);
  const live = c.status === "active" || c.status === "paused";
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Budget</b>
      <label className="sxrow"><span title="LinkedIn's minimum is $10 a day">Daily budget</span><span className="row" style={{ gap: 8 }}><input className="input" style={{ width: 120 }} type="number" min={10} aria-label="Daily budget" value={daily} onChange={(e) => setDaily(Number(e.target.value))} /><span className={daily < 10 ? "warnt small" : "small dim"}>{daily < 10 ? "At least $10" : `about ${money(daily * 30)} a month`}</span></span></label>
      <label className="sxrow"><span title="Spend stops at this amount">Total cap</span><span className="row" style={{ gap: 8 }}><input className="input" style={{ width: 120 }} type="number" min={10} aria-label="Total cap" value={total} onChange={(e) => setTotal(Number(e.target.value))} /><span className="small dim">{total >= daily ? `stops around day ${Math.max(1, Math.floor(total / Math.max(1, daily)))}` : ""}</span></span></label>
      {!live && <label className="sxrow"><span>Start</span><input className="input" type="date" aria-label="Start" defaultValue={c.startAt?.slice(0, 10)} onBlur={(e) => e.target.value && save({ startAt: e.target.value })} /></label>}
      <span className="small dim">Spend is on your own LinkedIn ad account</span>
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small" disabled={daily < 10 || total < daily} onClick={() => (live ? run("budget", { do: "budget", daily, total }) : save({ daily, total }))}>Save budget</button></div>
    </div>
  );
}

function CheckStep({ v, run, save, busy, go }: { v: View; run: (w: string, b: Record<string, unknown>) => Promise<any>; save: (p: Record<string, unknown>) => Promise<unknown>; busy: string; go: (s: Step) => void }) {
  const c = v.campaign; const [fixes, setFixes] = useState<{ kind: string; label: string; patch: Record<string, unknown> }[]>([]);
  const check = async () => { const r = await run("audience", { do: "audience" }); setFixes(r?.fixes ?? []); };
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="spread"><b>Check</b><button className="btn small" disabled={!!busy} onClick={check}>{busy === "audience" ? "Checking…" : "Check audience"}</button></div>
      <div className="col" style={{ gap: 4 }}>{v.checks.map((x) => <div key={x.key} className={`flag ${x.ok ? "done" : "amber"} small`}><span className="row" style={{ gap: 8 }}><Icon name={x.ok ? "check2" : "info"} size={13} />{x.text}</span>{!x.ok && <span className="dim">{x.need}</span>}</div>)}</div>
      {c.audience !== null && c.audience < 300 && (
        <div className="col" style={{ gap: 6 }}>
          <span className="small"><Status tone="warn">On hold: audience under 300</Status></span>
          <div className="row" style={{ gap: 8 }}>{fixes.filter((f) => f.kind !== "titles").map((f) => <button key={f.kind} className="btn small" onClick={async () => { await save(f.patch); await check(); }}>{f.label}</button>)}
            <button className="btn ghost small" onClick={() => go("People")}>Add job titles</button></div>
        </div>
      )}
      <label className="row" style={{ gap: 8, alignItems: "flex-start" }}><input type="checkbox" checked={c.notPolitical} onChange={(e) => save({ notPolitical: e.target.checked })} />
        <span className="small">{POLITICAL} <a href="https://www.linkedin.com/legal/ads-policy" target="_blank" rel="noreferrer">Learn more ↗</a></span></label>
    </div>
  );
}

function Launch({ v, run, busy }: { v: View; run: (w: string, b: Record<string, unknown>, p?: string) => Promise<unknown>; busy: string }) {
  const s = useStore(); const may = can(s, "abm", "approve");
  const c = v.campaign; const ok = v.checks.every((x) => x.ok);
  return (
    <div className="col" style={{ gap: 12 }}>
      <b>Approve and launch</b>
      <dl className="abmdl"><dt>Companies</dt><dd>{v.accounts.filter((a) => a.li_org_urn).length} on LinkedIn</dd><dt>People</dt><dd>{c.titles.map((t) => t.name).join(", ") || "–"} · {c.seniorities.map((u) => SENIORITIES.find((x) => x.urn === u)?.name).join(", ") || "any seniority"}</dd>
        <dt>Where</dt><dd>{c.locations.map((l) => l.name).join(", ") || "–"}</dd><dt>Creative</dt><dd>{c.creative?.kind === "tla" ? `Thought Leader Ad · ${c.creative.author || "member's post"}` : c.creative?.kind === "image" ? c.creative.headline || c.creative.fileName : "–"}</dd>
        <dt>Budget</dt><dd>${c.daily} a day · {money(c.total)} total</dd><dt>Audience</dt><dd>{c.audience === null ? "not checked" : c.audience < 300 ? "under 300" : c.audience.toLocaleString("en-US")}</dd></dl>
      {c.tlaState === "needs_approval" && <div className="flag amber small"><span>Needs LinkedIn approval: the post's author approves sponsoring it on LinkedIn</span><button className="btn small" disabled={!!busy} onClick={() => run("recheck", { do: "recheck" })}>Check again</button></div>}
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        {(c.status === "draft" || c.status === "on_hold") && <button className="btn primary" disabled={!!busy || !v.checks.filter((x) => x.key !== "political").every((x) => x.ok)} title={!ok ? "Fix the checks first" : undefined} onClick={() => run("push", { do: "push" })}>{busy === "push" ? "Creating…" : "Create draft on LinkedIn"}</button>}
        {c.status === "pushed" && <button className="btn primary" disabled={!!busy || !may || !ok || c.tlaState === "needs_approval"} title={!may ? "Ask an owner or admin to approve" : !ok ? "Fix the checks first" : undefined}
          onClick={() => run("launch", {}, `/api/abm/linkedin/campaigns/${c.id}/launch`)}>{busy === "launch" ? "Launching…" : "Approve and launch"}</button>}
        {(c.status === "active" || c.status === "paused") && <span className="small dim">Launched {c.launchedAt ? new Date(c.launchedAt).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : ""}{c.approvedBy ? ` · approved by ${c.approvedBy}` : ""}</span>}
      </div>
    </div>
  );
}

function Results({ v, onSync, busy }: { v: View; onSync: () => void; busy: string }) {
  const c = v.campaign; const rows = v.results.filter((r) => r.account_id);
  const others = v.results.length - rows.length;
  return (
    <div className="col" style={{ gap: 12 }}>
      <MetricStrip items={[
        { label: "Spend", value: money(c.spend), sub: `of ${money(c.total)} cap` },
        { label: "Impressions", value: c.impressions.toLocaleString("en-US") },
        { label: "Clicks", value: c.clicks, sub: c.impressions ? `${((c.clicks / c.impressions) * 100).toFixed(2)}% CTR` : undefined },
        { label: "Companies reached", value: `${rows.length} of ${c.accountIds.length}` },
      ]} />
      <div className="spread"><span className="small dim" title="LinkedIn's rules for results per company">{v.note}</span><button className="btn small" disabled={!!busy} onClick={onSync}>{busy === "sync" ? "Getting results…" : "Get results now"}</button></div>
      {rows.length ? <div className="tcard"><table className="dt ah">
        <thead><tr><th>Company</th><th className="num">Impressions</th><th className="num">Clicks</th><th className="num">CTR</th><th className="num" title="Likes, comments, shares">Engaged</th><th /></tr></thead>
        <tbody>{rows.map((r) => (
          <tr key={r.org_urn}><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{r.domain && <Favicon domain={r.domain} size={16} />}<Link href={`/outbound/accounts/${r.entity_id ?? r.account_id}?tab=ads`}>{r.name}</Link></span></td>
            <td className="num">{r.impressions.toLocaleString("en-US")}</td><td className="num">{r.clicks}</td><td className="num">{r.impressions ? `${((r.clicks / r.impressions) * 100).toFixed(1)}%` : "–"}</td><td className="num">{r.engagements || "–"}</td>
            <td><FollowUp account={{ entityId: r.entity_id ?? r.account_id!, abmAccountId: r.account_id, name: r.name ?? "", domain: r.domain ?? "", tier: c.tier as 1 | 2 | 3, industry: null, employees: null }} /></td></tr>))}</tbody>
      </table></div> : <Empty icon="bars" title="No results yet" text="Results per company arrive 12–24 h after launch." />}
      {others > 0 && <span className="small dim">{others} other {others === 1 ? "company" : "companies"} not in your list also saw it</span>}
    </div>
  );
}

// ---- Settings › LinkedIn Ads --------------------------------------------------------------------------------------------------
export function LinkedInSettings({ onError }: { onError: (m: string) => void }) {
  const sp = useSearchParams();
  const [s, err, load, setS] = useLoad<LiStatus>("/api/abm/linkedin?accounts=1");
  const [busy, setBusy] = useState(false);
  const result = sp.get("linkedin");
  const post = async (body: Record<string, unknown>) => { setBusy(true); onError(""); try { setS(await api<LiStatus>("/api/abm/linkedin", body)); } catch (e) { onError((e as Error).message); } finally { setBusy(false); } };
  const head: ReactNode = <span id="linkedin">LinkedIn Ads</span>;
  if (!s) return <Section title={head}>{err ? <ErrorLine onRetry={load}>{err}</ErrorLine> : <Skel w={260} h={20} />}</Section>;
  const tier = s.tier.name === "standard" ? "Standard" : `${s.tier.limit} ad accounts${s.tier.used != null ? ` (${s.tier.used} used)` : ""}`;
  return (
    <Section title={head}>
      {result && ["denied", "expired", "failed", "signin", "not_ready"].includes(result) && <ErrorLine>{result === "denied" ? "LinkedIn wasn't connected." : result === "not_ready" ? "LinkedIn isn't set up yet · ask your GTM Engineers team." : "That didn't connect. Try again."}</ErrorLine>}
      <List>
        <Row title="Connection" meta={s.connected ? `Connected by ${s.connectedBy ?? "–"}${s.expiresSoon ? " · reconnect soon" : ""}` : "Your own LinkedIn ad account; spend stays on it"}
          right={s.state === "reconnect" ? <Connect s={s} /> : s.connected ? <span className="row" style={{ gap: 6 }}><Status tone="good">Connected</Status><button className="btn ghost small" disabled={busy} onClick={() => post({ disconnect: true })}>Disconnect</button></span> : <Connect s={s} />} />
        {s.state === "reconnect" && <Row title={<span className="warnt">LinkedIn signed us out</span>} meta={s.error ?? "Reconnect to keep campaigns and results going"} />}
        {s.connected && s.state !== "reconnect" && <Row title="Ad account" meta={s.adAccount ? `${s.adAccount.name} · ${s.adAccount.currency}${s.adAccount.page ? "" : " · not linked to a Company Page"}` : "Pick the account campaigns go into"}
          right={<select className="input" aria-label="Ad account" disabled={busy || !s.accounts?.length} value={s.adAccount?.id ?? ""} onChange={(e) => post({ adAccount: e.target.value })}>
            <option value="" disabled>Pick an ad account</option>
            {(s.accounts ?? []).map((a) => <option key={a.id} value={a.id} disabled={!a.canWrite}>{a.name}{a.test ? " (test)" : ""}{a.canWrite ? "" : " · view only"}</option>)}
          </select>} />}
        {s.error && s.state !== "reconnect" && <Row title={<span className="warnt">Couldn&apos;t read your ad accounts</span>} meta={s.error} />}
        <Row title="LinkedIn access" meta={tier} right={<span className="small dim" title="Thought Leader Ads need the post's author to approve on LinkedIn">Thought Leader Ads with approval</span>} />
      </List>
    </Section>
  );
}
