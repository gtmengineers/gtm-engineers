"use client";
// Search & AI answers overview: everything you act on in Search, on one page: what needs you, the pipeline from idea
// to live, the best next pages to write or fix, results, and the tools.
import { PlanFixButtons, planFailLine } from "@/components/plan-status";
import { PlanImportButton } from "@/components/plan-import";
import { useAI } from "@/lib/ai-connections";
import { AgentHomeHead, StartCards } from "@/components/agent-home";
import { TurnList, useTurnItems } from "@/components/turn-list";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { byOrder, fmtDate, nextStep, Shell, stageLabel, tasks } from "@/components/shell";
import { PlanControls } from "@/components/plan-controls";
import { Empty, Glyph, List, Row, Section, Stat, Stats, Status } from "@/components/ui";
import { act, auditVerb, NOT_RELEVANT, useLoaded, useStore, useVisit } from "@/lib/store";
import { contentIdeas } from "@/lib/keyword-groups";
import { auditGain, pageKind } from "@/lib/search-kit";
import { demoOutline } from "@/lib/demo-lazy";
import { isLive } from "@/lib/mode";
import { newSearchOn } from "@/lib/new-search";
import { useVis } from "@/lib/use-vis";
import { performance } from "@/lib/performance";
import { ScheduleAsk } from "@/components/schedule-ask";
import { ReadinessLine } from "@/components/ai-readiness";
import { demoReport } from "@/components/bing-performance";
import { outlineCheckOn } from "@/lib/page-review";
import { SearchCost } from "@/components/search-cost";

const SEARCH = "var(--ag-search)";

export default function SearchOverview() {
  const s = useStore(); const router = useRouter();
  // New Search switched on: its home is the chat-first agent (a full load, so the two looks never share a page).
  // Only once the saved state is in: before that the store holds defaults, and a demo default of "on" would win.
  const loaded = useLoaded();
  const goNew = loaded && newSearchOn(s) && !(typeof window !== "undefined" && /(^|[?&])full=1(&|$)/.test(window.location.search));
  useEffect(() => { if (goNew) window.location.replace("/agent/search"); }, [goNew]);
  const my = tasks(s);
  const perf = useMemo(() => performance(s), [s]);
  // Live numbers come from their Search Console (last 28 days vs the 28 before), not the demo math.
  const [gsc, setGsc] = useState<{ totals: { clicks: number; impressions: number; position: number }; before: { clicks: number; impressions: number; position: number }; queries: { key: string; position: number; dPosition: number | null; impressions: number }[] } | null | "off">(null);
  const site0 = s.context?.site ?? "";
  useEffect(() => {
    if (!isLive() || !site0) return; let on = true;
    fetch(`/api/search/performance?domain=${encodeURIComponent(site0)}&range=28d`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (on) setGsc(r.ok && j.data ? j.data : "off"); }).catch(() => on && setGsc("off"));
    return () => { on = false; };
  }, [site0]);
  // Bing's 28 days too, when Bing Webmaster Tools is connected (demo: once it's connected on Connections).
  const [bing, setBing] = useState<{ clicks: number; impressions: number; before: number } | null>(null);
  const bingDemo = !isLive() && !!s.connections.tools?.["bing-webmaster"];
  useEffect(() => {
    if (!isLive()) { if (bingDemo) { const d = demoReport(site0 || "fernway.io", "28d"); setBing({ clicks: d.totals.clicks, impressions: d.totals.impressions, before: d.before.clicks }); } else setBing(null); return; }
    if (!site0) return; let on = true;
    fetch(`/api/search/bing?domain=${encodeURIComponent(site0)}&range=28d`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (on) setBing(r.ok && j.data ? { clicks: j.data.totals.clicks, impressions: j.data.totals.impressions, before: j.data.before.clicks } : null); }).catch(() => on && setBing(null));
    return () => { on = false; };
  }, [site0, bingDemo]);
  const gscOn = isLive() ? !!gsc && gsc !== "off" : s.connections.searchConsole;
  const vis = useVis(s);
  const plan = s.pages.filter((p) => p.state !== "stopped");
  const inPlan = (k: string) => plan.some((p) => p.keyword === k);
  const ideas = contentIdeas(s.candidates, inPlan, NOT_RELEVANT);   // regrouped like Recommendations
  const page2 = (s.audit?.pages ?? []).filter((p) => p.position != null && Math.round(p.position) >= 11 && Math.round(p.position) <= 20).length;
  const fixes = (s.audit?.pages ?? []).filter((p) => auditGain(p) > 0 && !plan.some((x) => x.url === p.url)).sort((a, b) => auditGain(b) - auditGain(a));
  const planned = byOrder(plan.filter((p) => ["queued", "paused"].includes(p.state)));
  const working = byOrder(plan.filter((p) => ["researching", "writing", "changes", "waiting_claude", "approved", "pr"].includes(p.state))).slice(0, 5);
  const [own, setOwn] = useState("");
  const stage = (st: string[]) => plan.filter((p) => st.includes(p.state)).length;
  const last = perf.weeks.at(-1)!, prev = perf.weeks.at(-5)!;
  const building = s.discovery !== "done" || s.audit?.state !== "done";
  const aiv = useAI().view; const aiOn = !!aiv && (!!aiv.writer || aiv.claude.status === "connected" || aiv.chatgpt.status === "connected");
  const write = (id: string) => { const ids = act.planKeywords([id]); if (ids[0]) { act.startPage(ids[0]); router.push(`/content/${ids[0]}`); } };
  const visit = useVisit("search"); const turn = useTurnItems("search");
  // Quick wins, from their own data: keywords just off page 1, and AI answers that name competitors but not you.
  const near = s.candidates.filter((c) => !inPlan(c.keyword) && (c.section === "quick" || (c.position && c.position > 3 && c.position <= 20))).sort((a, b) => b.tp - a.tp);
  const missing = [...new Map(vis.answers.filter((a) => !a.youAt && a.brands.length).map((a) => [a.question, a])).values()];
  const top = near[0] ?? ideas[0];
  const brief = (q: string) => { const id = act.addOwn(q, { plan: true }); if (id) { act.startPage(id); router.push(`/content/${id}`); } };
  const moved = isLive()
    ? (gsc && gsc !== "off" ? gsc.queries.filter((q) => q.dPosition && q.impressions >= 3).sort((a, b) => Math.abs(b.dPosition!) - Math.abs(a.dPosition!)).slice(0, 4)
        .map((q) => ({ keyword: q.key, pos: Math.round(q.position), w1: -Math.round(q.dPosition!), url: "", volume: 0, impressions: q.impressions })) : [])
    : perf.tracked.filter((t) => t.pos && t.w1).sort((a, b) => Math.abs(b.w1) - Math.abs(a.w1)).slice(0, 4).map((t) => ({ ...t, impressions: 0 }));
  const primary = !visit.ready ? undefined : !visit.first && my[0] ? <Link className="btn primary" href={my[0].href}>Review {my.length} draft{my.length === 1 ? "" : "s"}</Link>
    : top ? <button className="btn primary clip" title={top.why} onClick={() => write(top.id)}>Write brief for “{top.keyword}”<SearchCost /></button> : undefined;
  const aiBox = <div><div className="small dim" style={{ marginBottom: 8 }} title="ChatGPT, Gemini and AI Overview, checked weekly">AI answers that name competitors, not you</div>
        {missing.length === 0 ? <Empty icon="sparkles" title={vis.answers.length ? "You're named where they are" : "Not checked yet"} text={vis.answers.length ? `${vis.answers.length} answers checked` : "AI answers are checked every Monday"} />
          : <List>{missing.slice(0, 4).map((a) => <Row key={a.question} icon={<Glyph icon="sparkles" tint={SEARCH} />} title={a.question}
            meta={<span title={`${a.engine} names ${a.brands.join(", ")}`}>{a.engine} names {a.brands.slice(0, 2).join(", ")}{a.brands.length > 2 ? ` +${a.brands.length - 2}` : ""}</span>}
            right={<button className="btn small" onClick={() => brief(a.question)}>Write brief<SearchCost /></button>} />)}</List>}</div>;
  // One list: keywords just off page 1, then AI answers that name competitors.
  const quickWins = <Section title="Quick wins" action={<Link href="/recommendations">All ideas</Link>}>
    {near.length === 0 && missing.length === 0 ? <Empty icon="flame" title={s.discovery === "done" ? "None right now" : s.discovery === "running" ? "Finding them" : "Not started yet"} text={s.discovery === "done" ? "New ones show after the weekly rank check" : s.discovery === "running" ? `${s.candidates.length} keywords checked so far` : "They come from your keyword plan"} />
      : <List>
        {near.slice(0, 3).map((c) => <Row key={c.id} icon={<Glyph icon="target" tint={SEARCH} />} title={<span title={c.why}>{c.keyword}</span>}
          meta={<>Just off page 1 · {c.position ? `#${c.position} · ` : ""}{c.volume.toLocaleString("en-US")}/mo · KD {c.kd}</>}
          right={<button className="btn small" title={c.why} onClick={() => write(c.id)}>Write brief<SearchCost /></button>} />)}
        {missing.slice(0, 3).map((a) => <Row key={a.question} icon={<Glyph icon="sparkles" tint={SEARCH} />} title={a.question}
          meta={<span title={`${a.engine} names ${a.brands.join(", ")}`}>AI answer · {a.engine} names {a.brands.slice(0, 2).join(", ")}{a.brands.length > 2 ? ` +${a.brands.length - 2}` : ""}, not you</span>}
          right={<button className="btn small" onClick={() => brief(a.question)}>Write brief<SearchCost /></button>} />)}
      </List>}
  </Section>;

  return (
    <Shell>
      <AgentHomeHead agent="search" name="Search & AI"
        extra={`${plan.length} pages in the plan · ${stage(["published"])} live · ${s.cadence} a month`}
        actions={<><PlanImportButton /><Link className="btn" href="/cmo?agent=search" title="Questions about your search: one chat for every agent"><Icon name="sparkles" size={14} />Ask AI CMO</Link>{visit.ready && visit.first && !turn.length ? primary : null}</>} />
      <StartCards agent="search" items={[
        { href: "/content?new=1", icon: "pen", label: "Write an SEO article", line: "Claude drafts it, you approve", cta: "Write", img: "/cards/se-write.jpg" },
        { href: "/recommendations", icon: "flame", label: "Find keywords to target", line: "Ranked by traffic you can win", cta: "See keywords", img: "/cards/se-keywords.jpg", badge: ideas.length || undefined },
        { href: "/audit?tab=near", icon: "wand", label: "Push pages onto page one", line: "Pages ranking 11 to 20", cta: "See pages", img: "/cards/se-lift.jpg", badge: page2 || undefined },
        { href: "/content", icon: "list", label: "Plan your content", line: "Every page, idea to live", cta: "Open plan", img: "/cards/se-plan.jpg" },
        { href: "/ai/overview", icon: "sparkles", label: "Check your AI visibility", line: "Are you named in AI answers?", cta: "Check", img: "/cards/se-ai.jpg" },
      ]} />
      {/* The shared Your turn list under the cards. */}
      <TurnList agent="search" />
      <ScheduleAsk keys={["search.rank_check", "search.ai_check"]} title="Keep rankings and AI answers checked" />

      {/* On live the keyword plan runs on the person's own AI, so without one it waits; say so, with the one step that
         unblocks it. */}
      {building && (s.discovery !== "running" && s.planError
        // It failed: why, and the button that fixes it, before anything else.
        ? <div className="row small" role="alert" style={{ marginBottom: 24, gap: 8, flexWrap: "wrap" }}><span className="grow" style={{ color: "var(--wn)" }}>{planFailLine(s.planError)}</span><PlanFixButtons small /></div>
        : isLive() && !aiOn
        ? <div className="row small dim" style={{ marginBottom: 24, gap: 8 }}>Keyword ideas start once your AI is connected<Link className="linkbtn small" href="/settings/your-ai">Connect your AI</Link></div>
        : s.discovery !== "running"
        // Nothing is running (it stopped or never started): say so, with the button that starts it.
        ? <div className="row small dim" style={{ marginBottom: 24, gap: 8 }}>No keyword ideas yet<button className="linkbtn small" onClick={() => act.findKeywordIdeas()}>Find keyword ideas</button></div>
        : <div className="row small dim" style={{ marginBottom: 24 }}><span className="spin" />Finding keyword ideas for {s.context?.site ?? "your site"}{s.candidates.length ? ` · ${s.candidates.length} so far` : ""}</div>)}

      {visit.ready && visit.first && quickWins}


      {visit.ready && !visit.first && <Section title="What changed" action={<Link href="/rankings">Performance</Link>}>
        <div className="grid2 qwins">
          <div><div className="small dim" style={{ marginBottom: 8 }}>{isLive() ? "Biggest position moves · 28 days" : "Rank changes this week"}</div>
          {moved.length === 0 ? <Empty icon="target" title={isLive() ? "No moves yet" : "No moves this week"} text={isLive() ? (gscOn ? "Positions vs the 28 days before" : "Connect Search Console") : "Next check Monday"} />
            : <List>{moved.map((t) => <Row key={t.keyword} href="/tools/rank-tracker" icon={<Glyph icon="target" tint="var(--n500)" />} title={t.keyword} meta={isLive() ? <>{t.impressions.toLocaleString("en-US")} impressions</> : <>{t.url} · {t.volume.toLocaleString("en-US")}/mo</>}
              right={<span className="small" style={{ color: t.w1 > 0 ? "var(--ok)" : "var(--er)", fontVariantNumeric: "tabular-nums" }} title="Positions moved since last week">#{t.pos} {t.w1 > 0 ? "▲" : "▼"}{Math.abs(t.w1)}</span>} />)}</List>}
        </div>
          {aiBox}
        </div>
      </Section>}

      {/* The pipeline in one line, not five boxes of mostly zeros; only once something is past "idea". */}
      {plan.length > 0 && <div className="pipeline-line small">
        {([["ideas", ideas.length, "/recommendations"], ["planned", stage(["queued", "paused"]), "/content?stage=Planned"], ["writing", stage(["researching", "writing", "changes", "waiting_claude"]), "/content?stage=Writing"], ["in review", stage(["review"]), "/content?stage=In%20review"], ["live", stage(["published"]), "/content?stage=Published"]] as const)
          .filter(([, n], i) => n > 0 || i === 0).map(([l, n, href], i) => <span key={l}>{i > 0 && <span className="dim"> · </span>}<Link href={href}><b>{n}</b> {l}</Link></span>)}
        <span className="grow" /><Link className="dim" href="/board?agent=search">Open board</Link>
      </div>}

      <div className="grid2 secpair">
        <Section title="Write next" action={<Link href="/recommendations">All {ideas.length}</Link>}>
          {ideas.length === 0 ? <Empty icon="flame" title={s.discovery === "running" ? "Finding ideas" : s.candidates.length ? "All ideas planned" : "No ideas yet"} />
            : <List>{ideas.slice(0, 4).map((c) => <Row key={c.id} icon={<Glyph icon="pen" tint={SEARCH} />} title={(() => { const t = isLive() ? c.keyword.replace(/^./, (x) => x.toUpperCase()) : demoOutline(c.keyword, [], pageKind(c.keyword)).title; return <span title={t}>{t}</span>; })()}
              meta={<>{c.keyword} · {c.volume.toLocaleString("en-US")}/mo · KD {c.kd}</>}
              right={<><button className="btn small ghost" title="Add it to the plan; it starts at your pace" onClick={() => act.planKeywords([c.id])}>Add to plan</button><button className="btn small" title="Start the brief now; Claude writes once it's ready" onClick={() => write(c.id)}>Write brief<SearchCost /></button></>} />)}</List>}
        </Section>
        <Section title="Fix next" action={<Link href="/audit">Content audit</Link>}>
          {fixes.length === 0 ? (isLive() && !s.audit ? <Empty icon="audit" title="Pages not audited yet" text="Scores every page on your site against the top results" action={<button className="btn" onClick={() => act.runAudit()}>Audit my pages</button>} />
              : <Empty icon="audit" title={s.audit?.state === "done" ? "Nothing to fix" : "Checking your pages"} />)
            : <List>{fixes.slice(0, 4).map((p) => <Row key={p.url} icon={<Glyph icon="wand" tint={SEARCH} />} title={<span title={p.title ?? p.url}>{p.title ?? p.url}</span>}
              meta={<>{p.url} · #{p.position} · +{auditGain(p)}/mo</>}
              right={<button className="btn small" onClick={() => { const id = act.improveFromAudit(p.url, true); if (id) router.push(`/content/${id}`); }}>{auditVerb(s, p.url)}</button>} />)}</List>}
        </Section>
      </div>

      <Section title="Results" action={<Link href="/rankings">Performance</Link>}>
        <Stats>
          {isLive() ? (gsc && gsc !== "off" ? <>
            <Stat label="Clicks · 28 days" value={gsc.totals.clicks.toLocaleString("en-US")} note={`${gsc.totals.clicks - gsc.before.clicks >= 0 ? "+" : ""}${gsc.totals.clicks - gsc.before.clicks} vs the 28 days before`} tone={gsc.totals.clicks >= gsc.before.clicks ? "good" : "bad"} href="/rankings" />
            <Stat label="Impressions · 28 days" value={gsc.totals.impressions.toLocaleString("en-US")} note={`${gsc.totals.impressions - gsc.before.impressions >= 0 ? "+" : ""}${gsc.totals.impressions - gsc.before.impressions} vs the 28 days before`} tone={gsc.totals.impressions >= gsc.before.impressions ? "good" : "bad"} href="/rankings" />
            <Stat label="Avg position" value={gsc.totals.position || "–"} note={gsc.before.position ? `${(gsc.totals.position - gsc.before.position).toFixed(1)} vs the 28 days before` : "From Search Console"} tone={gsc.totals.position <= gsc.before.position ? "good" : "bad"} href="/rankings" />
          </> : null) : <>
          {s.connections.searchConsole && <Stat label="Clicks / week" value={last.clicks.toLocaleString("en-US")} note={`${last.clicks - prev.clicks >= 0 ? "+" : ""}${last.clicks - prev.clicks} vs 4 weeks ago`} tone={last.clicks >= prev.clicks ? "good" : "bad"} href="/rankings" />}
          <Stat label="Avg position" value={last.position} note={`${(last.position - prev.position).toFixed(1)} vs 4 weeks ago`} tone={last.position <= prev.position ? "good" : "bad"} href="/rankings" />
          </>}
          {bing && <Stat label="Bing · 28 days" value={bing.clicks.toLocaleString("en-US")} note={<span title={`Clicks from Bing · ${bing.impressions.toLocaleString("en-US")} impressions`}>{bing.clicks - bing.before >= 0 ? "+" : ""}{bing.clicks - bing.before} clicks vs the 28 days before</span>} tone={bing.clicks >= bing.before ? "good" : "bad"} href="/rankings" />}
          <Stat label="Named in AI answers" value={`${vis.you.mention}%`} note={vis.you.mention ? "of answers" : "Not yet"} href="/ai/overview" />
          {stage(["published"]) > 0 && <Stat label="Pages live" value={stage(["published"])} href="/content?stage=Published" />}
        </Stats>
        {(isLive() ? gsc === "off" : !s.connections.searchConsole) && <div className="connline small"><span className="dim">Clicks, impressions and CTR come from Search Console</span><Link className="btn small" href="/connections#search-console">Connect Search Console</Link></div>}
        {/* Can AI search read the site (robots.txt, llms.txt, markup, pages without JavaScript)? */}
        <ReadinessLine />
        {(() => { const rp = s.pages.filter((p) => p.repurpose?.length); const done = rp.reduce((n, p) => n + p.repurpose!.filter((r) => r.state !== "draft").length, 0); const next = rp.find((p) => p.repurpose!.some((r) => r.state === "draft"));
          return rp.length ? <div className="row small dim" style={{ marginTop: 8 }} title="LinkedIn post, LinkedIn carousel, Instagram carousel and X thread from each approved page">Repurposed: {done} of {rp.length * 4} from {rp.length} page{rp.length === 1 ? "" : "s"}{next && <Link href={`/content/${next.id}`}>Repurpose “{next.outline?.title ?? next.keyword}”</Link>}</div> : null; })()}
      </Section>

      {planned.length > 0 && <Section title={<>Planned <span className="dim" style={{ fontWeight: 400 }}>{planned.length || ""}</span></>} action={<label className="row small dim" style={{ gap: 8, cursor: "pointer" }} title="Claude waits for your OK on each outline before writing"><input type="checkbox" checked={outlineCheckOn(s)} onChange={(e) => act.setCheck("outline", e.target.checked)} />Approve outlines before writing</label>}>
        <List>
          {planned.map((p) => <Row key={p.id} href={`/content/${p.id}`} icon={<Glyph icon={p.action === "improve" ? "wand" : "file"} tint="var(--n500)" />} title={<span title={p.outline?.title ?? p.planTitle ?? p.keyword}>{p.outline?.title ?? p.planTitle ?? p.keyword}</span>}
            meta={<>{p.keyword} · {p.state === "paused" ? "Paused" : s.mode === "auto" ? `starts ${fmtDate(p.due)}` : p.go ? "Starting" : p.startOn ? `starts ${fmtDate(p.startOn)}` : "Not started"}</>}
            right={<PlanControls p={p} />} />)}
          <div className="lrow"><Glyph icon="plus" tint="var(--n500)" /><input aria-label="Add your own: a keyword or title, then Enter" className="input grow" placeholder="Add your own: a keyword or title, then Enter" value={own} onChange={(e) => setOwn(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && own.trim()) { act.addOwn(own, { plan: true }); setOwn(""); } }} /><button className="btn small" disabled={!own.trim()} onClick={() => { act.addOwn(own, { plan: true }); setOwn(""); }}>Add to plan</button></div>
        </List>
      </Section>}

      {working.length > 0 && <Section title="In progress" action={<Link href="/content">Content</Link>}>
        <List>{working.map((p) => { const n = nextStep(s, p); const lbl = stageLabel(s, p); return <Row key={p.id} href={`/content/${p.id}`} icon={<Glyph icon={p.action === "improve" ? "wand" : "file"} tint="var(--n500)" />} title={<span title={p.outline?.title ?? p.planTitle ?? p.keyword}>{p.outline?.title ?? p.planTitle ?? p.keyword}</span>}
          meta={<>{p.keyword}{p.due && p.state === "queued" ? ` · starts ${fmtDate(p.due)}` : ""}</>}
          right={<Status tone={n.hold ? "warn" : n.you ? "acc" : "mute"}>{lbl}</Status>} />; })}</List>
      </Section>}

    </Shell>
  );
}
