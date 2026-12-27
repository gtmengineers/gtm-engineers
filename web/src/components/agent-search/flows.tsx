"use client";
import { t, msg, tx } from "@/lib/i18n";

// Search's flows: the jobs you can run, each a short chat with cards. Choosing one (the Run a flow menu, the
// Flows panel, a chat chip) posts the flow at the bottom of the chat: its numbered steps, done ones ticked, the current one
// marked, each paid step with its price. The steps follow the real store as the flow moves, and the same line shows on
// the page's job in Work. Main flows keep their paper-sculpture pictures (owner rule: never strip picture cards).
import { RiCheckLine, RiSearchLine } from "@remixicon/react";
import { useState } from "react";
import { Money, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { outlineWaits } from "@/lib/page-review";
import type { Page, State } from "@/lib/types";
import { PanelTitle } from "./ui";

import type { FlowId } from "./intents";
export type { FlowId };
export type FlowGroup = "Write" | "Find" | "Track" | "Set up";
export type Step = { name: string; price?: string };
export type Flow = {
  id: FlowId; name: string; ask: string; group: FlowGroup; line: string; cost: string; short: string; intro: string; open?: string;
  steps: Step[]; img?: string;
  /** The picture card's line: short enough for two lines at four across (QA2: cut mid-word). */
  pic?: string;
};

const BRIEF = "$0.04";
export const FLOWS: Flow[] = [
  { id: "article", group: msg("Write"), name: msg("Write an article"), ask: msg("Write an article"), line: msg("Keyword → brief → your AI writes → you review → publish"), cost: "$0.04", short: "$0.04", img: "/cards/se-write.jpg", pic: msg("A brief, your AI writes, you approve"),
    intro: msg("Pick the keyword. I read the top 10 and build the brief; you approve the outline, your AI writes, you review the draft, then it goes out."),
    steps: [{ name: msg("Keyword") }, { name: msg("Brief"), price: BRIEF }, { name: msg("You approve the outline") }, { name: msg("Your AI writes"), price: msg("on your plan") }, { name: msg("You review the draft") }, { name: msg("Publish") }] },
  { id: "import", group: msg("Write"), name: msg("Bring in an article"), ask: msg("Bring in an article I already have"), line: msg("Paste, upload or link → Content Score → fix → publish"), cost: msg("Score check $0.04"), short: "", open: "import",
    intro: msg("Paste it, upload a file or give me the link. It opens in the editor with the Content Score."),
    steps: [{ name: msg("Paste, upload or link") }, { name: msg("Content Score"), price: BRIEF }, { name: msg("You fix and approve") }, { name: msg("Publish") }] },
  { id: "refresh", group: msg("Write"), name: msg("Refresh a page"), ask: msg("Refresh a page that's slipping"), line: msg("A page losing clicks → what changed → rewrite → review"), cost: "$0.04", short: "$0.04", img: "/cards/se-lift.jpg", pic: msg("Pages losing clicks, rewritten"),
    intro: msg("Pages that slipped. A refresh reads the top 10 again; you review the rewrite before it goes out."),
    steps: [{ name: msg("Pick a page") }, { name: msg("What changed") }, { name: msg("Brief"), price: BRIEF }, { name: msg("You approve the outline") }, { name: msg("Your AI rewrites"), price: msg("on your plan") }, { name: msg("You review") }, { name: msg("Publish") }] },
  { id: "repurpose", group: msg("Write"), name: msg("Repurpose"), ask: msg("Repurpose a page"), line: msg("An approved page → LinkedIn, carousel, X thread, newsletter"), cost: "", short: "",
    intro: msg("Pick an approved page; your AI turns it into posts and a newsletter section."),
    steps: [{ name: msg("Pick an approved page") }, { name: msg("Your AI drafts the posts"), price: msg("on your plan") }, { name: msg("You edit and send") }] },
  { id: "grow", group: msg("Track"), name: msg("Improve an existing page"), ask: msg("Improve an existing page"), line: msg("A page on positions 4–20 in Search Console → a rewrite you approve → 28-day watch"), cost: "$0.04", short: "$0.04", open: "grow",
    intro: msg("Pages that could do better: positions 4 to 20 with searches behind them. Pick one; you approve the brief and the rewrite before it goes out."),
    steps: [{ name: msg("Pick a page") }, { name: msg("Where it stands") }, { name: msg("Brief"), price: BRIEF }, { name: msg("You approve") }, { name: msg("Publish") }, { name: msg("28-day watch") }, { name: msg("Earn mentions") }] },
  { id: "keywords", group: msg("Find"), name: msg("Keyword plan"), ask: msg("What should I write next?"), line: msg("What to write next, ranked by traffic you can win"), cost: "$0.20", short: "$0.20", open: "ideas", img: "/cards/se-keywords.jpg", pic: msg("What to write next, by traffic"),
    intro: msg("The best ideas from your keyword plan. Write a brief now, or add them to the plan at your pace."),
    steps: [{ name: msg("Read your site and competitors"), price: "$0.20" }, { name: msg("Pick the ideas") }, { name: msg("Add to the plan or write a brief") }] },
  { id: "competitors", group: msg("Find"), name: msg("Check competitors"), ask: msg("How do my competitors compare?"), line: msg("Who beats you, on what, and turning gaps into briefs"), cost: msg("$0.22 a site"), short: msg("$0.22 a site"), open: "competitors",
    intro: msg("The competitors Search watches. Read them to see what they rank for that you don't."),
    steps: [{ name: msg("Who you're up against") }, { name: msg("Read them"), price: msg("$0.22 a site") }, { name: msg("Add the gaps to the plan") }] },
  { id: "rankings", group: msg("Track"), name: msg("Rankings check"), ask: msg("Check my rankings"), line: msg("Clicks, positions and what moved, from Search Console"), cost: "", short: "", open: "rankings",
    intro: "",
    steps: [{ name: msg("Connect Search Console") }, { name: msg("What moved") }] },
  { id: "ai", group: msg("Track"), name: msg("AI answers check"), ask: msg("Are we named in AI answers?"), line: msg("Where ChatGPT, Gemini and AI Overview name you, or don't"), cost: msg("From $0.02"), short: msg("From $0.02"), open: "ai", img: "/cards/se-ai.jpg", pic: msg("Where ChatGPT and Gemini name you"),
    intro: "",
    steps: [{ name: msg("Pick your buyers' questions") }, { name: msg("Ask the assistants"), price: msg("From $0.02") }, { name: msg("Where you're named") }] },
  { id: "setup", group: msg("Set up"), name: msg("Set up Search"), ask: msg("Set up Search"), line: msg("Your site, market, Search Console, your AI, where pages go"), cost: "", short: "", open: "setup",
    intro: msg("Here's each setup step and where it stands."),
    steps: [{ name: msg("Site and market") }, { name: "Search Console" }, { name: msg("Your AI") }, { name: msg("Where pages go") }] },
];
export const GROUPS: FlowGroup[] = [msg("Write"), msg("Find"), msg("Track"), msg("Set up")];
/** The flows shown as picture cards (a new chat, the Flows panel at full width). */
export const MAIN_FLOWS: FlowId[] = ["article", "keywords", "refresh", "ai"];
export const flowOf = (id: FlowId) => FLOWS.find((x) => x.id === id)!;

/** Start a flow in the chat from anywhere in the frame (the Flows artifact, Work). */
export const runFlow = (id: FlowId) => window.dispatchEvent(new CustomEvent("agent-search:flow", { detail: id }));
/** A page was started inside a flow (a refresh from the panel): the flow's card in the chat follows that page. */
export const flowPage = (flow: FlowId, id: string) => window.dispatchEvent(new CustomEvent("agent-search:flow-page", { detail: { flow, id } }));

/** Where an article (or a refresh) is, as the index of its current step; the step count when it's all done. */
export function articleAt(s: Pick<State, "checks">, p: Page | undefined, refresh = false): number {
  const o = refresh ? 1 : 0; // a refresh has "What changed" before the brief
  if (!p) return 0;
  switch (p.state) {
    case "researching": return outlineWaits(s, p) ? 2 + o : 1 + o;
    case "writing": case "waiting_claude": case "changes": return 3 + o;
    case "review": return 4 + o;
    case "approved": case "pr": return 5 + o;
    case "published": return 6 + o;
    default: return 1 + o;
  }
}

/** The current step of a flow from the store (and the page it started, if any). */
export function flowAt(id: FlowId, s: State, pageId?: string): number {
  const p = pageId ? s.pages.find((x) => x.id === pageId) : undefined;
  switch (id) {
    case "article": return p ? articleAt(s, p) : 0;
    case "refresh": return p ? articleAt(s, p, true) : 0;
    case "import": return p ? (p.state === "published" ? 4 : ["approved", "pr"].includes(p.state) ? 3 : 2) : 0;
    case "repurpose": return p ? ((p.repurpose ?? []).some((r) => r.state !== "draft") ? 3 : (p.repurpose ?? []).length ? 2 : 1) : 0;
    case "keywords": return s.discovery === "running" || !s.candidates.length ? 0 : 1;
    // "Read them" is done once they've been read, not when they're switched on.
    case "competitors": return s.competitors.some((c) => c.readAt) ? 2 : 1;
    case "rankings": return s.connections.searchConsole ? 1 : 0;
    case "ai": return s.prompts.length ? 2 : 0;
    case "grow": return 0;
    case "setup": { const done = [!!s.context?.site, !!s.connections.searchConsole, !!s.connections.claude, !!s.connections.publish]; const i = done.indexOf(false); return i < 0 ? 4 : i; }
  }
}

/** Which flow a page belongs to, one rule for the chat card and Work: brought in, a rewrite of a live page, or new. */
export function flowForPage(p: Pick<Page, "imported" | "refresh" | "action">): FlowId { return p.imported ? "import" : p.refresh || p.action === "improve" ? "refresh" : "article"; }

/** "Step 3 of 6 · You approve the outline", for a page's job in Work. */
export function articleStepLine(s: State, p: Page): string {
  const id = flowForPage(p); const fl = flowOf(id);
  if (!["researching", "writing", "waiting_claude", "changes", "review", "approved", "pr"].includes(p.state)) return "";
  const at2 = flowAt(id, s, p.id);
  return at2 >= fl.steps.length ? "" : t("Step {value1} of {value2} · {value3}", { value1: at2 + 1, value2: fl.steps.length, value3: fl.steps[at2]!.name });
}

/** The flow's steps, numbered: done ticked, the current one marked, prices beside paid steps still to come. */
export function FlowSteps({ flow, at }: { flow: Flow; at: number }) {
  return (
    <ol className="flex flex-wrap gap-x-1 gap-y-1.5" aria-label={t("{value1}: steps", { value1: flow.name })}>
      {flow.steps.map((st, i) => {
        const done = i < at, cur = i === at;
        return (
          <li key={st.name} aria-current={cur ? "step" : undefined}
            className={cx("flex min-h-7 items-center gap-1.5 rounded-full py-0.5 ps-0.5 pe-2.5 text-body-2-regular", cur ? "bg-accent-500/12 text-accent-600 ring-1 ring-inset ring-accent-500/30" : done ? "text-text-secondary" : "text-text-tertiary")}>
            <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full text-caption-1-medium tabular-nums", cur ? "bg-accent-500 text-white" : done ? "bg-background-tertiary-default text-text-secondary" : "bg-background-secondary-default text-text-tertiary")}>
              {done ? <RiCheckLine className="size-3.5" aria-label={t("Done")} /> : i + 1}
            </span>
            <span className={cx(cur && "font-medium")}>{tx(st.name)}</span>
            {st.price && !done && <span className={cx("whitespace-nowrap tabular-nums", cur ? "text-accent-600/80" : "text-text-tertiary")}>· {tx(st.price.replace(/^About /, ""))}</span>}
          </li>
        );
      })}
    </ol>
  );
}

/** A flow as a picture card: picture, name, one line, price, Run. */
export function FlowPicture({ f, onRun }: { f: Flow; onRun: () => void }) {
  return (
    <button type="button" onClick={onRun} className="group flex min-w-0 flex-col overflow-hidden rounded-2xl bg-background-primary-default text-start shadow-xs ring-1 ring-separator-border outline-none transition-shadow hover:shadow-md focus-visible:ring-2 focus-visible:ring-border-focus-ring">
      <span className="block aspect-[16/10] w-full overflow-hidden bg-background-secondary-default">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={f.img} alt="" loading="lazy" className="size-full object-cover motion-safe:transition-transform motion-safe:duration-300 motion-safe:group-hover:scale-[1.03]" />
      </span>
      <span className="flex flex-1 flex-col gap-0.5 px-3 pt-2 pb-2.5">
        <span className="text-body-medium text-text-primary">{tx(f.name)}</span>
        <span className="line-clamp-2 text-body-2-regular text-text-tertiary" title={tx(f.line)}>{tx(f.pic ?? f.line)}</span>
        <span className="mt-auto flex items-center gap-2 pt-1.5">{f.cost && <Money>{tx(f.cost)}</Money>}<span className="ms-auto text-body-2-medium text-accent-600 group-hover:underline">{t("Run")}</span></span>
      </span>
    </button>
  );
}

/** Rows grouped Write · Find · Track · Set up; the name always shows in full, the price after it in grey. */
export function FlowRows({ list, onRun }: { list: Flow[]; onRun: (id: FlowId) => void }) {
  return (
    <>
      {GROUPS.map((g) => {
        const items = list.filter((f) => f.group === g);
        if (!items.length) return null;
        return (
          <section key={g} className="flex flex-col">
            <h3 className="px-1 pb-0.5 text-caption-1-medium tracking-wide text-text-tertiary uppercase">{tx(g)}</h3>
            {items.map((f) => (
              <button key={f.id} type="button" onClick={() => onRun(f.id)} className="group flex min-h-12 items-center gap-3 rounded-xl px-1 py-1.5 text-start hover:bg-background-tertiary-default">
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="text-body-medium text-text-primary">{tx(f.name)}</span>
                  <span className="truncate text-body-2-regular text-text-tertiary" title={tx(f.line)}>{tx(f.line)}</span>
                </span>
                {f.short && <Money className="shrink-0">{tx(f.short)}</Money>}
                <span className="shrink-0 text-body-2-medium text-accent-600 group-hover:underline">{t("Run")}</span>
              </button>
            ))}
          </section>
        );
      })}
    </>
  );
}

export function FlowsView() {
  const [q, setQ] = useState("");
  const { state } = useFrame();
  const list = FLOWS.filter((f) => `${f.name} ${f.line} ${f.group}`.toLowerCase().includes(q.toLowerCase()));
  const pictures = !q && state.expanded;
  return (
    <>
      <PanelTitle title={t("Plays")} sub={t("Run one and I walk it with you in the chat, step by step.")} />
      <label className="mx-1 flex h-10 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring">
        <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
        <input aria-label={t("Search flows")} placeholder={t("Search flows")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
      </label>
      {pictures && (
        <div className="grid grid-cols-2 gap-3 px-1 @3xl:grid-cols-4">
          {MAIN_FLOWS.map((id) => <FlowPicture key={id} f={flowOf(id)} onRun={() => runFlow(id)} />)}
        </div>
      )}
      <div className="grid grid-cols-1 gap-x-6 gap-y-3 @3xl:grid-cols-2">
        <FlowRows list={pictures ? list.filter((f) => !MAIN_FLOWS.includes(f.id)) : list} onRun={runFlow} />
        {!list.length && <p className="px-1 text-body-2-regular text-text-tertiary">{t("No flow called that.")}</p>}
      </div>
    </>
  );
}
