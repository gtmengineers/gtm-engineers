"use client";
import { t, tx } from "@/lib/i18n";

// ABM's chat cards (flows.md §0.4, F1–F14): decision (verb + object, one blue button, price beside it), stop, connect,
// flow steps, answer chips, inline picks, needs-you, the website-visits choice, the visitor-tag switch, page thumbnail,
// undo lines. Built from the frame's pieces (Card, Primary, Done, Warn) so ABM looks like every other agent.
import { RiCheckLine, RiCloseCircleLine, RiExternalLinkLine, RiLoader4Line, RiSearchLine } from "@remixicon/react";
import { createContext, useContext, useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { AgentAvatar, NeedsList, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { CardView as FrameCard } from "@/components/agent-frame/cards";
import { Card, Done, Line, Skeleton, ToolLogo, Warn } from "@/components/agent-frame/ui";
import { CHIP } from "@/components/agent-frame/chip";
import { Primary } from "./ui";
import { useNeeds } from "./use-abm";
import dynamic from "next/dynamic";

// Lazy: keeps the old ABM store out of the demo's import chain (live-resolve.tsx does the same).
const LiveOpening = dynamic(() => import("./live-abm").then((m) => m.LiveOpening), { loading: () => <Skeleton rows={1} /> });
const LiveSetupStart = dynamic(() => import("./live-icp-chat").then((m) => m.LiveSetupStart), { loading: () => <Skeleton rows={2} /> });

export type Step = { name: string; price?: string; s?: "done" | "now" | "todo" | "fail" };
type Link = { label: string; href: string };
export type ACard =
  | { k: "decide"; title: string; line?: ReactNode; price?: string; primary?: string; secondary?: string; third?: string; result?: string; state?: "waiting" | "done" | "declined" | "readonly" | "sent" | "disabled"; warn?: string; quote?: string; rows?: [string, string][]; open?: string; expand?: boolean; go?: string; link?: Link; disabledWhy?: string }
  | { k: "stop"; job: string; reason: string; fix: string; fixPrice?: string; alt?: string; altPrice?: string; open?: string }
  | { k: "connect"; tool: string; line?: string; waiting?: string; alt?: string; key?: boolean; signin?: boolean; error?: string }
  | { k: "money"; need?: string; have?: string; why?: string }
  | { k: "flow"; name: string; steps: Step[]; line: string; meta?: string; open?: string; expand?: boolean; primary?: string; go?: string }
  | { k: "steps"; items: [string, "done" | "now" | "todo" | "fail", string?][] }
  | { k: "chips"; items: { label: string; go?: string }[] }
  | { k: "pick"; title?: string; items: { label: string; sub?: string; on?: boolean }[]; primary: string; secondary?: string; result: string; add?: string; search?: boolean; more?: string; go?: string }
  | { k: "needs"; ids?: string[]; more?: number; title?: string }
  | { k: "hear"; text: string }
  | { k: "undo"; text: string }
  | { k: "visits" }
  | { k: "tag" }
  | { k: "thumb"; title: string; line: string; open: string }
  | { k: "suggest"; items: [string, string][] }
  | { k: "skeleton" }
  | { k: "thinking" }
  /** A signed-in company's opening (live-abm.tsx LiveOpening): set up ABM, or what needs you, from its own ABM. */
  | { k: "live" }
  /** A signed-in company's "Set up ABM" (live-icp-chat.tsx): the ICP asked here when there's none, else the panel. */
  | { k: "setup-start" }
  /** An ask's whole answer from the AI, in place (components/agent-frame/ask-reply.tsx). */
  | { k: "node"; node: ReactNode }
  /** One of the frame's cards (e.g. the fix when the AI couldn't answer). */
  | { k: "frame"; c: import("@/components/agent-frame/cards").CardSpec };

/** The thread: a card can post your words and the next step (demo walk), or open a flow by name. */
export type AbmChatApi = { go: (sceneId: string, you?: string) => void; flow: (id: string) => void };
export const AbmChatContext = createContext<AbmChatApi>({ go: () => {}, flow: () => {} });
const useChat = () => useContext(AbmChatContext);

const OPENS = /^(Open|Review|Edit|See|Read|Change|Show|Fix)/;

export function AbmCard({ c }: { c: ACard }) {
  switch (c.k) {
    case "node": return <>{c.node}</>;
    case "frame": return <FrameCard c={c.c} />;
    case "decide": return <Decide c={c} />;
    case "stop": return <Stop c={c} />;
    case "connect": return <Connect c={c} />;
    case "money": return <FrameCard c={{ k: "money", need: c.need, have: c.have, why: c.why }} />;
    case "flow": return <FlowCard c={c} />;
    case "steps": return <StepsBlock c={c} />;
    case "chips": return <Chips c={c} />;
    case "pick": return <Pick c={c} />;
    case "needs": return <Needs c={c} />;
    case "hear": return <p className="ps-1 text-body-2-regular text-text-tertiary">{tx(c.text)}</p>;
    case "undo": return <UndoLine text={tx(c.text)} />;
    case "visits": return <VisitsChoice />;
    case "tag": return <TagSwitch />;
    case "thumb": return <Thumb c={c} />;
    case "suggest": return <Suggest items={c.items} />;
    case "skeleton": return <Skeleton rows={2} />;
    case "thinking": return <Thinking />;
    case "live": return <LiveOpening />;
    case "setup-start": return <LiveSetupStart />;
  }
}

function Decide({ c }: { c: Extract<ACard, { k: "decide" }> }) {
  const { openArtifact } = useFrame();
  const { go } = useChat();
  const [st, setSt] = useState(c.state ?? "waiting");
  const open = () => c.open && openArtifact(c.open, c.expand ? { expand: true } : undefined);
  const press = (label: string, then: "done" | "declined") => {
    if (c.open && OPENS.test(label)) return open();
    setSt(then);
    if (then === "done" && c.go) setTimeout(() => go(c.go!), 350); // ui-timer: a short pause before the next chat step
  };
  return (
    <Card title={tx(c.title)}>
      <div className="flex flex-col gap-2">
        {c.quote && <blockquote className="border-s-2 border-border-button-default ps-3 text-body-regular text-text-primary">“{c.quote.replace(/^“|”$/g, "")}”</blockquote>}
        {c.line && <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>}
        {c.rows && <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2">{c.rows.map(([k, v]) => <div key={k} className="flex gap-3 text-body-2-regular"><dt className="w-28 shrink-0 text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 text-text-primary">{v}</dd></div>)}</dl>}
        {c.warn && <Warn>{tx(c.warn)}</Warn>}
        {st === "done" ? <Done onUndo={() => setSt("waiting")}>{c.result ? tx(c.result) : t("Done")}</Done>
          : st === "declined" ? <Done onUndo={() => setSt("waiting")}>{c.secondary && /^(Keep|Pause|Drop|Skip|No|Not)/.test(c.secondary) ? tx(c.secondary) : t("Not now")}</Done>
          : st === "sent" ? <p className="text-body-2-regular text-text-tertiary">{c.result ? tx(c.result) : t("Sent")}</p>
          : st === "readonly" ? <p className="text-body-2-regular text-text-tertiary">{c.result && tx(c.result)}</p>
          : (
            <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:flex-wrap sm:items-center">
              {c.primary && <Primary label={tx(c.primary)} price={c.price} disabled={st === "disabled"} title={st === "disabled" ? c.disabledWhy : undefined} onClick={() => press(c.primary!, "done")} />}
              {c.secondary && <Primary label={tx(c.secondary)} variant="secondary" onClick={() => press(c.secondary!, "declined")} />}
              {c.third && <Primary label={tx(c.third)} variant="ghost" onClick={() => press(c.third!, "declined")} />}
            </div>
          )}
        {c.link && <a href={c.link.href} target="_blank" rel="noreferrer" className="inline-flex min-h-11 w-fit items-center gap-1 rounded-lg ps-1 text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{tx(c.link.label)}<RiExternalLinkLine className="size-3.5" aria-hidden /></a>}
      </div>
    </Card>
  );
}

function Stop({ c }: { c: Extract<ACard, { k: "stop" }> }) {
  const { openArtifact } = useFrame();
  const [st, setSt] = useState<"open" | "trying" | "gone">("open");
  return (
    <Card tone="stop" label={t("Stopped")} title={<>{t("Stopped: {job}", { job: c.job })}</>}>
      <div className="flex flex-col gap-2">
        <Line>{tx(c.reason)}</Line>
        {st === "open" ? (
          <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:flex-wrap sm:items-center">
            <Primary label={tx(c.fix)} price={c.fixPrice} onClick={() => (c.open ? openArtifact(c.open, { expand: c.open.startsWith("admaker") }) : setSt("trying"))} />
            {c.alt && <Primary label={tx(c.alt)} price={c.altPrice} variant="secondary" onClick={() => setSt("trying")} />}
            <Primary label={t("Dismiss")} variant="ghost" onClick={() => setSt("gone")} />
          </div>
        ) : st === "trying" ? <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 motion-safe:animate-spin" aria-hidden />{t("Running again. I'll post here when it's done.")}</p>
          : <p className="text-body-2-regular text-text-tertiary">{t("Dismissed. It stays in Work › Done this week.")}</p>}
      </div>
    </Card>
  );
}

function Connect({ c }: { c: Extract<ACard, { k: "connect" }> }) {
  const [st, setSt] = useState<"ask" | "done" | "later">("ask");
  if (st === "done") return <Card title={t("{tool} connected", { tool: c.tool })}><Done>{t("Connected (demo) · {value}", { value: c.waiting ? t("the waiting step started") : t("ready") })}</Done></Card>;
  return (
    <Card title={<span className="flex items-center gap-2"><ToolLogo name={c.tool} size={24} />{t("Connect")} {c.tool}</span>} meta={c.waiting}>
      <div className="flex flex-col gap-2">
        {c.line && <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>}
        {c.error && <Warn>{tx(c.error)}</Warn>}
        {c.key && <input aria-label={t("{tool} key", { tool: c.tool })} placeholder={t("Paste your key")} className="h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />}
        {st === "later" ? <p className="text-body-2-regular text-text-tertiary">{t("It waits in Needs you. Connect any time.")}</p> : (
          <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:flex-wrap sm:items-center">
            {c.signin !== false && <Primary label={t("Connect {tool}", { tool: c.tool })} onClick={() => setSt("done")} />}
            {c.key && <Primary label={t("Check and save the key")} variant={c.signin === false ? "primary" : "secondary"} onClick={() => setSt("done")} />}
            {c.alt && <Primary label={tx(c.alt)} variant="secondary" onClick={() => setSt("later")} />}
            <Primary label={t("Later")} variant="ghost" onClick={() => setSt("later")} />
          </div>
        )}
      </div>
    </Card>
  );
}

function StepDot({ s, spin, n }: { s?: Step["s"]; spin?: boolean; n: number }) {
  return (
    <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full text-caption-1-medium tabular-nums",
      s === "done" ? "bg-background-tertiary-default text-text-secondary" : s === "now" ? "bg-accent-500 text-white" : s === "fail" ? "bg-background-tertiary-default text-text-primary" : "bg-background-tertiary-default text-text-tertiary")}>
      {s === "done" ? <RiCheckLine className="size-3.5" aria-hidden /> : s === "fail" ? "!" : s === "now" && spin ? <RiLoader4Line className="size-3.5 motion-safe:animate-spin motion-reduce:animate-none" aria-hidden /> : n}
    </span>
  );
}

function FlowCard({ c }: { c: Extract<ACard, { k: "flow" }> }) {
  const { openArtifact } = useFrame();
  const { go } = useChat();
  const [pressed, setPressed] = useState(false);
  const at = c.steps.findIndex((s) => s.s === "now" || s.s === "fail");
  const spin = /…$/.test(c.line);
  const allDone = c.steps.every((s) => s.s === "done");
  return (
    <Card title={tx(c.name)} meta={c.meta ?? (at >= 0 ? t("Step {step} of {total}", { step: at + 1, total: c.steps.length }) : allDone ? "Done" : undefined)}
      footer={c.primary ? (pressed ? <Done>{t("Started")}</Done> : <Primary label={tx(c.primary)} onClick={() => { setPressed(true); if (c.go) setTimeout(() => go(c.go!, c.primary), 300); /* ui-timer: a short pause before the next chat step */ }} />) : c.open ? <Primary label={t("Open")} variant="secondary" onClick={() => openArtifact(c.open!, c.expand ? { expand: true } : undefined)} /> : undefined}>
      <div className="flex flex-col gap-2">
        <ol className="flex flex-col gap-1.5">
          {c.steps.map((s, i) => (
            <li key={tx(s.name)} aria-current={s.s === "now" ? "step" : undefined} className="flex items-center gap-2">
              <StepDot s={s.s} spin={spin} n={i + 1} />
              <span className={cx("min-w-0 flex-1 text-body-regular", s.s === "now" || s.s === "fail" ? "text-text-primary" : "text-text-secondary")}>{tx(s.name)}</span>
                          </li>
          ))}
        </ol>
        <p className="text-body-2-regular text-text-tertiary">{typeof c.line === "string" ? tx(c.line) : c.line}</p>
      </div>
    </Card>
  );
}

/** "Reading deals ✓ · Grouping ✓ · Counting …": what ABM checked, inline, no card chrome. */
function StepsBlock({ c }: { c: Extract<ACard, { k: "steps" }> }) {
  return (
    <ol className="flex flex-col gap-1.5 rounded-2xl bg-background-primary-default px-4 py-3">
      {c.items.map(([textValue, s], i) => (
        <li key={textValue} className="flex items-center gap-2">
          <StepDot s={s === "todo" ? undefined : s} spin n={i + 1} />
          <span className={cx("min-w-0 flex-1 text-body-regular", s === "now" ? "text-text-primary" : "text-text-secondary")}>{tx(textValue)}</span>
          
        </li>
      ))}
    </ol>
  );
}

function Chips({ c }: { c: Extract<ACard, { k: "chips" }> }) {
  const { go } = useChat();
  const [picked, setPicked] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-2 ps-1 sm:flex-row sm:flex-wrap">
      {c.items.map((it) => (
        <button key={it.label} type="button" disabled={!!picked} onClick={() => { setPicked(it.label); if (it.go) go(it.go, it.label); }}
          className={cx("flex min-h-11 cursor-pointer items-center justify-center rounded-full border px-4 text-body-medium transition-colors disabled:cursor-default lg:min-h-9",
            picked === it.label ? "border-border-button-default bg-background-secondary-hover text-text-primary" : picked ? "border-separator-border bg-background-primary-default text-text-tertiary" : "border-separator-border bg-background-primary-default text-text-primary hover:bg-background-primary-hover")}>
          {it.label}
        </button>
      ))}
    </div>
  );
}

function Pick({ c }: { c: Extract<ACard, { k: "pick" }> }) {
  const { go } = useChat();
  const [on, setOn] = useState(new Set(c.items.filter((i) => i.on).map((i) => i.label)));
  const [q, setQ] = useState("");
  const [st, setSt] = useState<"open" | "done" | "sent">("open");
  const list = c.items.filter((i) => !q || i.label.toLowerCase().includes(q.toLowerCase()));
  return (
    <Card title={c.title ?? t("Pick")}>
      <div className="flex flex-col gap-2">
        {c.search && (
          <label className="flex h-11 items-center gap-2 rounded-xl bg-background-secondary-default px-3 ring-1 ring-transparent focus-within:ring-border-focus-ring lg:h-10">
            <RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden />
            <input aria-label={t("Find a person")} placeholder={t("Find a person")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
          </label>
        )}
        <div className="flex flex-col rounded-xl bg-background-secondary-default ps-3">
          {list.map((i) => (
            <label key={i.label} className="flex min-h-12 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
              <Checkbox aria-label={i.label} isSelected={on.has(i.label)} isDisabled={st !== "open"} onChange={(v) => { const n = new Set(on); if (v) n.add(i.label); else n.delete(i.label); setOn(n); }} />
              <span className="flex min-w-0 flex-col"><span className="text-body-regular text-text-primary">{i.label}</span>{i.sub && <span className="text-body-2-regular text-text-tertiary">{i.sub}</span>}</span>
            </label>
          ))}
          {c.more && <button type="button" className="min-h-11 cursor-pointer py-2 pe-3 text-start text-body-medium text-accent-600 hover:underline">{c.more}</button>}
          {c.add && <button type="button" className="min-h-11 cursor-pointer py-2 pe-3 text-start text-body-medium text-accent-600 hover:underline">+ {c.add}</button>}
        </div>
        {st === "done" ? <Done onUndo={() => setSt("open")}>{c.result}</Done> : st === "sent" ? <p className="text-body-2-regular text-text-tertiary">{t("Sent to Jordan · Waiting for Jordan")}</p> : (
          <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:flex-wrap sm:items-center">
            <Primary label={tx(c.primary)} disabled={!on.size} onClick={() => { setSt("done"); if (c.go) setTimeout(() => go(c.go!), 350); /* ui-timer: a short pause before the next chat step */ }} />
            {c.secondary && <Primary label={tx(c.secondary)} variant="secondary" onClick={() => setSt("sent")} />}
          </div>
        )}
      </div>
    </Card>
  );
}

function Needs({ c }: { c: Extract<ACard, { k: "needs" }> }) {
  const { openArtifact } = useFrame();
  const { go } = useChat();
  // Needs you in ABM (one definition: work that stopped until you approve, pick, pay, connect or decide), from abm.needs.
  const { rows, summary } = useNeeds();
  const NEEDS: Record<string, { title: string; sub: string; primary: string; price?: string; go?: string }> = Object.fromEntries(rows.map((r) => [r.id, r]));
  const all = rows.slice(0, summary?.total ?? 0).map((w) => w.id);
  const ids = (c.ids ?? all).slice(0, 3);
  const more = c.more ?? (summary?.total ?? 0) - ids.length;
  const [gone, setGone] = useState<Set<string>>(new Set());
  // The calm opening: the kit's NeedsList (at most 3 plain rows, title + one button; the rest stay in Work).
  return <NeedsList more={more} onMore={() => openArtifact("work")} rows={ids.filter((id) => NEEDS[id]).map((id) => ({ id, title: NEEDS[id]!.title, done: gone.has(id), button: { label: NEEDS[id]!.primary, price: NEEDS[id]!.price, onClick: () => (NEEDS[id]!.go ? go(NEEDS[id]!.go!, NEEDS[id]!.title) : setGone(new Set([...gone, id]))) } }))} />;
}

function UndoLine({ text }: { text: string }) {
  const [undone, setUndone] = useState(false);
  return (
    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 ps-1">
      <p className={cx("text-body-regular", undone ? "text-text-tertiary line-through" : "text-text-secondary")}>{text}</p>
      {undone ? <span className="text-body-2-regular text-text-tertiary">{t("Undone")}</span> : <Primary label={t("Undo")} variant="ghost" onClick={() => setUndone(true)} />}
    </div>
  );
}

/** F14 step 1: your own tool first; the company tag is optional and priced. */
function VisitsChoice() {
  const { go } = useChat();
  const [st, setSt] = useState<string | null>(null);
  const opts: [string, string, string?, string?][] = [
    [t("Use HubSpot tracking"), t("Connected · companies, and the contacts HubSpot already knows"), undefined, "visits-done"],
    [t("Connect another tool"), t("Leadfeeder, Dealfront, RB2B, Snitcher, or a webhook"), undefined, "visits-fail-key"],
    [t("Switch on a company visitor tag"), t("Which companies visit, never people · charged per company identified, with a monthly cap"), t("$0.25 a company"), "visits-tag"],
    [t("Skip for now"), t("Score uses ads, emails, forms and meetings"), undefined, "visits-off"],
  ];
  return (
    <Card title={t("Count website visits")}>
      <div className="flex flex-col rounded-xl bg-background-secondary-default ps-3">
        {opts.map(([textValue, s, , g], i) => (
          <button key={textValue} type="button" disabled={!!st} onClick={() => { setSt(textValue); if (g) go(g, textValue); }}
            className={cx("flex min-h-[56px] cursor-pointer items-center gap-3 border-b border-separator-border py-2.5 pe-3 text-start last:border-b-0 disabled:cursor-default", st === textValue && "text-accent-600")}>
            <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", st === textValue ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{st === textValue && <span className="size-2 rounded-full bg-white" />}</span>
            <span className="flex min-w-0 flex-1 flex-col"><span className={cx("text-body-medium", i === 0 ? "text-text-primary" : "text-text-primary")}>{textValue}{i === 0 && <span className="ms-2 text-body-2-regular text-text-tertiary">{t("Best")}</span>}</span><span className="text-body-2-regular text-text-tertiary">{tx(s)}</span></span>
            
          </button>
        ))}
      </div>
    </Card>
  );
}

/** F14 step 2 (decided: company-level only, the provider's tag through us, cap required, the customer's yes). */
function TagSwitch() {
  const { go } = useChat();
  const [cap, setCap] = useState("50");
  const [ok, setOk] = useState(false);
  const [st, setSt] = useState<"ask" | "on">("ask");
  const n = Number(cap) || 0;
  return (
    <Card title={t("Switch on company visitor tag")}>
      <div className="flex flex-col gap-3">
        <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular">
          <div className="flex gap-3"><dt className="w-36 shrink-0 text-text-tertiary">{t("Price")}</dt><dd className="text-text-primary">{t("$0.25 a company identified")}</dd></div>
          <div className="flex gap-3"><dt className="w-36 shrink-0 text-text-tertiary">{t("Counted")}</dt><dd className="text-text-primary">{t("Once per company a month; only companies you didn't know")}</dd></div>
          <div className="flex gap-3"><dt className="w-36 shrink-0 text-text-tertiary">{t("Who")}</dt><dd className="text-text-primary">{t("Companies only, never people · EU and UK visitors only with consent")}</dd></div>
        </dl>
        <label className="flex flex-wrap items-center gap-2 text-body-regular text-text-primary">
          {t("Monthly cap")} <span className="flex h-11 items-center rounded-xl bg-background-primary-default px-3 ring-1 ring-inset ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10">$<input aria-label={t("Monthly cap in dollars")} inputMode="numeric" value={cap} onChange={(e) => setCap(e.target.value.replace(/\D/g, ""))} disabled={st === "on"} className="w-14 bg-transparent text-body-medium tabular-nums outline-none" /></span>
          <span className="text-body-2-regular text-text-tertiary">{t("= up to {value} companies a month. Identifying stops at the cap.", { value: Math.floor(n / 0.25) })}</span>
        </label>
        <label className="flex cursor-pointer items-start gap-2 text-body-regular text-text-primary">
          <Checkbox aria-label={t("Our privacy policy covers visitor identification")} isSelected={ok} isDisabled={st === "on"} onChange={setOk} />
          <span>{t("Our privacy policy covers visitor identification")}</span>
        </label>
        {st === "on" ? <Done onUndo={() => setSt("ask")}>{t("On · cap ${n}/month · install next", { n: n })}</Done> : (
          <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:flex-wrap sm:items-center">
            <Primary label={t("Switch on company visitor tag")} price={t("$0.25 a company · cap ${n}/month", { n })} disabled={!ok || !n} title={!ok ? t("Tick the privacy line first") : !n ? t("Set a monthly cap first") : undefined} onClick={() => { setSt("on"); setTimeout(() => go("visits-install"), 400); /* ui-timer: a short pause before the next chat step */ }} />
            <Primary label={t("Use HubSpot tracking instead")} variant="secondary" onClick={() => go("visits-done")} />
          </div>
        )}
      </div>
    </Card>
  );
}

function Thumb({ c }: { c: Extract<ACard, { k: "thumb" }> }) {
  const { openArtifact } = useFrame();
  return (
    <Card title={tx(c.title)} meta={typeof c.line === "string" ? tx(c.line) : c.line}>
      <button type="button" onClick={() => openArtifact(c.open)} className="block w-full cursor-pointer overflow-hidden rounded-xl text-start ring-1 ring-separator-border outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring">
        <MiniPage />
      </button>
      <div className="flex flex-col gap-2 pt-3 sm:flex-row sm:items-center"><Primary label={t("Open the page")} onClick={() => openArtifact(c.open)} /></div>
    </Card>
  );
}

/** A small drawing of Brightwell's page (the real page renders in the editor). */
export function MiniPage({ big = false }: { big?: boolean }) {
  return (
    <div className={cx("flex flex-col gap-2 bg-white p-4 text-[#111]", big ? "min-h-[420px] gap-4 p-5 sm:p-8" : "")} aria-hidden>
      <div className="flex items-center gap-2"><span className="size-4 rounded bg-[#0f3d2e]" /><span className="text-[11px] font-semibold">Fernway</span><span className="ms-auto text-[10px] text-[#555]">for Brightwell Health</span></div>
      <p className={cx("font-semibold leading-tight", big ? "text-[24px] sm:text-[34px]" : "text-[15px]")}>Brightwell: two new hospitals, one contract process</p>
      <p className={cx("text-[#444]", big ? "text-[16px]" : "text-[11px]")}>Pellam&apos;s legal team cut review time from 9 days to 3. Here&apos;s how it would work at Brightwell.</p>
      <div className="flex gap-2"><span className={cx("rounded-md bg-[#0f3d2e] text-white", big ? "px-4 py-2 text-[14px]" : "px-2 py-1 text-[10px]")}>Book 20 minutes with Marcus</span></div>
      <div className={cx("grid gap-2", big ? "grid-cols-1 pt-6 sm:grid-cols-3" : "grid-cols-3 pt-1")}>{["9 → 3 days review", "2 new sites, 1 flow", "Audit-ready"].map((t) => <span key={t} className={cx("rounded-md bg-[#f1f4f2] text-[#0f3d2e]", big ? "p-4 text-[14px]" : "p-1.5 text-[9px]")}>{t}</span>)}</div>
      {big && <>
        <div className="mt-6 grid gap-6 border-t border-[#eee] pt-8 sm:grid-cols-[1fr_2fr]">
          <p className="text-[13px] font-semibold tracking-wide text-[#0f3d2e] uppercase">How Pellam did it</p>
          <div className="flex flex-col gap-3"><p className="text-[20px] leading-7">“We had two hospitals' worth of vendor contracts landing on four lawyers. Fernway gave us one review queue and the renewal dates we'd been missing.”</p><p className="text-[13px] text-[#666]">Head of Legal Operations, Pellam · case study</p></div>
        </div>
        <div className="grid gap-4 border-t border-[#eee] pt-8 sm:grid-cols-3">
          {[["1", "Bring both sites' contracts in", "We read them and find every renewal date."], ["2", "One review flow", "Approvals by contract type, the same at every hospital."], ["3", "Ready for the auditor", "Every change and approval, kept."]].map(([n, t, d]) => <div key={n} className="flex flex-col gap-1"><span className="text-[13px] text-[#0f3d2e]">{n}</span><p className="text-[16px] font-semibold">{t}</p><p className="text-[14px] text-[#555]">{d}</p></div>)}
        </div>
        <div className="flex flex-col gap-2 border-t border-[#eee] pt-8"><p className="text-[18px] font-semibold">Questions Brightwell's team asks</p>{["How long does it take to bring in our contracts?", "Does it work with DocuSign?", "Who at Brightwell would use it every day?"].map((q) => <p key={q} className="border-b border-[#eee] py-2 text-[15px] text-[#333]">{q}</p>)}</div>
      </>}
    </div>
  );
}

/** A fresh chat (calm pass): at most 3 quiet text suggestions, no pictures, no chip rows. Tapping one asks it. */
/** Chips, gone once one is picked. */
function Suggest({ items }: { items: [string, string][] }) {
  const { go } = useChat();
  const [picked, setPicked] = useState(false);
  if (picked) return null;
  return (
    <div className="flex flex-wrap gap-2 ps-1">
      {items.slice(0, 3).map(([textValue, id]) => (
        <button key={textValue} type="button" onClick={() => { setPicked(true); go(id, textValue); }} className={cx(CHIP, "px-3")}>{tx(textValue)}</button>
      ))}
    </div>
  );
}

function Thinking() {
  return (
    <div className="flex items-center gap-2 ps-1 text-body-regular text-text-secondary">
      <RiLoader4Line className="size-4 motion-safe:animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />{t("Thinking…")} <button type="button" className="ms-1 inline-flex min-h-11 cursor-pointer items-center gap-1 text-body-2-medium text-text-tertiary hover:text-text-secondary lg:min-h-0"><RiCloseCircleLine className="size-4" aria-hidden />{t("Stop")}</button>
    </div>
  );
}

export { AgentAvatar };
