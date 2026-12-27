"use client";
import { msg, t, tx } from "@/lib/i18n";

// Hover help, the BoardUI way.
// BoardUI puts its Tooltip on icon-only buttons (and an "About" info button), opens after 200 ms, closes at once, and
// opens the next one straight away while you move between them (react-aria's warm-up). We do the same, opt-in only:
// - <Hint text> wraps one element in BoardUI's Tooltip (react-aria), delay 200.
// - <HintLayer/> (once, in the agent layout) shows the same surface for elements marked data-hint="…", and for
//   data-hint-cut elements only while their text is actually cut short. Nothing is detected automatically.
// - term("Asks first") marks a jargon/status word with its meaning from the word list below (agents add theirs with
//   addHints in their own hints.ts); priceLine("$0.04") gives a price its one short line.
import { useEffect, useRef, useState, type DOMAttributes, type ReactElement, type ReactNode } from "react";
import type { FocusableElement } from "@react-types/shared";
import { createPortal } from "react-dom";
import { walletOn } from "@/lib/mode";
import { Focusable } from "react-aria-components";
import { Tooltip, TooltipTrigger, TOOLTIP_CARETS } from "@/components/agent-ui/base/tooltip/tooltip";

/* ------------------------------------------------------------------ the map */

/** Word → what it means and what to do next. Keys match the whole visible text, case-insensitive. */
const HINTS = new Map<string, string>();
/** Patterns for words with a name or number in them ("Waiting for Jordan"). */
const PATTERNS: [RegExp, (m: RegExpMatchArray) => string][] = [];

/** Add hints from any agent's folder: addHints({ "Ready to send": "…" }, [[/^Waiting for (\w+)/, (m) => `…${m[1]}…`]]). */
export function addHints(words: Record<string, string>, patterns: [RegExp, (m: RegExpMatchArray) => string][] = []) {
  for (const [k, v] of Object.entries(words)) HINTS.set(k.trim().toLowerCase(), v);
  PATTERNS.push(...patterns);
}
export function hintFor(text: string): string | undefined {
  const t = text.trim().replace(/[.…]+$/, "").toLowerCase();
  if (!t || t.length > 60) return undefined;
  const hit = HINTS.get(t) ?? HINTS.get(`${t}…`);
  if (hit) return tx(hit);
  for (const [re, f] of PATTERNS) { const m = text.trim().match(re); if (m) return f(m); }
  // "Interested · Tier 1 · Priya": explain each known part.
  if (text.includes(" · ")) {
    const parts = text.split(" · ").map((x) => x.trim()).filter((x) => !x.includes(" · "));
    const said = parts.map((x) => { const h = hintFor(x); return h ? `${x}: ${h}` : ""; }).filter(Boolean);
    if (said.length) return said.join("\n");
  }
  return undefined;
}

// The shared words (kit, frame, the table, Work). Agents add their own in their folders.
addHints({
  "Asks first": msg("Anything that costs money or goes out waits for your yes. Change it in Settings › Permissions."),
  "Bypass all": msg("Goes ahead without asking, but never spends past your budget."),
  "Needs you": msg("Nothing moves until you press something here."),
  "Up to date": msg("Nothing waits on you and nothing is running."),
  "Running": msg("Working now. It keeps going if you leave this page; the result lands in Work."),
  "Thinking": msg("Working on an answer. It keeps going if you leave."),
  "Waiting": msg("Someone else has it now. You'll see it here when they answer."),
  "Done": msg("Finished. Open it to see what it did."),
  "Paused": msg("Nothing runs until you turn it back on."),
  "Locked": msg("Not in your plan yet. Ask your GTM Engineers team to turn it on."),
  "Stopped": msg("It hit a problem and stopped. The line next to it says what to fix."),
  "Draft": msg("Not sent or published yet. Edit it, then approve it."),
  "Scheduled": msg("Goes out at the time shown. Change or cancel it from Work."),
  "Keeps going if you leave": msg("Keeps going even if you close this tab. You'll find it in Work."),
  "Ready to send": msg("Checked and approved. It goes out at the next send time; open it to hold or change it."),
  "Risky": msg("The address may bounce. It's held back unless you choose to send it anyway."),
  "Unsure": msg("We couldn't tell if it's a fit. Look at the row, then keep it or drop it."),
  "Verified": msg("The email was checked and should deliver."),
  "Not found": msg("No tool found a value. Try another tool on this column, or leave it empty."),
  "Finding": msg("Tools are looking now. It fills in by itself."),
  "Queued": msg("Waiting its turn. It runs in a moment."),
  "Not run": msg("Not filled in yet. Press ▶ to fill it. You see the price first."),
  "Error": msg("We couldn't find this one. Open it to see why, or try again."),
  "On hold": msg("Held until you release it."),
  "Waiting for your AI": msg("Your own Claude or ChatGPT writes this. Keep its app open on your computer so it can finish."),
  "Skipped": msg("Skipped: this row didn't match the column's rule."),
  "Today": msg("Everything below happened today."),
  "This week": msg("Everything below happened this week."),
  "Connected": msg("Signed in and working. Nothing to do."),
  "Needs a new sign-in": msg("The sign-in expired. Reconnect it so the agents that use it can keep going."),
  "Coming soon": msg("Not available yet. You can ask to be told when it's ready."),
  "Not connected": msg("Connect it to let agents read from it or post to it. Nothing posts without your yes."),
}, [
  [/^Waiting (?:for|on) (\w+)/i, (m) => t("{value1} has it now. You'll see it here when they answer; nudge them from Work.", { value1: m[1] })],
  [/^Sent to (\w+)/i, (m) => t("{value1} has it to check. Nothing goes out until they answer.", { value1: m[1] })],
  [/^Step (\d+) of (\d+)/i, (m) => t("This flow is on step {value1} of {value2}. Steps that cost money or go out wait for your yes.", { value1: m[1], value2: m[2] })],
  [/^Needs you: (.+)/i, (m) => t("Nothing moves until you {value1}. Open the agent to do it.", { value1: m[1] })],
  [/^(\d+) need you$/i, (m) => t("{value1} things wait on a person. Open Work to see them.", { value1: m[1] })],
  [/^Work · (\d+)$/i, (m) => t("{value1} things across your agents wait on you. Open Work to clear them.", { value1: m[1] })],
  [/^(?:See )?(\d+) more in Work$/i, () => t("The rest of what waits on you. Open Work to see all of it.")],
  [/^Update ready/i, () => t("A new version of this agent's skill is out. It keeps using the old one until you say yes.")],
]);

/** A price's hover: what it covers and the usual range (similar runs cost 0.7×–1.5×). */
export function priceHint(price: string, what?: string): string {
  const m = price.match(/\$\s?([\d,]+(?:\.\d+)?)/);
  if (!m) return "";
  const n = parseFloat(m[1]!.replace(/,/g, ""));
  const unit = price.slice((m.index ?? 0) + m[0].length).trim().replace(/^·\s*/, "");
  const f = (x: number) => (x >= 100 ? `$${Math.round(x)}` : x >= 1 ? `$${x.toFixed(2)}` : `$${x.toFixed(x < 0.01 ? 4 : 2)}`);
  const covers = what ? t("Covers: {what}{unit}.", { what: tx(what), unit: unit ? ` (${unit})` : "" }) : unit ? t("Covers {unit}.", { unit }) : t("Covers this step.");
  return walletOn() ? t("{covers} Usually {low}–{high}. Taken from your wallet only when it runs; nothing if it fails.", { covers, low: f(n * 0.7), high: f(n * 1.5) }) : t("{covers} Usually {low}–{high}. Billed to your own account only when it runs; nothing if it fails.", { covers, low: f(n * 0.7), high: f(n * 1.5) });
}


/** Props that mark a jargon/status word with its meaning: <span {...term("Risky")}>Risky</span>. */
export function term(word: string): { "data-hint"?: string } {
  const h = hintFor(word);
  return h ? { "data-hint": h } : {};
}
/** A price's one short line: "Taken when it runs · usually $0.03–$0.06". */
export function priceLine(price?: string): { "data-hint"?: string } {
  if (!price || /^free$/i.test(price.trim())) return {};
  const m = price.match(/\$\s?([\d,]+(?:\.\d+)?)/);
  if (!m) return {};
  const n = parseFloat(m[1]!.replace(/,/g, ""));
  const f = (x: number) => (x >= 100 ? `$${Math.round(x)}` : x >= 1 ? `$${x.toFixed(2)}` : `$${x.toFixed(x < 0.01 ? 4 : 2)}`);
  return { "data-hint": t("Taken when it runs · usually {low}–{high}", { low: f(n * 0.7), high: f(n * 1.5) }) };
}

/* ------------------------------------------------------------------ <Hint> */

/** One element with BoardUI's Tooltip. `children` must be one focusable element (a button, a link). */
export function Hint({ text, children, side = "top" }: { text?: ReactNode; children: ReactElement; side?: "top" | "bottom" | "start" | "end" }) {
  if (!text) return children;
  return (
    <TooltipTrigger delay={200}>
      <Focusable>{children as ReactElement<DOMAttributes<FocusableElement>, string>}</Focusable>
      <Tooltip placement={side}>{text}</Tooltip>
    </TooltipTrigger>
  );
}

/* ------------------------------------------------------------------ the layer (opt-in) */

type Shown = { text: string; x: number; y: number; below: boolean; n: number };
const textOf = (el: Element) => (el.textContent ?? "").replace(/\s+/g, " ").trim();
const cutShort = (el: HTMLElement) => el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1;

/** Only what's marked: data-hint, or data-hint-cut while its text is cut short. */
function hintAt(start: Element): { text: string; anchor: Element } | null {
  const own = start.closest("[data-hint], [data-hint-cut]");
  if (!own) return null;
  const t = own.getAttribute("data-hint");
  if (t) return { text: t, anchor: own };
  if (cutShort(own as HTMLElement)) return { text: textOf(own), anchor: own };
  return null;
}

export function HintLayer() {
  const [shown, setShown] = useState<Shown | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const anchor = useRef<Element | null>(null);
  // react-aria's warm-up: once a tooltip has shown, the next opens at once until 500 ms pass with none open.
  const warmUntil = useRef(0);
  useEffect(() => {
    const root = document.querySelector(".agent-root") ?? document.body;
    let n = 0;
    // Screen readers: while a hint shows, it describes its element (aria-describedby → one hidden node that holds the
    // words). Set at once, before the visual delay, so a keyboard focus reads it. Elements that already describe
    // themselves with the same words (a disabled button's reason) are marked data-hint-described and left alone.
    const desc = document.createElement("span");
    desc.id = "gtm-hint-desc"; desc.hidden = true; document.body.appendChild(desc);
    const link = (el: Element | null, on: boolean) => {
      if (!el || el.hasAttribute("data-hint-described")) return;
      const ids = (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter((x) => x && x !== desc.id);
      if (on) ids.push(desc.id);
      if (ids.length) el.setAttribute("aria-describedby", ids.join(" ")); else el.removeAttribute("aria-describedby");
    };
    const hide = () => {
      if (timer.current) clearTimeout(timer.current);
      if (anchor.current) warmUntil.current = Math.max(warmUntil.current === Infinity ? 0 : warmUntil.current, Date.now() + 500);
      link(anchor.current, false);
      anchor.current = null; setShown(null);
    };
    const show = (el: Element, delay: number) => {
      const h = hintAt(el);
      if (!h) { if (anchor.current && !anchor.current.contains(el)) hide(); return; }
      if (anchor.current === h.anchor) return;
      hide(); anchor.current = h.anchor;
      desc.textContent = h.text; link(h.anchor, true);
      timer.current = setTimeout(() => { // ui-timer: hover delay before a hint shows
        const r = h.anchor.getBoundingClientRect();
        if (!r.width || !document.contains(h.anchor)) return;
        const below = r.top < 64;
        warmUntil.current = Infinity;
        setShown({ text: h.text, x: Math.min(Math.max(r.left + r.width / 2, 124), window.innerWidth - 124), y: below ? r.bottom + 10 : r.top - 10, below, n: ++n });
      }, Date.now() < warmUntil.current ? 0 : delay);
    };
    const over = (e: Event) => { if (e.target instanceof Element) show(e.target, 200); };
    const out = (e: PointerEvent) => { if (anchor.current && !(e.relatedTarget instanceof Node && anchor.current.contains(e.relatedTarget))) hide(); };
    const focus = (e: FocusEvent) => { const t = e.target; if (t instanceof Element && t.matches(":focus-visible")) show(t, 0); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") hide(); };
    root.addEventListener("pointerover", over, true);
    root.addEventListener("pointerout", out as EventListener, true);
    root.addEventListener("focusin", focus as EventListener, true);
    root.addEventListener("focusout", hide, true);
    root.addEventListener("pointerdown", hide, true);
    window.addEventListener("scroll", hide, true);
    window.addEventListener("keydown", esc);
    return () => {
      root.removeEventListener("pointerover", over, true); root.removeEventListener("pointerout", out as EventListener, true);
      root.removeEventListener("focusin", focus as EventListener, true); root.removeEventListener("focusout", hide, true);
      root.removeEventListener("pointerdown", hide, true); window.removeEventListener("scroll", hide, true); window.removeEventListener("keydown", esc);
      link(anchor.current, false); desc.remove();
    };
  }, []);
  if (!shown || typeof document === "undefined") return null;
  const caret = shown.below ? TOOLTIP_CARETS.bottom : TOOLTIP_CARETS.top;
  // BoardUI Tooltip's surface, caret and entrance (scale 0.9 + blur 4px + fade, 200 ms), placed by hand.
  return createPortal(
    <div role="tooltip" aria-hidden key={shown.n} className="gtm-tip pointer-events-none fixed z-[130] flex flex-col items-center" style={{ left: shown.x, top: shown.y, transform: `translate(-50%, ${shown.below ? "0" : "-100%"})` }}>
      {shown.below && <svg width={caret.width} height={caret.height} viewBox={`0 0 ${caret.width} ${caret.height}`} className="-mb-px block overflow-visible fill-background-primary-default stroke-border-button-default"><path d={caret.path} /></svg>}
      <div className="max-w-[240px] select-none rounded-lg border border-border-button-default bg-background-primary-default px-2.5 py-1.5 text-caption-1-medium whitespace-pre-line text-text-primary shadow-dropdown">{tx(shown.text)}</div>
      {!shown.below && <svg width={caret.width} height={caret.height} viewBox={`0 0 ${caret.width} ${caret.height}`} className="-mt-px block overflow-visible fill-background-primary-default stroke-border-button-default" style={{ filter: `drop-shadow(${caret.shadow} rgb(0 0 0 / 0.05))` }}><path d={caret.path} /></svg>}
    </div>,
    document.querySelector(".agent-root") ?? document.body,
  );
}
