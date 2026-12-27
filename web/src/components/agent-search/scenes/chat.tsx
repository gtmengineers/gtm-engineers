"use client";
import { t, msg, tx } from "@/lib/i18n";

// The Search chat for a Phase A state (?state=<id>): the same thread look as the live chat (grey bubbles, the blob
// under each reply, the kit cards) with the cards a state needs. Frame cards (decide, stop, connect, flow, money,
// closest) come from the shared kit so every agent's cards match; the few Search-only cards live here.
import { RiArrowDownSLine, RiArrowUpSLine, RiCalendarScheduleLine, RiLoader4Line } from "@remixicon/react";
import { useEffect, useRef, useState } from "react";
import { chatLog, routeAsk } from "@/components/agent-ui/kit";
import "../patterns";
import { AgentMsg, afterYou, CardActions, DayChip, greetingLine, PromptBar, Status, UserMsg, useFrame, type BlobState } from "@/components/agent-ui/kit";
import { CardView, type CardSpec } from "@/components/agent-frame/cards";
import { Card, Done, Line } from "@/components/agent-frame/ui";
import { SEARCH_AGENT } from "../chat";
import { openAddMoney } from "../add-money";
import { attach } from "../attach";
import type { ToolStep } from "./fixtures";
import type { SearchScene } from "./list";

/** Search-only cards; everything else is a frame CardSpec. */
export type SCard =
  | CardSpec
  /** The data-tools line under a result: one line, opens to each step; always open when one failed. */
  | { k: "tools"; label: string; total: string; steps: ToolStep[]; open?: boolean }
  /** A paid/approve button the server refused (S13 / G90): the button goes back, the reason sits under it. */
  | { k: "refused"; title: string; line: string; button: string; reason: string }
  /** Search paused (S23 / G89): every card says so and offers Resume. */
  | { k: "paused"; title: string; line?: string }
  /** The Setup card right after the first run, with the first keyword plan as its one paid step (G3). */
  | { k: "setup-plan" }
  /** A plain moves summary instead of one line per page (S19 / Q56). */
  | { k: "moves"; text: string; open: string; label: string }
  /** An "Undo" line in the thread (Q47 A: no toasts in the frame). */
  | { k: "undo"; text: string }
  /** Wallet empty before queueing (S14): Add money opens the sheet in place; Try again with its price. */
  | { k: "wallet"; need: string; have: string; what?: string }
  /** Pick one meaning (meaning check). */
  | { k: "pick"; title: string; options: [string, string][] };

export type SMsg = { you: string } | { say?: string | string[]; card?: SCard; cards?: SCard[]; face?: BlobState };

const isFrame = (c: SCard): c is CardSpec => !["tools", "refused", "paused", "setup-plan", "moves", "undo", "pick", "wallet"].includes(c.k);

export function SCardView({ c }: { c: SCard }) {
  if (isFrame(c)) return <CardView c={c} />;
  switch (c.k) {
    case "tools": return <ToolsLine c={c} />;
    case "refused": return <Refused c={c} />;
    case "paused": return <Paused c={c} />;
    case "setup-plan": return <SetupPlan />;
    case "moves": return <MovesLine c={c} />;
    case "undo": return <UndoLine text={c.text} />;
    case "pick": return <Pick c={c} />;
    case "wallet": return <Wallet c={c} />;
  }
}

/** "The top 10 ran on DataForSEO, Ahrefs, Crawl4AI · $0.05 in all" — opens to each step with its outcome and cost. */
export function ToolsLine({ c }: { c: Extract<SCard, { k: "tools" }> }) {
  const failed = c.steps.some((s) => s.outcome === "failed");
  const [open, setOpen] = useState(c.open ?? failed);
  const tools = [...new Set(c.steps.filter((s) => s.outcome !== "failed" && s.tool !== "GTM Engineers check").map((s) => s.tool))];
  return (
    <div className="flex min-w-0 flex-col gap-1.5 ps-1">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="inline-flex min-h-11 cursor-pointer items-center gap-1 self-start rounded-lg text-start text-body-2-regular text-text-tertiary hover:text-text-secondary lg:min-h-7">
        <span>{tools.length ? t("{value1} ran on {value2} · {value3} in all{value4}", { value1: c.label, value2: tools.join(", "), value3: c.total, value4: failed ? (c.steps.some((x) => x.outcome === "backup") ? t(" · one tool failed, the backup worked") : t(" · one tool failed")) : "" }) : t("{value1} didn't run: {value2} both failed · nothing was charged", { value1: c.label, value2: c.steps.map((x) => x.tool).join(" and ") })}</span>
        {open ? <RiArrowUpSLine className="size-4 shrink-0" aria-hidden /> : <RiArrowDownSLine className="size-4 shrink-0" aria-hidden />}
      </button>
      {open && (
        <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">
          {c.steps.map((s) => (
            <li key={s.step + s.tool} className="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1 border-b border-separator-border py-2 pe-3 last:border-b-0">
              <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{s.step}</span>
              <span className="text-body-2-medium text-text-primary">{s.tool}</span>
              <Status size="sm" tone={s.outcome === "failed" ? "amber" : s.outcome === "backup" ? "neutral" : "neutral"} className="w-[88px] justify-center">{s.outcome === "failed" ? (s.note ?? t("Failed")) : s.outcome === "backup" ? t("Backup") : s.outcome === "skipped" ? t("Skipped") : t("Done")}</Status>
              <span className="w-12 text-end text-body-2-regular text-text-tertiary tabular-nums">{s.cost}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function Refused({ c }: { c: Extract<SCard, { k: "refused" }> }) {
  return (
    <Card title={c.title}>
      <div className="flex flex-col gap-2">
        <Line>{tx(c.line)}</Line>
        <CardActions primary={{ label: c.button }} secondary={[{ label: t("Ask a teammate") }]} />
        <p role="alert" className="text-body-2-regular text-text-secondary">{tx(c.reason)}</p>
      </div>
    </Card>
  );
}

function Paused({ c }: { c: Extract<SCard, { k: "paused" }> }) {
  const [on, setOn] = useState(true);
  return (
    <Card title={c.title} meta={on ? t("Search is paused") : undefined}>
      <div className="flex flex-col gap-2">
        {c.line && <Line>{tx(c.line)}</Line>}
        {on ? <>
          <p className="text-body-2-regular text-text-tertiary">{t("Nothing new starts until you resume. Rankings and AI answers keep being checked.")}</p>
          <CardActions primary={{ label: t("Resume Search"), onClick: () => setOn(false) }} />
        </> : <Done onUndo={() => setOn(true)}>{t("Search is running again")}</Done>}
      </div>
    </Card>
  );
}

function SetupPlan() {
  const rows: [string, string, string][] = [
    ["Search Console", msg("Asked when Rankings or Refresh need it"), msg("Later")],
    [msg("Your AI"), msg("Asked before your first draft"), msg("Later")],
    [msg("Where pages go"), msg("Asked at the first approved draft"), msg("Later")],
  ];
  const [ran, setRan] = useState(false);
  return (
    <Card title={t("Set up Search")} meta={t("3 of 6 done")}>
      <div className="flex flex-col gap-3">
        <ul className="flex flex-col rounded-xl bg-background-secondary-default ps-3">
          {[[t("Site and market"), "fernway.io · United States", "done"], [t("Competitors"), "ironclad.com, juro.com and 3 more", "done"], [t("Buyers"), t("3 ICPs"), "done"], ...rows].map(([textValue, s, st]) => (
            <li key={textValue} className="flex min-h-12 items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{textValue}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>
              {st === "done" ? <Status size="sm" tone="good">{t("Done")}</Status> : <span className="text-body-2-regular text-text-tertiary">{tx(st)}</span>}
            </li>
          ))}
        </ul>
        <Line>{t("Nothing has run yet. The first keyword plan reads your site and 5 competitors and lists what to write next.")}</Line>
        {ran ? <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 motion-safe:animate-spin" aria-hidden />{t("Finding keyword ideas. I'll post here when they're ready.")}</p> : (
          <CardActions primary={{ label: t("Run your first keyword plan"), price: "$0.20", onClick: () => setRan(true) }} secondary={[{ label: t("Not now"), tone: "quiet" }]} />
        )}
      </div>
    </Card>
  );
}

function MovesLine({ c }: { c: Extract<SCard, { k: "moves" }> }) {
  const { openArtifact } = useFrame();
  return <p className="flex flex-wrap items-center gap-x-2 ps-1 text-body-2-regular text-text-tertiary">{c.text}<button type="button" onClick={() => openArtifact(c.open, { expand: true })} className="inline-flex min-h-11 cursor-pointer items-center text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{tx(c.label)}</button></p>;
}

function UndoLine({ text }: { text: string }) {
  const [undone, setUndone] = useState(false);
  return <p className="flex flex-wrap items-center gap-x-2 ps-1 text-body-2-regular text-text-tertiary">{undone ? t("Undone.") : text}{!undone && <button type="button" onClick={() => setUndone(true)} className="inline-flex min-h-11 cursor-pointer items-center text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Undo")}</button>}</p>;
}

function Wallet({ c }: { c: Extract<SCard, { k: "wallet" }> }) {
  const [gone, setGone] = useState(false);
  return (
    <Card tone="stop" label={t("Stopped")} title={c.what ? t("Stopped: {value1}", { value1: c.what }) : t("Not enough in your wallet")}>
      <div className="flex flex-col gap-2">
        <Line>{t("{value1}This needs {value2}; you have {value3}. Nothing was queued or charged.", { value1: c.what ? t("Not enough in your wallet. ") : "", value2: c.need, value3: c.have })}</Line>
        {gone ? <p className="text-body-2-regular text-text-tertiary">{t("Dismissed. It stays in Work › Needs you.")}</p> : (
          <CardActions primary={{ label: t("Add money"), onClick: openAddMoney }} secondary={[{ label: t("Try again"), price: c.need }, { label: t("Dismiss"), tone: "quiet", onClick: () => setGone(true) }]} />
        )}
      </div>
    </Card>
  );
}

function Pick({ c }: { c: Extract<SCard, { k: "pick" }> }) {
  const [v, setV] = useState<string | null>(null);
  return (
    <Card title={c.title}>
      {v ? <Done onUndo={() => setV(null)}>{t("{v} · reading the top 10 for it", { v })}</Done> : (
        <div className="flex flex-col gap-2">
          {c.options.map(([textValue, s]) => (
            <button key={textValue} type="button" onClick={() => setV(textValue)} className="flex min-h-12 cursor-pointer flex-col items-start rounded-xl bg-background-secondary-default px-3 py-2 text-start hover:bg-background-secondary-hover">
              <span className="text-body-medium text-text-primary">{textValue}</span><span className="text-body-2-regular text-text-tertiary">{s}</span>
            </button>
          ))}
        </div>
      )}
    </Card>
  );
}

/* ================================================================ the thread */

type Run = { you: string } | { say: string[]; cards: SCard[]; face?: BlobState; hear?: SCard };
function runs(msgs: SMsg[]): Run[] {
  const out: Run[] = [];
  for (const m of msgs) {
    if ("you" in m) { out.push({ you: m.you }); continue; }
    const cards = [...(m.card ? [m.card] : []), ...(m.cards ?? [])];
    const say = m.say === undefined ? [] : Array.isArray(m.say) ? m.say : [m.say];
    const bare = !say.length && cards.length === 1 && ["hear", "undo", "moves", "tools"].includes(cards[0]!.k);
    if (bare) { out.push({ say: [], cards: [], hear: cards[0] }); continue; }
    const last = out.at(-1);
    if (last && !("you" in last) && !last.hear && !say.length) { last.cards.push(...cards); if (m.face) last.face = m.face; continue; }
    out.push({ say, cards, face: m.face });
  }
  return out;
}

export const GREETING = greetingLine("Sarah");

export function SceneChat({ scene }: { scene: SearchScene }) {
  const scroller = useRef<HTMLDivElement>(null);
  const [input, setInput] = useState("");
  const [typed, setTyped] = useState<SMsg[]>([]);
  const { openArtifact } = useFrame();
  const greet: SMsg[] = scene.greeting === "calm" ? [{ say: greetingLine("Sarah", 2) }]
    : scene.greeting === "fresh" ? [{ say: t("What should we work on?"), card: { k: "suggest", items: [msg("What should I write next?"), msg("Which pages are losing clicks?"), msg("Are we named in AI answers?")] } }]
    : scene.greeting === "none" ? []
    : scene.greeting === "new" ? [{ say: t("{value1} I find what to write; your AI writes it and you approve it.", { value1: greetingLine("Sarah") }) }]
    : scene.greeting === "loading" ? [{ card: { k: "skeleton" } }]
    : [{ say: GREETING }];
  const msgs = [...greet, ...(scene.msgs ?? []), ...typed];
  useEffect(() => {
    const el = scroller.current; if (!el) return;
    const go = () => el.scrollTo({ top: el.scrollHeight });
    go(); const t = [setTimeout(go, 150), setTimeout(go, 600)];
    return () => t.forEach(clearTimeout);
  }, [typed.length]);
  const send = () => {
    const textValue = input.trim(); if (!textValue) return; setInput("");
    // The shared intent router (pattern 8): a clear match opens its view, even in a preview.
    const ask = routeAsk(textValue, "search");
    if (ask.hit?.agent === "search") { setTyped((p) => [...p, { you: textValue }, { say: t("Here's {value1}.", { value1: ask.hit!.label.toLowerCase() }) }]); ask.hit.go(); return; }
    setTyped((p) => [...p, { you: textValue }, { say: t("This is a preview of one state on demo data. Open a new chat to use Search."), card: { k: "closest", flows: ["search.article", "search.keywords", "search.rankings"] } }]);
  };
  return (
    <>
      {scene.role && <div className="w-full px-3 pt-1"><p className="rounded-xl bg-background-tertiary-default px-3 py-2 text-center text-body-2-medium text-text-secondary">{scene.role === "viewer" ? t("Signed in as Priya (view only on Search)") : t("Signed in as Jordan (edit on Search · Sarah approves)")}</p></div>}
      <div className="relative min-h-0 flex-1">
        <div ref={scroller} className="h-full overflow-x-hidden overflow-y-auto">
          <div {...chatLog(t("Search chat"))} className="mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            <DayChip />
            {runs(msgs).map((r, i, rs) => "you" in r ? <UserMsg key={i} text={r.you} /> : r.hear ? <div key={i}><SCardView c={r.hear} /></div> : (
              <AgentMsg key={i} agent={SEARCH_AGENT} face={r.face} text={r.say} actions={r.say.length > 0 && afterYou(rs, i)}>
                {r.cards.length > 0 && <div className="flex flex-col gap-3">{r.cards.map((c, j) => <SCardView key={j} c={c} />)}</div>}
              </AgentMsg>
            ))}
          </div>
        </div>
      </div>
      <PromptBar value={input} onChange={setInput} onSend={send} attachItems={[{ id: "plan", label: t("Upload a plan"), hint: t("A sheet, a document, a link or pasted text"), icon: RiCalendarScheduleLine, onSelect: () => openArtifact("upload") }]} onAttach={(a) => { if (a.file) openArtifact(attach(a.file)); }} offline={scene.offline} />
    </>
  );
}


