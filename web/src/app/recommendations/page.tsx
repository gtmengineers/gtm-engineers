"use client";
// Recommendations: three tabs refreshed every Monday, each row with a Score and one action.
// Optimize: your pages just outside the top 10 → Optimize. Content Ideas: topics with a suggested title → Write or
// Plan. Mentions: sources AI cites that don't name you → Draft outreach (Claude drafts it, you send it).
import { PlanFixButtons, planFailLine } from "@/components/plan-status";
import Link from "next/link";
import { LiveEmpty } from "@/components/live-empty";
import { isLive } from "@/lib/mode";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { fmt, Shell, Tip } from "@/components/shell";
import { OutreachModal } from "@/components/outreach";
import { KD, Score } from "@/components/table";
import { aiVisibility, EMPTY_VIS } from "@/lib/aivis";
import { auditGain, pageKind } from "@/lib/search-kit";
import { demoCompetitorOnly, demoOutline } from "@/lib/demo-lazy";
import { act, auditVerb, NOT_RELEVANT, plannedFor, useStore } from "@/lib/store";
import { Empty, PageHeader, SkelTable, Status, Working } from "@/components/ui";
import { PlanImportButton } from "@/components/plan-import";
import { Bar, Favicon, useSort } from "@/components/datatable";
import { Icon } from "@/components/icons";
import { AuditTable, auditRows } from "@/components/search-tables";
import { nameOf } from "@/lib/competitors";
import type { PlanSources, Stage } from "@/lib/types";
import { contentIdeas } from "@/lib/keyword-groups";
import { SourceChain } from "@/components/sources";
import { money } from "@/lib/money";
import { sellerKind, stageOf } from "@/lib/search-stage";

type Tab = "optimize" | "ideas" | "mentions";
const title = (k: string) => (isLive() ? k.replace(/^./, (c) => c.toUpperCase()) : demoOutline(k, [], pageKind(k)).title);

export default function Recommendations() {
  const s = useStore(); const router = useRouter();
  const [tab, setTab] = useState<Tab>("ideas");
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [draft, setDraft] = useState<string | null>(null);
  const [hidNow, setHidNow] = useState<string[]>([]);   // just hidden: the Undo line
  const [showHidden, setShowHidden] = useState(false);
  // Mo, 2 Dec: a planned idea stays where it was (as "Planned · Open it") until you leave, so the rows don't shift
  // under the pointer and a double-click never plans the next idea.
  const [justPlanned, setJustPlanned] = useState<IdeaRow[]>([]);
  // Live: ideas come from the keyword plan job; until it has run, say so.
  // Nothing at all yet (no plan, no audit): the empty page. With an audit, its Optimize tab shows while ideas wait.
  if (isLive() && s.discovery === "idle" && !s.candidates.length && !(s.audit?.pages ?? []).length) return <Shell><LiveEmpty title="Recommendations" icon="flame" heading={s.planError ? "Your keyword plan didn't run" : "Your keyword plan hasn't run yet"} text={s.planError ? planFailLine(s.planError) : "What to write and fix comes from your site, your competitors and real search data."} extra={<span className="row" style={{ gap: 8, justifyContent: "center" }}><PlanFixButtons /><PlanImportButton /></span>} /></Shell>;
  const inPlan = (k: string) => s.pages.find((p) => p.keyword === k && p.state !== "stopped");
  // Pages that could gain visits first; then pages far behind the top pages with no search data to size it.
  const legal = (u: string) => /\b(terms|privacy|cookies?|legal|disclaimer|gdpr|imprint|accessibility|sitemap)\b/i.test(u);
  const gaining = (s.audit?.pages ?? []).filter((p) => !legal(p.url) && auditGain(p) > 0).sort((a, b) => auditGain(b) - auditGain(a));
  const behind = (s.audit?.pages ?? []).filter((p) => !legal(p.url) && auditGain(p) === 0 && !p.unscored && p.keyword && p.topAvg - p.score >= BEHIND).sort((a, b) => (b.topAvg - b.score) - (a.topAvg - a.score));
  const opt = [...gaining, ...behind];
  // "the grouping in itself is not being done properly. A lot of duplicate keywords". Plans saved before
  // a grouping rule existed (a customer's, 23 Nov) are regrouped with today's rules: one row per page, the others as
  // its related searches (lib/keyword-groups.ts).
  const ideas = contentIdeas(s.candidates, (k) => !!inPlan(k), NOT_RELEVANT);
  const idsOf = new Map(ideas.map((gr) => [gr.id, gr.ids]));
  const all = (ids: string[]) => [...new Set(ids.flatMap((id) => idsOf.get(id) ?? [id]))];
  /** Plan the row kept; the rest of its group goes onto it as related searches first, so the page covers them all. */
  const planGroup = (id: string) => { for (const o of idsOf.get(id) ?? []) if (o !== id) act.merge(o, id); return id; };
  const known = new Set([...s.candidates.map((c) => c.keyword), ...s.pages.map((p) => p.keyword)]);
  const extra = isLive() ? [] : demoCompetitorOnly().filter((x) => x.fit >= 2 && !known.has(x.keyword) && !(s.hiddenIdeas ?? []).includes(x.keyword));
  const hidden = [...s.candidates.filter((c) => c.notForReason === NOT_RELEVANT).map((c) => ({ id: c.id, keyword: c.keyword })), ...(s.hiddenIdeas ?? []).map((k) => ({ id: k, keyword: k }))];
  const hide = (ids: string[]) => { const each = all(ids); act.notRelevant(each); setHidNow(each); setSel(new Set()); };
  const vis = isLive() ? EMPTY_VIS : aiVisibility(s);
  // where the searcher is counts most (ready to buy first), then fit, then searches (on a log scale, so a big
  // definition can't outrank a buyer's search), less difficulty.
  const ideaScore = (tp: number, kd: number, bp: number, stage: Stage = "learn") => Math.max(1, Math.min(99, Math.round(20 + STAGE_PTS[stage] + bp * 6 + Math.min(25, 7 * Math.log10(tp + 1)) - kd / 4)));
  const tabs: [Tab, string, number, string][] = [["ideas", "Content ideas", ideas.length + extra.length, "Searches that fit what you sell, where a competitor ranks or no one does well"], ["optimize", "Optimize", opt.length, "Your pages just outside the top 10"], ["mentions", "Mentions", vis.gap.length, "Sites AI cites that name competitors, not you"]];
  const write = (id: string) => { const ids = act.planKeywords([planGroup(id)]); if (ids[0]) { act.startPage(ids[0]); router.push(`/content/${ids[0]}`); } };
  if (s.discovery === "running" || (!isLive() && s.discovery !== "done")) return <Shell><PageHeader title="Recommendations" sub="Finding what to write and fix" /><div className="col sx-load"><Working>Comparing your site with the top 10 and your competitors · a few minutes</Working><SkelTable rows={6} cols={6} /></div></Shell>;
  const total = tabs.reduce((n, t) => n + t[2], 0);
  const sc = !!s.connections.searchConsole;
  const kind = sellerKind(s.context?.pitch ?? "", s.context?.offerings ?? []);   // for ideas saved before stages
  const ideaRows: IdeaRow[] = [
    ...ideas.map((c) => { const best = Object.entries(c.ranks ?? {}).filter(([d, r]) => d !== "you" && r != null).sort((x, y) => x[1]! - y[1]!)[0]; return { id: c.id, keyword: c.keyword, related: c.related, title: title(c.keyword), why: c.why, linksTo: c.linksTo ?? (c.action === "improve" ? c.url : undefined), impressions: c.impressions ?? 0, score: ideaScore(c.tp, c.kd, c.bp, c.stage ?? stageOf(c.keyword, [], kind)), stage: c.stage ?? stageOf(c.keyword, [], kind), volumes: c.volumes, volume: c.volume, kd: c.kd, tp: c.tp, who: best?.[0] ?? "", pos: best?.[1] ?? 999, cand: true }; }),
    ...extra.map((x) => ({ id: x.keyword, keyword: x.keyword, title: title(x.keyword), why: `${nameOf(x.who)} ranks #${x.pos}; not in your map yet`, linksTo: undefined, impressions: 0, score: ideaScore(x.volume * 2.2, x.kd, x.fit, stageOf(x.keyword, [], kind)), stage: stageOf(x.keyword, [], kind), volume: x.volume, kd: x.kd, tp: Math.round(x.volume * 2.2), who: x.who, pos: x.pos, cand: false })),
  ];
  // Planning takes an idea out of the list; its row stays (same score, same place) as "Planned ✓" until you leave.
  for (const r of justPlanned) if (!ideaRows.some((x) => x.id === r.id)) ideaRows.push(r);
  const planExtra = (k: string, go: boolean) => { const x = extra.find((e) => e.keyword === k)!; const id = act.planIdea(x.keyword, x.topic, x.volume, x.kd, x.who, x.pos, x.fit); if (id && go) router.push(`/content/${id}`); };
  return (
    <Shell>
      <PageHeader title="Recommendations" sub={<span title="Ranked by how much each could move your traffic">{total} to act on</span>} actions={<PlanImportButton />} />
      {s.planSources?.line && !s.planSources.closed && <PlanSourcesLine src={s.planSources} />}
      <div className="tabs" style={{ marginBottom: 20 }}>{tabs.map(([k, l, n, hint]) => <button key={k} title={hint} className={tab === k ? "on" : ""} onClick={() => { setTab(k); setSel(new Set()); }}>{l} <span className="dim">{n}</span></button>)}</div>

        {tab === "optimize" && (!s.audit ? <Empty icon="audit" title="No audit yet" text="Score every page against the top 10." action={<button className="btn primary" onClick={() => act.runAudit()}>Audit my pages</button>} />
          : s.audit.state !== "done" ? <div className="col sx-load"><Working>Checking your pages · about a minute</Working><SkelTable rows={5} cols={sc ? 8 : 5} /></div>
          : opt.length === 0 ? <Empty icon="check2" title="Every page is in good shape" text="Each page scores close to the top 10." />
          : <><AuditTable rows={auditRows(opt.slice(0, 10))} sc={sc} action={(r) => { const planned = plannedFor(s, r.url); return planned ? <Link className="btn small" href={`/content/${planned.id}`}>Open in plan</Link> : <button className="btn small" onClick={() => { const id = act.improveFromAudit(r.url, true); if (id) router.push(`/content/${id}`); }}>{auditVerb(s, r.url)}</button>; }} />{opt.length > 5 && <div className="row" style={{ justifyContent: "center", marginTop: 12 }}><Link className="btn" href="/audit">See all {opt.length} in Content audit</Link></div>}</>)}

        {tab === "ideas" && <>
          {ideaRows.length === 0 && isLive() && s.discovery === "idle" ? <Empty icon="sparkles" title="Your keyword plan hasn&apos;t run yet" text="Ideas come from your site, your competitors and real search data." action={<Link className="btn" href="/content">Plan a page yourself</Link>} />
            : ideaRows.length === 0 ? <Empty icon="sparkles" title="No new ideas" text="Refreshed Mondays." action={<Link className="btn" href="/topical-map">Open topical map</Link>} />
            : <IdeasTable rows={ideaRows} sel={sel} setSel={setSel} allIds={ideaRows.map((r) => r.id)} onPlan={(r) => { if (inPlan(r.keyword) || justPlanned.some((x) => x.id === r.id)) return; setJustPlanned((x) => [...x, r]); if (r.cand) act.planKeywords([planGroup(r.id)]); else planExtra(r.id, false); }} plannedId={(r) => inPlan(r.keyword)?.id} onWrite={(r) => r.cand ? write(r.id) : planExtra(r.id, true)} onHide={(r) => hide([r.id])} />}
          {hidNow.length > 0 && hidden.some((h) => hidNow.includes(h.id)) && <div className="rec-undo small"><span className="grow">Hid {hidNow.length === 1 ? `“${hidden.find((h) => h.id === hidNow[0])?.keyword}”` : `${hidNow.length} ideas`} · they stay hidden when ideas refresh</span><button className="linkbtn" onClick={() => { hidNow.forEach((id) => act.relevantAgain(id)); setHidNow([]); }}>Undo</button></div>}
          {hidden.length > 0 && <div className="col" style={{ gap: 6, marginTop: 14 }}>
            <button className="linkbtn small dim" style={{ alignSelf: "flex-start" }} onClick={() => setShowHidden(!showHidden)}>{showHidden ? "Hide the list" : `${hidden.length} hidden by you`}</button>
            {showHidden && <div className="rec-hidden">{hidden.map((h) => <span key={h.id} className="rec-hid"><span className="clamp1">{h.keyword}</span><button className="linkbtn tiny" onClick={() => act.relevantAgain(h.id)}>Bring back</button></span>)}</div>}
          </div>}
          {sel.size > 0 && <div className="bulkbar"><span className="small" title={`At ${s.cadence} a month they start ${s.cadence >= 4 ? "every Thursday" : "on Thursdays"} from your next free slot. Claude writes each one; you review every draft.`}><b>{sel.size} selected</b></span><span className="row"><button className="btn ghost small" style={{ color: "#fff", background: "transparent" }} onClick={() => setSel(new Set())}>Clear</button><button className="btn ghost small" style={{ color: "#fff", background: "transparent" }} title="Hide them; they stay hidden when ideas refresh" onClick={() => hide([...sel])}>Not relevant</button><button className="btn" onClick={() => { const ids = [...sel]; act.planKeywords(ids.filter((id) => ideas.some((c) => c.id === id)).map(planGroup)); ids.filter((id) => !ideas.some((c) => c.id === id)).forEach((k) => planExtra(k, false)); setSel(new Set()); }}>Add {sel.size} to plan</button></span></div>}
        </>}

        {tab === "mentions" && (vis.gap.length === 0 ? <Empty icon="check2" title="No mention gaps" text="Every source AI cites names you." /> : <div className="tcard">
          <table className="dt"><thead><tr><th>Score</th><th>Source</th><th className="num"><Tip text="Times AI answers cite it">Cited</Tip></th><th>Names instead</th><th>Outreach</th><th /></tr></thead>
            <tbody>{vis.gap.map((g) => { const o = s.outreach?.find((x) => x.domain === g.domain); return (
              <tr key={g.domain}><td><Score n={Math.min(99, 35 + g.times)} /></td><td><span className="site"><Favicon domain={g.domain} /><b>{g.domain}</b></span></td><td className="num">{g.times}×</td><td>{g.brand}</td><td>{o ? <Status tone={o.state === "sent" ? "good" : "warn"}>{o.state === "sent" ? `Sent ${o.at}` : "Draft ready"}</Status> : null}</td>
                <td><button className="btn small" title="Claude drafts the email; you send it" onClick={() => { act.draftOutreach(g.domain, g.brand); setDraft(g.domain); }}>{o?.state === "writing" ? "Writing…" : o ? "Open draft" : "Draft outreach"}</button></td></tr>); })}</tbody></table>
        </div>)}
      {draft && <OutreachModal domain={draft} onClose={() => setDraft(null)} />}
    </Shell>
  );
}


/** The plan used backups: say who refused, who answered, what it cost; the full chain on demand. */
function PlanSourcesLine({ src }: { src: PlanSources }) {
  const [open, setOpen] = useState(false);
  const total = src.steps.reduce((n, x) => n + x.usd, 0);
  return (
    <div className="col" style={{ gap: 6, marginBottom: 14 }}>
      <div className="plan-src" style={{ marginBottom: 0 }}><span>Built with backups: {src.line} · {money(total)} in all</span>
        <button className="linkbtn tiny" onClick={() => setOpen(!open)}>{open ? "Hide providers" : "See providers"}</button>
        <button className="btn ghost small" style={{ padding: "0 6px", marginLeft: "auto" }} aria-label="Close" title="Close · shows again if a new plan uses backups" onClick={() => act.closePlanSources()}><Icon name="x" size={13} /></button></div>
      {open && <SourceChain steps={src.steps} />}
    </div>
  );
}
/** Points below the top pages' average that make a page worth fixing even without search data. */
const BEHIND = 15;
const STAGE_PTS: Record<Stage, number> = { buy: 30, compare: 18, learn: 0 };
const STAGE_LABEL: Record<Stage, [string, string]> = { buy: ["Ready to buy", "Looking for a provider, pricing or a quote"], compare: ["Comparing", "Best-of lists, reviews, alternatives"], learn: ["Learning", "What it is, how it works: a guide, not a sales page"] };
type IdeaRow = { related?: string[]; stage: Stage; volumes?: Record<string, number>; id: string; keyword: string; title: string; why?: string; /** The page of theirs the article links to. */ linksTo?: string; impressions: number; score: number; volume: number; kd: number; tp: number; who: string; pos: number; cand: boolean };
function IdeasTable({ rows, sel, setSel, allIds, onPlan, onWrite: _onWrite, onHide, plannedId }: { rows: IdeaRow[]; sel: Set<string>; setSel: (f: (x: Set<string>) => Set<string>) => void; allIds: string[]; onPlan: (r: IdeaRow) => void; onWrite: (r: IdeaRow) => void; onHide: (r: IdeaRow) => void; plannedId: (r: IdeaRow) => string | undefined }) {
  const [only, setOnly] = useState<Stage | "" | "few">("");
  // ideas nobody searches for (no searches a month, no impressions) sit in their own tab, not above real ones.
  const few = (r: IdeaRow) => r.volume < 10 && r.tp < 10 && !r.impressions;
  const main = rows.filter((r) => !few(r)); const fewN = rows.length - main.length;
  const { sorted, Th } = useSort(only === "few" ? rows.filter(few) : only ? main.filter((r) => r.stage === only) : main, "score");
  const maxTp = Math.max(1, ...rows.map((r) => r.tp));
  const n = (st: Stage) => main.filter((r) => r.stage === st).length;
  return (
    <div className="col" style={{ gap: 12 }}>
    <div className="chips" role="tablist" aria-label="Where the searcher is">
      <button role="tab" aria-selected={!only} className={!only ? "on" : ""} onClick={() => { setOnly(""); setSel(() => new Set()); }}>All {main.length}</button>
      {(["buy", "compare", "learn"] as const).filter((st) => n(st)).map((st) => <button key={st} role="tab" aria-selected={only === st} className={only === st ? "on" : ""} title={STAGE_LABEL[st][1]} onClick={() => { setOnly(st); setSel(() => new Set()); }}>{STAGE_LABEL[st][0]} {n(st)}</button>)}
      {fewN > 0 && <button role="tab" aria-selected={only === "few"} className={only === "few" ? "on" : ""} title="Fewer than 10 searches a month and no impressions on your site yet" onClick={() => { setOnly("few"); setSel(() => new Set()); }}>Few searches {fewN}</button>}
    </div>
    <div className="tcard"><table className="dt ah">
      <thead><tr><th style={{ width: 34 }}><input type="checkbox" aria-label="Select all" checked={sel.size > 0 && sel.size === allIds.length} onChange={(e) => setSel(() => e.target.checked ? new Set(allIds) : new Set())} /></th><Th k="score" num tip="0–100: traffic it could bring, how well it fits what you sell, and how hard it is">Score</Th><Th k="title">Suggested title</Th><Th k="volume" num tip="Searches a month">SV</Th><Th k="kd" num tip="Keyword difficulty, 0–100">KD</Th><Th k="tp" num tip="Visits a month the top page gets across all the searches it ranks for">Traffic potential</Th><Th k="pos" num tip="The competitor ranking highest for it">Who ranks</Th><th /></tr></thead>
      <tbody>{sorted.map((r) => (
        <tr key={r.id}>
          <td><input type="checkbox" aria-label={`Select ${r.keyword}`} checked={sel.has(r.id)} onChange={(e) => setSel((x) => { const n = new Set(x); if (e.target.checked) n.add(r.id); else n.delete(r.id); return n; })} /></td>
          <td className="num"><Score n={r.score} /></td>
          <td className="sx-page" title={r.why}><span className="rowtitle">{r.title}</span><span className="sub"><span className={`stage-tag ${r.stage}`} title={STAGE_LABEL[r.stage][1]}>{STAGE_LABEL[r.stage][0]}</span> <span className="sx-kw">{r.keyword}</span>{r.related?.length ? <span title={`One page covers these too: ${r.related.join(", ")}`}> +{r.related.length} similar</span> : null} · New article{r.linksTo ? <> · links to your <b>{r.linksTo}</b> page</> : null}</span></td>
          <td className="num" title={r.volumes ? Object.entries(r.volumes).map(([m, v]) => `${m}: ${fmt(v)}`).join(" · ") : undefined}>{fmt(r.volume)}</td>
          <td className="num"><KD kd={r.kd} /></td>
          <td className="num"><Bar v={r.tp} max={maxTp} /></td>
          <td className="num">{r.who ? <span className="sx-who" title={`${nameOf(r.who)} ranks #${r.pos}`}><Favicon domain={r.who} /><span>#{r.pos}</span></span> : <span className="dim" title="No competitor in the top 100">–</span>}</td>
          <td className="num">{plannedId(r) ? <span className="row sx-acts"><Link className="linkbtn small" href={`/content/${plannedId(r)}`}>Open it</Link><span className="btn small" aria-disabled style={{ opacity: .6, cursor: "default" }}>Planned ✓</span></span> : <span className="row sx-acts"><button className="btn small" title={`A new article${r.linksTo ? ` that links to your ${r.linksTo} page (that page stays as it is)` : ""}. It joins your plan; start it from Content.`} onClick={() => onPlan(r)}>Plan this article</button><button className="btn ghost small" style={{ padding: "0 6px" }} aria-label={`Not relevant: ${r.keyword}`} title="Not relevant · hide it" onClick={() => onHide(r)}><Icon name="x" size={13} /></button></span>}</td>
        </tr>))}</tbody>
    </table></div>
    </div>
  );
}
