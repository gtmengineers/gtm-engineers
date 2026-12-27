"use client";
import { sharedJson, adaptivePoll } from "@/lib/poll";
// The work board: everything your AI agents can do or are doing, in five columns. Available (ideas you haven't picked)
// · Planned (with start dates) · In progress (research, Claude writing) · Your turn (drafts to review, merges, outreach,
// posts) · Live. Drag an idea into Planned, or press Plan. Filter by agent.
import Link from "next/link";
import { keywordTitle } from "@/lib/keyword-title";
import { isLive } from "@/lib/mode";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { OutreachModal } from "@/components/outreach";
import { fmt, fmtDate, Modal, nextStep, Shell } from "@/components/shell";
import { aiVisibility } from "@/lib/aivis";
import { auditGain } from "@/lib/search-kit";
import { demoCompetitorOnly } from "@/lib/demo-lazy";
import { act, NOT_RELEVANT, useStore } from "@/lib/store";
import { contentIdeas } from "@/lib/keyword-groups";
import type { Page } from "@/lib/types";
import { can } from "@/lib/access";
import { Icon } from "@/components/icons";
import { PlanControls } from "@/components/plan-controls";
import { gtm, slotLabel, useGtm } from "@/lib/gtm";
import { prTodos, usePr } from "@/lib/pr";
import { useAbmFlow } from "@/lib/abm-flow-store";
import { IDEA_CARDS } from "@/lib/demo-lazy";
import { AGENT_LOOK, PageHeader } from "@/components/ui";
import { Assignee, assigneeOf } from "@/components/assignee";
import { useYourTurn } from "@/lib/your-turn";
import { me } from "@/lib/access";
import { searchWorking } from "@/lib/page-review";
import { useMyEmail } from "@/components/first-name";
import type { AgentId } from "@/lib/types";
import { UsedFacts } from "@/components/used-facts";
const LOOK: Record<string, string> = { Search: "search", Social: "social", Email: "newsletter", Outbound: "outbound", Creatives: "creatives", PR: "pr", ABM: "abm" };

type Col = "available" | "planned" | "progress" | "you" | "live";
type Ag = "Search" | "Social" | "Email" | "Outbound" | "Creatives" | "PR" | "ABM";
type Card = { id: string; col: Col; agent: Ag; title: string; sub: string; meta?: string; why?: string; next: string; href?: string; onOpen?: () => void; plan?: () => void; page?: Page };
const COLS: [Col, string, string][] = [["available", "Ideas", "Ideas your agents found, and your own. Drag one to Planned, or press Plan."], ["planned", "Planned", "In your plan. In Manual, nothing starts until you press Start, pick a day, or drag it to In progress."], ["progress", "In progress", "Being researched or written. Drag a planned card here to start it."], ["you", "Your turn", "Needs you: review, merge, send"], ["live", "Live", "Published and tracked"]];


// ?agent=search|social|newsletter|outbound|creatives and ?col=you come from the WaitingBar: open straight on
// that agent's "Your turn" cards.
const FROM_ID: Record<string, Ag> = { search: "Search", social: "Social", newsletter: "Email", outbound: "Outbound", creatives: "Creatives", pr: "PR", abm: "ABM" };

export default function Board() {
  const s = useStore(); const g = useGtm(); const prs = usePr(); const af = useAbmFlow(); const router = useRouter(); const path = usePathname(); const myEmail = useMyEmail();
  const turn = useYourTurn();
  const [agent, setAgent] = useState<"All" | Ag>("All");
  // Read the query after mount (no Suspense, no hydration mismatch); re-read when the WaitingBar or "Show all" changes it.
  const [onlyYou, setOnlyYou] = useState(false);
  const [qs, setQs] = useState("");
  useEffect(() => { const q = new URLSearchParams(window.location.search); setAgent(FROM_ID[q.get("agent") ?? ""] ?? "All"); setOnlyYou(false); if (q.get("col") === "you") setTimeout(() => document.querySelector(".kanban.board > :nth-child(4)")?.scrollIntoView({ block: "nearest", inline: "center" }), 300); }, [path, qs]);   // "Open board" links show every column, scrolled to Your turn
  const [who, setWho] = useState<"all" | "mine" | "none">("all");
  // Outbound lives on the server: messages to review, plays running, the next run
  const [ob, setOb] = useState<{ review?: number; running?: { name?: string; id?: string; done?: number; total?: number }[]; next_run?: { name: string; at: string } | null } | null>(null);
  useEffect(() => { let live = true; const load = () => sharedJson("/api/outbound/summary").then((j) => { if (live) setOb(j); }).catch(() => {}); load(); const stopPoll = adaptivePoll(load, { fast: 15000 }).stop;   return () => { live = false; stopPoll(); }; }, []);
  // To-do cards (a suggested change with its reasoning) from the weekly check, triggered runs and Ask AI.
  const [todos, setTodos] = useState<Todo[]>([]);
  const loadTodos = () => fetch("/api/todo", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { cards: [] })).then((j) => setTodos(j.cards ?? [])).catch(() => {});
  useEffect(() => { void loadTodos(); }, []);
  const [todo, setTodo] = useState<Todo | null>(null);
  // Home's "See why" on a suggested change opens it here (/board?col=you&todo=<id>).
  useEffect(() => { const id = new URLSearchParams(window.location.search).get("todo"); const t = id && todos.find((x) => x.id === id); if (t) setTodo(t); }, [todos]);
  const [over, setOver] = useState<Col | null>(null);
  const [outreach, setOutreach] = useState<string | null>(null);
  const [share, setShare] = useState<string | null>(null);
  const cards: Card[] = [];
  const inPlan = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => p.keyword));
  // Available: content ideas, pages to optimize, searches only competitors win, mention gaps.
  contentIdeas(s.candidates, (k) => inPlan.has(k), NOT_RELEVANT).forEach((c) => cards.push({ id: `c:${c.id}`, col: "available", agent: "Search", title: keywordTitle(c.keyword), sub: c.action === "improve" ? `Improve ${c.url}` : "New page", meta: `SV ${fmt(c.volume)} · KD ${c.kd}`, why: c.why, next: "", plan: () => act.planKeywords([c.id]) }));
  (isLive() ? [] : demoCompetitorOnly()).filter((x) => x.fit >= 2 && !inPlan.has(x.keyword) && !s.candidates.some((c) => c.keyword === x.keyword)).forEach((x) => cards.push({ id: `x:${x.keyword}`, col: "available", agent: "Search", title: keywordTitle(x.keyword), sub: "New page", meta: `SV ${fmt(x.volume)} · KD ${x.kd}`, why: `${x.who} ranks #${x.pos}; you don't`, next: "", plan: () => { act.planIdea(x.keyword, x.topic, x.volume, x.kd, x.who, x.pos, x.fit); } }));
  (s.audit?.pages ?? []).filter((p) => auditGain(p) > 0 && !s.pages.some((x) => x.url === p.url && x.action === "improve" && x.state !== "stopped")).forEach((p) => cards.push({ id: `a:${p.url}`, col: "available", agent: "Search", title: p.keyword, sub: `Optimize ${p.url}`, meta: `Score ${p.score} vs ${p.topAvg}`, why: `#${p.position} today · +${fmt(auditGain(p))} visits/mo possible`, next: "", plan: () => { act.improveFromAudit(p.url); } }));
  aiVisibility(s).gap.forEach((g) => { const o = s.outreach?.find((x) => x.domain === g.domain); cards.push({ id: `m:${g.domain}`, col: o ? (o.state === "sent" ? "live" : "you") : "available", agent: "Search", title: `Get mentioned on ${g.domain}`, sub: "Outreach", meta: `Cited ${g.times}× by AI`, why: `Names ${g.brand}, not you`, next: o ? (o.state === "sent" ? `Sent ${o.at}` : "Draft ready: send it") : "", onOpen: () => { act.draftOutreach(g.domain, g.brand); setOutreach(g.domain); }, plan: () => { act.draftOutreach(g.domain, g.brand); setOutreach(g.domain); } }); });
  s.pages.filter((p) => p.state !== "stopped").forEach((p) => {
    const n = nextStep(s, p, myEmail);
    // A brief whose outline (or meaning) waits for a yes is "you"; one asked of a teammate is theirs.
    const col: Col = p.state === "published" ? "live" : p.state === "queued" || p.state === "paused" ? "planned" : searchWorking(s, p, myEmail) ? "progress" : "you";
    cards.push({ id: p.id, col, agent: "Search", title: p.keyword, sub: p.action === "improve" ? `Rewrite ${p.url}` : "New page", meta: p.state === "published" ? (p.results?.weeks.at(-1)?.position ? `#${p.results.weeks.at(-1)!.position} this week` : "First check Monday") : `${fmt(p.volume)}/mo`,
      next: p.state === "queued" ? (s.mode === "auto" ? `Starts ${fmtDate(p.due)}` : p.go ? "Starting" : p.startError ? `Can't start: ${p.startError}` : p.startOn ? `Starts ${fmtDate(p.startOn)}` : "Not started") : p.state === "paused" ? "Paused" : p.state === "proposed" ? "Suggested: add it or skip it" : n.button ?? n.text.split(".")[0]!, href: `/content/${p.id}`, page: p });
  });
  (s.shares ?? []).forEach((x) => cards.push({ id: x.id, col: x.state === "done" ? "live" : "you", agent: x.agent, title: x.title, sub: x.agent === "Social" ? "Post" : "Item", next: x.state === "done" ? `Posted ${x.at}` : "Draft ready: post it", onOpen: () => setShare(x.id) }));
  // Social posts and newsletter issues: their plan and each piece are the two reviews.
  g.social.posts.filter((p) => p.state !== "skipped").forEach((p) => cards.push({ id: `s:${p.id}`, col: p.state === "posted" ? "live" : p.state === "planned" || p.state === "scheduled" ? "planned" : p.state === "review" || p.state === "waiting_claude" ? "you" : "progress", agent: "Social", title: p.title, sub: p.kind === "carousel" ? "PDF carousel" : "Post",
    next: p.state === "planned" ? "In next week's plan: approve the week" : p.state === "review" ? "Review post" : p.state === "waiting_claude" ? "Connect Claude to write it" : p.state === "scheduled" ? `Scheduled ${slotLabel(p.slot)}` : p.state === "posted" ? `${p.stats?.impressions.toLocaleString("en-US")} impressions` : "Claude is writing", href: p.state === "planned" ? "/social" : `/social/write?id=${p.id}` }));
  g.newsletter.issues.forEach((i) => cards.push({ id: `n:${i.id}`, col: i.state === "sent" ? "live" : i.state === "scheduled" ? "planned" : i.state === "writing" ? "progress" : "you", agent: "Email", title: `#${i.no} ${i.subject || "Next issue"}`, sub: "Issue",
    next: i.state === "plan" ? "Pick what goes in" : i.state === "review" ? "Review issue" : i.state === "waiting_claude" ? "Connect Claude to write it" : i.state === "scheduled" ? `Goes out ${fmtDate(i.sendAt)}` : i.state === "sent" ? `${i.stats ? (i.stats.clicks / i.stats.delivered * 100).toFixed(1) : 0}% clicked` : "Claude is writing", href: `/newsletter/i/${i.id}` }));
  // Creative sets: ideas you haven't made, sets being made, drafts to approve, and approved sets.
  IDEA_CARDS.filter((k) => !g.creatives.campaigns.some((c) => c.title === k.title)).forEach((k) => cards.push({ id: `k:${k.id}`, col: "available", agent: "Creatives", title: k.title, sub: "Creative set", why: k.why, next: "", plan: () => gtm.makeCampaign(k.title, k.why, k.productId, ["LinkedIn", "Meta ads"]) }));
  g.creatives.campaigns.forEach((c) => { const drafts = c.creativeIds.filter((id) => g.creatives.items.find((x) => x.id === id)?.state === "draft").length;
    cards.push({ id: `cs:${c.id}`, col: c.making ? "progress" : drafts ? "you" : "live", agent: "Creatives", title: c.title, sub: "Creative set", next: c.making ? `Making ${c.variants ?? 4} variants` : drafts ? `Approve ${drafts} creative${drafts > 1 ? "s" : ""}` : `${c.creativeIds.length} approved`, href: `/creatives/sets?c=${c.id}` }); });
  // PR & Media: what waits on you (one card each, the same rule as the bar), pitches being written, and sent ones.
  prTodos(prs).forEach((t) => cards.push({ id: t.id, col: "you", agent: "PR", title: t.title, sub: t.kind === "request" ? "Request" : t.kind === "approve" ? "Pitch" : "Reply", next: t.meta, href: t.href }));
  prs.pitches.filter((x) => x.state === "writing" || x.state === "waiting_claude").forEach((x) => cards.push({ id: `pw:${x.id}`, col: "progress", agent: "PR", title: x.title, sub: "Pitch", next: x.state === "writing" ? "Claude is writing" : "Connect Claude to write it", href: `/pr/pitches/${x.id}` }));
  prs.pitches.filter((x) => x.state === "sent").forEach((x) => { const r = x.msgs.filter((m) => m.state === "replied").length; cards.push({ id: `ps:${x.id}`, col: "live", agent: "PR", title: x.title, sub: "Pitch", next: `${r} repl${r === 1 ? "y" : "ies"} of ${x.msgs.filter((m) => m.sentAt).length}`, href: `/pr/pitches/${x.id}` }); });
  // ABM: pages to approve and stuck accounts wait on you; accounts with sales are in progress. Their "Your turn"
  // cards are the same items their homes count (lib/your-turn), so the home, the badge and the Board agree.
  af.accounts.filter((a) => a.stage === "sales").forEach((a) => cards.push({ id: `aw:${a.id}`, col: "progress", agent: "ABM", title: a.name, sub: "With sales", next: `${a.owner} · ${a.next.text}`, href: `/abm/accounts/${a.id}` }));
  (ob?.running ?? []).forEach((r, i) => cards.push({ id: `o:run:${r.id ?? i}`, col: "progress", agent: "Outbound", title: r.name ?? "Play running", sub: "Play", next: r.total ? `${r.done ?? 0} of ${r.total} done` : "Running", href: r.id ? `/outbound/plays/${r.id}` : "/outbound/plays" }));
  if (ob?.next_run) cards.push({ id: "o:next", col: "planned", agent: "Outbound", title: ob.next_run.name, sub: "Play", next: `Next run ${new Date(ob.next_run.at).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })}`, href: "/outbound/plays" });
  // Your turn is exactly the list Home and the badges count: the same items, one card each.
  for (let i = cards.length - 1; i >= 0; i--) if (cards[i]!.col === "you") cards.splice(i, 1);
  for (const x of turn) {
    const t = x.id.startsWith("td:") ? todos.find((y) => `td:${y.id}` === x.id) : undefined;
    const sh = x.id.startsWith("ls:") ? x.id.slice(3) : undefined;
    const od = x.id.startsWith("so:") ? x.id.slice(3) : undefined;
    cards.push({ id: `yt:${x.id}`, col: "you", agent: FROM_ID[x.agent] ?? "Search", title: x.title, sub: x.tag ?? x.verb, why: x.sub, next: x.verb,
      href: t || sh || od ? undefined : x.href, onOpen: t ? () => setTodo(t) : sh ? () => setShare(sh) : od ? () => setOutreach(od) : undefined });
  }
  const allowed = (c: Card) => can(s, LOOK[c.agent] as AgentId, "view");
  const agLabel = (a: Ag | "All") => (a === "Email" ? "Newsletter" : a === "Social" ? "LinkedIn" : a === "PR" ? "PR & Media" : a);
  // A person on every card that's moving or waiting on someone; ideas and live work stay unassigned until taken.
  const active = (c: Card) => c.col === "planned" || c.col === "progress" || c.col === "you";
  const agentId = (c: Card) => LOOK[c.agent] as AgentId;
  const owner = (c: Card) => assigneeOf(s, c.id, agentId(c), active(c));
  const mine = me(s).email;
  const shown = cards.filter((c) => allowed(c) && (agent === "All" || c.agent === agent) && (who === "all" || (who === "mine" ? owner(c) === mine : !owner(c))));
  // "Need you" counts items, the same rule as the waiting bar, Home and the sidebar: Outbound's card holds
  // many messages, so it weighs what it holds. Everyone + all agents is exactly the shared total.
  const needYou = shown.filter((c) => c.col === "you").length;
  const [allIdeas, setAllIdeas] = useState(false);
  // On a phone the board opens on the column that matters, with a switcher.
  const [phoneCol, setPhoneCol] = useState<Col>("you");
  const dragged = (e: React.DragEvent) => e.dataTransfer.getData("text/plain");
  return (
    <Shell>
      <PageHeader title="Board" sub={`Your turn ${needYou} · ${shown.filter((c) => c.col === "progress").length} in progress · ${shown.filter((c) => c.col === "live").length} live`}
        actions={<div className="bhead">
          <div className="chips bwho" role="group" aria-label="Whose">{([["all", "Everyone"], ["mine", "Mine"], ["none", "Unassigned"]] as const).map(([k, l]) => <button key={k} className={who === k ? "on" : ""} onClick={() => setWho(k)}>{l}</button>)}</div>
          <select className="input bsel" aria-label="Agent" value={agent} onChange={(e) => setAgent(e.target.value as "All" | Ag)}>{(["All", "Search", "Social", "Email", "Outbound", "Creatives", "PR", "ABM"] as const).map((a) => <option key={a} value={a}>{a === "All" ? "All agents" : agLabel(a)}</option>)}</select>
          
        </div>} />
        {!onlyYou && <div className="chips bphone" role="tablist" aria-label="Column">{COLS.map(([col, label]) => <button key={col} role="tab" aria-selected={phoneCol === col} className={phoneCol === col ? "on" : ""} onClick={() => setPhoneCol(col)}>{label}</button>)}</div>}
        {onlyYou && <div className="row bonly"><span /><button className="btn small ghost" onClick={() => { const to = agent === "All" ? "/board" : `/board?agent=${Object.keys(FROM_ID).find((k) => FROM_ID[k] === agent)}`; router.replace(to); setQs(to); }}>Show all columns</button></div>}
        <div className={`kanban board${onlyYou ? " onlyyou" : ""}`}>
          {COLS.filter(([col]) => !onlyYou || col === "you").map(([col, label, help]) => { const list = shown.filter((c) => c.col === col); const limit = col === "available" ? (allIdeas ? 60 : 5) : 200; return (
            <div key={col} className={`kcol${over === col ? " over" : ""}${phoneCol === col ? " phoneon" : ""}`} onDragOver={(e) => { if (["available", "planned", "progress"].includes(col)) { e.preventDefault(); setOver(col); } }} onDragLeave={() => setOver(null)}
              onDrop={(e) => { e.preventDefault(); setOver(null); const c = cards.find((x) => x.id === dragged(e)); if (!c) return;
                if (col === "planned" && c.col === "available") c.plan?.();
                else if (col === "available" && c.col === "planned" && c.page) act.backToIdeas(c.page.id);
                else if (col === "progress" && c.col === "planned" && c.page) act.startPage(c.page.id); }}>
              <div className="khead" title={help}><span>{label}</span><span className="kcount">{list.length}</span></div>
              <div className="kbody">
              {(col === "available" || col === "planned") && (agent === "All" || agent === "Search") && <AddCard plan={col === "planned"} />}
              {list.slice(0, limit).map((c) => (
                <div key={c.id} className={`kcard2${col === "you" ? " rev" : ""}`} title={[agLabel(c.agent), c.sub, c.meta, c.why].filter(Boolean).join(" · ")} draggable={(col === "available" && !c.id.startsWith("m:")) || (col === "planned" && !!c.page)} onDragStart={(e) => e.dataTransfer.setData("text/plain", c.id)} onClick={() => (c.href ? router.push(c.href) : c.onOpen?.())}>
                  <span className="ktitle">{c.title}</span>
                  <span className="kmeta"><span className="kicon" style={{ color: AGENT_LOOK[LOOK[c.agent]!]!.tint }}><Icon name={AGENT_LOOK[LOOK[c.agent]!]!.icon} size={12} /></span><span className="kmtext">{(col === "available" || col === "you" ? c.sub : c.next || c.sub) ?? agLabel(c.agent)}</span><Assignee s={s} cardId={c.id} agent={agentId(c)} active={active(c)} size={18} /></span>
                  {col === "available" && c.plan && <button className="btn small kact" onClick={(e) => { e.stopPropagation(); c.plan!(); }}>{c.id.startsWith("m:") ? "Draft outreach" : c.id.startsWith("k:") ? "Make set" : "Plan"}</button>}
                  {col === "planned" && c.page && <div className="kplan" onClick={(e) => e.stopPropagation()}><PlanControls p={c.page} /></div>}
                </div>
              ))}
              {list.length > limit && (col === "available" && !allIdeas
                ? <button className="linkbtn small" style={{ padding: 8 }} onClick={() => setAllIdeas(true)}>Show all {list.length}</button>
                : <Link className="tiny" style={{ color: "var(--accent)", padding: 8 }} href="/recommendations">{list.length - limit} more</Link>)}
              {list.length === 0 && <div className="tiny dim" style={{ padding: 8 }}>{col === "planned" ? "Drop ideas here" : col === "progress" ? "Drop a planned card here to start it" : col === "you" ? "All caught up" : "Nothing yet"}</div>}
              </div>
            </div>); })}
        </div>
      {outreach && <OutreachModal domain={outreach} onClose={() => setOutreach(null)} />}
      {share && <ShareModal id={share} onClose={() => setShare(null)} />}
      {todo && <TodoModal t={todo} onClose={() => setTodo(null)} onDone={() => { setTodo(null); void loadTodos(); }} />}
    </Shell>
  );
}

/** Your own idea, typed straight into Ideas or Planned. */
function AddCard({ plan }: { plan: boolean }) {
  const [open, setOpen] = useState(false); const [k, setK] = useState(""); const [day, setDay] = useState("");
  if (!open) return <button className="kadd" onClick={() => setOpen(true)}><Icon name="plus" size={14} />Add {plan ? "to plan" : "idea"}</button>;
  const add = () => { if (!k.trim()) return; act.addOwn(k, { plan, startOn: day || undefined }); setK(""); setDay(""); setOpen(false); };
  return (
    <div className="kcard2 col" style={{ gap: 8, cursor: "default" }}>
      <input aria-label="Keyword or title" className="input" autoFocus placeholder="Keyword or title" value={k} onChange={(e) => setK(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); if (e.key === "Escape") setOpen(false); }} />
      {plan && <label className="row tiny dim" style={{ gap: 8 }}>Start on <input className="input" type="date" style={{ padding: "4px 8px", width: "auto" }} value={day} onChange={(e) => setDay(e.target.value)} /></label>}
      <div className="row" style={{ gap: 8 }}><button className="btn small primary" disabled={!k.trim()} onClick={add}>Add</button><button className="btn small ghost" onClick={() => setOpen(false)}>Cancel</button></div>
    </div>
  );
}

type Todo = { id: string; agent: string; kind: string; title: string; source: string; action?: { kind: string; args: Record<string, string> } | null; reasoning: { saw: string; matters: string; suggest: string; ifYes: string; ifNo: string; source: string; href?: string } };
const TODO_AGENT: Record<string, string> = { search: "Search", social: "Social", newsletter: "Email", outbound: "Outbound", creatives: "Creatives" };

/** A suggested change: a to-do card with its reasoning attached. */
function TodoModal({ t, onClose, onDone }: { t: Todo; onClose: () => void; onDone: () => void }) {
  const router = useRouter(); const s = useStore();
  // "Do it" on a page change opens that page; anything else goes to Ask AI to plan it.
  const target = t.action?.kind === "improve_page" ? s.pages.find((p) => p.keyword.toLowerCase() === String(t.action?.args.keyword ?? "").toLowerCase() && p.state !== "stopped") : undefined;
  // Something the person's AI asked them to approve: open the screen where they approve it.
  const open = t.action?.kind === "open" && String(t.action.args.href ?? "").startsWith("/") ? String(t.action.args.href) : null;
  const decide = async (status: "done" | "dismissed") => { await fetch("/api/todo", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id: t.id, status }) }).catch(() => {}); onDone(); };
  const r = t.reasoning ?? ({} as Todo["reasoning"]);
  const rows: [string, string | undefined][] = [["What we saw", r.saw], ["Why it matters", r.matters], ["What we suggest", r.suggest], ["If you say yes", r.ifYes], ["If you say no", r.ifNo]];
  return (
    <Modal onClose={onClose}>
      <div className="row" style={{ gap: 8 }}><span className="tag warn">{t.kind === "yes" ? "Needs your yes" : "Suggested change"}</span><span className="tag">{TODO_AGENT[t.agent] ?? "Search"}</span></div>
      <h2 style={{ margin: "4px 0 0" }}>{t.title}</h2>
      <dl style={{ display: "grid", gridTemplateColumns: "130px minmax(0, 1fr)", gap: "10px 16px", margin: "8px 0", fontSize: "var(--t-md)" }}>
        {rows.filter(([, v]) => v).map(([k, v]) => [<dt key={`k${k}`} className="dim" style={{ fontWeight: 500 }}>{k}</dt>, <dd key={`v${k}`} style={{ margin: 0 }}>{v}</dd>])}
      </dl>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <button className="btn primary" onClick={async () => { await decide("done"); router.push(open ?? (target ? `/content/${target.id}` : "/search/ask")); }}>{open ? "Open to approve" : target ? "Open the page" : "Do it"}</button>
        <button className="btn" onClick={() => decide("dismissed")}>Not now</button>
        <button className="btn ghost" onClick={() => router.push("/cmo?agent=search")}>Ask AI CMO about this</button>
      </div>
      {r.source && <div className="tiny dim" style={{ borderTop: "1px solid var(--n150)", paddingTop: 10 }}>Found by: {r.source}{r.href ? <> · <a href={r.href}>See the run in Activity</a></> : null}</div>}
    </Modal>
  );
}

function ShareModal({ id, onClose }: { id: string; onClose: () => void }) {
  const s = useStore(); const x = s.shares?.find((y) => y.id === id);
  const [copied, setCopied] = useState(false);
  if (!x) return null;
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>{x.title}</h2>
      <div className="small sub">{x.pageId.startsWith("pr:") ? "Drafted from your coverage" : "Drafted from your published page"} · you post it</div>
      <textarea aria-label="Text" className="input" rows={8} value={x.text} onChange={(e) => act.editShare(id, e.target.value)} />
      <div className="row"><UsedFacts ids={x.facts} /><span className="grow" /><button className="btn" onClick={() => { navigator.clipboard?.writeText(x.text); setCopied(true); }}>{copied ? "Copied" : "Copy"}</button>{x.state === "done" ? <span className="tag good">Posted {x.at}</span> : <button className="btn primary" onClick={() => { act.markShared(id); onClose(); }}>Mark as posted</button>}</div>
    </Modal>
  );
}
