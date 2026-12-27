"use client";
import { t, tx, tn, msg } from "@/lib/i18n";
// Outbound's thread cards (phase-a/outbound/flows.md §0, §2): decision cards D1–D21 with the price beside one blue
// button, the "connect later" card (CL), the flow card that follows a job, Needs you, picture cards, chips, pick-one,
// small previews. The frame's own stop / connect / add-money cards pass through unchanged. Buttons change the card in
// place (done / not now / sent / undo) and can post the next step of the flow into the thread, so every flow clicks
// through end to end on demo data.
import { liveCompany } from "@/components/agent-frame/frame-api";
import { RiArrowRightSLine, RiCheckLine, RiDownload2Line, RiFileCopyLine, RiLoader4Line, RiStopCircleLine } from "@remixicon/react";
import { createContext, useContext, useState, type ReactNode } from "react";
import { allIntents, NeedsList, useFrame, useView, type BlobState } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { CardView, type CardSpec } from "@/components/agent-frame/cards";
import { Bar, Card, Done, Line, Warn } from "@/components/agent-frame/ui";
import { Primary, Suggest } from "./ui";

export type OStep = { name: string; price?: string; s?: "done" | "now" | "fail" };
export type Msg = { you: string } | { say?: string | string[]; card?: OC; face?: BlobState };

export type OC =
  | {
      k: "d"; title: string; line?: ReactNode; meta?: string; price?: string; primary?: string; secondary?: string; third?: string;
      result?: string; state?: "waiting" | "done" | "declined" | "readonly" | "sent" | "disabled";
      /** Why the primary is off (shown as words, never a silent grey button). */
      reason?: string; warn?: string; rows?: [string, string][];
      /** Artifact the Open/Review/Edit buttons open. */
      open?: string; expand?: boolean;
      /** Messages the thread gets when the primary is pressed (the next step of the flow). */
      then?: Msg[]; tone?: "stop" | "cl";
      sample?: { to: string; subject: string; body: string };
      /** A bold total for spends over $5 (one card, no second dialog). */
      big?: string;
    }
  | { k: "cl"; title: string; line: string; count: number; what?: string; instantly?: boolean }
  | { k: "flow"; name: string; steps: OStep[]; line?: string; meta?: string; open?: string; run?: [number, number]; stop?: boolean }
  | { k: "hear"; text: string; undo?: boolean }
  | { k: "needs"; ids?: string[]; empty?: boolean }
  | { k: "pics" }
  | { k: "chips"; ids: string[]; line?: string }
  | { k: "closest"; ids: string[] }
  /** "Did you mean:" — the shared router's closest intents; tapping one runs it. */
  | { k: "intents"; ids: string[] }
  | { k: "pick"; title: string; line?: string; options: { label: string; meta?: string; on?: boolean }[]; primary: string; price?: string; multi?: boolean; then?: Msg[]; secondary?: string; result?: string }
  | { k: "input"; title: string; placeholder: string; value?: string; primary: string; price?: string; then?: Msg[] }
  | { k: "thinking"; text: string }
  | { k: "banner"; text: string; action: string }
  | { k: "frame"; c: CardSpec }
  /** An ask's whole answer from the AI, in place (components/agent-frame/ask-reply.tsx). */
  | { k: "node"; node: ReactNode };

/** The chat gives cards a way to post the next step (and to start a flow from a picture card or chip). */
export const ChatCtx = createContext<{ push: (m: Msg[]) => void; start: (flowId: string) => void; ask?: (text: string) => void }>({ push: () => {}, start: () => {} });

const OPEN_RE = /^(Open|Review|Edit|See|Answer|Show|Check the|Change)/;

export function OCard({ c }: { c: OC }) {
  switch (c.k) {
    case "d": return <Decide c={c} />;
    case "cl": return <ConnectLater c={c} />;
    case "flow": return <FlowCard c={c} />;
    case "hear": return <Hear c={c} />;
    case "needs": return <Needs c={c} />;
    case "pics": return <Pictures />;
    case "node": return <>{c.node}</>;
    case "chips": return <Chips ids={c.ids} line={c.line} />;
    case "closest": return <Closest ids={c.ids} />;
    case "intents": { const list = allIntents().filter((i) => c.ids.includes(i.id)); return <Suggest items={list.map((i) => `${i.label}${i.sub ? ` · ${i.sub}` : ""}`)} onPick={(t) => list.find((i) => t.startsWith(i.label))?.go()} />; }
    case "pick": return <Pick c={c} />;
    case "input": return <InputCard c={c} />;
    case "thinking": return <p className="flex items-center gap-2 ps-1 text-body-regular text-text-secondary"><RiLoader4Line className="size-4 motion-safe:animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />{c.text}</p>;
    case "banner": return <PausedBanner text={c.text} action={c.action} />;
    case "frame": {
      // The frame's stop / connect cards, drawn with Outbound's compact buttons (the phone pattern).
      const f = c.c;
      if (f.k === "stop") return <Decide c={{ k: "d", tone: "stop", title: t("Stopped: {job}", { job: f.job }), line: f.reason, primary: f.fix, price: f.fixPrice, secondary: f.alt, third: msg("Dismiss"), result: t("Running again. I'll post here when it's done.") }} />;
      if (f.k === "connect") return <Decide c={{ k: "d", title: t("Connect {tool}", { tool: f.tool }), meta: f.waiting, line: f.line, warn: f.error, primary: f.signin === false ? t("Paste your {value1} API key", { value1: f.tool }) : t("Sign in with {value1}", { value1: f.tool }), secondary: f.key && f.signin !== false ? msg("Paste an API key") : undefined, third: msg("Later"), result: t("{value1} connected · the waiting step started", { value1: f.tool }) }} />;
      return <CardView c={f} />;
    }
  }
}

function Decide({ c }: { c: Extract<OC, { k: "d" }> }) {
  const { openArtifact } = useFrame();
  const { push } = useContext(ChatCtx);
  const [st, setSt] = useState(c.state ?? "waiting");
  const [note, setNote] = useState<string>();
  const press = (label: string, primary: boolean) => {
    if (c.open && OPEN_RE.test(label)) { openArtifact(c.open, c.expand ? { expand: true } : undefined); return; }
    const ask = label.match(/^Ask (\w+)/);
    if (ask && ask[1] !== "for" && ask[1] !== "our") { setNote(t("Sent to {value} by email. They can approve from the link. Waiting for {value2} since 10:12.", { value: ask[1], value2: ask[1] })); setSt("sent"); return; }
    if (!primary && /^(Not now|Later|Cancel|Keep|Skip|Leave|No|Dismiss)/.test(label)) { setSt("declined"); setNote(label === "Dismiss" ? t("Dismissed. It stays in Activity.") : label === "Cancel" ? t("Canceled") : label.startsWith("Keep") || label.startsWith("Leave") ? label : t("Not now")); return; }
    setNote(primary ? c.result : label); setSt("done");
    if (primary && c.then) push(c.then);
  };
  return (
    <Card title={tx(c.title)} meta={c.meta ? tx(c.meta) : undefined} tone={c.tone === "stop" ? "stop" : undefined}>
      <div className="flex flex-col gap-2">
        {c.line && <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>}
        {c.rows && <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2">{c.rows.map(([k, v]) => <div key={k} className="flex gap-3 text-body-2-regular"><dt className="w-32 shrink-0 text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 text-text-primary tabular-nums">{v}</dd></div>)}</dl>}
        {c.sample && <Sample s={c.sample} />}
        {c.warn && <Warn>{tx(c.warn)}</Warn>}
        {c.big && <p className="text-body-2-regular text-text-secondary">{t("That's more than $5. You can stop it any time; nothing is charged for rows that didn't run.")}</p>}
        {st === "done" ? <Done onUndo={() => setSt("waiting")}>{note ?? t("Done")}</Done>
          : st === "declined" ? <Done onUndo={() => setSt("waiting")}>{note ?? t("Not now")}</Done>
          : st === "sent" ? <p className="text-body-2-regular text-text-tertiary">{note ?? c.result}</p>
          : st === "readonly" ? <p className="text-body-2-regular text-text-tertiary">{c.result ?? "Sarah decides this"}</p>
          : (
            <>
              {st === "disabled" && c.reason && <p className="text-body-2-regular text-text-secondary">{tx(c.reason)}</p>}
              <div className="flex flex-wrap items-center gap-2 pt-1">
                {c.primary && <Primary label={tx(c.primary)} price={c.price} variant={/^(Delete|Remove|Disconnect)/.test(c.primary) ? "danger" : "primary"} disabled={st === "disabled"} title={st === "disabled" ? c.reason : undefined} onClick={() => press(c.primary!, true)} />}
                {c.secondary && <Primary label={tx(c.secondary)} variant="secondary" onClick={() => press(c.secondary!, false)} />}
                {c.third && <Primary label={tx(c.third)} variant="ghost" onClick={() => press(c.third!, false)} />}
              </div>
            </>
          )}
      </div>
    </Card>
  );
}

/** The first email of a batch, shown on the D3 card (Q2: one card, page through the rest in Drafts). */
function Sample({ s }: { s: { to: string; subject: string; body: string } }) {
  return (
    <div className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2.5">
      <p className="text-body-2-regular text-text-tertiary">{t("To {value1}", { value1: s.to })}</p>
      <p className="text-body-medium text-text-primary">{s.subject}</p>
      <p className="line-clamp-3 text-body-2-regular whitespace-pre-line text-text-secondary">{s.body}</p>
    </div>
  );
}

/** CL: a step whose tool is "coming soon". Never a dead button, never counted as Needs you. Q1 (B):
 *  Instantly users can paste their own key meanwhile; everyone can download the approved rows. */
function ConnectLater({ c }: { c: Extract<OC, { k: "cl" }> }) {
  const [st, setSt] = useState<"open" | "csv" | "copied" | "tell" | "key">("open");
  return (
    <Card title={tx(c.title)} meta="Coming soon">
      <div className="flex flex-col gap-2">
        <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>
        {st === "csv" ? <Done onUndo={() => setSt("open")}>{tn(c.count, "Downloaded legal-ops-q1-approved.csv · {count} row", "Downloaded legal-ops-q1-approved.csv · {count} rows")}</Done>
          : st === "copied" ? <Done onUndo={() => setSt("open")}>{tn(c.count, "Copied {count} row", "Copied {count} rows")}</Done>
          : st === "tell" ? <p className="text-body-2-regular text-text-tertiary">{t("We'll tell you here and by email when it's ready. They wait in Work › Waiting.")}</p>
          : st === "key" ? (
            <div className="flex flex-col gap-2 rounded-xl bg-background-secondary-default p-3">
              <label className="text-body-2-medium text-text-secondary" htmlFor="ik">{t("Instantly API key")}</label>
              <input id="ik" placeholder={t("Paste your key")} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
              <p className="text-body-2-regular text-text-tertiary">{t("Instantly › Settings › Integrations › API. Free from us; your Instantly plan sends.")}</p>
              <div className="flex flex-wrap items-center gap-2"><Primary label={t("Save key")} onClick={() => setSt("open")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setSt("open")} /></div>
            </div>
          ) : (
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <Primary label={t("Download the {count} as CSV", { count: c.count })} onClick={() => setSt("csv")} />
              {c.instantly && <Primary label={t("Use my Instantly key")} variant="secondary" onClick={() => setSt("key")} />}
              <Primary label={t("Copy rows")} variant={c.instantly ? "ghost" : "secondary"} onClick={() => setSt("copied")} />
              <Primary label={t("Tell me when it's ready")} variant="ghost" onClick={() => setSt("tell")} />
            </div>
          )}
      </div>
    </Card>
  );
}

/** One card per job: name, numbered steps, current one highlighted, price beside paid steps, the running line + Stop. */
function FlowCard({ c }: { c: Extract<OC, { k: "flow" }> }) {
  const { openArtifact } = useFrame();
  const [stopped, setStopped] = useState(false);
  const at = c.steps.findIndex((s) => s.s === "now" || s.s === "fail");
  const busy = !!c.run || /…$/.test(c.line ?? "");
  return (
    <Card title={c.name} meta={c.meta ?? (at >= 0 ? t("Step {value1} of {value2}", { value1: at + 1, value2: c.steps.length }) : c.steps.every((s) => s.s === "done") ? "Done" : undefined)}>
      <div className="flex flex-col gap-2">
        <ol className="flex flex-col gap-1">
          {c.steps.map((s, i) => (
            <li key={s.name} className="flex min-h-7 items-center gap-2">
              <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full text-caption-1-medium tabular-nums",
                s.s === "done" ? "bg-background-tertiary-default text-text-tertiary" : s.s === "now" ? "bg-background-tertiary-hover font-medium text-text-primary" : s.s === "fail" ? "bg-background-tertiary-hover text-text-primary" : "bg-background-tertiary-default text-text-tertiary")}>
                {s.s === "done" ? <RiCheckLine className="size-3.5" aria-hidden /> : s.s === "fail" ? "!" : s.s === "now" && busy && !stopped ? <RiLoader4Line className="size-3.5 motion-safe:animate-spin motion-reduce:animate-none" aria-hidden /> : i + 1}
              </span>
              <span className={cx("min-w-0 flex-1 text-body-regular", s.s === "now" || s.s === "fail" ? "text-text-primary" : "text-text-secondary")}>{tx(s.name)}</span>
              
            </li>
          ))}
        </ol>
        {c.run && !stopped && <Bar value={c.run[0]} max={c.run[1]} />}
        {stopped ? <p className="text-body-2-regular text-text-secondary">{t("Stopped. Nothing is charged for the rows that didn't run.")}</p> : c.line && <p className="text-body-2-regular text-text-tertiary">{typeof c.line === "string" ? tx(c.line) : c.line}</p>}
        {(c.stop || c.open) && !stopped && (
          <div className="flex flex-wrap items-center gap-2 pt-0.5">
            {c.open && <Primary label={t("Open")} variant="secondary" onClick={() => openArtifact(c.open!)} />}
            {c.stop && <button type="button" onClick={() => setStopped(true)} className="flex min-h-11 cursor-pointer items-center justify-center gap-1.5 rounded-lg px-2 text-body-2-medium text-text-secondary hover:bg-background-secondary-hover sm:min-h-8"><RiStopCircleLine className="size-4" aria-hidden />{t("Stop")}</button>}
          </div>
        )}
      </div>
    </Card>
  );
}

function Hear({ c }: { c: Extract<OC, { k: "hear" }> }) {
  const [undone, setUndone] = useState(false);
  return (
    <p className="flex flex-wrap items-center gap-x-2 ps-1 text-body-2-regular text-text-tertiary">
      <span>{undone ? t("Undone.") : c.text}</span>
      {c.undo && !undone && <button type="button" onClick={() => setUndone(true)} className="min-h-11 cursor-pointer text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Undo")}</button>}
    </p>
  );
}

/** Needs you, Outbound only (flows.md §0): per job, top 3, "+N in Work". */
function Needs({ c }: { c: Extract<OC, { k: "needs" }> }) {
  const { openArtifact } = useFrame();
  const all = (useView("outbound.work").data?.rows ?? []).filter((w) => w.group === "needs");
  const items = c.ids ? all.filter((w) => c.ids!.includes(w.id)) : all;
  const [gone, setGone] = useState<Set<string>>(new Set());
  if (c.empty) return <p className="ps-1 text-body-regular text-text-tertiary">{t("Nothing needs you. 2 jobs are running.")}</p>;
  // The kit's calm Needs you: at most 3 rows of title + one button, then "N more in Work".
  return <NeedsList onMore={() => openArtifact("work")} rows={items.map((w) => ({
    id: w.id, title: w.title, done: gone.has(w.id),
    button: w.action ? { label: w.action, price: w.price, onClick: () => (w.open && /^(Open|Answer)/.test(w.action!) ? openArtifact(w.open) : setGone(new Set([...gone, w.id]))) } : undefined,
  }))} />;
}

/** A fresh chat (calm pass): 3 quiet text suggestions; tapping one asks it. No pictures, no chip rows. */
function Pictures() {
  const { start, ask } = useContext(ChatCtx);
  // A real company: its own words, never the demo's ("Find heads of legal ops", "Mid-size carriers"); the question goes
  // to its AI.
  const asks: [string, string][] = liveCompany() ? [[t("Find people who fit our ICP"), "find"], [t("Write a campaign"), "campaign"], [t("How is outbound doing?"), "ask"]]
    : [["Find heads of legal ops", "find"], ["Write a campaign for Mid-size carriers", "campaign"], ["How is outbound doing?", "results"]];
  return <Suggest items={asks.map(([textValue]) => textValue)} onPick={(x) => { const id = asks.find(([y]) => y === x)![1]; if (id === "ask" && ask) ask(x); else start(id); }} />;
}

function Chips({ ids, line }: { ids: string[]; line?: string }) {
  const { push } = useContext(ChatCtx);
  return (
    <div className="flex flex-col gap-1">
      {line && <p className="ps-1 text-body-2-regular text-text-tertiary">{line}</p>}
      <Suggest items={ids} onPick={(textValue) => push([{ you: textValue }, { say: t("Got it. The next step uses what you picked.") }])} />
    </div>
  );
}

function Closest({ ids }: { ids: string[] }) {
  const { start } = useContext(ChatCtx);
  const flows = useView("outbound.flows").data?.rows ?? [];
  return (
    <div className="flex flex-col overflow-hidden rounded-2xl bg-background-primary-default">
      {ids.map((id) => { const f = flows.find((x) => x.id === id); if (!f) return null; return (
        <button key={id} type="button" onClick={() => start(id)} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border px-4 py-2.5 text-start last:border-b-0 hover:bg-background-secondary-hover/50">
          <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{f.name}</span><span className="text-body-2-regular text-text-tertiary">{f.line}</span></span>
          <RiArrowRightSLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
        </button>
      ); })}
    </div>
  );
}

/** D15 Pick one (or several): rows with a tick, one primary. */
function Pick({ c }: { c: Extract<OC, { k: "pick" }> }) {
  const { push } = useContext(ChatCtx);
  const [on, setOn] = useState<Set<number>>(new Set(c.options.map((o, i) => (o.on ? i : -1)).filter((i) => i >= 0)));
  const [done, setDone] = useState(false);
  const toggle = (i: number) => setOn((p) => { const n = c.multi ? new Set(p) : new Set<number>(); if (p.has(i) && c.multi) n.delete(i); else n.add(i); return n; });
  return (
    <Card title={tx(c.title)} meta={c.multi ? t("{value1} picked", { value1: on.size }) : undefined}>
      <div className="flex flex-col gap-2">
        {c.line && <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>}
        <div role={c.multi ? "group" : "radiogroup"} aria-label={tx(c.title)} className="flex flex-col overflow-hidden rounded-xl bg-background-secondary-default">
          {c.options.map((o, i) => (
            <button key={o.label} type="button" role={c.multi ? "checkbox" : "radio"} aria-checked={on.has(i)} disabled={done} onClick={() => toggle(i)}
              className={cx("flex min-h-12 cursor-pointer items-center gap-3 border-b border-separator-border px-3 py-2 text-start last:border-b-0", on.has(i) && "bg-background-secondary-hover")}>
              <span className={cx("flex size-5 shrink-0 items-center justify-center ring-1 ring-inset", c.multi ? "rounded-md" : "rounded-full", on.has(i) ? "bg-accent-500 text-white ring-accent-500" : "bg-background-primary-default ring-border-button-default")}>{on.has(i) && <RiCheckLine className="size-3.5" aria-hidden />}</span>
              <span className="min-w-0 flex-1 text-body-regular text-text-primary">{o.label}</span>
              {o.meta && !/\$/.test(o.meta) && <span className="shrink-0 text-body-2-regular text-text-tertiary tabular-nums">{o.meta}</span>}
            </button>
          ))}
        </div>
        {done ? <Done onUndo={() => setDone(false)}>{c.result ?? t("{primary} · done", { primary: c.primary })}</Done> : (
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <Primary label={tx(c.primary)} price={c.price} disabled={!on.size} title={!on.size ? t("Pick at least one") : undefined} onClick={() => { setDone(true); if (c.then) push(c.then); }} />
            {c.secondary && <Primary label={tx(c.secondary)} variant="ghost" onClick={() => setDone(true)} />}
          </div>
        )}
      </div>
    </Card>
  );
}

function InputCard({ c }: { c: Extract<OC, { k: "input" }> }) {
  const { push } = useContext(ChatCtx);
  const [v, setV] = useState(c.value ?? "");
  const [done, setDone] = useState(false);
  return (
    <Card title={tx(c.title)}>
      {done ? <Done onUndo={() => setDone(false)}>{liveCompany() ? t("Got {value}", { value: v || c.placeholder }) : t("Reading {value}…", { value: v || c.placeholder })}</Done> : (
        <form className="flex flex-wrap items-center gap-2" onSubmit={(e) => { e.preventDefault(); setDone(true); if (c.then) push(c.then); }}>
          <input aria-label={tx(c.title)} value={v} onChange={(e) => setV(e.target.value)} placeholder={c.placeholder} className="h-11 min-w-0 flex-1 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring sm:h-10" />
          <Primary label={tx(c.primary)} price={c.price} onClick={() => { setDone(true); if (c.then) push(c.then); }} />
        </form>
      )}
    </Card>
  );
}

function PausedBanner({ text, action }: { text: string; action: string }) {
  const [on, setOn] = useState(true);
  return on ? (
    <div className="flex flex-col gap-2"><Warn>{text}</Warn><div><Primary label={action} variant="secondary" onClick={() => setOn(false)} /></div></div>
  ) : <Card title={t("Outbound is running again")}><Done>{t("2 plays and 1 schedule resumed")}</Done></Card>;
}

/** Small "Download / Copy" pair used inside panels. */
export function ExportButtons({ n }: { n: number }) {
  const [st, setSt] = useState<string>();
  return st ? <Done onUndo={() => setSt(undefined)}>{st}</Done> : (
    <div className="flex flex-wrap items-center gap-2">
      <button type="button" onClick={() => setSt(tn(n, "Downloaded {count} row", "Downloaded {count} rows"))} className="flex min-h-11 cursor-pointer items-center gap-1.5 rounded-lg px-2 text-body-2-medium text-text-secondary hover:bg-background-secondary-hover sm:min-h-8"><RiDownload2Line className="size-4" aria-hidden />{t("Download CSV")}</button>
      <button type="button" onClick={() => setSt(tn(n, "Copied {count} row", "Copied {count} rows"))} className="flex min-h-11 cursor-pointer items-center gap-1.5 rounded-lg px-2 text-body-2-medium text-text-secondary hover:bg-background-secondary-hover sm:min-h-8"><RiFileCopyLine className="size-4" aria-hidden />{t("Copy rows")}</button>
    </div>
  );
}
