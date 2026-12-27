"use client";
import { everyVisible } from "@/lib/poll";
// Search › Ask AI: the AI's read of where you stand in search, then a chat about it.
// The read: where you stand · the call (3 bets) · fix first · needs your yes · first moves. Numbers are ours; the bets
// and every answer are written by the company's own Claude or ChatGPT. Offered actions run only when pressed.
import Link from "next/link";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Shell } from "@/components/shell";
import { Empty, PageHeader, Section, SkelTable, Status } from "@/components/ui";
import { CreditTag } from "@/components/credits";
import { Icon } from "@/components/icons";
import { AiText, Questionnaire, RunChip, SourcesTrail, ThinkingSteps, type Progress, type Question, type Source } from "@/components/ask-ui";
import { act, useStore } from "@/lib/store";

type Stand = { domain: string; mine: boolean; nonbrand: number; brandShare: number; keywords: number; top10: number; refDomains: number | null; benchmark: boolean; winsOn: string[] };
type Gap = { k: string; market: string; sv: number; kd: number | null; cpc: number | null; who: string; pos: number; url: string; reachable: boolean };
type Bet = { name: string; title: string; why: string; keywords: string[]; sv: number; kdMin: number | null; kdMax: number | null; cpcMax: number | null };
type Move = { page: string; keyword: string; market: string; sv: number; kd: number | null; bet: string };
type Read = { numbers: { period: string | null; markets: { market: string; stand: Stand[] }[]; gaps: Gap[]; reachKd: number; blockers: { level: string; title: string; detail: string }[]; needsYes: { title: string; detail: string }[] }; bets: Bet[]; notNow: string; firstMoves: Move[]; writtenAt: string | null };
type Action = { id: string; kind: "add_to_plan" | "move_to_top" | "make_card" | "refresh_competitors"; label: string; args: Record<string, any>; status?: "done" | "declined" };
type Msg = { id: string; role: "me" | "ai"; text: string; by?: string; used?: string[]; actions?: Action[]; at: string; pending?: boolean; error?: boolean;
  steps?: { label: string; done: boolean }[]; sources?: Source[]; questions?: Question[]; answered?: boolean };
type Data = { read: Read; status: string; error: string | null; at: string | null; messages: Msg[]; progress?: Record<string, Progress> };

const n = (v: number | null | undefined) => (v === null || v === undefined ? "–" : Math.round(v).toLocaleString("en-US"));
const range = (a: number | null, b: number | null) => (a === null ? "–" : a === b ? `${a}` : `${a}–${b}`);
const day = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");

export default function AskAI() {
  const s = useStore();
  const [d, setD] = useState<Data | null>(null);
  const [err, setErr] = useState("");
  const [mk, setMk] = useState("");
  const [msg, setMsg] = useState("");
  const [showRead, setShowRead] = useState<boolean | null>(null);
  const [undo, setUndo] = useState<Record<string, string[]>>({});
  const scroller = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);   // near the bottom → follow new messages; scrolled up to read → stay put
  const load = useCallback(() => fetch("/api/search/ask", { cache: "no-store" }).then((r) => r.ok ? r.json() : Promise.reject(r.status)).then(setD).catch(() => setErr("Couldn't load Ask AI. Try again in a moment.")), []);
  useEffect(() => { void load(); }, [load]);
  const waiting = !!d && (d.status === "writing" || d.messages.some((m) => m.pending));
  const refreshing = d?.progress?.competitors?.status === "running";
  useEffect(() => { if (!waiting && !refreshing) return; return everyVisible(() => void load(), 1500); }, [waiting, refreshing, load]);
  const lastId = d?.messages.at(-1)?.id; const lastPending = d?.messages.at(-1)?.pending;
  const first = useRef(true);   // open at the latest message; after that, follow smoothly
  useEffect(() => { const el = scroller.current; if (!el || !pinned.current || !d?.messages.length) return; el.scrollTo({ top: el.scrollHeight, behavior: first.current ? "auto" : "smooth" }); if (d?.messages.length) first.current = false; }, [d?.messages.length, lastId, lastPending, !!scroller.current]);

  const post = async (body: unknown) => { const r = await fetch("/api/search/ask", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }); await load(); return r.ok; };
  const send = async (text: string) => { const t = text.trim(); if (!t || waiting) return; setMsg(""); setShowRead(false); pinned.current = true; await post({ message: t }); };

  const gaps = useMemo(() => new Map((d?.read.numbers.gaps ?? []).map((g) => [g.k.toLowerCase(), g])), [d]);
  /** Add keywords to the plan (as Recommendations does). Returns the new pages' ids, for Undo. */
  const addToPlan = (keywords: string[]) => {
    for (const k of keywords) { const g = gaps.get(k.toLowerCase()); if (g) act.addFromCompetitor(g.k, "", g.sv, g.kd ?? 0, g.who, g.pos, 2); }
    const ids = act.candidateIds(keywords);
    return act.planKeywords(ids);
  };
  /** Answers to the AI's questions: kept as company facts (Brain sees them too), then sent on so it can advise. */
  const answer = async (m: Msg, items: { q: string; a: string }[]) => {
    const facts = items.map((x) => `${x.q.replace(/\?$/, "")}: ${x.a}`);
    act.editContext({ productFacts: [...(s.context?.productFacts ?? []).filter((f) => !facts.some((x) => x.split(":")[0] === f.split(":")[0])), ...facts] });
    await post({ answers: { msg: m.id, items } });
  };
  const run = async (m: Msg, a: Action) => {
    if (a.kind === "add_to_plan") { const made = addToPlan(a.args.keywords ?? []); setUndo((u) => ({ ...u, [a.id]: made })); }
    if (a.kind === "move_to_top") { const p = s.pages.find((x) => x.keyword.toLowerCase() === String(a.args.keyword).toLowerCase()); if (p) for (let i = 0; i < 60; i++) act.move(p.id, -1); }
    if (a.kind === "refresh_competitors") await fetch("/api/search/competitors", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ domains: a.args.domains, markets: a.args.markets }) });
    await post({ decide: { msg: m.id, action: a.id, status: "done" } });
  };

  const read = d?.read;
  const cur = read?.numbers.markets.find((x) => x.market === mk) ?? read?.numbers.markets[0];
  const hasRead = !!read && read.numbers.markets.length > 0;
  // With no visits, no bets and no first moves, the read is all zeros and contradictions. Then it's a chat first, like
  // Ask AI CMO: what it knows, and good first questions.
  const mine = read?.numbers.markets[0]?.stand.find((x) => x.mine);
  const fresh = !!read && !(mine?.nonbrand) && !read.bets.length && !read.firstMoves.length;
  const open = fresh ? false : showRead ?? !(d?.messages.length);
  const sites = 1 + s.competitors.filter((c) => c.on).length;
  const markets = 1 + (s.context?.markets?.length ?? 0);
  // Starters: a bold title, one gray line; the full ask is sent (and shows on hover).
  const extra = s.context?.markets?.[0];
  const FIRST = [
    { title: "Which keywords should we go after first?", sub: "", ask: "We're just starting in search. Which keywords should we go after first, and why?" },
    { title: "What pages should our site have?", sub: "", ask: "What pages should our site have to win searches from our buyers?" },
    { title: "Who are we up against in Google?", sub: "", ask: "Who are we up against in Google for what we sell, and where are they weak?" },
    { title: "How do we get named in AI answers?", sub: "", ask: "How do we get named when people ask ChatGPT or Google's AI about what we sell?" },
  ];
  const starters = fresh ? FIRST : [
    { title: "Why these 3 bets?", sub: "and what we'd give up with the others", ask: "Why these 3 bets, and what would we give up by picking others?" },
    { title: "What should we write first?", sub: "the one page to start this week", ask: "What's the one page we should start this week, and why?" },
    { title: "What changed since last month?", sub: "competitors, ranks and AI answers", ask: "What changed since last month: competitors, our ranks and AI answers?" },
    extra ? { title: `Is ${extra} worth it yet?`, sub: "searches and competitors there", ask: `Is ${extra} worth working on yet? Look at searches and competitors there.` }
      : { title: "What's holding us back?", sub: "the blockers, biggest first", ask: "What's holding us back most in search, biggest first?" },
  ];

  return (
    <Shell>
      {(err || !d || !hasRead) && <PageHeader title="Ask AI" sub="Where you stand in search, and what to do next" />}
      {err ? <Empty title="Ask AI didn't load" text={err} /> : !d ? <SkelTable rows={6} cols={5} /> : !hasRead ? (
        <Empty icon="sparkles" title="Competitor research hasn't run yet" text={`Ask AI reads it: ${sites} ${sites === 1 ? "site" : "sites"} in ${markets} ${markets === 1 ? "market" : "markets"}. Run it on the Competitors page.`}
          action={<Link className="btn primary" href="/competitors">Open Competitors</Link>} />
      ) : (
        <div className="askpage">
          {/* One slim bar: name, the read in one line, runs, actions. */}
          <div className="asktop">
            <div className="asktop-l">
              <h1 title={`From your site, ${sites - 1} competitors and real search data. Rewritten after each monthly competitor refresh.`}>Ask AI</h1>
              {!fresh && <span className="dim">Updated {day(d.read.writtenAt ?? d.at)}</span>}
              {!fresh && <button className="askread-chip" aria-expanded={open} onClick={() => setShowRead(!open)} title={open ? "Hide the read" : "Show the full read"}>
                <b>{read!.bets.length} bets</b><span>{read!.numbers.blockers.length} to fix</span><span>{read!.numbers.needsYes.length} need your yes</span><span>{read!.firstMoves.length} first moves</span>
                <Icon name="chevron" size={12} />
              </button>}
              <RunChip title="Refreshing competitor data" doneText="Competitor data refreshed" p={d.progress?.competitors} />
              <RunChip title="Writing the read" doneText="Read rewritten" p={d.progress?.read} />
            </div>
            <div className="asktop-r">
              <Link className="btn ghost small" href="/activity">See what ran</Link>
              {!fresh && <button className="btn ghost small" disabled={d.status === "writing"} onClick={() => post({ rewrite: true })} title="Writes the read again from this month's numbers, on your own AI">{d.status === "writing" ? "Writing…" : "Rewrite the read"}</button>}
            </div>
          </div>
          <div className="askscroll" ref={scroller} onScroll={(e) => { const el = e.currentTarget; pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80; }}>
          {open && <div className="col askreadfull" style={{ gap: 20 }}>
            <Section title="Where you stand" action={<span className="tiny dim">Monthly visits from Google</span>}>
              {read!.numbers.markets.length > 1 && <div className="tabs">{read!.numbers.markets.map((m) => <button key={m.market} className={cur?.market === m.market ? "on" : ""} onClick={() => setMk(m.market)}>{m.market}</button>)}</div>}
              <div style={{ overflowX: "auto" }}><table className="dt">
                <thead><tr><th>Site</th><th className="num" title="Visits from searches that don't name the site">Non-brand visits</th><th className="num" title="Share of visits from people searching their own name">Brand share</th><th className="num" title="Sites linking to them">Linking sites</th><th>Wins on</th></tr></thead>
                <tbody>{cur?.stand.map((x) => (
                  <tr key={x.domain} className={!x.mine && !x.benchmark ? "dimrow" : undefined} style={x.mine ? { background: "var(--n25)" } : undefined}>
                    <td><b>{x.domain}</b>{x.mine && <span className="tiny dim"> · you</span>}</td><td className="num">{n(x.nonbrand)}</td>
                    <td className="num" title={!x.benchmark && !x.mine ? "Mostly people searching their name: not a benchmark" : undefined}>{x.brandShare}%</td>
                    <td className="num">{n(x.refDomains)}</td><td className="small">{x.mine && !x.nonbrand ? "Nothing yet" : x.winsOn.join(", ") || "–"}</td>
                  </tr>))}</tbody>
              </table></div>
            </Section>

            <Section title="The call" action={<span className="tiny dim">Where competitors are weak and you can reach · KD up to {read!.numbers.reachKd} for now</span>}>
              {d.status === "waiting_ai" || (!read!.bets.length && d.status !== "writing") ? (
                <div className="card row small" style={{ gap: 12 }}><span className="grow">{d.error ?? "The bets are written by your own Claude or ChatGPT."}</span>{d.status === "waiting_ai" ? <Link className="btn small" href="/settings?tab=ai">Connect Claude</Link> : <button className="btn small" onClick={() => post({ rewrite: true })}>Write the bets</button>}</div>
              ) : d.status === "writing" && !read!.bets.length ? <div className="card small dim">Your AI is writing the bets · a minute or two</div> : (
                <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(240px, 1fr))", gap: 12 }}>
                  {read!.bets.map((b) => (
                    <div key={b.name} className="card col" style={{ gap: 6, padding: "14px 16px" }}>
                      <Status tone="acc">{b.name}</Status><b>{b.title}</b>
                      <span className="tiny dim">{n(b.sv)} SV · KD {range(b.kdMin, b.kdMax)}{b.cpcMax ? ` · CPC up to $${Math.round(b.cpcMax)}` : ""}</span>
                      <span className="small">{b.why}</span>
                    </div>))}
                </div>)}
              {read!.notNow && <div className="small" style={{ color: "var(--ink2)" }}><b>Not now:</b> {read!.notNow}</div>}
            </Section>

            {read!.numbers.blockers.length > 0 && <Section title="Fix first">
              <div className="card col" style={{ gap: 10 }}>{read!.numbers.blockers.map((b) => (
                <div key={b.title} className="row" style={{ gap: 12, alignItems: "flex-start" }}><Status tone={b.level === "Blocker" ? "bad" : "warn"}>{b.level}</Status><div className="grow"><b className="small">{b.title}</b><div className="tiny dim">{b.detail}</div></div></div>))}
              </div>
            </Section>}

            {read!.numbers.needsYes.length > 0 && <Section title="Needs your yes">
              <div className="card col" style={{ gap: 10 }}>{read!.numbers.needsYes.map((y) => <div key={y.title}><b className="small">{y.title}</b><div className="tiny dim">{y.detail} · we won&apos;t name a competitor in published copy without your yes</div></div>)}</div>
            </Section>}

            {read!.firstMoves.length > 0 && <Section title="First moves" action={<button className="btn primary small" onClick={() => addToPlan(read!.firstMoves.map((m) => m.keyword))}>Add all {read!.firstMoves.length} to the plan</button>}>
              <div style={{ overflowX: "auto" }}><table className="dt">
                <thead><tr><th>Page</th><th>Keyword</th><th>Market</th><th className="num">SV</th><th className="num">KD</th><th>Bet</th><th></th></tr></thead>
                <tbody>{read!.firstMoves.map((m) => { const planned = s.pages.some((p) => p.keyword.toLowerCase() === m.keyword.toLowerCase() && p.state !== "stopped"); return (
                  <tr key={m.keyword}><td><b>{m.page}</b></td><td>{m.keyword}</td><td className="small dim">{m.market}</td><td className="num">{n(m.sv)}</td><td className="num">{m.kd ?? "–"}</td><td className="small dim">{m.bet}</td>
                    <td>{planned ? <span className="tiny dim">In the plan</span> : <button className="linkbtn small" onClick={() => addToPlan([m.keyword])}>Add to plan</button>}</td></tr>); })}</tbody>
              </table></div>
            </Section>}
            {d.messages.length > 0 && <button className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setShowRead(false)}>Hide the read</button>}
          </div>}

          {/* The chat: their messages in gray bubbles, answers as plain text, starters as a bold title and one gray
             line, the composer pinned to the bottom. */}
          <div className="askchat">
            {fresh && d.messages.length === 0 && (
              <div className="askai">
                <span className="askavatar" aria-hidden><Icon name="sparkles" size={14} /></span>
                <div className="asktext cmohello">
                  <p className="cmohi">Hi{s.context?.company ? `, ${s.context.company} team` : ""}. I'm your Search &amp; AI assistant.</p>
                  <p>I help you win Google searches and get named in AI answers. What I know so far:</p>
                  <ul className="cmoknow">
                    {s.context?.site && <li><span>Your site</span><b>{s.context.site}</b></li>}
                    {(s.context?.offerings?.length ?? 0) > 0 && <li><span>You sell</span><b>{s.context!.offerings.slice(0, 3).join(" · ")}</b></li>}
                    <li><span>Competitors</span>{s.competitors.some((c) => c.on) ? <b>{s.competitors.filter((c) => c.on).map((c) => c.domain).slice(0, 4).join(" · ")}</b> : <Link href="/competitors">Pick your competitors</Link>}</li>
                  </ul>
                  <p className="dim">Once your first pages are live I'll show where you stand and what to do next. Until then, ask me anything.</p>
                </div>
              </div>
            )}
            {d.messages.length === 0 ? (
              <div className="askstarters">
                {starters.map((x) => (
                  <button key={x.title} className="askstarter" title={x.ask} disabled={waiting} onClick={() => send(x.ask)}>
                    <b>{x.title}</b><span>{x.sub}</span>
                  </button>
                ))}
              </div>
            ) : d.messages.map((m) => m.role === "me" ? (
              <div key={m.id} className="askme">{m.text}</div>
            ) : (
              <div key={m.id} className="askai">
                <span className="askavatar" aria-hidden><Icon name="sparkles" size={14} /></span>
                {m.pending ? <ThinkingSteps steps={m.steps} />
                  : <AiText text={m.text} error={m.error} />}
                {!m.pending && (m.sources?.length ? <SourcesTrail sources={m.sources} /> : m.used?.length ? <div className="askused">{m.used.map((u) => <span key={u}>{u}</span>)}</div> : null)}
                {!m.pending && m.questions?.length ? (m.answered ? <div className="askdone"><Icon name="check" size={14} />Answered</div>
                  : <Questionnaire questions={m.questions} busy={waiting} onSend={(items) => answer(m, items)} />) : null}
                {m.actions?.map((a) => a.status === "done" ? (
                  <div key={a.id} className="askdone"><Icon name="check" size={14} />{a.label}
                    {undo[a.id]?.length ? <button className="linkbtn small" onClick={() => { undo[a.id]!.forEach((id) => act.removePage(id)); setUndo((u) => ({ ...u, [a.id]: [] })); }}>Undo</button> : null}
                    {a.kind === "make_card" && <Link className="small" href="/board">Open Your turn</Link>}
                  </div>
                ) : a.status === "declined" ? null : (
                  <div key={a.id} className="row" style={{ gap: 8, flexWrap: "wrap" }}>
                    <button className="btn primary small" onClick={() => run(m, a)}>{a.label}{a.kind === "refresh_competitors" && <CreditTag action="search.competitor_research" units={(a.args.domains?.length ?? sites) * (a.args.markets?.length ?? markets)} />}</button>
                    <button className="btn small" onClick={() => post({ decide: { msg: m.id, action: a.id, status: "declined" } })}>Not now</button>
                  </div>
                ))}
              </div>
            ))}
          </div>
          </div>

          <div className="askdock">
            <div className={`askbox ${waiting ? "working" : ""}`}>
              <label htmlFor="askmsg" className="sr-only">Message</label>
              <textarea id="askmsg" rows={1} placeholder="Ask about your search plan" value={msg}
                onChange={(e) => { setMsg(e.target.value); e.target.style.height = "auto"; e.target.style.height = `${Math.min(200, e.target.scrollHeight)}px`; }}
                onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); void send(msg); } }} />
              <button className="asksend" aria-label="Send" title="Send" disabled={!msg.trim() || waiting} onClick={() => send(msg)}><Icon name="arrow" size={16} /></button>
            </div>
            <div className="tiny dim" style={{ textAlign: "center" }}>Runs on your own Claude · $0 · numbers come from your data</div>
          </div>
        </div>
      )}
    </Shell>
  );
}
