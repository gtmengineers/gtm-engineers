"use client";
// Ads per account. LinkedIn delivers only to 300+ matched members per campaign, so:
//   AccountAds (account page › Ads): this account's reach for the committee targeting → 300+ "Run 1:1 campaign" (the wizard,
//     prefilled: this account, its committee's titles, a creative named for it, $20 a day); under 300 "Add to cluster
//     “Tier N · <industry>”" (8–30 similar accounts; shows the cluster's reach and who else is in it) or a Thought Leader
//     Ad; "Ads to the buying committee by name" waits for LinkedIn's Matched Audiences approval. Its own spend,
//     impressions, clicks, engaged people, and Follow up (runs a play).
//   AddToAdsDialog (accounts selection bar) and NewCampaignDialog (Ads › New campaign): reach per account → 1:1 for the big
//     ones, clusters for the rest → preview → drafts (approve to launch).
// Demo reads lib/abm.tsx; live reads /api/abm/linkedin/account/[id] and /api/abm/linkedin/reach. No costs or suppliers.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Modal } from "./shell";
import { Favicon, MetricStrip } from "./datatable";
import { Empty, ErrorLine, List, Row, Section, Status } from "./ui";
import { isLive } from "@/lib/mode";
import {
  abm, accOf, accountReach, accountResults, audience, CLUSTER_MAX, CLUSTER_MIN, clusterCampaign, clusterOf, FOUNDER_POSTS, MIN_AUDIENCE, money, oneCampaign, targets, useAbm, type AbmState, type Campaign,
} from "@/lib/abm";
import type { SlotAccount, SlotDialogProps } from "./account-slot-types";

// ---- one view model for demo and live ------------------------------------------------------------------------------------
type Reach = { reach: number | null; source: "linkedin" | "estimate" | null; mode: "one" | "cluster"; clusterLabel: string };
type CampV = { id: string; name: string; kind: "tier" | "one" | "cluster"; status: [string, "good" | "warn" | "acc" | "mute" | "bad"]; companies: number; named: boolean; result: { impressions: number; clicks: number; spend?: number } | null };
type Member = { id: string; entityId: string | null; name: string; domain: string };
type AdsV = {
  reach: Reach; campaigns: CampV[]; totals: { spend: number; impressions: number; clicks: number; engagedPeople: number };
  cluster: { label: string; campaign: { id: string; name: string; audience: number | null; companies: number; accounts: Member[] } | null };
  one: { id: string; name: string } | null; matched: { available: boolean; gate: string };
};
const GATE = "Available once LinkedIn approves Matched Audiences";
const LIVE_STATE: Record<string, [string, "good" | "warn" | "acc" | "mute" | "bad"]> = { draft: ["Draft", "mute"], on_hold: ["On hold: audience under 300", "warn"], pushed: ["Draft on LinkedIn", "acc"], active: ["Live", "good"], paused: ["Paused", "mute"], failed: ["Needs attention", "bad"] };
const DEMO_STATE: Record<Campaign["state"], [string, "good" | "warn" | "acc" | "mute"]> = { draft: ["Draft", "mute"], approved: ["Approved", "acc"], live: ["Live", "good"], paused: ["Paused", "mute"] };
const reachText = (r: Reach) => r.reach === null ? "not checked" : r.reach < MIN_AUDIENCE ? `under ${MIN_AUDIENCE}` : `about ${r.reach.toLocaleString("en-US")}`;

function demoAds(p: AbmState, id: string): AdsV | null {
  const a = accOf(p, id); if (!a?.tier) return null;
  const reach = accountReach(p, a); const label = clusterOf(a); const cl = clusterCampaign(p, label); const one = oneCampaign(p, a.id);
  return {
    reach: { reach, source: "estimate", mode: reach >= MIN_AUDIENCE ? "one" : "cluster", clusterLabel: label },
    campaigns: p.campaigns.filter((c) => c.companies.includes(a.id)).map((c) => { const r = c.results.find((x) => x.accountId === a.id); return { id: c.id, name: c.name, kind: c.kind ?? "tier", status: DEMO_STATE[c.state], companies: c.companies.length, named: c.creative?.kind === "headline" && c.creative.accountId === a.id, result: r ? { impressions: r.impressions, clicks: r.clicks } : null }; }),
    totals: accountResults(p, a.id),
    cluster: { label, campaign: cl ? { id: cl.id, name: cl.name, audience: cl.titles.length ? audience(p, cl) : null, companies: cl.companies.length, accounts: cl.companies.filter((x) => x !== a.id).map((x) => accOf(p, x)).filter(Boolean).map((x) => ({ id: x!.id, entityId: x!.id, name: x!.name, domain: x!.domain })) } : null },
    one: one ? { id: one.id, name: one.name } : null,
    matched: { available: false, gate: GATE },
  };
}
async function liveAds(abmId: string): Promise<AdsV> {
  const r = await fetch(`/api/abm/linkedin/account/${abmId}`, { cache: "no-store" });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "That didn't load. Try again.");
  const one = j.campaigns.find((c: any) => c.kind === "one");
  return {
    reach: j.reach, totals: j.totals, matched: { available: j.matched.available, gate: j.matched.gate },
    campaigns: j.campaigns.map((c: any) => ({ id: c.id, name: c.name, kind: c.kind, status: c.tlaState === "needs_approval" ? ["Needs LinkedIn approval", "warn"] : LIVE_STATE[c.status] ?? [c.status, "mute"], companies: c.companies, named: c.named, result: c.result })),
    cluster: { label: j.reach.clusterLabel, campaign: j.cluster.campaign ? { ...j.cluster.campaign, accounts: j.cluster.campaign.accounts.map((m: any) => ({ id: m.id, entityId: m.entity_id, name: m.name, domain: m.domain })) } : null },
    one: one ? { id: one.id, name: one.name } : null,
  };
}
async function post(path: string, body: unknown) {
  const r = await fetch(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "That didn't work. Try again.");
  return j;
}

export function KindTag({ kind }: { kind?: string }) {
  return kind === "one" ? <span className="tag acc" title="One account, its own campaign (300+ members)">1:1</span> : kind === "cluster" ? <span className="tag mute" title="Similar accounts share one campaign (each under 300 members)">1:few</span> : null;
}

/** "Follow up": plays run on ABM's canvas, so this opens ABM › Plays. */
export function FollowUp({ account, small = true }: { account: SlotAccount; small?: boolean }) {
  return <Link className={`btn ghost${small ? " small" : ""}`} href="/abm/plays" title={`Pick a play for ${account.name} in ABM › Plays`}>Follow up</Link>;
}

// ---- the account page's Ads tab ---------------------------------------------------------------------------------------------
export function AccountAds({ account }: { account: SlotAccount }) {
  const p = useAbm(); const router = useRouter();
  const id = account.abmAccountId;
  const [lv, setLv] = useState<AdsV | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState("");
  const load = useCallback(() => { if (isLive() && id) liveAds(id).then(setLv).catch((e) => setErr(e.message)); }, [id]);
  useEffect(load, [load]);
  const v = isLive() ? lv : id ? demoAds(p, id) : null;
  if (!id) return <Empty icon="megaphone" title="Not an ABM target" text="Add it to ABM to run ads on it." />;
  if (!v) return err ? <ErrorLine onRetry={load}>{err}</ErrorLine> : <div className="small dim">Loading…</div>;
  const r = v.reach; const big = r.mode === "one";
  const inCluster = v.cluster.campaign && v.campaigns.some((c) => c.id === v.cluster.campaign!.id);
  const act = async (what: "one" | "cluster" | "reach" | "committee") => {
    setBusy(what); setErr("");
    try {
      if (!isLive()) {
        if (what === "one") { const cid = abm.startOneToOne(id); if (cid) router.push(`/outbound/ads/${cid}`); }
        if (what === "cluster") abm.addToCluster([id]);
        return;
      }
      const j = await post(`/api/abm/linkedin/account/${id}`, { do: what });
      if (what === "one") router.push(`/outbound/ads/${j.campaign.id}`); else load();
    } catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  const tla = () => {
    const c = v.cluster.campaign; if (!c) return;
    if (!isLive()) { const f = FOUNDER_POSTS[0]!; abm.useThoughtLeader(c.id, f.id, `Founder's post: “${f.text}”`); }
    router.push(`/outbound/ads/${c.id}?step=Creative`);
  };
  return (
    <div className="col" style={{ gap: 16 }}>
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="card" style={{ padding: 16 }}>
        <div className="row" style={{ gap: 12, alignItems: "flex-start", flexWrap: "wrap" }}>
          <span className="col grow" style={{ gap: 4, minWidth: 0 }}>
            <span className="small dim" title={`LinkedIn members at ${account.name} matching the buying committee's titles and seniority. LinkedIn needs ${MIN_AUDIENCE}+ per campaign.`}>Reach on LinkedIn</span>
            <span className="row" style={{ gap: 8, flexWrap: "wrap" }}><b style={{ fontSize: 20 }}>{reachText(r)}</b>{r.source === "estimate" && isLive() && <span className="tag mute" title="From company size; LinkedIn's own count once it's connected">estimate</span>}
              <Status tone={big ? "good" : "warn"}>{big ? "Enough for its own campaign" : `Under ${MIN_AUDIENCE}: runs in a cluster`}</Status></span>
          </span>
          <span className="row" style={{ gap: 8, flexWrap: "wrap" }}>
            {isLive() && <button className="btn ghost small" disabled={!!busy} onClick={() => act("reach")}>{busy === "reach" ? "Checking…" : "Check reach again"}</button>}
            {big ? (v.one ? <Link className="btn" href={`/outbound/ads/${v.one.id}`}>Open 1:1 campaign</Link> : <button className="btn" disabled={!!busy} onClick={() => act("one")}>{busy === "one" ? "Starting…" : "Run 1:1 campaign"}</button>)
              : inCluster ? <Link className="btn" href={`/outbound/ads/${v.cluster.campaign!.id}`}>Open cluster campaign</Link>
              : <button className="btn" disabled={!!busy} onClick={() => act("cluster")}>{busy === "cluster" ? "Adding…" : `Add to cluster “${r.clusterLabel}”`}</button>}
          </span>
        </div>
      </div>

      {v.totals.impressions > 0 && <MetricStrip items={[
        { label: "Spend", value: money(Math.round(v.totals.spend)), sub: "its share of each campaign" },
        { label: "Impressions", value: v.totals.impressions.toLocaleString("en-US") },
        { label: "Clicks", value: v.totals.clicks, sub: v.totals.impressions ? `${((v.totals.clicks / v.totals.impressions) * 100).toFixed(2)}% CTR` : undefined },
        { label: "Engaged people", value: v.totals.engagedPeople, sub: "seen by your visitor ID" },
      ]} />}

      <Section title="Campaigns" action={<FollowUp account={account} />}>
        {v.campaigns.length ? <List>{v.campaigns.map((c) => (
          <Row key={c.id} href={`/outbound/ads/${c.id}`} title={<span className="row" style={{ gap: 6 }}>{c.name}<KindTag kind={c.kind} />{c.named && <span className="tag mute" title={`The ad names ${account.name}`}>named</span>}</span>}
            meta={c.result ? `${c.result.impressions.toLocaleString("en-US")} impressions · ${c.result.clicks} clicks` : c.kind === "one" ? "Only this account" : `${c.companies} compan${c.companies === 1 ? "y" : "ies"} · no results for this one yet`}
            right={<Status tone={c.status[1]}>{c.status[0]}</Status>} />))}</List>
          : <Empty icon="megaphone" title="Not in a campaign yet" text={big ? "Big enough for its own 1:1 campaign." : `Add it to “${r.clusterLabel}” with similar accounts.`} />}
      </Section>

      {!big && (
        <Section title={`Cluster · ${r.clusterLabel}`} action={v.cluster.campaign ? <button className="btn ghost small" onClick={tla} title="Sponsor the founder's post; its author approves on LinkedIn">Use a Thought Leader Ad</button> : undefined}>
          {v.cluster.campaign ? (
            <div className="col" style={{ gap: 8 }}>
              <span className="small"><Link href={`/outbound/ads/${v.cluster.campaign.id}`}>{v.cluster.campaign.name}</Link><span className="dim"> · {v.cluster.campaign.companies} compan{v.cluster.campaign.companies === 1 ? "y" : "ies"} · </span>
                <span className={v.cluster.campaign.audience !== null && v.cluster.campaign.audience < MIN_AUDIENCE ? "warnt" : "dim"} title={`LinkedIn needs ${MIN_AUDIENCE}+`}>{v.cluster.campaign.audience === null ? "reach not checked" : v.cluster.campaign.audience < MIN_AUDIENCE ? "reach under 300" : `reach ${v.cluster.campaign.audience.toLocaleString("en-US")}`}</span>
                {v.cluster.campaign.companies < CLUSTER_MIN && <span className="dim" title={`${CLUSTER_MIN}–${CLUSTER_MAX} similar accounts works best`}> · add more like it</span>}</span>
              {v.cluster.campaign.accounts.length > 0 && <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>{v.cluster.campaign.accounts.slice(0, 12).map((m) => (
                <Link key={m.id} className="tag mute" style={{ gap: 6 }} href={`/outbound/accounts/${m.entityId ?? m.id}?tab=ads`}><Favicon domain={m.domain} name={m.name} size={14} />{m.name}</Link>))}
                {v.cluster.campaign.accounts.length > 12 && <span className="small dim">+{v.cluster.campaign.accounts.length - 12}</span>}</div>}
            </div>
          ) : <span className="small dim">No campaign for this cluster yet · adding {account.name} makes one</span>}
        </Section>
      )}

      <List>
        <Row title="Ads to the buying committee by name" meta={v.matched.available ? "Their committee's emails go into your contact list on LinkedIn (hashed)" : v.matched.gate}
          right={<button className="btn small" disabled={!v.matched.available || !!busy} title={v.matched.available ? undefined : v.matched.gate} onClick={() => act("committee")}>{busy === "committee" ? "Adding…" : "Add the committee"}</button>} />
      </List>
    </div>
  );
}

// ---- Add to ads: reach per account → 1:1 or cluster → drafts ---------------------------------------------------------------
type PlanRow = { id: string; entityId: string; name: string; domain: string; tier: number; reach: number | null; source: Reach["source"]; mode: "one" | "cluster"; cluster: string; already: string[] };
type PlanV = { rows: PlanRow[]; left: number; clusters: { label: string; campaign: { name: string; companies: number } | null }[] };

function demoPlan(p: AbmState, accounts: SlotAccount[]): PlanV {
  const rows: PlanRow[] = [];
  for (const s of accounts) {
    const a = accOf(p, s.abmAccountId ?? s.entityId); if (!a?.tier) continue;
    const reach = accountReach(p, a);
    rows.push({ id: a.id, entityId: a.id, name: a.name, domain: a.domain, tier: a.tier, reach, source: "estimate", mode: reach >= MIN_AUDIENCE ? "one" : "cluster", cluster: clusterOf(a), already: p.campaigns.filter((c) => c.companies.includes(a.id)).map((c) => c.name) });
  }
  const clusters = [...new Set(rows.map((r) => r.cluster))].map((label) => { const c = clusterCampaign(p, label); return { label, campaign: c && c.state !== "live" && c.state !== "paused" ? { name: c.name, companies: c.companies.length } : null }; });
  return { rows, left: accounts.length - rows.length, clusters };
}
async function livePlan(accounts: SlotAccount[]): Promise<PlanV> {
  const ids = accounts.map((a) => a.abmAccountId).filter((x): x is string => !!x);
  if (!ids.length) return { rows: [], left: accounts.length, clusters: [] };
  const j = await post("/api/abm/linkedin/reach", { accountIds: ids });
  return {
    rows: j.accounts.map((a: any) => ({ id: a.accountId, entityId: a.entityId ?? a.accountId, name: a.name, domain: a.domain, tier: a.tier, reach: a.reach, source: a.source, mode: a.mode, cluster: a.clusterLabel, already: a.already })),
    left: accounts.length - j.accounts.length,
    clusters: j.clusters.map((c: any) => ({ label: c.label, campaign: c.campaign })),
  };
}

function PlanStep({ accounts, onClose, title }: { accounts: SlotAccount[]; onClose: () => void; title: string }) {
  const p = useAbm();
  const [lp, setLp] = useState<PlanV | null>(null); const [err, setErr] = useState("");
  const [modes, setModes] = useState<Record<string, "one" | "cluster">>({});
  const [done, setDone] = useState<{ id: string; name: string; kind: "one" | "cluster" }[] | null>(null); const [busy, setBusy] = useState(false);
  const key = accounts.map((a) => a.entityId).join(",");
  useEffect(() => { if (isLive()) livePlan(accounts).then(setLp).catch((e) => setErr(e.message)); }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  const demo = useMemo(() => (isLive() ? null : demoPlan(p, accounts)), [p, key]); // eslint-disable-line react-hooks/exhaustive-deps
  const plan = isLive() ? lp : demo;
  const modeOf = (r: PlanRow) => modes[r.id] ?? r.mode;
  const confirm = async () => {
    if (!plan) return;
    setBusy(true); setErr("");
    const picks = plan.rows.map((r) => ({ accountId: r.id, mode: modeOf(r) }));
    try { if (isLive()) { const j = await post("/api/abm/linkedin/reach", { apply: picks }); setDone(j.made); const over = j.made.filter((m: any) => m.leftOut > 0).map((m: any) => `${m.name}: LinkedIn takes 200 companies in one campaign, ${m.leftOut} left out`); const said = [...over, ...(j.failed ?? []).map((f: any) => f.why)]; if (said.length) setErr(said.join(" · ")); } else setDone(abm.applyAds(picks)); }
    catch (e) { setErr((e as Error).message); } finally { setBusy(false); }
  };
  const ones = plan?.rows.filter((r) => modeOf(r) === "one").length ?? 0;
  const groups = new Set(plan?.rows.filter((r) => modeOf(r) === "cluster").map((r) => r.cluster)).size;
  if (done) return (
    <>
      <h3 style={{ margin: 0 }}>{done.length} draft{done.length === 1 ? "" : "s"} in Ads</h3>
      <List>{done.map((c) => <Row key={c.id} href={`/outbound/ads/${c.id}`} title={<span className="row" style={{ gap: 6 }}>{c.name}<KindTag kind={c.kind} /></span>} meta="Draft · approve it to launch" />)}</List>
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Done</button><Link className="btn primary" href="/outbound/ads">Open Ads</Link></div>
    </>
  );
  return (
    <>
      <h3 style={{ margin: 0 }}>{title}</h3>
      <div className="small dim" title={`LinkedIn needs ${MIN_AUDIENCE}+ matched members per campaign`}>{MIN_AUDIENCE}+ on LinkedIn → its own 1:1 campaign · fewer → a 1:few cluster of similar accounts</div>
      {err && <ErrorLine>{err}</ErrorLine>}
      {!plan ? <div className="small dim">Checking reach…</div> : !plan.rows.length ? <Empty icon="megaphone" title="None of these are ABM targets" text="Add them to ABM first." /> : (
        <>
          <div className="tcard" style={{ maxHeight: 340, overflow: "auto" }}><table className="dt ah">
            <thead><tr><th>Account</th><th className="num" title="LinkedIn members matching the committee targeting">Reach</th><th>Goes into</th></tr></thead>
            <tbody>{plan.rows.map((r) => (
              <tr key={r.id}>
                <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={r.domain} name={r.name} size={16} /><span className="col" style={{ gap: 0, minWidth: 0 }}><span>{r.name}</span>{r.already.length > 0 && <span className="tiny dim">in {r.already.join(", ")}</span>}</span></span></td>
                <td className="num"><span className={r.reach !== null && r.reach < MIN_AUDIENCE ? "warnt" : ""}>{r.reach === null ? "–" : r.reach < MIN_AUDIENCE ? "under 300" : r.reach.toLocaleString("en-US")}</span></td>
                <td><select className="input" style={{ minWidth: 170 }} aria-label={`Campaign for ${r.name}`} value={modeOf(r)} onChange={(e) => setModes({ ...modes, [r.id]: e.target.value as "one" | "cluster" })}>
                  <option value="one" disabled={r.reach === null || r.reach < MIN_AUDIENCE}>1:1 campaign</option>
                  <option value="cluster">Cluster “{r.cluster}”</option>
                </select></td>
              </tr>))}</tbody>
          </table></div>
          {groups > 0 && <div className="col" style={{ gap: 2 }}>{plan.clusters.filter((c) => plan.rows.some((r) => r.cluster === c.label && modeOf(r) === "cluster")).map((c) => {
            const adding = plan.rows.filter((r) => r.cluster === c.label && modeOf(r) === "cluster").length; const total = (c.campaign?.companies ?? 0) + adding;
            return <span key={c.label} className="small"><b>{c.label}</b><span className="dim"> · {c.campaign ? `adds ${adding} to ${c.campaign.companies} now` : `new, ${adding} compan${adding === 1 ? "y" : "ies"}`}</span>{total < CLUSTER_MIN && <span className="dim" title={`${CLUSTER_MIN}–${CLUSTER_MAX} similar accounts works best`}> · small, add more like these</span>}</span>;
          })}</div>}
          {plan.left > 0 && <span className="small dim">{plan.left} not in ABM left out</span>}
        </>
      )}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
        <button className="btn ghost" onClick={onClose}>Cancel</button>
        <button className="btn primary" disabled={!plan?.rows.length || busy} onClick={confirm}>{busy ? "Making drafts…" : `Make ${ones + groups} draft${ones + groups === 1 ? "" : "s"}`}</button>
      </div>
    </>
  );
}

export function AddToAdsDialog({ accounts, onClose }: SlotDialogProps) {
  return <Modal onClose={onClose} wide><div className="col" style={{ gap: 12 }}><PlanStep accounts={accounts} onClose={onClose} title={`Add ${accounts.length === 1 ? accounts[0]!.name : `${accounts.length} accounts`} to ads`} /></div></Modal>;
}

// ---- New campaign (Ads screen): choose accounts, a tier or a cluster → the same plan ---------------------------------------
type Pickable = SlotAccount & { cluster: string };
export function NewCampaignDialog({ onClose }: { onClose: () => void }) {
  const p = useAbm();
  const [live, setLive] = useState<Pickable[] | null>(null);
  const [q, setQ] = useState(""); const [picked, setPicked] = useState<string[]>([]); const [next, setNext] = useState(false);
  useEffect(() => {
    if (!isLive()) return;
    fetch("/api/abm/accounts", { cache: "no-store" }).then((r) => r.json()).then((j) => setLive((j.accounts ?? []).filter((a: any) => a.tier && !a.excluded).map((a: any): Pickable => ({ entityId: a.entity_id ?? a.entityId ?? a.id, abmAccountId: a.id, name: a.name || a.domain, domain: a.domain, tier: a.tier, industry: a.industry ?? null, employees: null, cluster: `Tier ${a.tier} · ${a.industry || "Other"}` })))).catch(() => setLive([]));
  }, []);
  const all: Pickable[] = isLive() ? live ?? [] : targets(p).filter((a) => a.source !== "customer" && a.source !== "competitor").map((a) => ({ entityId: a.id, abmAccountId: a.id, name: a.name, domain: a.domain, tier: a.tier!, industry: a.industry, employees: a.employees, cluster: clusterOf(a) }));
  const chosen = all.filter((a) => picked.includes(a.entityId));
  if (next) return <Modal onClose={onClose} wide><div className="col" style={{ gap: 12 }}><PlanStep accounts={chosen} onClose={onClose} title={`New campaign · ${chosen.length} account${chosen.length === 1 ? "" : "s"}`} /></div></Modal>;
  const shown = all.filter((a) => !q.trim() || a.name.toLowerCase().includes(q.trim().toLowerCase()));
  const clusters = [...new Set(all.map((a) => a.cluster))].sort();
  const toggleSet = (ids: string[]) => setPicked(ids.every((x) => picked.includes(x)) ? picked.filter((x) => !ids.includes(x)) : [...new Set([...picked, ...ids])]);
  return (
    <Modal onClose={onClose} wide>
      <div className="col" style={{ gap: 12 }}>
        <h3 style={{ margin: 0 }}>New campaign</h3>
        <div className="col" style={{ gap: 6 }}>
          <span className="small dim">Pick accounts, a tier or a cluster</span>
          <div className="chips">{[1, 2, 3].map((t) => { const ids = all.filter((a) => a.tier === t).map((a) => a.entityId); return ids.length ? <button key={t} className={ids.every((x) => picked.includes(x)) ? "on" : ""} onClick={() => toggleSet(ids)}>Tier {t} · {ids.length}</button> : null; })}</div>
          <div className="chips">{clusters.map((c) => { const ids = all.filter((a) => a.cluster === c).map((a) => a.entityId); return <button key={c} className={ids.every((x) => picked.includes(x)) ? "on" : ""} onClick={() => toggleSet(ids)} title="Similar accounts: same tier and industry">{c} · {ids.length}</button>; })}</div>
        </div>
        <input className="input" aria-label="Find an account" placeholder="Find an account" value={q} onChange={(e) => setQ(e.target.value)} />
        <div className="tcard" style={{ maxHeight: 280, overflow: "auto" }}>
          {isLive() && !live ? <div className="small dim" style={{ padding: 12 }}>Loading…</div> : !shown.length ? <div className="small dim" style={{ padding: 12 }}>No ABM targets match</div> : (
            <table className="dt ah"><tbody>{shown.map((a) => (
              <tr key={a.entityId}><td style={{ width: 28 }}><input type="checkbox" aria-label={`Pick ${a.name}`} checked={picked.includes(a.entityId)} onChange={() => toggleSet([a.entityId])} /></td>
                <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={a.domain} name={a.name} size={16} />{a.name}</span></td><td className="small dim">{a.cluster}</td></tr>))}</tbody></table>
          )}
        </div>
        <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
          <button className="btn ghost" onClick={onClose}>Cancel</button>
          <button className="btn primary" disabled={!picked.length} onClick={() => setNext(true)}>Check reach{picked.length ? ` for ${picked.length}` : ""}</button>
        </div>
      </div>
    </Modal>
  );
}
