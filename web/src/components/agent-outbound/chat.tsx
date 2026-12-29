"use client";
import { noPictures } from "@/components/agent-frame/attach";
import { useHandedAsk } from "@/components/agent-frame/suggestions-panel";
import { useChatOwner } from "@/components/agent-frame/owner";
import { LoadEarlier } from "@/components/agent-frame/chat";
import { openingThenSaved, turnsOf } from "@/components/agent-frame/ask";
import { msg, t } from "@/lib/i18n";
import { RiFileList3Line, RiUserForbidLine } from "@remixicon/react";
// The Outbound chat: greeting by situation, the scene's messages, then whatever you type or start (picture cards,
// chips, Run a flow ▾, the Flows panel). Typed words route to Outbound's flows on demo data; anything else gets the 3
// closest flows. One composer: Asks before spending · spent today · Run a flow ▾ · mic · send.
import { useAgentInbox, useArrivalSlots } from "@/components/agent-frame/inbox";
import { Fragment, useEffect, useRef, useState } from "react";
import { AgentMsg, afterYou, chatLog, DayChip, EmptyChat, greetingLine, PromptBar, routeAsk, UserMsg, type AgentDef, type Attached, type AttachItem, type BlobState, useDraft, useKeptScroll, useFollow, useView } from "@/components/agent-ui/kit";
import { emptyFor } from "@/components/agent-frame/registry";
import { liveCompany, session } from "@/components/agent-frame/frame-api";
import { ChatCtx, OCard, type Msg, type OC } from "./cards";
import { asksLive, restoreIfUntouched, slashCommand, useAskMessages } from "@/components/agent-frame/ask-reply";
import { FLOW_START, startMsgs, type ObScene } from "./scenes";

/** Outbound's own item in the "+" menu, after the kit's file / spreadsheet / picture. */
const ATTACH: AttachItem[] = [
  { id: "import", label: msg("Import a list (CSV)"), hint: msg("Becomes a list · up to 50,000 rows"), icon: RiFileList3Line, accept: ".csv,.xls,.xlsx,text/csv" },
  { id: "customers", label: msg("Upload your customers"), hint: msg("Never contact · CSV or Excel"), icon: RiUserForbidLine, accept: ".csv,.xls,.xlsx,text/csv" },
];

const OUTBOUND: AgentDef = { id: "outbound", name: "Outbound", tint: "purple", href: "/agent/outbound", preview: "" };

type Run = { you: string } | { say: string[]; cards: OC[]; face?: BlobState; hear?: OC };
function runs(msgs: Msg[]): Run[] {
  const out: Run[] = [];
  for (const m of msgs) {
    if ("you" in m) { out.push({ you: m.you }); continue; }
    if ((m.card?.k === "hear" || m.card?.k === "banner") && !m.say) { out.push({ say: [], cards: [], hear: m.card }); continue; }
    const say = m.say === undefined ? [] : Array.isArray(m.say) ? m.say : [m.say];
    out.push({ say, cards: m.card ? [m.card] : [], face: m.face });
  }
  return out;
}

/** Greeting by situation (calm pass): one short sentence; at most 3 rows; numbers live in Results. */
export function greeting(kind: ObScene["greeting"], role?: ObScene["role"], needs?: number, first = "", site = ""): Msg[] {
  if (role === "rep") return [{ say: greetingLine("Jordan") }];
  switch (kind ?? "home") {
    case "none": return [];
    case "loading": return [{ card: { k: "frame", c: { k: "skeleton" } } }, { card: { k: "hear", text: t("Still loading…") } }];
    case "first": return [{ say: t("I'm Outbound. What's your website?"), card: { k: "input", title: t("Your website"), placeholder: "fernway.io", value: "fernway.io", primary: msg("Read my site"), then: startMsgs("setup") } }];
    // A new chat opens with one line, no suggestion chips.
    case "new": return [{ say: `${greetingLine(first)} ${t("What should we work on?")}` }];
    case "before": return [{ say: t("{value1} Legal ops Q1 is ready for a campaign.", { value1: greetingLine(first) }), card: { k: "d", title: "Write a campaign for Legal ops Q1", line: t("Your AI writes the plan first; you approve it before any email is written."), primary: msg("Write a campaign"), third: msg("Not now"), then: FLOW_START.campaign } }];
    case "short": return [{ say: greetingLine(first) }];
    // Nothing waiting (a new company): the first jobs, never a bare hello with no next step.
    // The website is known already (the Chief's set-up read it): don't ask it again.
    default: return needs !== 0 ? [{ say: greetingLine(first, needs ?? 0), card: { k: "needs" } }] : site ? [{ say: t("{value1} Who should we reach first?", { value1: greetingLine(first) }), card: { k: "d", title: t("Set up Outbound"), line: t("Who to reach, your mailbox and what to send. I'll start from {site}.", { site }), primary: msg("Set up Outbound"), then: startMsgs("setup") } }] : [{ say: t("{value1} What's your website?", { value1: greetingLine(first) }), card: { k: "input", title: t("Your website"), placeholder: "yourcompany.com", value: site, primary: msg("Read my site"), then: startMsgs("setup") } }];
  }
}

/** Typed words → a flow (demo). Order matters: specific before general. */
const ROUTES: [RegExp, string][] = [
  [/set ?up|onboard/, "setup"], [/plan (a |my )?list|niche|ai list|build a (lead )?list/, "plan"], [/import|csv|excel|upload|paste/, "import"],
  [/post|engag|hiring|luma|event|maps|local|google results|ads library|source/, "source"], [/email|decision maker|waterfall/, "emails"],
  [/enrich|tech stack|column|first line/, "enrich"], [/segment|split|list score/, "segments"], [/account|people|record/, "records"],
  [/my lists|lists|rename|trash|export|template/, "lists"], [/saved|recipe/, "saved"], [/campaign|sequence|write/, "campaign"],
  [/review|draft|approve/, "review"], [/build a play|can you build|ask for a play/, "ask-play"], [/play|every (monday|week|day)|signal/, "play"],
  [/repl/, "replies"], [/meeting|booked|calendly/, "meetings"], [/result|doing|reply rate|how is/, "results"], [/mailbox|domain|warm|deliverab|sending/, "sending"],
  [/what can|autonomy|by itself|pause outbound/, "autonomy"], [/how many|which|who has/, "ask"], [/find|lead|heads? of|vp|director|companies/, "find"],
];
function route(text: string): Msg[] {
  const textValue = text.toLowerCase();
  if (/^(hi|hello|hey|thanks|thank you)\b/.test(textValue)) return [{ you: text }, { say: t("{value1} Tell me who you want to reach, or start one of these:", { value1: greetingLine(session().me.first) }), card: { k: "closest", ids: ["find", "plan", "play"] } }];
  // A view by name ("lists", "campaigns", "replies", "results") opens that view from the header menu.
  const view = routeAsk(text, "outbound").hit;
  if (view?.id.startsWith("outbound:view:")) { setTimeout(() => view.go(), 0); /* ui-timer: navigate after this message renders */ return [{ you: text }, { say: t("Here are your {value1}.", { value1: view.label.toLowerCase() }) }]; }
  // An ask that is exactly one of the router's phrases ("test a second offer") goes there before the keyword routes.
  if (view && !view.id.startsWith("flow:") && [view.label, ...view.phrases].some((x) => x.toLowerCase() === textValue.trim())) { const h = view; setTimeout(() => h.go(), 0); /* ui-timer: navigate after this message renders */ return [{ you: text }, { say: t("Opening {value1}.", { value1: h.label }) }]; }
  const hit = ROUTES.find(([re]) => re.test(textValue));
  if (hit) return [{ you: text }, ...startMsgs(hit[1])];
  // Anything else: the shared intent router (pattern 8). A clear match runs; otherwise "Did you mean" with 3 closest.
  const routed = routeAsk(text, "outbound");
  if (routed.hit) { const h = routed.hit; setTimeout(() => h.go(), 0); /* ui-timer: navigate after this message renders */ return [{ you: text }, { say: t("Opening {value1}.", { value1: h.label }) }]; }
  return [{ you: text }, { say: t("Did you mean:"), card: { k: "intents", ids: routed.closest.map((i) => i.id) } }];
}

export function ObChat({ scene, offline, fresh = false }: { scene?: ObScene; offline?: boolean; /** New chat: a new chat on the server (else the one kept for this company and person). */ fresh?: boolean }) {
  // A new chat: the kit's centred empty state until the first message.
  const empty = scene?.greeting === "new";
  const [typed, setTyped] = useState<Msg[]>([]);
  const [input, setInput] = useDraft("outbound"); // kept per agent while you visit others
  const inputRef = useRef(input); inputRef.current = input;
  const scroller = useRef<HTMLDivElement>(null);
  useKeptScroll(`chat:${"outbound"}`, scroller);
  // Needs-you count and the flow catalog come from the data (one source per number).
  const needs = useView("outbound.work").data?.summary.needs;
  const flows = useView("outbound.flows").data?.rows;
  useView("outbound.icps"); // the company's saved ICPs: set-up and Find leads read them
  const obFlow = (id: string) => flows?.find((f) => f.id === id);
  const who = useView("frame.session").data?.summary; const first = who?.me.first ?? "";
  const asks = useAskMessages<Msg>("outbound", fresh);
  // Another chat opened (Past chats): its own messages, not this one's.
  const shownChat = useRef(asks.chatId);
  useEffect(() => { if (shownChat.current !== asks.chatId) { shownChat.current = asks.chatId; setTyped([]); } }, [asks.chatId]);
  // The chat's saved messages (leaving Outbound and coming back shows the same chat, its answers' Stop, Approve, Continue).
  const saved = asks.history.map((l): Msg => ("node" in l ? { card: { k: "node", node: l.node } } : l));
  // An ask's placeholder shows the AI's whole answer in place (words as they come, Stop, Approve, Continue).
  const shown = asks.unsaved(typed).map((m): Msg => { const node = "you" in m ? undefined : asks.reply(m); return node === undefined ? m : { card: { k: "node", node } }; });
  // Sends of this chat kept from before a reload or restart, until the server has them.
  shown.push(...asks.restored.map((l): Msg => ("node" in l ? { card: { k: "node", node: l.node } } : l)));
  const inbox = useAgentInbox("outbound", () => scroller.current?.scrollTo({ top: scroller.current.scrollHeight }));
  const place = useArrivalSlots(inbox.arrivals);   // what an agent says while the chat is open stays in time order
  // The opening is for a new chat only, never added into a conversation.
  // A chat started here keeps its opening on top as its messages come back from the server.
  const msgs = [...openingThenSaved(saved.length && asks.reopened ? [] : greeting(scene?.greeting ?? (scene ? "short" : "home"), scene?.role, needs, first, who?.company.site ?? ""), saved), ...(scene?.msgs ?? []), ...shown];
  useFollow(scroller, typed.length, asks.chatId);
  const push = (m: Msg[]) => setTyped((p) => [...p, ...m]);
  const start = (id: string) => { const f = obFlow(id); if (!f) return; push([{ you: liveCompany() ? f.name : f.ask }, ...startMsgs(id)]); };
  // Flows started from the Flows panel or a play card.
  const startRef = useRef(start); startRef.current = start;
  const hasFlow = useRef(obFlow); hasFlow.current = obFlow;
  useEffect(() => {
    const f = (e: Event) => startRef.current((e as CustomEvent<string>).detail);
    const p = (e: Event) => setTyped((x) => [...x, ...(e as CustomEvent<Msg[]>).detail]);
    const lib = (e: Event) => {
      const d = (e as CustomEvent<{ id?: string; agent?: string; local?: string }>).detail;
      const id = d?.local ?? d?.id?.replace(/^outbound\./, "");
      if (d?.agent === "outbound" && id && hasFlow.current(id)) startRef.current(id);
    };
    window.addEventListener("agent-outbound:flow", f); window.addEventListener("agent-outbound:push", p); window.addEventListener("agent:run-flow", lib);
    return () => { window.removeEventListener("agent-outbound:flow", f); window.removeEventListener("agent-outbound:push", p); window.removeEventListener("agent:run-flow", lib); };
  }, []);
  // ?run=<flow> (another agent's Start): once the flow catalog is in (live answers after the first frame).
  useEffect(() => {
    const run = new URLSearchParams(window.location.search).get("run")?.replace(/^outbound\./, "");
    // Live: wait for the session too, so the reply names the company.
    if (run && hasFlow.current(run) && (who || !liveCompany())) { startRef.current(run); const u = new URL(window.location.href); u.searchParams.delete("run"); window.history.replaceState(null, "", u.pathname + u.search); }
  }, [flows, who]);
  // "+" is the kit's attachment menu (never the Flows library). A spreadsheet starts Import; a customer list goes to
  // Never contact; anything else is read with the chat.
  // ?attach=menu / ?attach=chip open the attachment states (gallery, review).
  const [attachState] = useState(() => (typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("attach")));
  const send = (attached: Attached[] = []) => {
    const textValue = input.trim(); if (!textValue && !attached.length) return; setInput("");
    // A real company's files: sent to the app first, then the question names them for Outbound's AI to read.
    if (attached.length && asksLive()) {
      // Bound to this chat: another chat opened while they upload gets nothing of it.
      const up: Msg = { say: t("Uploading {names}…", { names: attached.map((a) => a.name).join(", ") }) };
      push([up]);
      asks.sendFiles(textValue, attached, (full) => { setTyped((p) => p.filter((m) => m !== up)); askRef.current(full); },
        (e: Error) => setTyped((p) => [...p.filter((m) => m !== up), { you: [textValue, ...attached.map((a) => t("Attached {name}", { name: a.name }))].filter(Boolean).join("\n") }, { say: e.message }]));
      return;
    }
    const sheet = attached.find((a) => a.kind === "sheet" || a.kind === "import");
    const customers = attached.find((a) => a.kind === "customers");
    if (customers) { push([{ you: [textValue, customers.name].filter(Boolean).join(" · ") }, { say: t("Added {value1} to Never contact. Nobody on it gets an email from Outbound or ABM.", { value1: customers.name }) }]); return; }
    if (sheet) { push([{ you: [textValue, sheet.name].filter(Boolean).join(" · ") }, ...(FLOW_START.import ?? [])]); return; }
    if (attached.length) { push([{ you: [textValue, attached[0]!.name].filter(Boolean).join(" · ") }, { say: t("Got {value1}. Tell me what to do with it, or attach a spreadsheet to import a list.", { value1: attached[0]!.name }) }]); return; }
    // A real company: every typed message goes to Outbound's AI with its tools, never lost or replaced by a
    // screen. Only a slash command ("/find", "/lists") or a click runs a shortcut.
    if (asksLive()) {
      const cmd = slashCommand(textValue);
      const r = cmd ? route(cmd) : null, last = r?.at(-1);
      if (r && last && !("you" in last) && last.card?.k !== "intents") { push([{ you: textValue }, ...r.slice(1)]); return; }
      ask(textValue);
      return;
    }
    push(route(textValue));
  };
  /** Ask Outbound's AI (typed words, or a question chip clicked on screen). */
  const ask = (textValue: string) => {
    const wait: Msg = { say: "" }, you: Msg = { you: textValue };
    push([you, wait]);
    asks.send(textValue, wait, () => setTyped((p) => p.map((m): Msg => (m === wait ? { say: t("Your AI didn't take that. Check Settings › Your AI, then send it again."), card: { k: "frame", c: { k: "ai-fix", why: "account" } } } : m))),
      turnsOf(typed.map((m) => { const said = "you" in m ? undefined : asks.said(m); return said === undefined ? m : { say: said }; })),
      // Not sent: the words stay as a message with Retry (same send id) and Discard; back in the
      // box only when nothing was typed there since.
      (why) => {
        const card: Msg = { card: { k: "frame", c: { k: "not-sent", text: textValue, reason: why || undefined,
          onRetry: () => { setTyped((p) => p.filter((m) => m !== card && m !== you)); askRef.current(textValue); },
          onDiscard: () => { asks.discard(textValue); setTyped((p) => p.filter((m) => m !== card)); } } } };
        setTyped((p) => p.map((m): Msg => (m === wait ? card : m)));
        restoreIfUntouched(inputRef.current, textValue, setInput);
      });
  };
  const askRef = useRef(ask); askRef.current = ask;
  const owner = useChatOwner();
  useHandedAsk("outbound", !!owner || !asksLive(), (x) => askRef.current(x));
  // A chip from an answer (Try again) asks again.
  useEffect(() => { const f = (e: Event) => askRef.current((e as CustomEvent<string>).detail); window.addEventListener("agent-frame:ask", f); return () => window.removeEventListener("agent-frame:ask", f); }, []);
  return (
    <ChatCtx.Provider value={{ push, start, ask }}>
      <div data-thread className="relative min-h-0 flex-1">
        <div ref={scroller} className="h-full overflow-x-hidden overflow-y-auto">
          {empty && shown.length === 0 && saved.length === 0 ? (
            <div className="flex min-h-full w-full flex-col"><EmptyChat agent={OUTBOUND} {...emptyFor("outbound")} /></div>
          ) : <div {...chatLog(t("Outbound chat"))} className="@container mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            <DayChip />
            <LoadEarlier saved={asks.saved} />
            {[msgs.slice(0, msgs.length - shown.length), msgs.slice(msgs.length - shown.length)].map((part, n) => <Fragment key={n}>
              {n === 1 && inbox.history}
              {(() => { const rr = runs(part); const sl = n === 1 ? place(rr.length) : null; return <>{rr.map((r, i, rs) => <Fragment key={i}>{sl?.at(i)}{"you" in r ? <UserMsg key={i} text={r.you} /> : r.hear ? <OCard key={i} c={r.hear} /> : (
                <AgentMsg key={i} agent={OUTBOUND} face={r.face} text={r.say} actions={r.say.length > 0 && afterYou(rs, i)}>
                  {r.cards.length > 0 && r.cards.map((c, j) => <OCard key={j} c={c} />)}
                </AgentMsg>
              )}</Fragment>)}{sl?.late}</>; })()}
            </Fragment>)}
          </div>}
        </div>
      </div>
      <PromptBar suggest noPicture={noPictures(asksLive())} value={input} onChange={setInput} onSend={send} offline={offline} attachItems={asksLive() ? [] : ATTACH} initialMenu={attachState === "menu"} initialAttached={attachState === "chip" ? [{ id: "demo", name: "webinar-leads.csv", size: 182_000, kind: "sheet" }] : []}
        onAttach={(a, item) => { if (item.id === "import") push([{ you: a.name }, ...(FLOW_START.import ?? [])]); }} />
    </ChatCtx.Provider>
  );
}
