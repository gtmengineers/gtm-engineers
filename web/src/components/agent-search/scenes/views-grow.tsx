"use client";
import { msg, t, tx } from "@/lib/i18n";

// Website pilot, step A: Search grows a rising page on fernway.com (the demo site). Rising pages
// from Search Console, the before/after review with its preview link (Ploy's compare view: side by side, removed /
// changed counts, Highlight changes, desktop/phone), AI-answer tracking for the site, technical / schema / llms.txt
// proposals, the 28-day watch with automatic roll-back, and the Puck editor (MIT; pages are JSON in the site repo) whose edits come back
// here as a change to approve. Demo data only; Phase B reads Search Console and the site's versions.
import { RiComputerLine, RiExternalLinkLine, RiHistoryLine, RiLayoutMasonryLine, RiPagesLine, RiSmartphoneLine, RiText } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Delta, Status } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row, Warn } from "@/components/agent-frame/ui";
import { useFrame } from "@/components/agent-ui/kit";
import { PanelTitle, Primary, Quiet } from "../ui";

const SITE = "fernway.com";
const PREVIEW = "https://3f9a21c7-fernway-site.fernway.workers.dev/agents/seo";

/** Pages climbing in Search Console (28 days against the 28 before). */
export const RISING = [ // data-ok: Phase A fixture for the website pilot
  { url: "/agents/seo", title: "SEO agent", from: 14.2, to: 9.8, impressions: 1840, up: 62, clicks: 31 },
  { url: "/agents/aeo", title: "AEO agent", from: 18.6, to: 12.1, impressions: 960, up: 48, clicks: 12 },
  { url: "/agents/outbound", title: "Outbound agent", from: 16.0, to: 11.4, impressions: 720, up: 35, clicks: 9 },
  { url: "/de/agents/seo", title: "SEO agent (German)", from: 19.0, to: 15.2, impressions: 210, up: 40, clicks: 2 },
];

/** Rising pages: the loop's input. */
export function RisingPages() {
  const { openArtifact } = useFrame();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Improve an existing page")} sub={t("{SITE} · Search Console, last 28 days against the 28 before", { SITE })} />
      <Line>{t("Pages between position 8 and 20 that climbed for 4 weeks. One change per page, then 28 days to read it.")}</Line>
      <Group title={t("Climbing")}>
        {RISING.map((p) => (
          <Row key={p.url} label={<span className="flex flex-col"><span className="text-text-primary">{p.title}</span><span className="text-body-2-regular text-text-tertiary">{p.url}</span></span>}
            sub={t("Position {value1} → {value2} · {value3} impressions · {value4} clicks", { value1: p.from, value2: p.to, value3: p.impressions.toLocaleString("en-US"), value4: p.clicks })}
            value={<Delta value={p.up} />}>
            <Primary label={t("Propose a change")} variant="secondary" onClick={() => openArtifact("grow-review")} />
          </Row>
        ))}
      </Group>
      <div className="flex flex-wrap gap-2"><Primary label={t("Open AI answers for the site")} variant="ghost" onClick={() => openArtifact("grow-ai")} /><Primary label={t("Open site fixes")} variant="ghost" onClick={() => openArtifact("grow-fixes")} /></div>
    </div>
  );
}

/* ------------------------------------------------------------------ the page mock (shared by review and edit) */

type Part = { k: string; old?: string; now: string; tag?: "changed" | "added" };
const PAGE: Part[] = [ // data-ok: Phase A fixture for the website pilot
  { k: "hero", old: "An SEO agent that works while you sleep.", now: "An SEO agent that writes on your own Claude, and asks before anything goes live.", tag: "changed" },
  { k: "sub", old: "Keyword plans, briefs and refreshes for B2B teams.", now: "Keyword plans, briefs and refreshes for B2B teams: you approve every draft and every change.", tag: "changed" },
  { k: "cta", now: "Book a fit call" },
  { k: "faq", now: "What does an SEO agent do? · Does it publish without me? · Which AI writes? · How is it priced? · Can it work on WordPress?", tag: "added" },
];

function PageMock({ side, highlight, phone, editable }: { side: "old" | "new"; highlight: boolean; phone: boolean; editable?: boolean }) {
  const mark = (p: Part, text: ReactNode) => !highlight || !p.tag ? text
    : side === "old" ? <span className="line-through decoration-2 opacity-60">{text}</span>
    : <span className="underline decoration-[#b8f53c] decoration-2 underline-offset-4">{text}</span>;
  const parts = PAGE.filter((p) => side === "new" || p.tag !== "added");
  return (
    <div className={cx("mx-auto flex w-full flex-col gap-3 rounded-2xl bg-[#0d1117] p-5 text-white", phone ? "max-w-[300px]" : "")}>
      <div className="flex items-center justify-between text-[13px] text-white/70"><span className="font-semibold text-white">GTM Engineers</span><span>{t("Agents · Pricing")}</span></div>
      {parts.map((p) => p.k === "hero" ? (
        <h3 key={p.k} contentEditable={editable} suppressContentEditableWarning className={cx("text-[26px] leading-8 font-semibold", editable && "rounded-md outline-1 outline-dashed outline-white/40 focus:outline-white")}>{mark(p, side === "old" ? p.old : p.now)}</h3>
      ) : p.k === "sub" ? (
        <p key={p.k} contentEditable={editable} suppressContentEditableWarning className={cx("text-[15px] leading-6 text-white/80", editable && "rounded-md outline-1 outline-dashed outline-white/30 focus:outline-white")}>{mark(p, side === "old" ? p.old : p.now)}</p>
      ) : p.k === "cta" ? (
        <span key={p.k} className="w-fit rounded-full bg-[#b8f53c] px-3 py-1.5 text-[13px] font-medium text-[#0d1117]">{p.now}</span>
      ) : (
        <div key={p.k} className="flex flex-col gap-1 rounded-xl bg-white/5 p-3 text-[13px] leading-5 text-white/80"><span className="font-medium text-white">{t("Questions")}</span>{mark(p, p.now)}</div>
      ))}
    </div>
  );
}

/** Before / after: what changes, side by side, with the preview link. Publish promotes that version. */
export function GrowReview() {
  const { openArtifact } = useFrame();
  const [highlight, setHighlight] = useState(true);
  const [phone, setPhone] = useState(false);
  const [st, setSt] = useState<"open" | "published" | "later">("open");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Review the change · /agents/seo")} sub={t("2 changed · 1 added · one change for this page, then 28 days to read it")}
        right={st === "open" ? <Primary label={t("Publish this version")} onClick={() => setSt("published")} /> : undefined} />
      <div className="flex flex-wrap items-center gap-2">
        <span role="radiogroup" aria-label={t("Size")} className="flex rounded-full bg-background-secondary-default p-0.5">
          {([[t("Desktop"), RiComputerLine, false], [t("Phone"), RiSmartphoneLine, true]] as const).map(([l, I, v]) => (
            <button key={l} type="button" role="radio" aria-checked={phone === v} aria-label={tx(l)} title={tx(l)} onClick={() => setPhone(v)} className={cx("flex size-9 cursor-pointer items-center justify-center rounded-full", phone === v ? "bg-background-primary-default shadow-xs" : "")}><I className="size-4" aria-hidden /></button>
          ))}
        </span>
        <label className="flex cursor-pointer items-center gap-2 text-body-2-medium text-text-secondary"><input type="checkbox" checked={highlight} onChange={(e) => setHighlight(e.target.checked)} className="size-4 accent-[color:var(--color-accent-600,#2563eb)]" />{t("Highlight changes")}</label>
        <a href={PREVIEW} target="_blank" rel="noreferrer" className="ms-auto inline-flex min-h-9 items-center gap-1 text-body-2-medium text-text-secondary underline-offset-2 hover:underline">{t("Open the preview")}<RiExternalLinkLine className="size-4" aria-hidden /></a>
      </div>
      <div className="grid gap-3 @3xl:grid-cols-2">
        <div className="flex flex-col gap-2"><span className="flex items-center justify-between text-body-2-medium text-text-secondary">{t("Live now")}<span className="text-text-tertiary">{t("2 removed")}</span></span><PageMock side="old" highlight={highlight} phone={phone} /></div>
        <div className="flex flex-col gap-2"><span className="flex items-center justify-between text-body-2-medium text-text-secondary">{t("Proposed")}<span className="text-text-tertiary">{t("2 changed · 1 added")}</span></span><PageMock side="new" highlight={highlight} phone={phone} /></div>
      </div>
      <Group title={t("What changes")}>
        <Row label={t("Hero line")} sub={t("Says who writes and that you approve: the questions the top 3 answer first")} />
        <Row label={t("Subline")} sub={t("Adds “you approve every draft and every change”")} />
        <Row label={t("5 questions + FAQ markup")} sub={t("FAQ schema for the 5 questions buyers ask in AI answers")} />
        <Row label={t("Link from /agents/aeo")} sub={t("One sentence on the AEO page links here")} />
      </Group>
      {st === "published" ? <Done onUndo={() => setSt("open")}>{t("Published · watching for 28 days · rolls back by itself if clicks fall 20%")}</Done>
        : st === "later" ? <Done onUndo={() => setSt("open")}>{t("Not now · kept in Activity, asked again in 4 weeks")}</Done>
        : (
          <div className="flex flex-wrap items-center gap-2">
            <Primary label={t("Edit the text yourself")} variant="secondary" onClick={() => openArtifact("grow-edit")} />
            <Quiet onClick={() => setSt("later")}>{t("Not now")}</Quiet>
          </div>
        )}
      <Line>{t("The live site doesn't change until you publish. Every change is a version you can go back to.")}</Line>
    </div>
  );
}

/** The Puck editor (MIT): change sections and words on the page itself; saving opens a pull request, and the edit comes back as a change to approve. */
export function GrowEdit() {
  const { openArtifact } = useFrame();
  const [sent, setSent] = useState(false);
  const [mode, setMode] = useState<"pages" | "sections" | "text" | "versions">("text");
  const tool = (k: typeof mode, icon: ReactNode, label: string) => mode === k
    ? <span className="inline-flex h-9 items-center gap-1 rounded-full bg-background-primary-default px-3 text-body-2-medium text-text-primary shadow-xs">{icon}{tx(label)}</span>
    : <Quiet onClick={() => setMode(k)}><span className="inline-flex items-center gap-1">{icon}{tx(label)}</span></Quiet>;
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Edit the page")} sub={t("Click any text, or add and move sections · saving sends it for approval")} />
      <div className="flex flex-wrap items-center gap-1.5 rounded-2xl bg-background-secondary-default p-1.5">
        {tool("pages", <RiPagesLine className="size-4" aria-hidden />, t("Pages"))}
        {tool("sections", <RiLayoutMasonryLine className="size-4" aria-hidden />, t("Sections"))}
        {tool("text", <RiText className="size-4" aria-hidden />, t("Text edit"))}
        <span className="min-w-0 flex-1 truncate rounded-full bg-background-primary-default px-3 py-2 text-body-2-regular text-text-secondary max-sm:order-last max-sm:basis-full">{SITE}/agents/seo</span>
        {tool("versions", <RiHistoryLine className="size-4" aria-hidden />, t("Versions"))}
      </div>
      {mode === "pages" && <Line>{t("Pages on {SITE} · /agents/seo (open) · /agents/aeo · / (home)", { SITE })}</Line>}
      {mode === "sections" && <Line>{t("Drag a section to move it, or add one · Hero, Features, FAQ, Pricing, Call to action")}</Line>}
      {mode === "versions" && <Line>{t("Version 3 · now · Version 2 · Nov 8 · Version 1 · Oct 2")}</Line>}
      <PageMock side="new" highlight={false} phone={false} editable />
      {sent ? <Done onUndo={() => setSent(false)}>{t("Sent for approval · it shows as before / after like any change")}</Done>
        : <div className="flex flex-wrap gap-2"><Primary label={t("Send for approval")} onClick={() => setSent(true)} /><Primary label={t("See before / after")} variant="secondary" onClick={() => openArtifact("grow-review")} /></div>}
    </div>
  );
}

/* ------------------------------------------------------------------ AI answers for the site */

const ENGINES = ["ChatGPT", "Gemini", "Claude", "Perplexity", "AI Overviews"] as const;
const QUESTIONS: { q: string; hits: ("named" | "cited" | "no")[] }[] = [ // data-ok: Phase A fixture for the website pilot
  { q: "Best AI agent for B2B SEO", hits: ["named", "no", "cited", "named", "no"] },
  { q: "SEO agent that writes on my own Claude", hits: ["cited", "no", "named", "no", "no"] },
  { q: "Surfer alternative with agents", hits: ["no", "no", "no", "named", "no"] },
  { q: "How to get named in ChatGPT answers", hits: ["no", "no", "no", "no", "no"] },
];
export function GrowAi() {
  const { openArtifact } = useFrame();
  const [adding, setAdding] = useState(false);
  const [q, setQ] = useState("");
  const [extra, setExtra] = useState<string[]>([]);
  const tone = { named: "good", cited: "neutral", no: "amber" } as const;
  const word = { named: msg("Named"), cited: msg("Cited"), no: msg("Not yet") } as const;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("AI answers · fernway.com")} sub={t("4 questions · 5 assistants · checked 3 times a day · $0.02 a check")} />
      <Line>{t("Named in 6 of 20 answers this week, cited twice. Judge it over weeks: answers vary day to day.")}</Line>
      {QUESTIONS.map((x) => (
        <Group key={x.q} title={x.q}>
          {ENGINES.map((e, i) => <Row key={e} label={e} value={<Status size="sm" tone={tone[x.hits[i]!]}>{word[x.hits[i]!]}</Status>} />)}
        </Group>
      ))}
      {extra.map((x) => <Group key={x} title={x}><Row label={t("All 5 assistants")} value={<Status size="sm">{t("First check at the next run")}</Status>} /></Group>)}
      {adding && <div className="flex flex-wrap gap-2"><input aria-label={t("Question")} autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("A question your buyers ask an AI")} className="h-10 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" /><Primary label={t("Add the question")} disabled={!q.trim()} onClick={() => { setExtra([...extra, q.trim()]); setQ(""); setAdding(false); }} /><Quiet onClick={() => setAdding(false)}>{t("Cancel")}</Quiet></div>}
      <div className="flex flex-wrap gap-2"><Primary label={t("Propose fixes for the misses")} onClick={() => openArtifact("grow-fixes")} />{!adding && <Primary label={t("Add a question")} variant="secondary" onClick={() => setAdding(true)} />}</div>
    </div>
  );
}

/* ------------------------------------------------------------------ technical, schema, llms.txt proposals */

const FIXES = [ // data-ok: Phase A fixture for the website pilot
  { what: "FAQ markup on the 10 agent pages", why: "AI answers quote question-and-answer blocks; 0 of 10 pages have them", where: "/agents/*" },
  { what: "llms.txt at the site root", why: "Lists the 10 agent pages and pricing for AI assistants; robots.txt already welcomes their bots", where: "/llms.txt" },
  { what: "Meta descriptions on 4 Japanese pages", why: "Search shows the menu text instead", where: "/ja/agents/*" },
  { what: "Links between /agents/aeo and /agents/seo", why: "Two rising pages that answer each other's questions", where: "2 pages" },
  { what: "Alt text on 6 home page images", why: "Missing alt text on the agent cards", where: "/" },
];
export function GrowFixes() {
  const { openArtifact } = useFrame();
  const [skipped, setSkipped] = useState<Set<string>>(new Set());
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Site fixes")} sub={t("{SITE} · technical, markup and llms.txt · each one is a change you approve", { SITE })} />
      <Group>
        {FIXES.filter((f) => !skipped.has(f.what)).map((f) => (
          <Row key={f.what} label={<span className="flex flex-col"><span className="text-text-primary">{f.what}</span><span className="text-body-2-regular text-text-tertiary">{f.where}</span></span>} sub={tx(f.why)}>
            <span className="flex gap-1"><Primary label={t("Review the change")} variant="secondary" onClick={() => openArtifact("grow-review")} /><Quiet onClick={() => setSkipped(new Set([...skipped, f.what]))}>{t("Skip")}</Quiet></span>
          </Row>
        ))}
      </Group>
      {skipped.size > 0 && <Line>{t("{value1} skipped · they come back in 4 weeks if still true", { value1: skipped.size })}</Line>}
    </div>
  );
}

/* ------------------------------------------------------------------ the 28-day watch and the roll-back */

export function GrowWatch({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  const [kept, setKept] = useState(false);
  const [rolledNow, setRolledNow] = useState(false);
  const rolled = variant === "rolled-back";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={rolled ? t("Rolled back · /agents/aeo") : t("Watching · /agents/seo")} sub={rolled ? t("Changed Nov 8 · rolled back Dec 6") : t("Published Nov 29 · day 9 of 28")} />
      {rolled && <Warn>{t("Clicks fell 24% against the 28 days before (1,210 impressions), so the page went back to the version before. The change is saved; try it again or change something else.")}</Warn>}
      <Group title={rolled ? t("28 days after the change") : t("So far, against the same days before")}>
        <Row label={t("Clicks")} value={<span className="flex items-center gap-2 tabular-nums">{rolled ? "19 → 14" : "31 → 44"}<Delta value={rolled ? -24 : 42} /></span>} />
        <Row label={t("Average position")} value={<span className="tabular-nums">{rolled ? "12.1 → 13.4" : "9.8 → 8.6"}</span>} />
        <Row label={t("Click rate")} value={<span className="tabular-nums">{rolled ? "2.0% → 1.4%" : "1.7% → 2.3%"}</span>} />
        <Row label={t("AI answers")} value={<span className="tabular-nums">{rolled ? t("Named 2 → 2") : t("Named 3 → 5")}</span>} />
      </Group>
      <Line>{t("The rule: roll back by itself if clicks fall more than 20% with at least 100 impressions. You can change it in Settings › Search.")}</Line>
      {rolled ? (kept ? <Done onUndo={() => setKept(false)}>{t("Kept the change anyway · watching 28 more days")}</Done>
        : <div className="flex flex-wrap gap-2"><Primary label={t("Keep it anyway")} variant="secondary" onClick={() => setKept(true)} /><Primary label={t("Try a different change")} onClick={() => openArtifact("grow-edit")} /></div>)
        : rolledNow ? <Done onUndo={() => setRolledNow(false)}>{t("Rolled back to the version before · the change is saved in Versions")}</Done>
        : <div className="flex flex-wrap gap-2"><Primary label={t("Roll back now")} variant="secondary" onClick={() => setRolledNow(true)} /></div>}
    </div>
  );
}
