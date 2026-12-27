"use client";
import { t, msg, tx } from "@/lib/i18n";

// Small shared pieces for the Search agent screens.
import { useShortOf } from "@/lib/wallet-guard";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { RiArrowRightUpLine } from "@remixicon/react";
import { useContext, useEffect, useRef, useState, type ReactNode, type TextareaHTMLAttributes } from "react";
import { Button, ButtonLink } from "@/components/agent-ui/base/buttons/button";
import { Status, tabIndexFor, tabKeys } from "@/components/agent-ui/kit";
import { useCredits } from "./support";
import { isLive } from "@/lib/mode";
import { StoreContext } from "@/lib/store/provider";
import { cents, money } from "@/lib/money";
import { cx } from "@/components/agent-ui/utils/cx";
import { PanelTitle as SharedPanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";

/** Usual prices in dollars when the server's price list isn't there (the demo): the same defaults the server starts from. */
const DEMO_USD: Record<string, number> = {
  "search.plan": 0.2, "search.brief": 0.04, "search.ai_visibility": 0.024, "search.competitor_research": 0.22, "search.competitor_read": 0.025,
  "search.content_audit": 0.007, "search.page_audit": 0.01, "search.read_page": 0.003, "search.keyword_research": 0.02, "search.serp_analyze": 0.012,
};
/** Paid checks read in the company's country: a guessed one is named beside their price until it's confirmed. */
const IN_COUNTRY = new Set(["search.plan", "search.ai_visibility", "search.competitor_research", "search.content_audit", "search.page_audit", "search.keyword_research", "search.serp_analyze"]);
/** "$0.20" for an action (Q48: no "about") (× units), from the company's own price list when live. "Free" when it costs nothing. */
export function usePrice(action: string, units = 1): string {
  // Company › Competitors shows these prices outside Search too, where there is no Search workspace to read.
  const m = useCredits(); const ctx = useContext(StoreContext)?.context;
  const c = isLive() ? m?.prices?.[action] : undefined;
  const usd = c !== undefined ? Number(c) * 0.01 * units : (DEMO_USD[action] ?? 0) * units;
  if (!usd) return "";
  const price = c !== undefined ? cents(Number(c) * units) : money(usd);
  return ctx?.countryGuessed && IN_COUNTRY.has(action) ? t("{price} · {country}, our guess", { price, country: ctx.country }) : price;
}

/**
 * Leaving /agent by any route the old components use (next/link, router.push): load the new page fully. Mounted once
 * in the agent layout. The agent CSS stays in a document once loaded, so an old page must never render in this one.
 */
export function useLeaveGuard() {
  const armed = useRef(false);
  useEffect(() => {
    armed.current = true;
    const onClick = (e: MouseEvent) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      const a = (e.target as HTMLElement | null)?.closest?.("a[href]") as HTMLAnchorElement | null;
      if (!a || a.target === "_blank" || a.hasAttribute("download")) return;
      const url = new URL(a.href, location.href);
      if (url.origin !== location.origin || url.pathname.startsWith("/agent")) return;
      e.preventDefault(); e.stopPropagation();
      location.assign(url.href);
    };
    document.addEventListener("click", onClick, true);
    return () => {
      document.removeEventListener("click", onClick, true);
      // A client-side move out of /agent (router.push in an old component): reload so the old page gets a clean document.
      setTimeout(() => { if (!location.pathname.startsWith("/agent")) location.reload(); }, 0); // ui-timer: after the move, reload the old page cleanly
    };
  }, []);
}

/** A quiet text button (Hide, Pause, Remove, Skip): no fill until hovered, so a card keeps one primary. */
// border-0 + bg-transparent: inside the editor island (no Tailwind reset) a bare button gets the browser's outset border.
export function Quiet({ children, onClick, title, disabled, type = "button", className }: { children: ReactNode; onClick?: () => void; title?: string; disabled?: boolean; type?: "button" | "submit"; className?: string }) {
  return (
    <button type={type} onClick={onClick} title={title ? tx(title) : undefined} disabled={disabled}
      className={cx("inline-flex min-h-11 cursor-pointer items-center justify-center rounded-lg border-0 bg-transparent px-2.5 text-body-medium whitespace-nowrap text-text-secondary transition-colors outline-none hover:bg-background-tertiary-default hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring disabled:cursor-not-allowed disabled:opacity-40 lg:min-h-8", className)}>
      {children}
    </button>
  );
}

export const CONNECT_RE = /^\/(connections|settings\/your-ai)/;
/** Back from connecting a tool in another tab: reload this chat once so the new connection shows. */
export function useBackFromConnect() {
  useEffect(() => {
    const f = () => { try { if (sessionStorage.getItem("agent-connecting")) { sessionStorage.removeItem("agent-connecting"); location.reload(); } } catch { /* fine */ } };
    window.addEventListener("focus", f); return () => window.removeEventListener("focus", f);
  }, []);
}

/** The one primary for a card: price above on phones, beside on desktop. */
export function Primary({ label, price, onClick, href, disabled, title, variant = "primary", busy = false }: { label: string; price?: string; onClick?: () => void; href?: string; disabled?: boolean; title?: string; variant?: "primary" | "secondary" | "ghost"; /** Working on it: spinner + the same label, clicks ignored. */ busy?: boolean }) {
  // A paid button the wallet can't cover says so instead of failing (lib/wallet-guard).
  const short = useShortOf(price, !!liveCompany()); if (short) { disabled = true; title = short; }
  const cls = variant === "primary" ? "max-sm:h-11 max-sm:flex-1" : "max-sm:h-11";
  const ext = !!href && /^https?:/.test(href);
  // Calm pass (kit CardActions): the price sits inside its paying button as small muted text; never "Free".
  const paid = !!price && !/^free/i.test(price);
  const tag = paid ? <span className="ms-1.5 shrink-0 text-[13px] font-normal whitespace-nowrap tabular-nums opacity-70">{price}</span> : null;
  return (
    <span className={variant === "primary" ? "flex min-w-0 items-center max-sm:w-full" : "flex items-center"}>
      {variant === "ghost" && !href ? <Quiet onClick={onClick} disabled={disabled || busy} title={title}>{busy && <span aria-hidden className="me-1.5 inline-block size-3.5 shrink-0 rounded-full border-2 border-current border-t-transparent opacity-70 motion-safe:animate-spin" />}{tx(label)}{tag}</Quiet> : href ? (
        <ButtonLink size="small" variant={variant} href={href} target={ext ? "_blank" : undefined} rel={ext ? "noreferrer" : undefined} title={title} className={cls} trailingIcon={ext ? RiArrowRightUpLine : undefined}>
          {tx(label)}{tag}
        </ButtonLink>
      ) : (
        <Button size="small" variant={variant} onClick={onClick} disabled={disabled} busy={busy} title={title} className={cls}>
          {tx(label)}{tag}
        </Button>
      )}
    </span>
  );
}

/** A quiet "Open full view" link to the current screen for what the panel leaves out. */
/** A textarea that grows with its text. `field-sizing: content` is Chrome-only, so the height is set from scrollHeight, again when the width changes. */
export function AutoTextarea(props: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  const ref = useRef<HTMLTextAreaElement>(null);
  const fit = () => { const el = ref.current; if (!el) return; el.style.height = "auto"; el.style.height = `${el.scrollHeight}px`; };
  useEffect(fit, [props.value]);
  useEffect(() => { const el = ref.current; if (!el || typeof ResizeObserver === "undefined") return; let w = el.clientWidth; const ro = new ResizeObserver(() => { if (el.clientWidth !== w) { w = el.clientWidth; fit(); } }); ro.observe(el); return () => ro.disconnect(); }, []);
  return <textarea ref={ref} {...props} style={{ overflow: "hidden", ...props.style }} />;
}


/** Panel opening: the shared PanelTitle; a title that repeats the header's name is said to screen readers only. */
const PANEL_NAMES = new Set<string>([msg("Rankings"), msg("AI answers"), msg("Competitors"), msg("Content audit"), msg("Ideas"), msg("Plan"), msg("Search work"), msg("Work"), msg("Setup"), msg("Set up Search"), msg("Upload a plan"), msg("Bring in an article"), msg("New content"), msg("Competitor changes"), msg("Where pages go"), msg("Connect your AI"), msg("Flows"), msg("Plays"), msg("Content plan"), msg("Repurpose"), msg("Ask the AIs"), msg("Details"), msg("Topical map"), msg("Keyword research"), msg("SERP analysis"), msg("Page check"), msg("Site fixes"), msg("Improve an existing page"), msg("Link outreach"), msg("Earn mentions"), msg("Edit the page")]);
export function PanelTitle({ title, sub, right }: { title: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  const repeat = typeof title === "string" && PANEL_NAMES.has(title);
  if (repeat && !sub && !right) return <h2 className="sr-only">{title}</h2>;
  return <SharedPanelTitle title={repeat ? <span className="sr-only">{title}</span> : title} sub={sub} right={right} />;
}

/** A numbers row: label left, value right-aligned and tabular. */
export function Figure({ label, value, hint }: { label: ReactNode; value: ReactNode; hint?: string }) {
  return (
    <div className="flex min-h-9 items-center gap-3" title={hint ? tx(hint) : undefined}>
      <span className="min-w-0 flex-1 truncate text-body-regular text-text-secondary">{typeof label === "string" ? tx(label) : label}</span>
      <span className="shrink-0 text-end text-body-medium text-text-primary tabular-nums">{value}</span>
    </div>
  );
}

/** A position move in words: places up (better, green) or down (worse, red). `places` > 0 = moved up. */
export function PosMove({ places }: { places: number }) {
  if (!places) return <Status size="sm" className="justify-center">{t("same")}</Status>;
  return <Status size="sm" tone={places > 0 ? "good" : "red"} className="justify-center whitespace-nowrap">{Math.abs(places)} {places > 0 ? t("up") : t("down")}</Status>;
}
/** An average position change: lower is better, so it says better or worse (never a bare arrow). */
export function PosChange({ now, before }: { now: number; before: number }) {
  const d = Math.round((now - before) * 10) / 10;
  if (!d) return <Status size="sm">{t("same")}</Status>;
  return <Status size="sm" tone={d < 0 ? "good" : "red"} className="whitespace-nowrap">{Math.abs(d)} {d < 0 ? t("better") : t("worse")}</Status>;
}

/** Light, dark or the computer's setting: the same choice and storage as Settings › Account (`gtm-theme`). */
export type ThemePick = "light" | "dark" | "system";
export function useThemePick(): [ThemePick, (t: ThemePick) => void] {
  const read = (): ThemePick => { if (typeof document === "undefined") return "light"; const t = document.documentElement.getAttribute("data-theme"); return t === "dark" || t === "system" ? t : "light"; };
  const [t, setT] = useState<ThemePick>("light");
  useEffect(() => setT(read()), []);
  const set = (x: ThemePick) => {
    try { if (x === "light") localStorage.removeItem("gtm-theme"); else localStorage.setItem("gtm-theme", x); } catch { /* private window */ }
    if (x === "light") document.documentElement.removeAttribute("data-theme"); else document.documentElement.setAttribute("data-theme", x);
    setT(x);
  };
  return [t, set];
}

/** Calm tabs: at most four, the rest under "More" (grey pill for the one open). */
export function CalmTabs({ items, value, onChange, max = 4, label = msg("Views") }: { items: readonly (readonly [string, string])[]; value: string; onChange: (v: string) => void; max?: number; label?: string }) {
  const shown = items.length > max ? items.slice(0, max - 1) : items;
  const rest = items.length > max ? items.slice(max - 1) : [];
  const inRest = rest.find(([k]) => k === value);
  const pill = (on: boolean) => cx("flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium whitespace-nowrap transition-colors max-lg:h-11", on ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover");
  const any = shown.some(([k]) => k === value);
  return (
    <div className="flex min-w-0 flex-wrap items-center gap-1">
      <div role="tablist" aria-label={tx(label)} onKeyDown={tabKeys} className="flex flex-wrap items-center gap-1">
        {shown.map(([k, l], i) => <button key={k} type="button" role="tab" aria-selected={value === k} tabIndex={tabIndexFor(value === k, i === 0, any)} onClick={() => onChange(k)} className={pill(value === k)}>{tx(l)}</button>)}
      </div>
      {rest.length > 0 && (
        <Dropdown>
          <DropdownTrigger aria-label={t("More views")} className={pill(!!inRest)}>{inRest ? tx(inRest[1]) : t("More")}</DropdownTrigger>
          <DropdownPopover aria-label={t("More views")} placement="bottom start" className="w-56">
            {rest.map(([k, l]) => <DropdownItem key={k} selected={value === k} onSelect={() => onChange(k)}>{tx(l)}</DropdownItem>)}
          </DropdownPopover>
        </Dropdown>
      )}
    </div>
  );
}
