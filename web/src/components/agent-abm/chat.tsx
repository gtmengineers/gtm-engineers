"use client";
import { noPictures } from "@/components/agent-frame/attach";
import { useHandedAsk } from "@/components/agent-frame/suggestions-panel";
import { useChatOwner } from "@/components/agent-frame/owner";
import { LoadEarlier } from "@/components/agent-frame/chat";
import { openingThenSaved, turnsOf } from "@/components/agent-frame/ask";
import { t, msg, tx } from "@/lib/i18n";

// ABM's chat (flows.md §0.1): the thread (grey bubbles, the agent's face and name under each run), the composer
// (Asks before spending · Spent today · Run a flow grouped Plan · Reach · People · Track · mic · send), and demo
// routing: typed words, chips, decision buttons and flow cards walk to the next state, so every flow is clickable.
import { useAgentInbox, useArrivalSlots } from "@/components/agent-frame/inbox";
import { Fragment, useEffect, useRef, useState } from "react";
import { AgentMsg, afterYou, chatLog, DayChip, EmptyChat, greetingLine, PromptBar, UserMsg, useFrame, type AgentDef, type AttachItem, type Attached, type BlobState, useDraft, useKeptScroll, useFollow, allIntents, routeAsk } from "@/components/agent-ui/kit";
import { emptyFor } from "@/components/agent-frame/registry";
import { AbmCard, AbmChatContext, type ACard } from "./cards";
import { ABM_FLOWS } from "./model";
import { useHome } from "./use-abm";
import { abmScene, type AMsg, type AScene } from "./scenes";
import { asksLive, restoreIfUntouched, slashCommand, useAskMessages } from "@/components/agent-frame/ask-reply";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { LIVE_ABM_KINDS, liveAbmArtifact } from "./live-resolve";

const ABM: AgentDef = { id: "abm", name: "ABM", tint: "blue", href: "/agent/abm", preview: "" };

type Run = { you: string } | { say: string[]; cards: ACard[]; face?: BlobState; hear?: ACard };
/** Consecutive ABM messages become one run with one name line under them (the bar); a bare line stands alone. */
function runs(msgs: AMsg[]): Run[] {
  // Calm pass: one card per message; a card follows its own words, never stacked under another card.
  const out: Run[] = [];
  for (const m of msgs) {
    if ("you" in m) { out.push({ you: m.you }); continue; }
    if ((m.card?.k === "hear" || m.card?.k === "undo") && !m.say) { out.push({ say: [], cards: [], hear: m.card }); continue; }
    const last = out.at(-1);
    const say = m.say === undefined ? [] : Array.isArray(m.say) ? m.say : [m.say];
    if (last && !("you" in last) && !last.hear && !say.length && last.cards.length === 0) { if (m.card) last.cards.push(m.card); if (m.face) last.face = m.face; continue; }
    out.push({ say, cards: m.card ? [m.card] : [], face: m.face });
  }
  return out;
}

/** The opening for a state; the name and needs-you count come from the data (abm.home). */
export function greetingFor(g: AScene["greeting"] | "home", who: { first?: string; needs?: number; running?: number } = {}): AMsg[] {
  const ME = { first: who.first ?? "" }, WORK_NEEDS = who.needs ?? 0;
  // Calm openings: one short sentence, then at most 3 plain rows; numbers live in the results dashboard.
  // Nothing waiting and nothing running (a new company): set up ABM, never a bare hello with no next step.
  if (g === "home" && who.needs === 0 && !who.running) g = "fresh";
  switch (g) {
    case "home": case "daily": return [{ say: greetingLine(ME.first, WORK_NEEDS), face: "needs" }, { card: { k: "needs" } }];
    // A new chat opens with one line, no suggestion chips.
    case "new": return [{ say: `${greetingLine(ME.first)} ${t("What should we work on?")}` }];
    case "fresh": return [{ say: t("{value} Which accounts should we go after?", { value: greetingLine(ME.first) }) }, { card: { k: "decide", title: t("Set up ABM"), line: t("5 short steps. Nothing costs money until you approve the plan."), primary: t("Set up ABM"), secondary: t("See a sample first"), open: "sample", go: "setup-2", result: t("Setting up") } }];
    default: return [];
  }
}

/** A signed-in company's opening: its own ABM (set up or not, what needs you), from the store the panels read. */
export function liveGreetingFor(first?: string, fresh = false): AMsg[] {
  // A new chat: one line, no suggestion chips.
  if (fresh) return [{ say: `${greetingLine(first ?? "")} ${t("What should we work on?")}` }];
  return [{ say: t("{value} What should we work on?", { value: greetingLine(first ?? "") }) }, { card: { k: "live" } }];
}
/** A signed-in company never walks the demo's scenes: an ask opens the company's own panel for that job. */
const LIVE_OPEN: [RegExp, string][] = [
  [/^(setup|sample)/, "setup"], [/^icp/, "icp"], [/^accounts?-(1|2|3|4|5|6|7|spreadsheet|fail|huge|dupes|teammate|refresh|loading|running|needs|waiting)/, "candidates"], [/^accounts/, "accounts"],
  [/^(plan|goal)/, "plan"], [/^(plays?|first-run)\b/, "plays"], [/^ads-by-account/, "ads-by-account"], [/^ads/, "ads"], [/^lp/, "lp-list"], [/^emails/, "emails"],
  [/^(bg|people|person)/, "people"], [/^handoff/, "handoff"], [/^monday/, "monday"], [/^results/, "results"], [/^scoring/, "scoring"], [/^visits/, "visits"],
  [/^(signals|watch)/, "signals"], [/^account/, "accounts"], [/^(work|notify)/, "work"],
];
const liveTarget = (id: string) => (LIVE_ABM_KINDS.includes(id.split(":")[0]!) || id === "work" ? id : LIVE_OPEN.find(([re]) => re.test(id))?.[1]);

/** Typed words → the state that answers them (demo stand-in for the customer's AI, Phase B). */
const INTENTS: [RegExp, string][] = [
  [/skip the banks/, "plan-steer"], [/budget to \$?\d+|cut the budget/, "plan-budget-change"], [/sample/, "sample"],
  [/set ?up/, "setup-1"], [/\bicp\b|ideal customer|who should we target/, "icp-1"], [/willow/, "bg-4-chat"],
  [/buying group|committee/, "bg-1"], [/former cfo|wrong person/, "bg-wrong"], [/ads by account|how are (the )?ads/, "ads-by-account"],
  [/\bads?\b/, "ads-1-chat"], [/landing page|\bpage\b/, "lp-1"], [/not now/, "handoff-notnow"],
  [/hand|sales ready|ready for sales|brief to/, "handoff-send"], [/monday|weekly review/, "monday-1"],
  [/result|dashboard|how are we doing|pipeline/, "results-1"], [/scor|points|count more/, "scoring-1-chat"],
  [/visit|visitor|tag/, "visits-1"], [/signal/, "signals"], [/from 2023|signal is wrong/, "watch-wrong"], [/^why/, "account-why"],
  [/brief me|orchard/, "account-brief"], [/compare/, "account-compare"], [/lumen/, "account-empty"],
  [/what's going on|whats going on|brightwell/, "account-1"], [/gift/, "gift-1"], [/email/, "emails-1"],
  [/target accounts|pick accounts|find accounts|account list/, "accounts-1"], [/\bplan\b/, "plan-1"],
];

/** The scene's own messages after its opening user line (we post the user's words ourselves). */
function tail(s: AScene): AMsg[] {
  const m = s.msgs ?? [];
  let i = 0; while (i < m.length && "you" in m[i]!) i++;
  return m.slice(i);
}

export function AbmChat({ scene, greeting, role, empty, fresh = false }: { scene?: AScene; greeting: AMsg[]; role?: string; /** A new chat: the kit's centred empty state until the first message. */ empty?: boolean; /** New chat: a new chat on the server (else the one kept for this company and person). */ fresh?: boolean }) {
  const ME = { first: useHome().summary?.me.first ?? "" };
  const { openArtifact } = useFrame();
  const [typed, setTyped] = useState<AMsg[]>([]);
  const [input, setInput] = useDraft("abm"); // kept per agent while you visit others
  const inputRef = useRef(input); inputRef.current = input;
  const scroller = useRef<HTMLDivElement>(null);
  useKeptScroll(`chat:${"abm"}`, scroller);
  const asks = useAskMessages<AMsg>("abm", fresh);
  // Another chat opened (Past chats): its own messages, not this one's.
  const shownChat = useRef(asks.chatId);
  useEffect(() => { if (shownChat.current !== asks.chatId) { shownChat.current = asks.chatId; setTyped([]); } }, [asks.chatId]);
  // The chat's saved messages (leaving ABM and coming back shows the same chat, its answers' Stop, Approve, Continue).
  const saved = asks.history.map((l): AMsg => ("node" in l ? { card: { k: "node", node: l.node } } : l));
  // An ask's placeholder shows the AI's whole answer in place (words as they come, Stop, Approve, Continue).
  const shown = asks.unsaved(typed).map((m): AMsg => { const node = "you" in m ? undefined : asks.reply(m); return node === undefined ? m : { card: { k: "node", node } }; });
  // Sends of this chat kept from before a reload or restart, until the server has them.
  shown.push(...asks.restored.map((l): AMsg => ("node" in l ? { card: { k: "node", node: l.node } } : l)));
  const inbox = useAgentInbox("abm", () => scroller.current?.scrollTo({ top: scroller.current.scrollHeight }));
  const place = useArrivalSlots(inbox.arrivals);   // what an agent says while the chat is open stays in time order
  // The opening is for a new chat only, never added into a conversation.
  // A chat started here keeps its opening on top as its messages come back from the server.
  const msgs = [...openingThenSaved(saved.length && asks.reopened ? [] : greeting, saved), ...(scene?.msgs ?? []), ...shown];
  useFollow(scroller, typed.length, asks.chatId);

  const go = (id: string, you?: string) => {
    if (id.startsWith("intent:")) { const i = allIntents().find((x) => x.id === id.slice(7)); if (i) { if (you) setTyped((p) => [...p, { you }]); i.go(); } return; }
    // A signed-in company: its own panel for the job (set-up is ABM's own set-up screen), never the demo's thread.
    if (liveCompany()) {
      const to = liveTarget(id); if (!to) { if (you) setTyped((p) => [...p, { you }, { say: t("Ask about an account, a play or results, or open Work.") }]); return; }
      // Set up ABM: the ICP is asked in the chat while there's none; the card opens the panel otherwise.
      if (to === "setup") { setTyped((p) => [...p, ...(you ? [{ you }] : []), { card: { k: "setup-start" } }]); return; }
      const label = liveAbmArtifact(to)?.label ?? "it";
      setTyped((p) => [...p, ...(you ? [{ you }] : []), { say: t("Opening {value}.", { value: /^[A-Z][a-z]/.test(label) ? label[0]!.toLowerCase() + label.slice(1) : label }) }]);
      openArtifact(to);
      return;
    }
    const s = abmScene(id);
    if (!s) return;
    setTyped((p) => [...p, ...(you ? [{ you }] : []), ...tail(s)]);
    if (s.open?.[0]) openArtifact(s.open[0], s.x ? { expand: true } : undefined);
    if (s.profile) window.dispatchEvent(new CustomEvent("abm:profile"));
  };
  // A signed-in company's words are the flow's name (the demo's asks name its accounts and reps).
  const flow = (id: string) => { const f = ABM_FLOWS.find((x) => x.id === id); if (f) go(f.state, liveCompany() ? tx(f.name) : f.ask); };
  // Flows started from the Flows panel or the Run a flow menu.
  const goRef = useRef(flow); goRef.current = flow;
  useEffect(() => { const f = (e: Event) => goRef.current((e as CustomEvent<string>).detail); window.addEventListener("abm:flow", f); return () => window.removeEventListener("abm:flow", f); }, []);
  const sceneRef = useRef(go); sceneRef.current = go;
  useEffect(() => { const f = (e: Event) => sceneRef.current((e as CustomEvent<string>).detail); window.addEventListener("abm:go", f); return () => window.removeEventListener("abm:go", f); }, []);
  // The Flows library: Run on this page sends "agent:run-flow"; from another page it arrives as ?run=<flow>.
  useEffect(() => {
    const f = (e: Event) => { const d = (e as CustomEvent<{ agent?: string; local?: string }>).detail; if (d?.agent === "abm" && d.local) goRef.current(d.local); };
    window.addEventListener("agent:run-flow", f);
    const run = new URLSearchParams(window.location.search).get("run");
    if (run) goRef.current(run.replace(/^abm\./, ""));
    return () => window.removeEventListener("agent:run-flow", f);
  }, []);

  // "+" is the kit's attachment menu (a file, a spreadsheet, a picture); flows open from the store button and typing.
  // A spreadsheet goes straight to target accounts (column mapping); other files sit as chips until sent.
  const onAttach = (a: Attached, item: AttachItem) => { if (item.id === "sheet") go("accounts-spreadsheet", t("Attached {name}", { name: a.name })); };
  const send = (raw: string, att: Attached[] = []) => {
    // A real company's files: sent to the app first, then the question names them for ABM's AI to read.
    if (att.length && asksLive()) {
      setInput("");
      // Bound to this chat: another chat opened while they upload gets nothing of it.
      const up: AMsg = { say: t("Uploading {names}…", { names: att.map((a) => a.name).join(", ") }) };
      setTyped((p) => [...p, up]);
      asks.sendFiles(raw, att, (full) => { setTyped((p) => p.filter((m) => m !== up)); askRef.current(full); },
        (e: Error) => setTyped((p) => [...p.filter((m) => m !== up), { you: [raw.trim(), ...att.map((a) => t("Attached {name}", { name: a.name }))].filter(Boolean).join("\n") }, { say: e.message }]));
      return;
    }
    const files = att.filter((a) => a.kind !== "sheet");
    if (files.length && !raw.trim()) { setTyped((p) => [...p, { you: t("Attached {value}", { value: files.map((f) => f.name).join(", ") }) }, { say: files.some((f) => f.kind === "picture") ? t("Got it. I can use the picture in an ad or on a landing page.") : t("Got the file. Ask me what to do with it.") }]); return; }
    const textValue = raw.trim(); if (!textValue) return;
    setInput("");
    // A real company: every typed message goes to ABM's AI with its tools, never lost or replaced by a
    // screen. Only a slash command ("/accounts", "/set up abm") or a click runs a shortcut.
    if (asksLive()) {
      const cmd = slashCommand(textValue);
      if (cmd !== null) {
        const view = routeAsk(cmd, "abm").hit; const hit = INTENTS.find(([re]) => re.test(cmd.toLowerCase()));
        if (hit) return go(hit[1], textValue);
        if (view) { setTyped((p) => [...p, { you: textValue }, { say: t("Opening {label}.", { label: view.label }) }]); setTimeout(() => view.go(), 0); /* ui-timer: open after this render */ return; }
      }
      ask(textValue);
      return;
    }
    const low = textValue.toLowerCase();
    if (/^(hi|hello|hey|thanks|thank you)\b/.test(low)) { setTyped((p) => [...p, { you: textValue }, { say: t("{value} Ask about any account, or start a flow.", { value: greetingLine(ME.first) }) }]); return; }
    if (/pause (abm|everything)/.test(low)) { setTyped((p) => [...p, { you: textValue }, { card: { k: "decide", title: t("Pause ABM"), line: t("Research, signals and plays stop; nothing new starts. Your LinkedIn campaigns keep running unless you pause them too."), primary: t("Pause ABM"), secondary: t("Pause ABM and LinkedIn campaigns"), result: t("ABM paused · LinkedIn campaigns still running") } }]); return; }
    // A view by name ("accounts", "buying groups", "plays", "results") opens that view from the header menu.
    const view = routeAsk(textValue, "abm").hit;
    if (view?.id.startsWith("abm:view:")) { setTyped((p) => [...p, { you: textValue }, { say: t("Here are your {value}.", { value: view.label.toLowerCase() }) }]); setTimeout(() => view.go(), 0); /* ui-timer: open after this render */ return; }
    const hit = INTENTS.find(([re]) => re.test(low));
    if (hit) return go(hit[1], textValue);
    // Anything else: the shared intent router (pattern 8). A clear match runs; otherwise "Did you mean" with 3 closest.
    const routed = routeAsk(textValue, "abm");
    if (routed.hit) { const h = routed.hit; setTyped((p) => [...p, { you: textValue }, { say: t("Opening {label}.", { label: h.label }) }]); setTimeout(() => h.go(), 0); /* ui-timer: open after this render */ return; }
    setTyped((p) => [...p, { you: textValue }, { say: t("Did you mean:"), card: { k: "chips", items: routed.closest.map((i) => ({ label: i.label, go: `intent:${i.id}` })) } }]);
  };
  /** Ask ABM's AI (typed words, or a chip from an answer). */
  const ask = (textValue: string) => {
    const wait: AMsg = { say: "" }, you: AMsg = { you: textValue };
    setTyped((p) => [...p, you, wait]);
    asks.send(textValue, wait, () => setTyped((p) => p.map((m): AMsg => (m === wait ? { say: t("Your AI didn't take that. Check Settings › Your AI, then send it again."), card: { k: "frame", c: { k: "ai-fix", why: "account" } } } : m))),
      turnsOf(typed.map((m) => { const said = "you" in m ? undefined : asks.said(m); return said === undefined ? m : { say: said }; })),
      // Not sent: the words stay as a message with Retry (same send id) and Discard; back in the
      // box only when nothing was typed there since.
      (why) => {
        const card: AMsg = { card: { k: "frame", c: { k: "not-sent", text: textValue, reason: why || undefined,
          onRetry: () => { setTyped((p) => p.filter((m) => m !== card && m !== you)); askRef.current(textValue); },
          onDiscard: () => { asks.discard(textValue); setTyped((p) => p.filter((m) => m !== card)); } } } };
        setTyped((p) => p.map((m): AMsg => (m === wait ? card : m)));
        restoreIfUntouched(inputRef.current, textValue, setInput);
      });
  };
  const askRef = useRef(ask); askRef.current = ask;
  const owner = useChatOwner();
  useHandedAsk("abm", !!owner || !asksLive(), (x) => askRef.current(x));
  useEffect(() => { const f = (e: Event) => askRef.current((e as CustomEvent<string>).detail); window.addEventListener("agent-frame:ask", f); return () => window.removeEventListener("agent-frame:ask", f); }, []);

  return (
    <AbmChatContext.Provider value={{ go, flow }}>
      <div data-thread className="relative min-h-0 flex-1">
        <div ref={scroller} className="h-full overflow-x-hidden overflow-y-auto">
          {empty && shown.length === 0 && saved.length === 0 ? (
            <div className="flex min-h-full w-full flex-col"><EmptyChat agent={ABM} {...emptyFor("abm")} /></div>
          ) : <div {...chatLog(t("ABM chat"))} className="@container mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            {role && <p className="rounded-xl bg-background-tertiary-default px-3 py-2 text-center text-body-2-medium text-text-secondary">{tx(role)}</p>}
            <DayChip />
            <LoadEarlier saved={asks.saved} />
            {[msgs.slice(0, msgs.length - shown.length), msgs.slice(msgs.length - shown.length)].map((part, n) => <Fragment key={n}>
              {n === 1 && inbox.history}
              {(() => { const rr = runs(part); const sl = n === 1 ? place(rr.length) : null; return <>{rr.map((r, i, rs) => <Fragment key={i}>{sl?.at(i)}{"you" in r ? <UserMsg key={i} text={r.you} /> : r.hear ? <AbmCard key={i} c={r.hear} /> : (
                <AgentMsg key={i} agent={ABM} face={r.face} text={r.say.map((line) => tx(line))} actions={r.say.length > 0 && afterYou(rs, i)}>
                  {r.cards.length > 0 && r.cards.map((c, j) => <AbmCard key={j} c={c} />)}
                </AgentMsg>
              )}</Fragment>)}{sl?.late}</>; })()}
            </Fragment>)}
          </div>}
        </div>
      </div>
      <PromptBar suggest noPicture={noPictures(asksLive())} value={input} onChange={setInput} onSend={(att) => send(input, att)} onAttach={onAttach} initialMenu={scene?.id === "attach-menu"} />
    </AbmChatContext.Provider>
  );
}


