"use client";
// AI visibility: Overview (Visibility Score, Mention Rate, Average Position, trend vs the top brand) · Sources (who AI
// cites, and the mention gap) · Competitors · Questions (grouped by topic, with each assistant's exact answer) ·
// All questions (the questions × assistants grid). Every Monday, each question 3 times per assistant.
import { ToolLogo } from "./tool-logo";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useMemo, useState } from "react";
import { Shell } from "@/components/shell";
import { Icon } from "@/components/icons";
import { Empty, List, PageHeader, Row, Section, Stat, Stats, Status } from "@/components/ui";
import { Bar, Favicon, useSort } from "@/components/datatable";
import { aiVisibility, type Answer, type Vis } from "@/lib/aivis";
import { ENGINES } from "@/lib/search-kit";
import { PromptPanel } from "@/components/panels";
import { useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";

export type Tab = "overview" | "sources" | "competitors" | "questions" | "fanout" | "volatility";
const TABS: Tab[] = ["overview", "sources", "competitors", "questions", "fanout", "volatility"];
/** The address for a tab: Prompts lives at /ai/prompts. */
export const slugOf = (t: Tab) => (t === "questions" ? "prompts" : t);
export const tabFromSlug = (slug?: string): Tab => (slug === "prompts" || slug === "questions" ? "questions" : TABS.includes(slug as Tab) ? (slug as Tab) : "overview");

function Line({ data }: { data: { week: string; you: number; top: number }[] }) {
  const W = 1100, H = 220, pad = 30; const max = Math.max(10, ...data.flatMap((d) => [d.you, d.top]));
  const pts = (k: "you" | "top") => data.map((d, i) => `${pad + (i * (W - pad * 2)) / (data.length - 1)},${H - pad - (d[k] / max) * (H - pad * 2)}`).join(" ");
  return <svg viewBox={`0 0 ${W} ${H}`} style={{ width: "100%", height: "auto", display: "block" }}>{[0, 0.5, 1].map((f) => <g key={f}><line x1={pad} x2={W - pad} y1={H - pad - f * (H - pad * 2)} y2={H - pad - f * (H - pad * 2)} stroke="var(--n150)" /><text x={pad - 6} y={H - pad - f * (H - pad * 2) + 4} fontSize={11} textAnchor="end" fill="var(--n400)">{Math.round(f * max)}</text></g>)}<polyline points={pts("top")} fill="none" stroke="var(--n400)" strokeWidth={1.5} strokeDasharray="4 4" /><polyline points={pts("you")} fill="none" stroke="var(--acc)" strokeWidth={2} strokeLinejoin="round" />{data.map((d, i) => <text key={d.week} x={pad + (i * (W - pad * 2)) / (data.length - 1)} y={H - 6} fontSize={11} textAnchor="middle" fill="var(--dim)">{d.week}</text>)}</svg>;
}

/** The shorter web searches assistants run before answering (fanout queries), and the phrases they share. */
function fanout(answers: Answer[]) {
  const byPrompt = new Map<string, string[]>();
  answers.forEach((a) => { if (byPrompt.has(a.promptId)) return; const k = a.question.toLowerCase().replace(/[?]/g, "").replace(/^(what's|what is|how do i|how to|how should a|do i need|where can i get|best|cheapest)\s*/, "").split(" ").slice(0, 5).join(" "); byPrompt.set(a.promptId, [`${k} 2026`, `${k} reviews`, `${k} for small business`, `${k} pricing`].slice(0, 3 + (a.question.length % 2))); });
  const count = new Map<string, number>();
  [...byPrompt.values()].flat().forEach((q) => q.split(" ").filter((w) => w.length > 4).forEach((w) => count.set(w, (count.get(w) ?? 0) + 1)));
  return { byPrompt, phrases: [...count.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12) };
}

/** `data`: live mode's measured answers (lib/aivis-live.ts); without it, the demo's. `note` adds to the subtitle. */
export function AiVisibility({ tab: asked, data, note }: { tab: Tab; data?: Vis; note?: string }) {
  const s = useStore();
  const tab: Tab = data && asked === "fanout" ? "overview" : asked;
  const v = useMemo(() => data ?? aiVisibility(s), [s, data]);
  const router = useRouter(); const setTab = (t: Tab) => router.push(`/ai/${slugOf(t)}`);
  const [eng, setEng] = useState<string>("All");
  const [open, setOpen] = useState<string | null>(null);
  const company = s.context?.company ?? (isLive() ? "You" : "Fernway");
  const answers = eng === "All" ? v.answers : v.answers.filter((a) => a.engine === eng);
  const engines = eng === "All" ? ENGINES : [eng];
  const sel = v.answers.filter((a) => a.promptId === open);
  const top = v.brands[0] ?? { name: "No competitor", visibility: 0 };
  const fo = useMemo(() => fanout(v.answers), [v.answers]);
  const allTabs: [Tab, string, string?][] = [["overview", "Overview"], ["sources", "Sources"], ["competitors", "Competitors"], ["questions", "Prompts"],
    ["fanout", "Searches AI ran", "Before answering, ChatGPT and Gemini search the web themselves. These are those searches: make your pages match them and the AI finds you."],
    ["volatility", "Volatility", data ? "How much each assistant's answers to your prompts changed since last week." : "How much each assistant's answers changed this week across thousands of sample prompts. A stormy week can move your numbers without anything you did."]];
  // Live: no fanout queries are measured yet, and volatility needs two weeks of answers.
  // "Searches AI ran" folds into each prompt's row and volatility is one line on Overview; their addresses still open.
  const tabs = allTabs.filter(([k]) => k !== "fanout" && k !== "volatility");
  // One prompt's answers, side by side on the page (not squeezed into a side panel): every assistant's answer to compare.
  if (open && sel.length) return (
    <Shell>
      <button className="phback linkbtn" onClick={() => setOpen(null)}><Icon name="back" size={14} />AI visibility</button>
      <AnswersFor rows={sel} company={company} />
    </Shell>
  );
  return (
    <Shell>
      <PageHeader title="AI visibility"
        sub={<span title="Each prompt is asked 3 times per assistant; we record which brands each answer names and which sites it cites.">{s.prompts.length} prompts · {ENGINES.length} assistants · every Monday{!v.live && " · not named yet"}{note && ` · ${note.replace(/^ · /, "")}`}</span>}
        actions={tab !== "questions" ? <Link className="btn" href="/ai/prompts#manage">Edit prompts</Link> : <a className="btn" href="#manage" onClick={(e) => { e.preventDefault(); document.getElementById("manage")?.scrollIntoView({ behavior: "smooth" }); }}>Edit prompts</a>} />
      <div className="aitabs">
        <div className="tabs">{tabs.map(([k, l, h]) => <button key={k} title={h} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}<button title="Can ChatGPT, Perplexity and Google's AI read your site? (was AI readiness)" onClick={() => router.push("/tools/ai-readiness")}>Site check</button></div>
        {tab === "questions" && <div className="chips">{["All", ...ENGINES].map((e) => <button key={e} className={eng === e ? "on" : ""} onClick={() => setEng(e)}>{e}</button>)}</div>}
      </div>

      {tab === "overview" && <>
        <Stats>
          <Stat label="Visibility score" value={v.you.visibility} note={v.brands.length ? `${top.name} leads with ${top.visibility}` : undefined} />
          <Stat label="Mention rate" value={`${v.you.mention}%`} note={`of ${v.answers.length * 3} answers`} />
          <Stat label="Average position" value={v.you.position ?? "—"} note={v.you.position ? "when named" : "not named yet"} />
        </Stats>
        {v.volatility.length > 0 && <div className="small dim" style={{ margin: "10px 0 24px" }} title="0–100: how much each assistant's answers changed versus last week. Flat 0–20 · Rippling 21–40 · Choppy 41–60 · Swell 61–80 · Storm 81–100. A stormy week can move your numbers without anything you did.">How much answers changed this week: {v.volatility.map((x) => `${x.engine} ${x.band.toLowerCase()} (${x.score})`).join(" · ")}</div>}
        <Section title={data ? `Last ${v.history.length} week${v.history.length === 1 ? "" : "s"}` : "Last 8 weeks"} action={<span className="legend"><span><i />{company}</span><span><i className="top" />{top.name}</span></span>}>
          <div className="card aichart">{v.history.length > 1 ? <Line data={v.history} /> : <div className="small dim" style={{ padding: 16 }}>The trend starts after the second Monday.</div>}{!v.live && <span className="aizero small dim">Not named yet · your line rises when an answer names {company}</span>}</div>
        </Section>
        <div className="grid2 aigrid">
          <Section title="By topic"><List>{v.topics.map((t) => { const inst = namedInstead(v.answers, t.topic, company); return <Row key={t.topic} title={t.topic}
            meta={t.mention > 0 ? `${t.questions} prompt${t.questions > 1 ? "s" : ""}` : <span className="row" style={{ gap: 8 }}>Named instead: {inst.map((b) => <span key={b} className="row" style={{ gap: 4 }} title={b}><Favicon domain={v.brands.find((x) => x.name === b)?.domain ?? ""} size={14} />{b}</span>)}</span>}
            right={t.mention > 0 ? <b className="num">{t.mention}%</b> : <span className="small dim">Not named</span>} />; })}</List></Section>
          <Section title="Top sources" action={<Link href="/ai/sources">All</Link>}><List>{v.sources.slice(0, 5).map((x) => <Row key={x.domain} title={x.domain} meta={`Cited ${x.times}×`} right={x.mentionsYou ? <Status tone="good">Names you</Status> : <Status tone="mute">Not you</Status>} />)}</List></Section>
        </div>
      </>}

      {tab === "sources" && <>
        {v.gap.length > 0 && <Section title={<span title="Sites AI cites that name your competitors but not you. Getting mentioned there is the quickest way into the answers.">Mention gap</span>}>
          <List>{v.gap.slice(0, 6).map((g) => <Row key={g.domain} icon={<Favicon domain={g.domain} size={20} />} title={g.domain} meta={`Names ${g.brand}, not you`} right={`Cited ${g.times}×`} />)}</List>
        </Section>}
        <Section title="All sources">
          {v.sources.length === 0 ? <Empty icon="globe" title="No sources yet" text="Checked every Monday." /> : <SourcesTable rows={v.sources} logo={(b) => b === company ? (s.context?.site ?? "") : v.brands.find((x) => x.name === b)?.domain ?? ""} company={company} />}
        </Section>
      </>}

      {tab === "competitors" && <div className="tcard"><table className="dt"><thead><tr><th>Brand</th><th className="num">Visibility score</th><th className="num">Mention rate</th><th className="num">Avg position</th><th /></tr></thead>
        <tbody><tr className="you"><td style={{ fontWeight: 500 }}>{company} <span className="tag acc">You</span></td><td className="num">{v.you.visibility}</td><td className="num">{v.you.mention}%</td><td className="num">{v.you.position ?? "–"}</td><td /></tr>
          {v.brands.map((b) => <tr key={b.name} className="click" title={`Open ${b.name}`} onClick={() => router.push(`/competitors/${b.domain}`)}><td><span className="site"><Favicon domain={b.domain} /><span className="lnk">{b.name}</span></span></td><td className="num">{b.visibility}</td><td className="num">{b.mention}%</td><td className="num">{b.position}</td><td className="num dim">›</td></tr>)}</tbody></table></div>}

      {tab === "questions" && <>
        {v.topics.map((t) => (
          <Section key={t.topic} title={t.topic} action={<span className="small dim">{t.mention}% name you</span>}>
            <div className="tcard"><table className="dt"><thead><tr><th>Prompt</th>{engines.map((e) => <th key={e} title="#: where you're named. Otherwise, the brand named first."><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><ToolLogo name={e} size={16} />{e}</span></th>)}</tr></thead>
              <tbody>{[...new Set(v.answers.filter((a) => a.topic === t.topic).map((a) => a.promptId))].map((pid) => { const row = answers.filter((a) => a.promptId === pid); return (
                <tr key={pid} className="click" title="See the answers" onClick={() => setOpen(pid)}><td style={{ fontWeight: 500 }}>{v.answers.find((a) => a.promptId === pid)!.question}{!data && (fo.byPrompt.get(pid) ?? []).length > 0 && <div className="tiny dim" style={{ fontWeight: 400, marginTop: 2 }} title="Before answering, assistants search the web themselves. Match these and the AI finds you.">AI searched: {(fo.byPrompt.get(pid) ?? []).join(" · ")}</div>}</td>{engines.map((e) => { const a = row.find((x) => x.engine === e); if (!a) return <td key={e} className="dim">–</td>; return <td key={e}>{a.youAt ? <span title={`Named in ${a.runsCited} of 3 runs`}><Status tone="good">#{a.youAt}</Status></span> : <span className="dim" title={a.brands[0] ? `${a.brands[0]} is named first` : "No brand named"}>{a.brands[0] ?? "–"}</span>}</td>; })}</tr>); })}</tbody></table></div>
          </Section>
        ))}
        <div id="manage" style={{ scrollMarginTop: 80 }}><Section title={<span title="Each prompt says where it came from. Changes apply from next Monday.">Edit prompts</span>}><PromptPanel /></Section></div>
      </>}

      {tab === "fanout" && <>
        <Section title="Common phrases"><div className="termwrap">{fo.phrases.map(([p, n]) => <span key={p} className="term">{p} <span>{n}</span></span>)}</div></Section>
        <Section title="By prompt">
          <div className="tcard"><table className="dt"><thead><tr><th>Prompt</th><th title="What the AI searched before answering">Searches AI ran</th><th className="num">Runs</th></tr></thead>
            <tbody>{s.prompts.map((pr) => { const qs = fo.byPrompt.get(pr.id) ?? []; return <tr key={pr.id} className="click" title="See the answers" onClick={() => setOpen(pr.id)}><td style={{ maxWidth: 360, fontWeight: 500, whiteSpace: "normal" }}>{pr.text}</td><td><span className="fochips">{qs.map((q) => <span key={q} className="tag mute">{q}</span>)}</span></td><td className="num">{qs.length * 3}</td></tr>; })}</tbody></table></div>
        </Section>
      </>}

      {tab === "volatility" && <Section title={<span title="Flat 0–20 · Rippling 21–40 · Choppy 41–60 · Swell 61–80 · Storm 81–100">This week</span>}>
        <Stats>{v.volatility.map((x) => <Stat key={x.engine} label={x.engine} value={<span title="0–100: how much this assistant's answers changed versus last week, across thousands of sample prompts">{x.score}<span className="small dim"> / 100</span></span>} note={`${x.band} · change vs last week`} tone={x.score <= 40 ? "good" : x.score > 60 ? "bad" : undefined} />)}</Stats>
      </Section>}

    </Shell>
  );
}

function AnswersFor({ rows, company }: { rows: Answer[]; company: string }) {
  return (
    <div className="col" style={{ gap: 0 }}>
      <PageHeader title={rows[0]?.question} sub={`${rows[0]?.topic} · Monday's check`} />
      <div className="cgrid" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(300px, 1fr))" }}>
      {rows.map((a) => (
        <div key={a.engine} className="ccard answer" style={{ padding: 16, borderTop: 0 }}>
          <div className="spread"><b className="row" style={{ gap: 8 }}><ToolLogo name={a.engine} size={20} />{a.engine}</b>{a.youAt ? <span title={`Named in ${a.runsCited} of 3 runs`}><Status tone="good">{company} #{a.youAt}</Status></span> : <Status tone="mute">Not named</Status>}</div>
          <div className="small">{a.text}</div>
          <div className="small dim" title="Brands, in the order named">{a.brands.join(" · ")}</div>
          <div className="small dim" title="Sources cited">{a.sources.map((x) => x.domain).join(" · ")}</div>
        </div>
      ))}
      </div>
    </div>
  );
}

type Src = { domain: string; times: number; mentionsYou: boolean; brands: string[]; sentiment: string };
function SourcesTable({ rows, logo, company }: { rows: Src[]; logo: (brand: string) => string; company: string }) {
  const flat = rows.map((r) => ({ ...r, you: r.mentionsYou ? 1 : 0, nb: r.brands.length }));
  const { sorted, Th } = useSort(flat, "times");
  const max = Math.max(1, ...rows.map((r) => r.times));
  const anyYes = rows.some((r) => r.mentionsYou);
  const tone = (x: string) => x === "positive" ? "good" : x === "mixed" ? "warn" : x === "negative" ? "bad" : "mute";
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="domain">Source</Th><Th k="times" num tip="Times AI answers cite it this week">Cited</Th>{anyYes && <Th k="you" tip={`Its page names ${company}`}>Names you</Th>}<Th k="nb">Brands named</Th><Th k="sentiment">Sentiment</Th></tr></thead>
      <tbody>{sorted.map((x, i) => <tr key={x.domain}>
        <td className="rank">{i + 1}</td>
        <td><span className="site"><Favicon domain={x.domain} /><span className="lnk">{x.domain}</span></span></td>
        <td className="num"><Bar v={x.times} max={max} label={`${x.times}×`} /></td>
        {anyYes && <td>{x.mentionsYou ? <Status tone="good">Yes</Status> : <Status tone="mute">No</Status>}</td>}
        <td><span className="sx-brands">{x.brands.map((b) => { const d = logo(b); return <span key={b} className={b === company ? "me" : ""} title={b}>{d && <Favicon domain={d} size={14} />}{b}</span>; })}</span></td>
        <td><Status tone={tone(x.sentiment)}>{(x.sentiment[0] ?? "").toUpperCase() + x.sentiment.slice(1)}</Status></td>
      </tr>)}</tbody>
    </table></div>
  );
}

/** The brands AI answers name first for a topic, when they don't name you. */
function namedInstead(answers: Answer[], topic: string, company: string) {
  const n = new Map<string, number>();
  answers.filter((a) => a.topic === topic).forEach((a) => { const b = a.brands.find((x) => x !== company); if (b) n.set(b, (n.get(b) ?? 0) + 1); });
  return [...n.entries()].sort((a, b) => b[1] - a[1]).slice(0, 3).map(([b]) => b);
}
