"use client";
// Company › Knowledge: one sheet grouped by a marketer's questions (What we sell · Who we sell to · Proof ·
// Competitors · Where we show up · Voice · Rules · What works, History last). Each fact is one line: source in grey,
// agent dots for who reads it; hover for Edit · Pin · Why. "Needs a look" comes first: new data that disagrees with
// your fact, learned facts (Keep / Dismiss) and facts just replaced. Your edits always win. Early signals are never
// read by an agent until they pass the evidence bar.
import { Suspense, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { AgentPage } from "@/components/gtm-ui";
import { CompanyHead } from "@/components/company-head";
import { KnowledgeFiles } from "@/components/company-knowledge";
import { Empty, Skel } from "@/components/ui";
import { Icon } from "@/components/icons";
import { Markdown } from "@/components/ask-ui";
import { act, useLoaded, useStore } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import { nameOf } from "@/lib/competitors";
import {
  BRAIN_AGENTS, SHEET, agentName, brainFor, confidenceWord, freshlyReplaced, knowledgeMemories, needsLook, progressOf, sectionOf,
  seedBrain, seedKnowledge, shortSource, sourceLine, toBrainMd, usDate, usedBy, type BrainAgent, type Memory, type SheetSection,
} from "@/lib/brain";
import { me } from "@/lib/access";

const DOT: Record<BrainAgent, string> = { search: "var(--ag-search)", social: "var(--ag-social)", newsletter: "var(--ag-newsletter)", outbound: "var(--ag-outbound)", creatives: "var(--ag-creatives)", watch: "var(--n400)" };
/** Old ?tab= links (Settings, Search settings) land on the matching section. */
const OLD_TAB: Record<string, string> = { company: "sell", voice: "voice", audiences: "who", learned: "works", rules: "rules", history: "history" };
const isYours = (m: Memory) => m.pinned || m.user_edited;
const VOICE_AGENTS: BrainAgent[] = ["search", "social", "newsletter", "outbound", "creatives"];
/** What a fact typed into a section becomes. Your own facts are yours from the start: new data never changes them. */
function newFact(sec: SheetSection, text: string): Memory {
  const base = { id: `you-${Date.now().toString(36)}`, text, status: "active" as const, confidence: 1, valid_from: new Date().toISOString().slice(0, 10), pinned: false, user_edited: true, origin: "you" as const, evidence: [{ source: "You", count: 1, detail: "typed by you" }], section: sec };
  if (sec === "who") return { ...base, type: "profile", block: "audiences", scope: "all" };
  if (sec === "voice") return { ...base, type: "profile", block: "voice", scope: VOICE_AGENTS };
  if (sec === "rules") return { ...base, type: "preference", scope: "all" };
  if (sec === "competitors") return { ...base, type: "fact", block: "company", scope: ["watch", "search", "outbound", "social"] };
  if (sec === "showup") return { ...base, type: "fact", block: "company", scope: ["search"] };
  return { ...base, type: "fact", block: "company", scope: "all" };
}

export default function BrainPage() { return <AgentPage><Suspense><Brain /></Suspense></AgentPage>; }

function Brain() {
  const s = useStore(); const loaded = useLoaded(); const g = useGtm();
  const sp = useSearchParams(); const oldTab = sp.get("tab");
  /** "Fix this" under a draft: /company/brain?fix=<id> opens that fact with edit open. */
  const fix = sp.get("fix");
  const [agent, setAgent] = useState<BrainAgent | "all">("all");
  const [q, setQ] = useState("");
  const [preview, setPreview] = useState<BrainAgent | null>(null);
  const [on, setOn] = useState<string>("");
  useEffect(() => { if (loaded && !s.brain && s.context) act.brainSeed(seedBrain(s.context, g.creatives.brand?.tone, s.competitors.filter((c) => c.on).map((c) => nameOf(c.domain)))); }, [loaded, s.brain, s.context, g.creatives.brand?.tone, s.competitors]);
  // Files added below feed What we sell and Proof (seeded for the demo if they haven't been added yet).
  useEffect(() => {
    if (!loaded || !s.brain) return;
    if (!s.knowledge && s.context) act.knowSeed(seedKnowledge((me(s).email?.split("@")[0] ?? "you").replace(/^\w/, (x) => x.toUpperCase())));
    act.knowSync(knowledgeMemories);
  }, [loaded, s.brain, s.knowledge, s.context]); // eslint-disable-line react-hooks/exhaustive-deps
  const [, tick] = useState(0);  // hides the Undo bar after 15 seconds
  useEffect(() => { if (!s.brain?.removed) return; const t = setTimeout(() => tick((x) => x + 1), 15000); return () => clearTimeout(t); }, [s.brain?.removed]);

  const mems = useMemo(() => s.brain?.mems ?? [], [s.brain?.mems]);
  const match = (m: Memory) => (agent === "all" || usedBy(m).includes(agent)) && (!q.trim() || m.text.toLowerCase().includes(q.trim().toLowerCase()));
  // Suggestions the agents learned wait under Needs a look only: they're not in the sheet until you keep them.
  const live = mems.filter((m) => m.status !== "outdated" && !m.pending);
  const look = needsLook(mems).filter(match);
  const rules = (agent === "all" || agent === "search") ? s.rules.filter((r) => !q.trim() || r.toLowerCase().includes(q.trim().toLowerCase())) : [];
  const sections = SHEET.map((x) => ({ ...x, rows: live.filter((m) => sectionOf(m) === x.key && match(m)) }));
  const history = mems.filter((m) => m.status === "outdated" && match(m)).sort((a, b) => (b.valid_to ?? "").localeCompare(a.valid_to ?? ""));
  const early = live.filter((m) => m.status === "early").length;
  const last = mems.reduce((t, m) => [m.valid_from, m.valid_to ?? ""].reduce((a, b) => (b > a ? b : a), t), "");
  const removed = s.brain?.removed && Date.now() - s.brain.removed.at < 15000 ? s.brain.removed : null;
  const filtering = agent !== "all" || !!q.trim();

  // The index follows the reader; old ?tab= links scroll to their section once.
  const sheet = useRef<HTMLDivElement>(null);
  const ready = !!s.brain;
  useEffect(() => {
    const root = sheet.current; if (!root) return;
    const io = new IntersectionObserver((es) => { const v = es.filter((e) => e.isIntersecting).sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)[0]; if (v) setOn(v.target.id.replace(/^k-/, "")); }, { rootMargin: "-10% 0px -70% 0px" });
    root.querySelectorAll("section[id^='k-']").forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, [ready, look.length, history.length]);
  useEffect(() => { if (ready && oldTab && OLD_TAB[oldTab]) document.getElementById(`k-${OLD_TAB[oldTab]}`)?.scrollIntoView({ block: "start" }); }, [ready, oldTab]);
  useEffect(() => { if (ready && fix) { setAgent("all"); setQ(""); } }, [ready, fix]);
  const go = (k: string) => { setOn(k); document.getElementById(`k-${k}`)?.scrollIntoView({ behavior: "smooth", block: "start" }); };

  if (!loaded || (!s.brain && s.context)) return <div className="brain"><CompanyHead at="knowledge" sub="Loading what your agents know…" /><div className="col" style={{ gap: 12 }}><Skel h={36} w={420} r={8} /><Skel h={96} r={12} /><Skel h={96} r={12} /><Skel h={96} r={12} /></div></div>;
  if (!s.context) return <div className="brain"><CompanyHead at="knowledge" /><Empty icon="sparkles" title="Nothing learned yet" text="Set up your workspace and the agents start learning from your site." /></div>;

  // What an agent reads: a long document, read on the page (not in a side panel).
  if (preview) return <div className="brain"><button className="phback linkbtn" onClick={() => setPreview(null)}><Icon name="back" size={14} />What your agents know</button><Preview agent={preview} setAgent={setPreview} onClose={() => setPreview(null)} /></div>;

  return (
    <div className="brain">
      <CompanyHead at="knowledge" sub={`What every agent knows about ${s.context.company ?? "your company"}`} />

      <div className="kstool">
        <span className="ksstats" title="Only your own data: no benchmarks across other companies. Early signals aren't used until they pass the evidence bar."><b>{live.length + s.rules.length}</b> facts<span className="sep">·</span><b>{early}</b> early signal{early === 1 ? "" : "s"}{last && <><span className="sep">·</span>updated {usDate(last)}</>}</span>
        <span className="grow" />
        <select className="input kssel" value={agent} onChange={(e) => setAgent(e.target.value as BrainAgent | "all")} aria-label="Read by">
          <option value="all">Read by: All agents</option>{BRAIN_AGENTS.map((a) => <option key={a} value={a}>Read by: {agentName(a)}</option>)}
        </select>
        <label className="ksfind"><Icon name="search" size={13} /><input aria-label="Find a fact" placeholder="Find a fact" value={q} onChange={(e) => setQ(e.target.value)} /></label>
        <button className="btn small" title="The context an agent gets: profile plus its most relevant facts, about 4,000 tokens" onClick={() => setPreview(agent === "all" ? "social" : agent)}><Icon name="eye" size={14} />Preview what {agent === "all" ? "an agent" : agentName(agent)} reads</button>
      </div>

      {removed && <div className="brundo"><span className="small">Deleted “{removed.m.text.slice(0, 60)}{removed.m.text.length > 60 ? "…" : ""}”</span><button className="btn small" onClick={() => act.brainUndoDelete()}>Undo</button></div>}

      <div className="kslayout">
        <nav className="ksidx" aria-label="Sections">
          {look.length > 0 && <button className={`look ${on === "look" ? "on" : ""}`} onClick={() => go("look")}><span className="ksdot" />Needs a look<span className="c">{look.length}</span></button>}
          {sections.map((x) => <button key={x.key} className={on === x.key ? "on" : ""} onClick={() => go(x.key)}>{x.title}<span className="c">{x.rows.length + (x.key === "rules" ? rules.length : 0)}</span></button>)}
          {history.length > 0 && <button className={on === "history" ? "on" : ""} onClick={() => go("history")}>History<span className="c">{history.length}</span></button>}
          <div className="h">Read by</div>
          <div className="lg">{BRAIN_AGENTS.map((a) => <span key={a}><i style={{ background: DOT[a] }} />{agentName(a)}</span>)}</div>
          <div className="h">Marks</div>
          <div className="lg marks"><span><i className="yours" />Yours: pinned or edited</span><span><i className="early" />Early: not used yet</span><span><i className="proven" />Proven on your results</span></div>
        </nav>

        <div className="kssheet" ref={sheet}>
          {look.length > 0 && <section id="k-look" className="kssec kslook">
            <div className="ksh"><span className="ksdot" /><h2>Needs a look</h2><span className="n">{look.length}</span><span className="grow" /><span className="q" title="New facts the agents learn aren't used until you keep them">Your call wins</span></div>
            <div className="ksrows">{look.map((m) => <LookRow key={m.id} m={m} mems={mems} fix={fix === m.id} />)}</div>
          </section>}

          {sections.map((x) => (filtering && !x.rows.length && !(x.key === "rules" && rules.length)) ? null : (
            <section key={x.key} id={`k-${x.key}`} className="kssec">
              <div className="ksh">
                <span className="ksth"><img src={`/cards/${x.pic}.jpg`} alt="" /></span>
                <h2>{x.title}</h2><span className="n">{x.rows.length + (x.key === "rules" ? rules.length : 0)}</span><span className="grow" />
                {x.key === "who" ? <Link className="q" href="/company/icp">Full profile in ICP</Link>
                  : x.key === "voice" ? <Link className="q" href="/company/brand">Colors and fonts are in Brand</Link>
                  : <span className="q">{x.note}</span>}
                {x.key === "proof" && <button className="btn ghost small" onClick={() => document.getElementById("knowledge")?.scrollIntoView({ behavior: "smooth" })}>Add files</button>}
                {x.key === "sell" && <Link className="btn ghost small" href="/company/brand" title="Re-read your site from Brand; only pages that changed update these facts">Re-read website</Link>}
              </div>
              <div className="ksrows">
                {x.rows.map((m) => <Row key={m.id} m={m} sec={x.key} mems={mems} fix={fix === m.id} />)}
                {x.key === "rules" && rules.map((r) => <SearchRule key={r} r={r} />)}
                {!x.rows.length && !(x.key === "rules" && rules.length) && <div className="ksnone">{x.key === "works" ? "Shows up once your results have enough data to trust." : "Nothing here yet."}</div>}
              </div>
              {x.add && <AddFact sec={x.key} label={x.add} />}
            </section>))}

          {history.length > 0 && <section id="k-history" className="kssec kshist">
            {history.map((m, i) => {
              const by = mems.find((x) => x.supersedes === m.id && x.status !== "outdated");
              return (
                <div key={m.id} className="kshrow">
                  {i === 0 ? <><Icon name="history" size={14} /><span className="t">History</span></> : <span className="kshpad" />}
                  <span className="d">{m.valid_to ? usDate(m.valid_to) : ""}</span>
                  <span className="grow ksclip"><s>{m.text}</s>{by && <span className="dim"> → {by.text}</span>}</span>
                  <button className="btn small" title="Put the old fact back" onClick={() => act.brainUndoReplace(m.id)}>Undo</button>
                </div>);
            })}
          </section>}

          {filtering && !look.length && sections.every((x) => !x.rows.length) && !rules.length && <Empty icon="search" title="Nothing matches" text="Try All agents or clear the search." />}

          <div id="knowledge" className="brprod"><KnowledgeFiles /></div>
        </div>
      </div>

    </div>
  );
}

/** "Head of Operations: owns renewals…" → bold head, then the rest. */
function Text({ m, sec }: { m: Memory; sec?: SheetSection | "history" }) {
  const x = sec !== "competitors" ? /^([^:.]{3,40}):\s+(.+)$/.exec(m.text) : null;
  return x ? <><b>{x[1]}</b> <em>—</em> {x[2]}</> : <>{sec === "competitors" ? m.text.replace(/^Competitors:\s*/, "") : m.text}</>;
}

function Dots({ m }: { m: Memory }) {
  const u = usedBy(m);
  if (u.length === BRAIN_AGENTS.length) return <span className="ksad" title={`Read by every agent`}><span>Every agent</span></span>;
  return <span className="ksad" title={`Read by ${u.map(agentName).join(", ")}`}>{u.map((a) => <i key={a} style={{ background: DOT[a] }} />)}</span>;
}

/** Opens the row's edit once and brings it into view, for "Fix this". */
function useFix(fix: boolean, id: string, open: () => void) {
  const done = useRef(false);
  useEffect(() => {
    if (!fix || done.current) return; done.current = true; open();
    const t = setTimeout(() => document.getElementById(`f-${id}`)?.scrollIntoView({ block: "center" }), 60); return () => clearTimeout(t);
  }, [fix, id]); // eslint-disable-line react-hooks/exhaustive-deps
}

function Row({ m, sec, mems, fix = false }: { m: Memory; sec: SheetSection; mems: Memory[]; fix?: boolean }) {
  const [edit, setEdit] = useState<string | null>(null); const [why, setWhy] = useState(false);
  useFix(fix, m.id, () => setEdit(m.text));
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { if (!why) return; const f = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setWhy(false); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, [why]);
  const p = m.status === "early" ? progressOf(m) : null;
  const proven = m.type === "insight" && m.stats?.passed;
  const mark = isYours(m) ? "yours" : m.status === "early" ? "early" : proven ? "proven" : "";
  if (edit !== null) return (
    <div id={`f-${m.id}`} className="ksr edit">
      <span className="bu yours" />
      <div>
        <textarea aria-label="Fact" className="input" rows={2} autoFocus value={edit} onChange={(e) => setEdit(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setEdit(null); if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { act.brainEdit(m.id, edit); setEdit(null); } }} />
        <div className="kseb"><button className="btn small primary" disabled={!edit.trim()} onClick={() => { act.brainEdit(m.id, edit); setEdit(null); }}>Save</button><button className="btn ghost small" onClick={() => setEdit(null)}>Cancel</button><span className="grow" />Your edit wins: new data only adds a note</div>
      </div>
    </div>);
  return (
    <div ref={box} id={`f-${m.id}`} className={`ksr ${m.status === "early" ? "early" : ""} ${why ? "hov" : ""}`}>
      <span className={`bu ${mark}`} />
      <span className="t">
        <Text m={m} sec={sec} />
        {m.pinned && <span className="kspin" title="Pinned: always read, never changed on its own"><Icon name="pin" size={12} /></span>}
        {m.status === "early" && <span className="ksetag" title={m.stats ? `Not used yet: needs ${m.stats.need}` : "Not used yet"}>Early</span>}
        {proven && m.stats && <span className="kscmp" title={`${m.stats.metric}: ${m.stats.a.label} vs ${m.stats.b.label}`}><b>{m.stats.a.value}</b> vs <b>{m.stats.b.value}</b></span>}
        {m.review && <span className="ksntag" title="Learned by the agents; waiting for your OK under Needs a look">New</span>}
        {m.conflict && <button className="ksctag" title={m.conflict} onClick={() => document.getElementById("k-look")?.scrollIntoView({ behavior: "smooth" })}>Needs a look</button>}
      </span>
      <span className="s" title={sourceLine(m)}>{p !== null && <span className="ksprog"><i style={{ width: `${Math.round(p * 100)}%` }} /></span>}{p !== null ? m.stats!.have : shortSource(m)}</span>
      <Dots m={m} />
      <span className="acts">
        <button className="ib" title="Edit" aria-label="Edit" onClick={() => setEdit(m.text)}><Icon name="pen" size={12} /></button>
        <button className={`ib ${m.pinned ? "on" : ""}`} title={m.pinned ? "Unpin" : "Pin: always read, never changed on its own"} aria-label={m.pinned ? "Unpin" : "Pin"} onClick={() => act.brainPin(m.id)}><Icon name="pin" size={12} /></button>
        <button className={`ib ${why ? "on" : ""}`} title="Why" aria-label="Why" onClick={() => setWhy(!why)}><Icon name="info" size={12} /></button>
      </span>
      {why && <Why m={m} mems={mems} onClose={() => setWhy(false)} />}
    </div>
  );
}

/** Why: where it came from, how sure, who reads it, what it's linked to. */
function Why({ m, mems, onClose }: { m: Memory; mems: Memory[]; onClose: () => void }) {
  const who = m.origin === "you" ? "added by you" : m.origin === "website" ? "read from your website" : m.origin === "setup" ? "from setup" : "learned by the agents";
  const sure = m.stats ? (m.stats.passed ? "Passed the evidence bar" : `Not used yet · needs ${m.stats.need}`) : m.origin === "you" ? "Yours · used as written" : `${confidenceWord(m.confidence)} · ${m.evidence.map((e) => `${e.count} ${e.detail}`).join(", ")}`;
  const old = m.supersedes ? mems.find((x) => x.id === m.supersedes) : undefined;
  const names = (m.text.match(/\b[A-Z][a-zA-Z]{3,}\b/g) ?? []).filter((w) => !/^(Never|Your|Pages|Posts|First|Customers|Head|Legal|Plain|Short|Operations|Checklist|Shorter|Skip|Post|Contract|What|Every)$/.test(w));
  const linked = names.length ? mems.filter((x) => x.id !== m.id && x.status !== "outdated" && names.some((w) => x.text.includes(w))).slice(0, 3) : [];
  return (
    <div className="kspop" role="dialog" aria-label="Why">
      <div className="kv">
        <span>From</span><span>{sourceLine(m) || "You"} · {who}, {usDate(m.valid_from)}</span>
        <span>How sure</span><span>{sure}</span>
        {m.stats && <><span>Numbers</span><span>{m.stats.a.label} {m.stats.a.value} vs {m.stats.b.label.toLowerCase()} {m.stats.b.value} · {m.stats.window}</span></>}
        <span>Read by</span><span className="ag">{m.status === "early" || m.pending ? <span className="dim">Nobody yet</span> : usedBy(m).map((a) => <b key={a}><i style={{ background: DOT[a] }} />{agentName(a)}</b>)}</span>
        {(old || linked.length > 0) && <><span>Linked</span><span className="ln">
          {old && <span className="dim">Replaced: <s>{old.text}</s></span>}
          {linked.map((x) => <button key={x.id} className="linkbtn" onClick={() => { onClose(); document.getElementById(`f-${x.id}`)?.scrollIntoView({ behavior: "smooth", block: "center" }); }}>{x.text.length > 56 ? `${x.text.slice(0, 56)}…` : x.text}</button>)}
        </span></>}
      </div>
      <div className="ft"><button className="linkbtn small" onClick={() => { onClose(); act.brainDelete(m.id); }}>Delete fact</button></div>
    </div>
  );
}

/** Needs a look: one line each, with the two choices. */
function LookRow({ m, mems, fix = false }: { m: Memory; mems: Memory[]; fix?: boolean }) {
  const [edit, setEdit] = useState<string | null>(null);
  useFix(fix, m.id, () => setEdit(m.text));
  let body: ReactNode, src: string, acts: ReactNode;
  if (m.status === "outdated") {
    const by = mems.find((x) => x.supersedes === m.id && x.status !== "outdated");
    body = <>{by?.text ?? m.text} <em>(was: <s>{m.text}</s>)</em></>;
    src = `Replaced ${m.valid_to ? usDate(m.valid_to) : ""} · ${shortSource(by ?? m)}`;
    acts = <><button className="btn small" onClick={() => act.brainSeen(m.id)}>Keep new</button><button className="btn small" onClick={() => { act.brainUndoReplace(m.id); act.brainSeen(m.id); }}>Put old back</button></>;
  } else if (m.conflict) {
    const site = m.conflict.replace(/^Your site now says:\s*/, "");
    body = <><Text m={m} /><span className="kscf">{m.conflict}</span></>;
    src = "Yours · new data disagrees";
    acts = <><button className="btn small" onClick={() => act.brainKeepConflict(m.id)}>Keep mine</button><button className="btn small" onClick={() => { if (site !== m.conflict) { act.brainEdit(m.id, site); act.brainKeepConflict(m.id); } else setEdit(m.text); }}>{site !== m.conflict ? "Use the site's" : "Change mine"}</button></>;
  } else if (m.pending) {
    // A suggestion: no agent reads it until you keep it.
    body = <Text m={m} />;
    src = `Suggested · ${shortSource(m)}`;
    acts = <><button className="btn small" title="Keep it: agents start using it" onClick={() => act.brainOk(m.id)}>Keep</button><button className="btn small" title="Change the words, then keep it" onClick={() => setEdit(m.text)}>Edit</button><button className="btn small" title="Remove it (you can undo)" onClick={() => act.brainDelete(m.id)}>Dismiss</button></>;
  } else {
    body = <Text m={m} />;
    src = `Learned · ${shortSource(m)}`;
    acts = <><button className="btn small" title="Keep it in the sheet" onClick={() => act.brainOk(m.id)}>Keep</button><button className="btn small" title="Remove it (you can undo); agents stop reading it" onClick={() => act.brainDelete(m.id)}>Dismiss</button></>;
  }
  if (edit !== null) return (
    <div id={`f-${m.id}`} className="ksr edit"><span className="bu yours" /><div>
      <textarea aria-label="Fact" className="input" rows={2} autoFocus value={edit} onChange={(e) => setEdit(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setEdit(null); }} />
      {m.pending || m.review
        ? <div className="kseb"><button className="btn small primary" disabled={!edit.trim()} onClick={() => { act.brainKeepEdited(m.id, edit); setEdit(null); }}>Keep</button><button className="btn ghost small" onClick={() => setEdit(null)}>Cancel</button><span className="grow" />Agents use it once you keep it</div>
        : <div className="kseb"><button className="btn small primary" disabled={!edit.trim()} onClick={() => { act.brainEdit(m.id, edit); act.brainKeepConflict(m.id); setEdit(null); }}>Save</button><button className="btn ghost small" onClick={() => setEdit(null)}>Cancel</button><span className="grow" />Your edit wins: new data only adds a note</div>}
    </div></div>);
  return (
    <div id={`f-${m.id}`} className={`ksr look ${freshlyReplaced(m) ? "rep" : ""}`}>
      <span className="bu early" />
      <span className="t">{body}</span>
      <span className="s" title={m.pending ? "No agent uses it until you keep it" : m.review ? "Learned before suggestions waited for you, so agents already use it" : sourceLine(m)}>{src}</span>
      <span className="lacts">{acts}</span>
    </div>
  );
}

/** Rules you set in Search & AI ("not a fit", "apply to every page"). */
function SearchRule({ r }: { r: string }) {
  return (
    <div className="ksr">
      <span className="bu yours" />
      <span className="t">{r}</span>
      <span className="s" title="Added when you marked something “not a fit” or chose “apply to every page” on a comment">You · Search &amp; AI</span>
      <span className="ksad" title="Read by Search & AI"><i style={{ background: DOT.search }} /></span>
      <span className="acts"><button className="ib" title="Remove this rule" aria-label="Remove this rule" onClick={() => act.removeRule(r)}><Icon name="x" size={12} /></button></span>
    </div>
  );
}

function AddFact({ sec, label }: { sec: SheetSection; label: string }) {
  const [t, setT] = useState<string | null>(null);
  const save = () => { if (t?.trim()) act.brainAdd(newFact(sec, t)); setT(null); };
  if (t === null) return <button className="ksadd" onClick={() => setT("")}><Icon name="plus" size={12} />{label}</button>;
  return (
    <div className="ksr edit ksaddrow"><span className="bu yours" /><div>
      <textarea aria-label={label} className="input" rows={2} autoFocus placeholder="One line, in your words" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setT(null); if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) save(); }} />
      <div className="kseb"><button className="btn small primary" disabled={!t.trim()} onClick={save}>Save</button><button className="btn ghost small" onClick={() => setT(null)}>Cancel</button><span className="grow" />Yours: new data never changes it</div>
    </div></div>);
}

function Preview({ agent, setAgent, onClose }: { agent: BrainAgent; setAgent: (a: BrainAgent) => void; onClose: () => void }) {
  const s = useStore(); const b = s.brain!; const r = brainFor(agent, b);
  const waiting = b.mems.filter((m) => m.pending && usedBy(m).includes(agent)).length;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="spread"><h3 style={{ margin: 0 }}>What {agentName(agent)} reads</h3><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <select className="input" value={agent} onChange={(e) => setAgent(e.target.value as BrainAgent)} aria-label="Agent">{BRAIN_AGENTS.map((a) => <option key={a} value={a}>{agentName(a)}</option>)}</select>
      <div className="tiny dim" title={`Profile blocks and the most relevant active facts, within about 4,000 tokens (this one: about ${r.tokens.toLocaleString("en-US")}). Early signals and replaced facts are left out.`}>{r.profile.length} profile · {r.memories.length} facts · {r.procedures.length} how-to{r.procedures.length === 1 ? "" : "s"}{waiting > 0 && <> · {waiting} suggestion{waiting === 1 ? "" : "s"} left out until you keep {waiting === 1 ? "it" : "them"}</>}</div>
      <Markdown className="brmd brmd-read" text={toBrainMd(agent, b, s.context?.company).split("\n").filter((l) => !l.startsWith("After the draft")).join("\n").replace(/ ?\[[a-z0-9-]+\]/gi, "")} />
    </div>
  );
}
