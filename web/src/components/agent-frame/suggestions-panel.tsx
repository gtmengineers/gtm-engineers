"use client";
// Suggestions from Chief of staff and the agents. One list, two places: the Mac menu bar panel (/agent/quick) and Chief of staff's home
// ("For today"). Each card: the agent's face and where it saw it, one line, Why? for the evidence, one button, Not now.
// A paid one asks "Spend $0.36?" in place first. Done and hidden ones stay as a line with Undo.
import { useRouter } from "next/navigation";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { RiCheckLine } from "@remixicon/react";
import { AgentAvatar, LiveStatus, runAction, useFrame, useView } from "@/components/agent-ui/kit";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { cx } from "@/components/agent-ui/utils/cx";
import { everyVisible } from "@/lib/poll";
import type { MorningBrief, Suggestion, SuggestionOpen } from "@/contracts/frame";
import { AGENTS } from "./registry";
import { getLang, localeTag, t, tn, tx } from "@/lib/i18n";
import { fmtDay } from "@/lib/dates";
import { useSpokenIds } from "./inbox";

/** The quiet text buttons (Why?, Not now, Undo): grey, so the card's one action stays the only coloured one. */
const QUIET = "inline-flex h-8 shrink-0 cursor-pointer items-center rounded-lg px-2 text-body-2-medium text-text-secondary outline-none hover:bg-background-secondary-hover hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring disabled:cursor-default disabled:opacity-50";

type Local = "done" | "hidden" | "open" | "confirm" | "busy";
type QuickBridge = { report: (open: number, urgent: { id: string; title: string; body: string }[]) => Promise<unknown>; openMain: (o: SuggestionOpen & { ask?: string; attach?: boolean }) => Promise<unknown>; hide: () => Promise<unknown> };

/** The menu bar panel's calls in the Mac app (bridge.rs `quick`); null in a browser. */
export const quickBridge = (): QuickBridge | null => (typeof window !== "undefined" ? ((window as unknown as { gtmDesktop?: { quick?: QuickBridge } }).gtmDesktop?.quick ?? null) : null);

/** "$0.36" from cents (the label may carry words: "Find emails · $0.36"). */
export const money = (cents: number) => (getLang() === "en" || getLang() === "xx" ? `$${(Math.max(0, cents) / 100).toFixed(2)}` : (Math.max(0, cents) / 100).toLocaleString(localeTag(), { style: "currency", currency: "USD", currencyDisplay: "narrowSymbol" }));
const agentName = (k: string) => AGENTS.find((a) => a.key === k)?.name ?? t("Chief of staff");
const agentTint = (k: string) => AGENTS.find((a) => a.key === k)?.tint ?? "sand";

/** A message for an agent's chat, handed over on an in-app move (the chat sends it when it opens: chat.tsx). */
let pendingAsk: { agent: string; text: string } | null = null;
export function takeAsk(agent: string): string | null {
  if (!pendingAsk || pendingAsk.agent !== agent) return null;
  const t = pendingAsk.text; pendingAsk = null; return t;
}
/** A card that starts a chat keeps its words in params.ask: said in that agent's chat. */
function said<O extends SuggestionOpen & { ask?: string }>(o: O): O {
  if (!o.params?.ask) return o;
  const { ask, ...params } = o.params;
  return { ...o, ask: o.ask ?? ask, params: Object.keys(params).length ? params : undefined };
}
/** A message handed to this agent's chat (a card, the menu bar panel, ?ask= on a fresh load), sent to its AI once: when
 *  the chat is `ready` (its own chat open for this person), so opening it can't clear what was just sent. */
export function useHandedAsk(agent: string, ready: boolean, say: (text: string) => void) {
  const sayRef = useRef(say); sayRef.current = say;
  useEffect(() => {
    if (!ready) return;
    const id = setTimeout(() => { // ui-timer: after the chat's own first effects
      const u = new URL(window.location.href); const inUrl = u.searchParams.get("ask")?.trim();
      if (inUrl) { u.searchParams.delete("ask"); window.history.replaceState(window.history.state, "", u.pathname + u.search + u.hash); }
      const text = takeAsk(agent) ?? inUrl; if (text) sayRef.current(text);
    }, 0);
    return () => clearTimeout(id);
  }, [agent, ready]);
}
/** Go to an agent (a panel, a message for its chat) inside this window. */
export function goInApp(push: (href: string) => void, to: SuggestionOpen & { ask?: string; attach?: boolean }) {
  const o = said(to);
  if (o.ask) pendingAsk = { agent: o.agent, text: o.ask };
  push(hrefFor({ ...o, ask: undefined }));
}

/** The app address for an agent and one of its panels. */
export function hrefFor(o: SuggestionOpen & { ask?: string; attach?: boolean }): string {
  const q = new URLSearchParams();
  if (o.panel) q.set("open", o.panel);
  for (const [k, v] of Object.entries(o.params ?? {})) if (k !== "open") q.set(k, v);
  if (o.ask) q.set("ask", o.ask);
  if (o.attach) q.set("attach", "menu");
  const s = q.toString().replace(/%3A/g, ":").replace(/%2C/g, ",");
  return `${o.agent === "chief" ? "/agent" : `/agent/${o.agent}`}${s ? `?${s}` : ""}`;
}

/** "checked 4 min ago" */
export function checkedLine(at: string | undefined, now: number): string {
  const ts = at ? Date.parse(at) : NaN;
  if (Number.isNaN(ts)) return "";
  const min = Math.max(0, Math.round((now - ts) / 60_000));
  if (min < 1) return t("checked just now");
  if (min < 60) return t("checked {n} min ago", { n: min });
  const h = Math.round(min / 60);
  return h < 24 ? t("checked {n} h ago", { n: h }) : t("checked {date}", { date: fmtDay(ts) });
}

/** The list's data: rows, or the summary's items while a server puts them there. */
export function useSuggestions() {
  const q = useView("chief.suggestions");
  const d = q.data;
  // The server answers { items, open_count, checked_at, quiet } at the top; a Page puts them in rows / summary.
  const top = d as unknown as { items?: Suggestion[]; open_count?: number; checked_at?: string | null; quiet?: boolean; brief?: MorningBrief | null } | undefined;
  const items: Suggestion[] = (d?.rows?.length ? d.rows : d?.summary?.items ?? top?.items) ?? [];
  const n = d?.summary?.open_count ?? top?.open_count;
  const open = typeof n === "number" ? n : items.filter((s) => s.status === "open").length;
  const brief = d?.summary?.brief ?? top?.brief ?? null;
  return { items, open, brief, checkedAt: d?.summary?.checked_at ?? top?.checked_at ?? undefined, quiet: !!(d?.summary?.quiet ?? top?.quiet), loading: q.loading && !d, error: q.error, refetch: q.refetch };
}

/** Re-render every minute (while visible) so "checked N min ago" stays true. */
export function useMinute(onTick?: () => void) {
  const [now, setNow] = useState(() => Date.now());
  const tick = useRef(onTick); tick.current = onTick;
  useEffect(() => everyVisible(() => { setNow(Date.now()); tick.current?.(); }, 60_000), []);
  return now;
}

/** The cards. `open` takes a suggestion's target (the quick panel opens the main window; Chief's home its own panel). */
export function SuggestionsList({ items, open, label = t("Suggestions"), focus }: { items: Suggestion[]; open: (o: SuggestionOpen) => void; label?: string; /** A card to bring into view (a Mac notification was clicked). */ focus?: string }) {
  const [local, setLocal] = useState<Record<string, Local>>({});
  const [say, setSay] = useState("");
  const set = (id: string, v: Local | undefined) => setLocal((p) => { const n = { ...p }; if (v) n[id] = v; else delete n[id]; return n; });
  const stateOf = (s: Suggestion): Local => local[s.id] ?? s.status;
  // One blue per view: the first card still open.
  // While one asks "Spend $0.36?", its Yes is the blue one.
  const firstOpen = items.find((s) => stateOf(s) === "confirm")?.id ?? items.find((s) => stateOf(s) === "open" || stateOf(s) === "busy")?.id;

  const fail = (id: string, back: Local, e: unknown) => { set(id, back); setSay(e instanceof Error && e.message ? t("Didn't go through: {error}", { error: e.message }) : t("Didn't go through. Try again.")); };
  const done = async (s: Suggestion) => {
    set(s.id, "busy"); setSay("");
    try {
      const r = await runAction("chief.suggestionDone", { id: s.id });
      set(s.id, "done"); setSay(r?.said ?? s.done ?? t("Done"));
      const to = r?.open ?? s.action.open;
      if (to) open(to);
    } catch (e) { fail(s.id, "open", e); }
  };
  const spend = async (s: Suggestion) => {
    if (!s.paid) return;
    set(s.id, "busy"); setSay("");
    try {
      const r = await runAction("chief.suggestionSpend", { id: s.id, cents: s.paid.cents });
      set(s.id, "done"); setSay(r?.said ?? s.done ?? t("Spent {price}", { price: money(s.paid.cents) }));
      if (r?.open) open(r.open);
    } catch (e) { fail(s.id, "confirm", e); }
  };
  const hide = async (s: Suggestion) => {
    set(s.id, "hidden"); setSay(t("Hidden for today"));
    try { await runAction("chief.suggestionHide", { id: s.id }); } catch (e) { fail(s.id, "open", e); }
  };
  const undo = async (s: Suggestion, was: Local) => {
    set(s.id, "open"); setSay(t("Put back"));
    try { await runAction("chief.suggestionUndo", { id: s.id }); } catch (e) { fail(s.id, was, e); }
  };

  return (
    <>
      <ul role="list" aria-label={tx(label)} className="flex flex-col gap-2">
        {items.map((s) => (
          <Card key={s.id} s={s} state={stateOf(s)} blue={s.id === firstOpen} focus={s.id === focus} onSay={setSay}
            onAct={() => (s.paid ? set(s.id, "confirm") : void done(s))}
            onSpend={() => void spend(s)} onCancel={() => set(s.id, "open")}
            onHide={() => void hide(s)} onUndo={(was) => void undo(s, was)} />
        ))}
      </ul>
      <LiveStatus className="sr-only">{tx(say)}</LiveStatus>
    </>
  );
}

function Card({ s, state, blue, focus = false, onAct, onSpend, onCancel, onHide, onUndo, onSay }: {
  s: Suggestion; state: Local; blue: boolean; focus?: boolean; onAct: () => void; onSpend: () => void; onCancel: () => void; onHide: () => void; onUndo: (was: Local) => void; onSay: (s: string) => void;
}) {
  const [why, setWhy] = useState(false);
  const whyId = useId();
  const cancel = useRef<HTMLButtonElement>(null);
  const act = useRef<HTMLButtonElement>(null);
  const was = useRef(state);
  // The in-place yes: focus goes to Cancel; leaving it puts focus back on the button.
  useEffect(() => {
    if (state === "confirm") cancel.current?.focus();
    else if (was.current === "confirm" && state === "open") act.current?.focus();
    was.current = state;
  }, [state]);
  // The card a notification was about: in view, its reason open, focus on its button.
  const li = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (!focus) return;
    setWhy(true);
    li.current?.scrollIntoView({ block: "nearest" });
    act.current?.focus();
  }, [focus]);
  const settled = state === "done" || state === "hidden";
  const variant = blue ? "primary" : "secondary";
  // A weekly check (rank check, AI answers): the yes turns it on, about this much a month, never more than the cap.
  const monthly = !!s.paid?.monthly;
  const ask = s.paid ? (monthly ? t("Turn on for about {price} a month?", { price: money(s.paid.cents) }) : t("Spend {price}?", { price: money(s.paid.cents) })) : "";
  const yes = s.paid ? (monthly ? t("Yes, up to {cap} a month", { cap: money(s.paid.cap ?? s.paid.cents) }) : t("Yes, spend {price}", { price: money(s.paid.cents) })) : "";
  return (
    <li ref={li} className={cx("flex flex-col gap-2 rounded-2xl border p-3", focus ? "border-border-focus-ring" : "border-separator-border", settled ? "bg-background-secondary-default" : "bg-background-primary-default")}>
      <div className="flex min-w-0 items-center gap-2">
        <AgentAvatar tint={agentTint(s.agent)} agent={s.agent} size="xs" badge={false} />
        <span className="truncate text-body-2-medium text-text-primary">{agentName(s.agent)}</span>
        {s.when && <span className="truncate text-body-2-regular text-text-tertiary">· {tx(s.when)}</span>}
      </div>
      <p className={cx("text-[14px] leading-5", settled ? "text-text-secondary" : "text-text-primary")}>{tx(s.title)}</p>
      {why && !settled && <p id={whyId} className="rounded-xl bg-background-tertiary-default px-3 py-2 text-body-2-regular text-text-secondary">{tx(s.why)}</p>}
      {state === "done" ? (
        <div className="flex items-center gap-1.5 text-body-2-regular text-text-secondary">
          <RiCheckLine className="size-4 text-state-success-text" aria-hidden />
          <span className="min-w-0 flex-1">{tx(s.done ?? t("Done"))}</span>
          <button type="button" className={QUIET} onClick={() => onUndo("done")}>{t("Undo")}</button>
        </div>
      ) : state === "hidden" ? (
        <div className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary">
          <span className="min-w-0 flex-1">{t("Hidden for today")}</span>
          <button type="button" className={QUIET} onClick={() => onUndo("hidden")}>{t("Undo")}</button>
        </div>
      ) : state === "confirm" && s.paid ? (
        <span role="group" aria-label={tx(ask)} className="flex flex-wrap items-center gap-1.5"
          onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); onCancel(); } }}>
          <span className={cx("text-body-2-medium text-text-secondary", !monthly && "whitespace-nowrap")}>{tx(ask)}</span>
          <Button size="small" variant="primary" onClick={onSpend}>{tx(yes)}</Button>
          <button ref={cancel} type="button" className={QUIET} onClick={onCancel}>{t("Cancel")}</button>
        </span>
      ) : (
        <div className="flex flex-wrap items-center gap-1.5">
          <Button ref={act} size="small" variant={variant} busy={state === "busy"} onClick={onAct}>{tx(s.action.label)}</Button>
          {s.paid && <span className="text-[13px] tabular-nums text-text-tertiary" title={tx(s.paid.label)}>{monthly ? t("{price}/month", { price: money(s.paid.cents) }) : money(s.paid.cents)}</span>}
          <span className="flex-1" />
          <button type="button" className={QUIET} aria-expanded={why} aria-controls={why ? whyId : undefined} onClick={() => setWhy(!why)}>{t("Why?")}</button>
          <button type="button" className={QUIET} disabled={state === "busy"} onClick={onHide}>{t("Not now")}</button>
        </div>
      )}
      {s.ask_mute && state === "open" && <StopAsking kind={s.kind} onSay={onSay} />}
    </li>
  );
}

/** The nudge: this kind was hidden 3 times in 2 weeks. Stop suggesting (mute, with Undo), or Keep (it asks again only
 *  after 3 more hides). */
function StopAsking({ kind, onSay }: { kind: string; onSay: (s: string) => void }) {
  const [st, setSt] = useState<"ask" | "muted" | "kept" | "busy">("ask");
  const go = async (next: "muted" | "kept" | "ask", run: () => Promise<unknown>, back: "ask" | "muted") => {
    setSt("busy");
    try { await run(); setSt(next); onSay(next === "muted" ? t("Won't suggest this again") : next === "kept" ? t("Will keep suggesting this") : t("Put back")); }
    catch (e) { setSt(back); onSay(e instanceof Error && e.message ? t("Didn't go through: {error}", { error: e.message }) : t("Didn't go through. Try again.")); }
  };
  if (st === "kept") return null;
  return (
    <div className="flex flex-wrap items-center gap-1.5 border-t border-separator-border pt-2 text-body-2-regular text-text-secondary">
      {st === "muted" ? <>
        <span className="min-w-0 flex-1">{t("Won't suggest this again. Turn it back on in Settings › Notifications.")}</span>
        <button type="button" className={QUIET} onClick={() => void go("ask", () => runAction("chief.suggestionsMute", { kind, on: false }), "muted")}>{t("Undo")}</button>
      </> : <>
        <span className="min-w-0 flex-1">{t("You've hidden this 3 times. Stop suggesting it?")}</span>
        <button type="button" className={QUIET} disabled={st === "busy"} onClick={() => void go("muted", () => runAction("chief.suggestionsMute", { kind, on: true }), "ask")}>{t("Stop suggesting")}</button>
        <button type="button" className={QUIET} disabled={st === "busy"} onClick={() => void go("kept", () => runAction("chief.suggestionsKeep", { kind }), "ask")}>{t("Keep")}</button>
      </>}
    </div>
  );
}

/** A brief with nothing in it isn't shown: three ways of saying "nothing" help nobody. */
export const briefQuiet = (b: MorningBrief) => !b.open && !b.today.length && b.happened.length <= 1 && (b.quiet ?? !b.happened.length);

/** Nothing waiting: what to start instead, each one a click. */
export function StartSomething({ onPick }: { onPick: (ask: string) => void }) {
  const asks = [t("Book more demos this month"), t("Write this week's LinkedIn posts"), t("Find keywords worth ranking for")];
  return (
    <div className="flex flex-col gap-2 p-2">
      <p className="text-body-medium text-text-primary">{t("Nothing is waiting for you. What should we work on?")}</p>
      <ul className="flex flex-col gap-1.5">
        {asks.map((a) => <li key={a}><button type="button" onClick={() => onPick(a)} className="w-full cursor-pointer rounded-xl border border-separator-border bg-background-primary-default px-3 py-2 text-start text-body-regular text-text-primary outline-none hover:bg-background-secondary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring">{a}</button></li>)}
      </ul>
    </div>
  );
}

/** Chief of staff's morning brief, at the top of For today and the menu bar panel: what happened since the last one,
 *  what needs you, what runs today. Fold it away (it stays folded until the next one). */
export function BriefBlock({ brief }: { brief: MorningBrief | null | undefined }) {
  const headId = useId();
  const key = brief ? `gtm-brief-folded:${brief.id}` : "";
  const [folded, setFolded] = useState(false);
  useEffect(() => { try { setFolded(!!key && localStorage.getItem(key) === "1"); } catch { /* storage off */ } }, [key]);
  if (!brief || briefQuiet(brief)) return null;
  const fold = (v: boolean) => { setFolded(v); try { if (v) localStorage.setItem(key, "1"); else localStorage.removeItem(key); } catch { /* storage off */ } };
  const made = Date.parse(brief.made_at);
  const at = Number.isNaN(made) ? "" : new Date(made).toLocaleTimeString(localeTag(), { hour: "numeric", minute: "2-digit" });
  return (
    <section aria-labelledby={headId} className="flex flex-col gap-2 rounded-2xl border border-separator-border bg-background-primary-default p-3">
      <div className="flex min-w-0 items-center gap-2">
        <AgentAvatar tint="sand" agent="chief" size="xs" badge={false} />
        <h3 id={headId} className="min-w-0 flex-1 truncate text-body-2-medium text-text-primary">{tx(brief.title)}{at && <span className="text-body-2-regular text-text-tertiary"> · {at}</span>}</h3>
        <button type="button" className={QUIET} aria-expanded={!folded} onClick={() => fold(!folded)}>{folded ? t("Show") : t("Hide")}</button>
      </div>
      {!folded && <>
        <ul className="flex flex-col gap-1 text-[14px] leading-5 text-text-primary">
          {brief.happened.map((l, i) => <li key={i}>{tx(l)}</li>)}
        </ul>
        {brief.open > 0 && <p className="text-body-2-regular text-text-secondary">{tn(brief.open, "{count} card needs you, below.", "{count} cards need you, below.")}</p>}
        {brief.today.length > 0 && <div className="flex flex-col gap-1">
          <p className="text-body-2-medium text-text-secondary">{t("Today")}</p>
          <ul className="flex flex-col gap-0.5 text-body-2-regular text-text-secondary">
            {brief.today.map((l, i) => <li key={i}>{tx(l)}</li>)}
          </ul>
        </div>}
      </>}
    </section>
  );
}

/** Chief of staff's home: "For today", in place of the old Needs you list. `fallback`: shown while the server can't
 *  answer suggestions (the old Needs you list), so the home is never empty. */
export function ForToday({ fallback }: { fallback?: ReactNode }) {
  const { items: all, brief, checkedAt, loading, error } = useSuggestions();
  // What an agent already said in a chat isn't shown again as a card.
  const spoken = useSpokenIds();
  const items = all.filter((s) => !spoken.has(s.id));
  const now = useMinute();
  const router = useRouter();
  const { openArtifact } = useFrame();
  const headId = useId();
  const open = (to: SuggestionOpen) => {
    const o = said<SuggestionOpen & { ask?: string }>(to);
    const here = typeof window !== "undefined" ? window.location.pathname : "";
    if (o.ask && o.agent === "chief" && here === "/agent") window.dispatchEvent(new CustomEvent("agent-frame:ask", { detail: o.ask }));
    else if (o.ask) goInApp(router.push, o);
    else if (o.agent === "chief" && (here === "/agent" || here === "/agent/chief") && o.panel && !Object.keys(o.params ?? {}).length) openArtifact(o.panel);
    else router.push(hrefFor(o));
  };
  if (error && !items.length) return <>{fallback ?? null}</>;
  if (loading) return <div className="h-24 w-full animate-pulse rounded-2xl bg-background-primary-default motion-reduce:animate-none" role="status" aria-label={t("Loading suggestions")} />;
  const checked = checkedLine(checkedAt, now);
  return (
    <section aria-labelledby={headId} className="flex w-full flex-col gap-2">
      <div className="flex items-baseline gap-2 ps-1">
        <h2 id={headId} className="text-body-medium text-text-primary">{t("For today")}</h2>
        {checked && <span className="text-body-2-regular text-text-tertiary">{checked}</span>}
      </div>
      <BriefBlock brief={brief} />
      {items.length ? <SuggestionsList items={items} open={open} label={t("For today")} />
        : <p className="ps-1 text-body-2-regular text-text-tertiary">{t("Nothing new")}{checked ? ` · ${checked}` : ""}</p>}
    </section>
  );
}

/** In the Mac app's main window: the menu bar panel asks to open an agent, a panel, or Chief's chat with a message
 *  (quick.rs sends window "gtm:open"). Same page: the frame opens it in place; another page: go there. */
export function DesktopOpenListener() {
  const router = useRouter();
  useEffect(() => {
    const f = (e: Event) => {
      const d = (e as CustomEvent<SuggestionOpen & { ask?: string | null; attach?: boolean; panel?: string | null }>).detail;
      if (!d?.agent) return;
      const o = said({ agent: d.agent, panel: d.panel ?? undefined, params: d.params ?? undefined, ask: d.ask ?? undefined, attach: !!d.attach });
      const path = o.agent === "chief" ? ["/agent", "/agent/chief"] : [`/agent/${o.agent}`];
      const here = path.includes(window.location.pathname);
      if (here && !o.attach && !Object.keys(o.params ?? {}).length) {
        if (o.panel) window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: o.panel }));
        if (o.ask) window.dispatchEvent(new CustomEvent("agent-frame:ask", { detail: o.ask }));
        return;
      }
      goInApp(router.push, o);
    };
    window.addEventListener("gtm:open", f);
    return () => window.removeEventListener("gtm:open", f);
  }, [router]);
  return null;
}
