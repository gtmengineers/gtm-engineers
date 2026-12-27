"use client";
// Ask CMO: every agent together, as a chat. The CMO opens with what it knows (company, what they sell, which agents
// are on) and a few questions to tap. The monthly review shows only once an agent has put something out
// (reviewReady in pipeline/ask/cmo.ts), as a card at the top of the conversation: 3 moves, one bet, per-agent lines
// behind "By agent".
import Link from "next/link";
import { useEffect, useState } from "react";
import { AskPane, type PaneData } from "@/components/ask-pane";
import { act, useStore } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import type { CmoNumbers, CmoRead } from "@/pipeline/ask/cmo";
import { cents } from "@/lib/money";
import { useAI } from "@/lib/ai-connections";

/** Your AI as it is now (Claude or ChatGPT), not a flag saved earlier; null while it loads, so nothing flashes. */
function useAiOn(): boolean | null { const ai = useAI(); return ai.view ? ai.view.writer !== null : null; }

type Read = { numbers: CmoNumbers; ai: CmoRead | null; writtenAt: string | null };
const NAME: Record<string, string> = { search: "Search & AI", social: "LinkedIn", outbound: "Outbound", newsletter: "Newsletter" };
const HREF: Record<string, string> = { search: "/search", social: "/social", outbound: "/outbound", newsletter: "/newsletter" };
const day = (iso: string | null | undefined) => (iso ? new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");
const Dot = ({ a }: { a: string }) => <i className="cmodot" aria-hidden style={{ background: `var(--ag-${a}, var(--n400))` }} />;

const FIRST = [
  { title: "What should we do first?", sub: "", ask: "We're just getting started. What should we do first, and why?" },
  { title: "Which agent should we set up next?", sub: "", ask: "Which agent should we set up next, and what would it add for us?" },
  { title: "Who should we go after?", sub: "", ask: "Who are our best buyers, and how should we reach them?" },
  { title: "What can you help with?", sub: "", ask: "What can you help me with as our CMO?" },
];
// Search's questions: Search › Overview's "Ask AI CMO" opens here with ?agent=search.
const SEARCH = [
  { title: "Which keywords should we write first?", sub: "", ask: "For Search & AI: which keywords should we write first, and why?" },
  { title: "Why aren't we named in AI answers?", sub: "", ask: "For Search & AI: why aren't we named in AI answers, and what would change that?" },
  { title: "Which pages are slipping?", sub: "", ask: "For Search & AI: which of our pages are slipping in Google, and what should we fix first?" },
];
const SOCIAL = [
  { title: "What should we post about next?", sub: "", ask: "For LinkedIn: what should we post about next, and why?" },
  { title: "Which posts worked best?", sub: "", ask: "For LinkedIn: which of our posts worked best lately, and what do they have in common?" },
  { title: "Who should we engage with?", sub: "", ask: "For LinkedIn: whose posts should we comment on this week?" },
];
const MONTH = [
  { title: "Where should effort go this month?", sub: "", ask: "Where should we put our effort this month, and what should we stop?" },
  { title: "What should I tell the founder?", sub: "", ask: "Summarize this month for the founder in five lines: what moved, what didn't, what's next." },
  { title: "Is our spend going to the right place?", sub: "", ask: "Is our spend going to the right agents for the results we're getting?" },
  { title: "Which agent should we set up next?", sub: "", ask: "Which agent should we set up next, and what would it add?" },
];

/** Hello, with only what we know for sure. */
function Greeting({ nu, ctx }: { nu: CmoNumbers; ctx: { company?: string; offerings?: string[]; buyers?: string } | null }) {
  const name = nu.company?.name || ctx?.company || "";
  const sells = nu.company?.sells?.length ? nu.company.sells : ctx?.offerings ?? [];
  const buyers = nu.company?.buyers || ctx?.buyers || "";
  // The same "set up" rule as Home's agent tiles, so the CMO never says "not set up" for a running agent.
  // The demo keeps setup in this browser, so the screen's own state wins.
  const g = useGtm(); const st = useStore(); const aiOn = useAiOn();
  const local: Record<string, boolean> = { search: !!st.context?.site, social: g.social.setup === "done", newsletter: g.newsletter.setup === "done" };
  const on = nu.agents.filter((a) => a.unlocked).map((a) => ({ ...a, setUp: a.setUp || !!local[a.agent] }));
  const ready = on.filter((a) => a.setUp);
  return (
    <div className="asktext cmohello">
      <p className="cmohi">Hi{name ? `, ${name} team` : ""}. I'm your AI CMO.</p>
      <p>I look across every agent and tell you where to put effort. What I know so far:</p>
      <ul className="cmoknow">
        {sells.length > 0 && <li><span>You sell</span><b>{sells.slice(0, 3).join(" · ")}</b></li>}
        {buyers && <li><span>Buyers</span><b>{buyers}</b></li>}
        <li><span>Agents</span><span className="cmoagents">{on.map((a) => (
          <Link key={a.agent} href={HREF[a.agent] ?? "/home"} className={`cmoagent ${a.setUp ? "on" : ""}`} title={a.setUp ? "Set up" : "Not set up yet"}><Dot a={a.agent} />{NAME[a.agent] ?? a.agent}{!a.setUp && <em>not set up</em>}</Link>
        ))}</span></li>
        {!name && !sells.length && <li><span>Company</span><Link href="/settings">Add your company</Link></li>}
      </ul>
      {aiOn === false && <p className="cmoconnect"><span>I answer on your own Claude or ChatGPT. Connect it first.</span> <Link className="btn small primary" href="/settings/your-ai">Connect your AI</Link></p>}
      <p className="dim">{ready.length ? "I'll write a monthly review once something has gone out. Until then, ask me anything." : "Set up an agent and I'll start tracking it. Ask me anything meanwhile."}</p>
    </div>
  );
}

/** The review as a card the CMO posts. */
function Review({ d, rewrite }: { d: PaneData<Read>; rewrite: () => void }) {
  const [more, setMore] = useState(false);
  const nu = d.read.numbers; const ai = d.read.ai!;
  const lines = ai.byAgent.filter((x) => x.working || x.notWorking || x.next);
  return (
    <>
      <div className="asktext"><p>Here's this month, across every agent.</p></div>
      <div className="cmocard">
        <div className="cmocard-h"><b>This month's review</b><span className="dim">{day(d.read.writtenAt)}</span></div>
        <div className="cmosec">
          <span className="cmolabel">Where to put effort</span>
          <ol className="cmomoves">{ai.effort.map((e) => <li key={e.title}><b>{e.title}</b>{e.why && <span>{e.why}</span>}</li>)}</ol>
        </div>
        {ai.bet.name && <div className="cmosec">
          <span className="cmolabel">One bet, every channel</span>
          <b className="cmobet">{ai.bet.name}</b>
          {ai.bet.lanes.length > 0 && <div className="cmolanes">{ai.bet.lanes.map((l) => <div key={l.agent}><span className="cmolane"><Dot a={l.agent} />{NAME[l.agent] ?? l.agent}</span><span>{l.move}</span></div>)}</div>}
        </div>}
        {ai.notNow && <div className="cmosec small"><span className="cmolabel">Not now</span><span>{ai.notNow}</span></div>}
        {more && lines.length > 0 && <div className="cmosec">
          <span className="cmolabel">By agent</span>
          <div className="cmobyagent">{lines.map((x) => (
            <div key={x.agent}>
              <span className="cmolane"><Dot a={x.agent} /><Link href={HREF[x.agent] ?? "/home"}>{NAME[x.agent] ?? x.agent}</Link></span>
              <span className="cmoparts">{x.working && <span><span className="cmook">Working</span> {x.working}</span>}{x.notWorking && <span><span className="cmobad">Not yet</span> {x.notWorking}</span>}{x.next && <span><span className="cmonext">Next</span> {x.next}</span>}</span>
            </div>))}</div>
        </div>}
        <div className="cmocard-f">
          {lines.length > 0 && <button className="linkbtn small" aria-expanded={more} onClick={() => setMore(!more)}>{more ? "Hide by agent" : "Show by agent"}</button>}
          <span className="tiny dim cmocredits">{cents(nu.credits.used)} spent this month</span>
          <button className="btn ghost small" disabled={d.status === "writing"} onClick={rewrite}>{d.status === "writing" ? "Writing…" : "Rewrite the review"}</button>
        </div>
      </div>
      {nu.yes.length > 0 && <div className="asktext small"><p><b>Needs your yes:</b> {nu.yes.slice(0, 3).join(" · ")}{nu.yes.length > 3 ? ` · ${nu.yes.length - 3} more` : ""} <Link href="/board">Open Your turn</Link></p></div>}
    </>
  );
}

export default function AskCMO() {
  const s = useStore(); const aiOn = useAiOn();
  // Read after mount (no Suspense around the Shell: a suspended Shell renders the store's first snapshot and bounces to /start).
  const [forAgent, setForAgent] = useState("");
  useEffect(() => { setForAgent(new URLSearchParams(location.search).get("agent") ?? ""); }, []);
  const ready = (d: PaneData<Read>) => d.read.numbers.ready === true;
  return (
    <AskPane<Read>
      endpoint="/api/ask/cmo" title="Ask AI CMO" aiName="AI CMO" readWord="review" chatAlways placeholder="Ask your AI CMO anything"
      starters={(d) => (forAgent === "search" ? SEARCH : forAgent === "social" ? SOCIAL : ready(d) && d.read.ai ? MONTH : FIRST)}
      runs={[{ kind: "read:cmo", title: "Writing the review", doneText: "Review written" }]}
      // A review saved without `ready`: offer to write it again (no AI call when there's nothing to review yet).
      rewriteLabel={(d) => (d.read.numbers.ready === undefined ? "Write the review" : null)}
      empty={{ title: "Nothing to review yet", text: "Set up an agent first.", action: <Link className="btn primary" href="/home">Open Home</Link> }}
      intro={(d, rewrite) => {
        if (!ready(d)) return <Greeting nu={d.read.numbers} ctx={s.context} />;
        if (d.read.ai) return <Review d={d} rewrite={rewrite} />;
        return (
          <div className="asktext col" style={{ gap: 10, alignItems: "flex-start" }}>
            <p>Your agents have started putting work out. I can write this month's review now.</p>
            {d.status === "writing" ? <span className="dim">Writing the review on your AI · a minute or two</span>
              // Saved while no AI was connected: once one is, offer to write it instead of asking to connect again.
              : d.status === "waiting_ai" && aiOn === false ? <Link className="btn small" href="/settings/your-ai">Connect your AI</Link>
              : <button className="btn primary small" onClick={rewrite}>Write the review</button>}
            {d.status === "failed" && d.error && <span className="small" style={{ color: "var(--er)" }}>{d.error}</span>}
          </div>
        );
      }}
      saveFacts={(facts) => act.editContext({ productFacts: [...(s.context?.productFacts ?? []).filter((f) => !facts.some((x) => x.split(":")[0] === f.split(":")[0])), ...facts] })}
    />
  );
}
