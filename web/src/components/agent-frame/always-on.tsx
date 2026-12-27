"use client";
import { t } from "@/lib/i18n";
// The desktop app's "Make your agents work 24/7" places: whatever only a server gives (running while the
// laptop sleeps, teammates, tools that reach the app from the internet, tools we don't list) points to a call where we
// set it up. Servers come only through that call. GET /api/desktop/asleep says `{ desktop: true }` (plus the last sleep,
// `from`/`to`) on the desktop and `{}` on a server, so on a server all of these disappear.
import { RiArrowRightSLine, RiCloseLine, RiFlashlightLine, RiMoonLine } from "@remixicon/react";
import { useEffect, useState } from "react";
import { Dialog } from "@/components/agent-ui/kit";
import { liveCompany } from "./frame-api";
import { Group, Primary, Row } from "./ui";

export const BOOK = "https://www.gtmengineers.si/book";
/** The team's calendar (a Cal.com event, "team/event"), the same one the website's /book page shows, set when the app is
 *  built (VITE_CAL_LINK). Without it, Book a call opens the website's booking page instead. */
export const CAL: string = (import.meta.env.VITE_CAL_LINK ?? "").trim().replace(/^https:\/\/cal\.com\//, "");

/** The calendar's address with what we know filled in: name, email, and a note saying where in the app they asked.
 *  No calendar set at build time: the website's booking page (it shows the same calendar), still inside the app. */
function calUrl(topic: string, embed: boolean) {
  if (!CAL) return BOOK;
  const c = liveCompany();
  const dark = typeof document !== "undefined" && document.documentElement.classList.contains("dark");
  const q = new URLSearchParams({ layout: "month_view", theme: dark ? "dark" : "light" });
  if (embed) q.set("embed", "gtme");
  if (c?.first) q.set("name", c.first);
  // The Mac app's own placeholder address (…@….local) is no use to our team: leave the email for them to type.
  if (c?.email && !/\.local$/i.test(c.email)) q.set("email", c.email);
  q.set("notes", ["From the app: " + topic, c?.name && `Company: ${c.name}`, c?.site && `Website: ${c.site}`].filter(Boolean).join(" · "));
  return `https://cal.com/${CAL}?${q}`;
}

/** "Book a call" that opens the calendar inside the app, not a website. `topic` goes into the booking's notes. */
export function BookCall({ topic, label, variant = "secondary" }: { topic: string; label?: string; variant?: "primary" | "secondary" | "ghost" }) {
  const [open, setOpen] = useState(false);
  return <>{<Primary label={label ?? t("Book a call")} variant={variant} onClick={() => setOpen(true)} />}{open && <BookDialog topic={topic} onClose={() => setOpen(false)} />}</>;
}

/** Opens the booking calendar in the app, from anywhere (Help, Make your agents work 24/7, the after-sleep line):
 *  one click, no page or button in between. `topic` goes into the booking's notes. */
export const openBooking = (topic: string) => window.dispatchEvent(new CustomEvent("agent-frame:book", { detail: topic }));

/** Mounted once on every agent page (app/agent/layout.tsx): the calendar that openBooking opens. */
export function BookHost() {
  const [topic, setTopic] = useState<string | null>(null);
  useEffect(() => { const f = (e: Event) => setTopic(String((e as CustomEvent<string>).detail || "Help")); window.addEventListener("agent-frame:book", f); return () => window.removeEventListener("agent-frame:book", f); }, []);
  return topic ? <BookDialog topic={topic} onClose={() => setTopic(null)} /> : null;
}

function BookDialog({ topic, onClose }: { topic: string; onClose: () => void }) {
  const [src] = useState(() => calUrl(topic, true));
  const [booked, setBooked] = useState(false);
  useEffect(() => {
    // The calendar says when a booking went through (Cal.com's embed events), so the header can say so too.
    const on = (e: MessageEvent) => {
      if (e.origin !== "https://cal.com" && e.origin !== "https://app.cal.com") return;
      const d = e.data as { type?: unknown; fullType?: unknown } | null;
      if (/bookingSuccessful/.test(String(d?.type ?? "") + String(d?.fullType ?? ""))) setBooked(true);
    };
    window.addEventListener("message", on);
    return () => window.removeEventListener("message", on);
  }, []);
  return (
    <Dialog label={t("Book a call")} onClose={onClose} overlayClassName="gtm-agent fixed inset-0 z-[110] flex items-center justify-center bg-black/50 sm:p-4" className="relative flex h-dvh w-full flex-col overflow-hidden bg-background-full shadow-xl sm:h-[min(760px,calc(100dvh-32px))] sm:w-[min(1000px,calc(100vw-32px))] sm:rounded-3xl">
      <div className="flex items-center gap-3 border-b border-separator-border px-5 py-3">
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-body-medium text-text-primary">{booked ? t("You're booked. See you on the call.") : t("Book a call with our team")}</span>
          <span className="truncate text-body-2-regular text-text-secondary">{booked ? t("The invite is in your email.") : <>{t("30 minutes · we set it up for you")} · <a href="mailto:hello@gtmengineers.si?subject=Help" className="text-text-secondary underline underline-offset-2 hover:text-text-primary">{t("Or email hello@gtmengineers.si")}</a></>}</span>
        </span>
        <Primary label={t("Open in browser")} variant="ghost" href={calUrl(topic, false)} />
        <button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-text-secondary hover:bg-background-secondary-hover"><RiCloseLine className="size-5" aria-hidden /></button>
      </div>
      <iframe src={src} title={t("Book a call")} className="min-h-0 w-full flex-1 border-0 bg-background-full" allow="payment" />
    </Dialog>
  );
}
export type Desktop = { desktop: boolean; asleep?: { from: string; to: string } };

let cached: Promise<Desktop> | null = null;
const load = () => (cached ??= fetch("/api/desktop/asleep", { cache: "no-store" })
  .then((r): Promise<{ desktop?: unknown; from?: unknown; to?: unknown }> => (r.ok ? r.json() : Promise.resolve({})))
  .then((j): Desktop => ({ desktop: j?.desktop === true, ...(j?.desktop === true && typeof j.from === "string" && typeof j.to === "string" ? { asleep: { from: j.from, to: j.to } } : {}) }))
  .catch(() => ({ desktop: false })));

/** Once per page load: on the desktop app or not, and the last sleep there (in the last 12 hours). */
export function useDesktop(): Desktop {
  const [d, setD] = useState<Desktop>({ desktop: false });
  useEffect(() => { let on = true; void load().then((v) => on && setD(v)); return () => { on = false; }; }, []);
  return d;
}

/** A tool that needs the app reachable from the internet, on the desktop: the call instead of set-up steps. */
export function Needs247({ title }: { title?: string }) {
  const row = <Row label={t("Needs your agents running 24/7")} sub={t("We set it up with you")}><BookCall topic={title ? `${title} needs the agents running 24/7` : "Agents running 24/7"} /></Row>;
  return title === undefined ? row : <Group title={title}>{row}</Group>;
}

/** Settings › Connections, everywhere: a tool that isn't listed is connected for them. */
export function MissingToolRow() {
  return <Row label={t("Don't see your tool?")} sub={t("We'll connect it for you")}><BookCall topic="Connect a tool that isn't listed" /></Row>;
}

/** Settings › Team on the desktop: a join link to this laptop can't be opened by a teammate. */
export function TeamOnServer() {
  return <Group><Row label={t("Work with your team")} sub={t("We set up a shared space for your team and move your data there")}><BookCall topic="Work with my team (shared space)" /></Row></Group>;
}

/** The agent sidebar's last line, desktop only: opens the booking calendar. */
export function SidebarAlwaysOn() {
  const { desktop } = useDesktop();
  if (!desktop) return null;
  // One click opens the calendar.
  return (
    <button type="button" onClick={() => openBooking("Agents running 24/7")} className="flex min-h-11 w-full cursor-pointer items-center gap-1.5 rounded-[10px] px-2 py-1.5 text-start text-body-2-regular text-text-tertiary outline-none hover:bg-background-tertiary-default hover:text-text-secondary focus-visible:ring-2 focus-visible:ring-border-focus-ring lg:min-h-8">
      <RiFlashlightLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
      <span className="min-w-0 flex-1 truncate">{t("Make your agents work 24/7")}</span>
      <RiArrowRightSLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
    </button>
  );
}

const clock = (iso: string) => new Date(iso).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
const KEY = "gtm-asleep-seen";

/** Work's top line after the laptop slept: when, the way to keep them running, and a dismiss kept per sleep. */
export function SleptLine() {
  const { asleep } = useDesktop();
  const [seen, setSeen] = useState<string | null>(null);
  useEffect(() => { try { setSeen(localStorage.getItem(KEY)); } catch { /* private mode */ } }, []);
  if (!asleep || seen === asleep.to) return null;
  const hide = () => { setSeen(asleep.to); try { localStorage.setItem(KEY, asleep.to); } catch { /* private mode */ } };
  return (
    <div role="status" className="flex items-center gap-2 rounded-xl bg-background-secondary-default py-2 ps-3 pe-1.5 text-body-2-regular text-text-secondary">
      <RiMoonLine className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
      <span className="min-w-0 flex-1">
        {t("Your agents paused while your laptop slept ({from} to {to})", { from: clock(asleep.from), to: clock(asleep.to) })}{" "}
        <button type="button" onClick={() => openBooking("Agents paused while the laptop slept")} className="cursor-pointer whitespace-nowrap text-text-primary underline-offset-2 hover:underline">{t("Keep them running 24/7")}</button>
      </span>
      <button type="button" aria-label={t("Dismiss")} onClick={hide} className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-tertiary-default"><RiCloseLine className="size-4" aria-hidden /></button>
    </div>
  );
}
