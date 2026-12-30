"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// The Flows library as BoardUI's Marketplace. The settings-modal
// shell (871×614, 24px radius, round close), a search field, pill tabs Discover · All flows · Scheduled · Connections,
// "Suggested this week" teammate boxes, per-agent tool boxes with a full-width white Run pill (price inside, never
// "Free"), and a detail view. Address: ?open=flows | flows:all | flows:scheduled | flows:connections | flows:flow:<id>.
import { goalReached } from "@/lib/goals";
import { RiArrowLeftSLine, RiArrowRightSLine, RiCheckLine, RiCloseLine, RiSearchLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { AgentAvatar, tableSpecOf, useAction, ViewSkeleton } from "@/components/agent-ui/kit";
import type { ActionName, TablePage } from "@/contracts/shape";
import { cx } from "@/components/agent-ui/utils/cx";
import { Dialog } from "@/components/agent-ui/kit/a11y";
import { runFlowAnywhere } from "./flows-library";
import { AGENTS, agentOf, allFlows, flowById, type AgentEntry, type FlowDef } from "./registry";
import { Primary, Status, ToolLogo } from "./ui";
import { allTools, ClayTable, scheduleKey, toolById, type ToolDef } from "@/components/agent-ui/kit";
import { customDef, liveCompany, useCustomAgents } from "./frame-api";
import { SlackChat } from "./live-slack";
import type { Schedule } from "@/contracts/frame";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { RiAddLine, RiBookOpenLine } from "@remixicon/react";
import { whenLine, type AgentTrigger } from "@/lib/playbooks";
import { runAction } from "@/lib/data/hooks";
import { OPEN_SIGNINS, useConnect } from "./live-jobs";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { Logo } from "@/components/agent-ui/kit/logo";
import { AllTools } from "./all-tools";
import { ClarityRow } from "./clarity-row";

// "Plays": nearly full screen, every section in a left
// rail (a side nav, not a tab strip), dense rows three to a line. Addresses stay flows:* so old links keep working.
const RAIL: [string, string][] = [["discover", msg("Discover")], ["all", msg("All plays")], ["playbooks", msg("Playbooks")], ["agents", msg("Agents")]];
const RAIL_MORE: [string, string][] = [["tools", msg("Tools")], ["connections", msg("Connections")], ["scheduled", msg("Schedules & triggers")]];
const SUGGESTED = ["search.competitors", "search.refresh", "abm.accounts", "linkedin.carousel"];
const paid = (p?: string) => !!p && !/^free$/i.test(p.trim());
/** A tool's price as the company sees it: a real company's panel price when it has one. */
const priceOf = (t: ToolDef) => (t.livePrice && liveCompany() ? t.livePrice : t.price);

/** BoardUI's white full-width pill ("Add"), with our price inside in muted text. */
/** A goal playbook whose goal is met: it says so instead of On/Off. */
const done = (p: { goal?: Parameters<typeof goalReached>[0] & { plan?: { state?: string } } }) => !!p.goal && p.goal.plan?.state === "approved" && goalReached(p.goal);

function RunPill({ price, onClick, label = t("Run") }: { price?: string; onClick: () => void; label?: string }) {
  return (
    <button type="button" onClick={(e) => { e.stopPropagation(); onClick(); }}
      className="flex h-[30px] w-full cursor-pointer items-center justify-center gap-1.5 rounded-full bg-background-primary-default text-body-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default transition-colors hover:bg-background-primary-hover max-lg:h-11">
      {tx(label)}{paid(price) && <span className="text-[13px] font-normal text-text-tertiary tabular-nums">{price}</span>}
    </button>
  );
}

function Section({ title, onAll, children }: { title: string; onAll?: () => void; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <div className="flex items-center justify-between px-2">
        <h3 className="text-[14px] leading-5 font-medium text-text-primary">{tx(title)}</h3>
        {onAll && <button type="button" onClick={onAll} className="flex cursor-pointer items-center gap-0.5 text-[14px] leading-5 font-medium text-text-secondary hover:text-text-primary"><span className="px-0.5">{t("View all")}</span><RiArrowRightSLine className="size-4" aria-hidden /></button>}
      </div>
      {children}
    </section>
  );
}

/** "Meet your next teammate": a centred box, the agent's face, the flow, the agent in grey. */
function TeammateBox({ f, onOpen }: { f: FlowDef; onOpen: () => void }) {
  const a = agentOf(f.agent)!;
  return (
    <button type="button" onClick={onOpen} className="flex h-[130px] min-w-0 cursor-pointer flex-col items-center justify-center gap-2 rounded-2xl bg-background-secondary-default px-2 py-4 text-center transition-colors hover:bg-background-secondary-hover">
      <AgentAvatar tint={a.tint} agent={a.key} size="nav" />
      <span className="flex min-w-0 flex-col gap-0.5">
        <span className="line-clamp-1 text-[14px] leading-5 font-medium text-text-primary">{tx(f.name)}</span>
        <span className="truncate text-[14px] leading-5 text-text-tertiary">{tx(a.name)}</span>
      </span>
    </button>
  );
}


/** A play as one dense row: face, name, agent · usual cost, one line; Run on the right. */
function FlowRow({ f, onOpen, onRun }: { f: FlowDef; onOpen: () => void; onRun: () => void }) {
  const a = agentOf(f.agent)!;
  return (
    <div onClick={onOpen}
      className="group/row flex min-h-[64px] min-w-0 cursor-pointer items-center gap-3 rounded-xl px-2.5 py-2 text-start transition-colors hover:bg-background-secondary-default">
      <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background-secondary-default ring-1 ring-inset ring-border-button-default group-hover/row:bg-background-primary-default"><AgentAvatar tint={a.tint} agent={a.key} size="xs" /></span>
      <span className="flex min-w-0 flex-1 flex-col">
        <button type="button" onClick={(e) => { e.stopPropagation(); onOpen(); }} className="truncate text-[14px] leading-5 font-medium text-text-primary cursor-pointer text-start outline-none focus-visible:underline">{tx(f.name)}</button>
        <span className="truncate text-[13px] leading-[18px] text-text-tertiary">{[a.name, paid(f.price) && f.price].filter(Boolean).join(" · ")}</span>
        <span className="line-clamp-2 text-[13px] leading-[18px] text-text-secondary">{tx(f.line ?? "")}</span>
      </span>
      {a.demo.off ? null : (
        <button type="button" onClick={(e) => { e.stopPropagation(); onRun(); }} className="h-8 shrink-0 cursor-pointer rounded-full bg-background-primary-default px-3 text-[13px] font-medium text-text-primary ring-1 ring-inset ring-border-button-default opacity-0 transition-opacity group-hover/row:opacity-100 focus-visible:opacity-100 [@media(hover:none)]:opacity-100">{t("Run")}</button>
      )}
    </div>
  );
}

/** Any other item as a dense row (playbooks, agents, connections, tools). */
/** Plays › Connections: Connect / Reconnect open the tool's own sign-in; Disconnect asks once more; coming-soon rows say so. */
/** The company's own Composio key: every tool
 *  that signs in through Composio uses it; without one, Connect asks for it. Sealed on our side, shown masked. */
/** The desktop app: Slack is dropped there for now. */
const desktopApp = () => typeof window !== "undefined" && !!(window as { gtmDesktop?: unknown }).gtmDesktop;

/** `start`: opened by a Connect elsewhere, so its steps show at once. */
export function ComposioKey({ start = false }: { start?: boolean } = {}) {
  const keys = useView("frame.keys");
  const saved = (keys.data?.rows ?? []).find((k) => String(k.tool).toLowerCase() === "composio");
  const [key, setKey] = useState(""); const [say, setSay] = useState(""); const [busy, setBusy] = useState(false); const [open, setOpen] = useState(start);
  const save = async () => {
    setBusy(true); setSay("");
    try { const r = await runAction("frame.saveKey", { tool: "Composio", key: key.trim(), for: t("Signing in your tools") }); keys.refetch(); setKey(""); setOpen(false); setSay(t("Saved · {value1}", { value1: r.masked })); }
    catch (e) { setSay(e instanceof Error && e.message ? e.message : t("Not saved. Try again.")); }
    setBusy(false);
  };
  const remove = async () => { setBusy(true); try { await runAction("frame.removeKey", { tool: "Composio" }); keys.refetch(); setSay(t("Removed")); } catch (e) { setSay(e instanceof Error && e.message ? e.message : t("Not removed. Try again.")); } setBusy(false); };
  // A Connect pressed before sign-ins are on opens this step.
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const show = () => { setOpen(true); requestAnimationFrame(() => { box.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }); box.current?.querySelector<HTMLInputElement>("input")?.focus(); }); };
    if (start) show();
    window.addEventListener(OPEN_SIGNINS, show); return () => window.removeEventListener(OPEN_SIGNINS, show);
  }, []);
  // Says what it is and why, with its name, before asking for anything.
  return (
    <div ref={box} data-composio="" className="flex flex-col gap-3 rounded-2xl bg-background-primary-default p-4 ring-1 ring-border-button-default">
      <div className="flex flex-wrap items-start gap-3">
        <Logo name="Composio" domain="composio.dev" size={32} />
        <span className="flex min-w-0 flex-1 basis-64 flex-col gap-1">
          <span className="text-body-medium text-text-primary">{saved ? t("Composio is connected") : t("First, connect Composio")}</span>
          <span className="text-body-2-regular text-text-secondary">{saved ? t("It signs you in to your tools. Pick any tool to connect it. Key {value1}", { value1: saved.key })
            : t("Composio is the service that signs you in to your tools, like Google Ads, HubSpot and Salesforce. It knows over 2,600 of them. You connect it once, then pick the tools you want. You can start on its free plan.")}</span>
        </span>
        {saved ? <><Primary label={t("Replace key")} variant="ghost" disabled={busy} onClick={() => setOpen(!open)} /><ConfirmButton label={t("Remove key")} question={t("Remove the Composio key? Connected tools stop syncing.")} disabled={busy} onConfirm={() => void remove()} /></>
          : <Primary label={open ? t("Close") : t("Connect Composio")} variant={open ? "ghost" : "primary"} onClick={() => setOpen(!open)} />}
      </div>
      {open && <>
        <ol className="flex list-decimal flex-col gap-1 ps-5 text-body-2-regular text-text-secondary">
          <li>{t("Make a free account at")} <a href="https://platform.composio.dev" target="_blank" rel="noreferrer" className="text-text-primary underline">{"Composio"}</a></li>
          <li>{t("Copy your key from its Settings › API keys")}</li>
          <li>{t("Paste it here")}</li>
        </ol>
        <div className="flex flex-wrap items-center gap-2">
          <input type="password" aria-label={t("Composio key")} autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && key.trim().length >= 8) void save(); }}
            placeholder={t("Paste your key")} className="h-10 min-w-0 flex-1 basis-56 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring placeholder:text-text-tertiary" />
          <Primary label={t("Save key")} busy={busy} disabled={busy || key.trim().length < 8} onClick={() => void save()} />
        </div>
      </>}
      <Status className="text-body-2-regular text-text-tertiary">{say}</Status>
    </div>
  );
}

/** Connections without the Plays window around it: the Composio key and every tool with Connect (Settings › Get set up). */
export function ConnectionsInline() {
  const rows = useView("frame.connections").data?.rows ?? [];
  // Sign-ins first while they're off: it's the step every Connect needs.
  const on = useSignInsOn();
  return <>{!on && <div className="pb-4"><ComposioKey /></div>}{!desktopApp() && <div className="pb-4"><SlackChat /></div>}<ClarityRow /><ConnectionRows rows={rows} oneColumn /><AllTools />{on && <div className="pt-4"><ComposioKey /></div>}</>;
}
/** The company's tool sign-ins (its own Composio key) are on. */
export const useSignInsOn = () => (useView("frame.keys").data?.rows ?? []).some((k) => String(k.tool).toLowerCase() === "composio");

function ConnectionRows({ rows, oneColumn = false }: { rows: { id: string; tool: string; state: string; used: string }[]; oneColumn?: boolean }) {
  const { go, say, busy } = useConnect();
  const [sure, setSure] = useState<string | null>(null);
  const [which, setWhich] = useState<string | null>(null);
  const off = async (id: string) => { if (sure !== id) { setSure(id); return; } setSure(null); await runAction("frame.removeConnection", { id }).catch((e: Error) => toast(t("Couldn't disconnect: {value1}", { value1: e.message || "try again" }))); };
  return <div className={cx("grid grid-cols-1 gap-x-2 gap-y-0.5", !oneColumn && "sm:grid-cols-2 xl:grid-cols-3")}>{rows.map((c) => (
    <Row key={c.id} icon={<ToolLogo name={c.tool} size={24} />} title={c.tool} sub={c.state === "on" ? t("Connected") : c.state === "failing" || c.state === "signedout" ? t("Needs a new sign-in") : c.state === "soon" ? t("Coming soon") : t("Not connected")}
      line={which === c.id && say ? say : t("Used by {value1}", { value1: c.used })}
      action={c.state === "on" ? (sure === c.id ? t("Click again to disconnect") : t("Disconnect")) : c.state === "soon" ? undefined : busy && which === c.id ? t("Connecting…") : c.state === "off" ? t("Connect") : t("Reconnect")}
      onOpen={() => { if (c.state === "soon") return; if (c.state === "on") { void off(c.id); return; } setWhich(c.id); void go(c.id); }} />
  ))}</div>;
}

function Row({ icon, title, sub, line, action, onOpen, extra }: { icon: ReactNode; title: string; sub: string; line?: string; action?: string; onOpen: () => void; extra?: ReactNode }) {
  return (
    <div role="button" tabIndex={0} onClick={onOpen} onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); onOpen(); } }}
      className="group/row flex min-h-[64px] min-w-0 cursor-pointer items-center gap-3 rounded-xl px-2.5 py-2 text-start transition-colors hover:bg-background-secondary-default">
      <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background-secondary-default ring-1 ring-inset ring-border-button-default group-hover/row:bg-background-primary-default">{icon}</span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="line-clamp-2 text-[14px] leading-5 font-medium text-text-primary">{tx(title)}</span>
        <span className="line-clamp-2 text-[13px] leading-[18px] text-text-tertiary">{tx(sub)}</span>
        {line && <span className="line-clamp-2 text-[13px] leading-[18px] text-text-secondary">{tx(line)}</span>}
        {extra}
      </span>
      {action && <span className="h-8 shrink-0 max-sm:hidden rounded-full bg-background-primary-default px-3 pt-1.5 text-[13px] font-medium text-text-primary ring-1 ring-inset ring-border-button-default opacity-0 transition-opacity group-hover/row:opacity-100 [@media(hover:none)]:opacity-100">{action}</span>}
    </div>
  );
}

type Need = { key: string; line?: string; label?: string; go?: () => void };

/** Check competitors and the like: the competitors it will check, and the field to add one right here. */
function CompetitorsNeed() {
  const rows = useView("frame.competitors").data?.rows ?? [];
  const [site, setSite] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const add = async () => {
    const d = site.trim().toLowerCase().replace(/^https?:\/\/(www\.)?/, "").replace(/\/.*$/, "");
    if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(d)) { setErr(t("Type their website, like rival.com")); return; }
    setBusy(true); setErr("");
    try { await runAction("frame.saveCompetitors", { competitors: [...rows.map((r) => ({ name: r.name, domain: r.domain })), { name: d.split(".")[0]!.replace(/^./, (c) => c.toUpperCase()), domain: d }] }); setSite(""); }
    catch (e) { setErr(e instanceof Error && e.message ? tx(e.message) : t("That didn't save. Please try again.")); }
    setBusy(false);
  };
  return (
    <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 last:border-b-0">
      <span className="flex items-center gap-2 text-[15px] text-text-secondary"><RiCheckLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />{rows.length ? tn(rows.length, "It checks this competitor", "It checks these {count} competitors") : t("The competitors you want checked")}</span> {/* not-a-count: counts the rows this panel shows */}
      {rows.length > 0 && <span className="flex flex-wrap gap-1.5 ps-6">{rows.map((r) => <span key={r.domain} className="flex items-center gap-1.5 rounded-full bg-background-primary-default px-2.5 py-1 text-[14px] text-text-primary ring-1 ring-inset ring-border-button-default"><ToolLogo name={r.domain} size={16} />{r.name}</span>)}</span>}
      <form className="flex items-center gap-2 ps-6" onSubmit={(e) => { e.preventDefault(); void add(); }}>
        <input value={site} onChange={(e) => setSite(e.target.value)} placeholder={t("Their website, like rival.com")} aria-label={t("Add a competitor")} className="h-9 min-w-0 flex-1 rounded-lg bg-background-primary-default px-3 text-[15px] text-text-primary ring-1 ring-inset ring-border-button-default outline-none placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring" />
        <button type="submit" disabled={busy || !site.trim()} className="h-9 shrink-0 cursor-pointer rounded-full px-3 text-[14px] font-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover disabled:cursor-default disabled:opacity-50">{busy ? t("Adding…") : t("Add a competitor")}</button>
      </form>
      {err && <span className="ps-6 text-[14px] text-text-tertiary">{err}</span>}
    </div>
  );
}

function Detail({ f, onBack, onRun }: { f: FlowDef; onBack: () => void; onRun: () => void }) {
  const a = agentOf(f.agent)!;
  const { openArtifact, openSettings } = useFrame();
  const text = `${f.id} ${f.name} ${f.line}`;
  // What the play reads, each with the place to fill it in on the same line.
  const needs: Need[] = [
    ...(/compet|rival/i.test(text) ? [{ key: "competitors" } as Need] : []),
    ...(/\b(icp|leads?|accounts?|prospects?)\b/i.test(text) && ["outbound", "abm"].includes(f.agent) ? [{ key: "icps", line: msg("Who you sell to, so it finds the right people"), label: msg("Edit who you sell to"), go: () => openArtifact("company:icps") }] : []),
    ...(f.steps.some((s) => /your ai/i.test(s.name)) ? [{ key: "ai", line: msg("Claude or ChatGPT. We'll ask you to connect it before the first draft."), label: msg("Set up your AI"), go: () => openSettings("ai") }] : []),
    ...(f.agent === "search" && /rank|refresh/i.test(f.id) ? [{ key: "gsc", line: msg("Google Search Console, so it sees your clicks and rankings"), label: msg("Connect"), go: () => openArtifact("flows:connections") }] : []),
    ...(f.agent === "linkedin" ? [{ key: "li", line: msg("Your LinkedIn account, so it can post once you approve"), label: msg("Connect"), go: () => openArtifact("flows:connections") }] : []),
  ];
  return (
    <div className="flex flex-col gap-5">
      <button type="button" onClick={onBack} className="-ms-2 flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-[15px] text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Plays")}</button>
      <div className="flex items-center gap-4">
        <AgentAvatar tint={a.tint} agent={a.key} size="lg" />
        <div className="flex min-w-0 flex-col gap-1">
          <h3 className="text-title-3-medium text-text-primary">{tx(f.name)}</h3>
          <p className="text-[15px] text-text-tertiary">{tx(a.name)}</p>
        </div>
      </div>
      <p className="text-[16px] leading-[1.6] text-text-secondary">{tx(f.line ?? "")}</p>
      <section className="flex flex-col gap-2">
        <h4 className="px-1 text-[15px] font-medium text-text-primary">{t("The steps")}</h4>
        <ol className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-1">
          {f.steps.map((s, i) => <li key={s.name} className="flex min-h-11 items-center gap-3 border-b border-separator-border py-2 last:border-b-0"><span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-background-primary-default text-caption-1-medium text-text-secondary tabular-nums ring-1 ring-inset ring-border-button-default">{i + 1}</span><span className="text-[15px] text-text-primary">{tx(s.name)}</span></li>)}
        </ol>
      </section>
      <section className="flex flex-col gap-2">
        <h4 className="px-1 text-[15px] font-medium text-text-primary">{t("What it needs")}</h4>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-1">
          {needs.map((n) => n.key === "competitors" ? <CompetitorsNeed key={n.key} /> : (
            <div key={n.key} className="flex min-h-11 items-center gap-2 border-b border-separator-border py-2 last:border-b-0"><RiCheckLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden /><span className="min-w-0 flex-1 text-[15px] text-text-secondary">{tx(n.line ?? "")}</span>{n.go && <button type="button" onClick={n.go} className="shrink-0 cursor-pointer rounded-full px-3 py-1 text-[14px] font-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover">{tx(n.label ?? "")}</button>}</div>
          ))}
          {!needs.length && <p className="flex min-h-11 items-center gap-2 py-2 text-[15px] text-text-secondary"><RiCheckLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden /><span className="flex-1">{t("You're all set. It works from your company profile.")}</span><button type="button" onClick={() => openArtifact("company:brain")} className="shrink-0 cursor-pointer rounded-full px-3 py-1 text-[14px] font-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover">{t("See your profile")}</button></p>}
        </div>
      </section>
      <div className="max-w-[260px]">{a.demo.off ? <p className="text-body-regular text-text-tertiary">{tx(a.demo.off)}</p> : <RunPill price={f.price} onClick={onRun} />}</div>
    </div>
  );
}

export function FlowsModal({ id, current, onNav, onClose }: { id: string; current?: string; onNav: (id: string) => void; onClose: () => void }) {
  const [q, setQ] = useState("");
  const custom = useCustomAgents();
  const SCHEDULES = useView("frame.scheduledJobs").data?.rows ?? [];
  const CONNECTIONS = useView("frame.connections").data?.rows ?? [];
  const PLAYBOOKS = useView("chief.playbooks").data?.rows ?? [];
  const TRIGGERS = useView("chief.triggers").data?.rows ?? [];
  const parts = id.split(":");
  const tab = parts[1] === "flow" ? "detail" : parts[1] === "tool" ? "tool" : parts[1] ?? "discover";
  const tool = parts[1] === "tool" ? toolById(parts.slice(2).join(":")) : undefined;
  const detail = parts[1] === "flow" ? flowById(parts.slice(2).join(":")) : undefined;
  if (typeof document === "undefined") return null;
  const order: AgentEntry[] = [...AGENTS].sort((x, y) => (x.key === current ? -1 : y.key === current ? 1 : 0));
  const match = (f: FlowDef) => !q || `${f.name} ${f.line} ${agentOf(f.agent)?.name}`.toLowerCase().includes(q.toLowerCase());
  const open = (f: FlowDef) => onNav(`flows:flow:${f.id}`);
  const run = (f: FlowDef) => { onClose(); setTimeout(() => runFlowAnywhere(f, current), 0); }; // ui-timer: start it after the modal closes
  const suggested = SUGGESTED.map((x) => flowById(x)).filter((x): x is FlowDef => !!x);
  const grid3 = "grid grid-cols-1 gap-x-2 gap-y-0.5 sm:grid-cols-2 xl:grid-cols-3";
  let body: ReactNode;
  if (detail) body = <Detail f={detail} onBack={() => onNav("flows")} onRun={() => run(detail)} />;
  // A real company's tool with its own panel (a typed ask lands here too): that panel, never the demo's inputs.
  else if (tool && tool.panel && liveCompany()) body = <OpenToolPanel t={tool} />;
  // One with no panel of its own is real only in the chat (its form answers for the demo).
  else if (tool && liveCompany() && !tool.id.startsWith("search.")) body = <AskInChat t={tool} onBack={() => onNav("flows:tools")} />;
  else if (tool) body = <ToolRun t={tool} onBack={() => onNav("flows:tools")} />;
  else if (tab === "tools" && !q) body = <div className={grid3}>{allTools().map((translationValue) => { const a = agentOf(translationValue.agent); return <Row key={translationValue.id} icon={a ? <AgentAvatar tint={a.tint} agent={a.key} size="xs" /> : null} title={tx(translationValue.name)} sub={[a?.name ?? translationValue.agent, paid(priceOf(translationValue)) && priceOf(translationValue)].filter(Boolean).join(" · ")} line={translationValue.line} action={t("Run")} onOpen={() => (translationValue.panel && liveCompany() ? window.location.assign(`/agent/${translationValue.agent}?open=${encodeURIComponent(translationValue.panel)}`) : onNav(`flows:tool:${translationValue.id}`))} />; })}</div>;
  else if (q) {
    // One search over plays, playbooks and tools.
    const hits = allFlows().filter(match);
    const ql = q.toLowerCase();
    const pbs = PLAYBOOKS.filter((p) => p.name.toLowerCase().includes(ql));
    const tls = allTools().filter((t) => `${t.name} ${t.line}`.toLowerCase().includes(ql));
    body = hits.length + pbs.length + tls.length ? <>
      {pbs.length > 0 && <Section title={t("Playbooks")}><div className={grid3}>{pbs.map((p) => <Row key={p.id} icon={<RiBookOpenLine className="size-[18px] text-foreground-icon-secondary" aria-hidden />} title={p.name} sub={done(p) ? t("Goal reached") : p.state === "on" ? t("On") : p.state === "off" ? t("Off") : t("Draft")} action={t("Open")} onOpen={() => window.location.assign(`/agent/playbooks/${p.id}`)} />)}</div></Section>}
      {hits.length > 0 && <Section title={t("Plays")}><div className={grid3}>{hits.map((f) => <FlowRow key={f.id} f={f} onOpen={() => open(f)} onRun={() => run(f)} />)}</div></Section>}
      {tls.length > 0 && <Section title={t("Tools")}><div className={grid3}>{tls.map((translationValue) => <Row key={translationValue.id} icon={null} title={tx(translationValue.name)} sub={paid(priceOf(translationValue)) ? priceOf(translationValue)! : t("Tool")} line={translationValue.line} action={t("Run")} onOpen={() => (translationValue.panel && liveCompany() ? window.location.assign(`/agent/${translationValue.agent}?open=${encodeURIComponent(translationValue.panel)}`) : onNav(`flows:tool:${translationValue.id}`))} />)}</div></Section>}
    </> : <p className="px-2 text-[15px] text-text-secondary">{t("Nothing matches that. Describe what you want and we'll build it.")}</p>;
  } else if (tab === "all") body = <>
    <Section title={t("Scheduled · {value1}", { value1: SCHEDULES.length })}><div className={grid3}>{SCHEDULES.map((s) => <ScheduleRow key={s.id} s={s} onOpen={() => onNav(`schedule:${scheduleKey(s.what)}`)} />)}</div></Section>
    {order.map((a) => a.flows.length ? <Section key={a.key} title={`${a.name} · ${a.flows.length}`}><div className={grid3}>{a.flows.map((f) => <FlowRow key={f.id} f={f} onOpen={() => open(f)} onRun={() => run(f)} />)}</div></Section> : null)}
  </>;
  else if (tab === "agents") body = <div className={grid3}>
    {/* Every agent on the team, the ones added from skills too, and the way to add another. */}
    <Row icon={<RiAddLine className="size-[18px] text-foreground-icon-secondary" aria-hidden />} title={t("Add an agent")} sub={t("From a skill, or describe it")} onOpen={() => onNav("add-agent")} />
    {AGENTS.map((a) => <Row key={a.key} icon={<AgentAvatar tint={a.tint} agent={a.key} size="xs" badge={false} />} title={tx(a.name)} sub={t("{value1} · {value2} plays", { value1: a.demo.off ?? t("On your team"), value2: a.flows.length })} line={a.does[0]!} action={t("Open")} onOpen={() => window.location.assign(a.href)} />)}
    {custom.map((c) => { const d = customDef(c); return <Row key={c.id} icon={<AgentAvatar tint={d.tint} agent={d.id} look={d.look} size="xs" badge={false} />} title={c.name} sub={c.update ? t("Update ready · {value1}", { value1: c.update.version }) : t("From a skill · {value1}", { value1: c.skill?.author ?? t("you") })} line={c.does[0] ?? ""} action={c.update ? t("Review the update") : t("Open")} onOpen={() => (c.update ? onNav(`add-agent:update:${c.id}`) : window.location.assign(d.href))} />; })}
  </div>;
  // Playbooks: written in plain English; each opens on its own page in the main area (Gumloop's layout).
  else if (tab === "playbooks") body = <div className="grid grid-cols-1 gap-x-2 gap-y-0.5 lg:grid-cols-2">
    <Row icon={<RiAddLine className="size-[18px] text-foreground-icon-secondary" aria-hidden />} title={t("New playbook")} sub={t("Talk it through with your chief of staff")} onOpen={() => window.location.assign("/agent/playbooks/new")} />
    {PLAYBOOKS.map((p) => {
      const g = p.goal, now = g?.progress?.at(-1)?.value ?? 0, pct = g?.target ? Math.min(100, Math.round((now / g.target) * 100)) : 0;
      return <Row key={p.id} icon={<RiBookOpenLine className="size-[18px] text-foreground-icon-secondary" aria-hidden />} title={p.name} sub={done(p) ? t("Goal reached") : [p.state === "on" ? msg("On") : p.state === "off" ? msg("Off") : msg("Draft"), g ? (g.plan?.state === "approved" ? msg("daily 9:00 AM") : g.plan ? msg("plan ready for you to approve") : msg("needs a plan")) : [p.state === "on" && t("daily 8:00 AM"), p.when?.enabled && whenLine(p.when).replace(/^When/, "when")].filter(Boolean).join(" · ") || tn(p.steps.length, "{count} step", "{count} steps")].join(" · ")}
        line={g?.review?.line ?? (p.lastRun ? t("Last run: {value1}", { value1: p.lastRun }) : undefined)} action={t("Open")} onOpen={() => window.location.assign(`/agent/playbooks/${p.id}`)}
        extra={g?.review ? <span className="mt-1 block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default" aria-hidden><span className="block h-full rounded-full bg-accent-500" style={{ width: `${pct}%` }} /></span> : undefined} />;
    })}
  </div>;
  // Schedules & triggers (step 6): what runs on a clock, then what runs when something happens.
  else if (tab === "scheduled") body = <>
    <Section title={t("Schedules · {value1}", { value1: SCHEDULES.length })}><div className={grid3}>{SCHEDULES.map((s) => <ScheduleRow key={s.id} s={s} onOpen={() => onNav(`schedule:${scheduleKey(s.what)}`)} />)}</div></Section>
    <Section title={t("Triggers · {value1}", { value1: TRIGGERS.length })}><div className={grid3}>
      <Row icon={<RiAddLine className="size-[18px] text-foreground-icon-secondary" aria-hidden />} title={t("New trigger")} sub={t("When something happens, ask an agent")} onOpen={() => window.location.assign("/agent/triggers/new")} />
      {TRIGGERS.map((t) => <TriggerRow key={t.id} t={t} />)}
    </div></Section>
  </>;
  else if (tab === "connections") body = <>{liveCompany() && !desktopApp() && <div className="pb-4"><SlackChat /></div>}{liveCompany() && <div className="pb-4"><AllTools /></div>}{liveCompany() && <ClarityRow />}<ConnectionRows rows={CONNECTIONS} />{liveCompany() && <div className="pt-4"><ComposioKey /></div>}</>;
  else body = <>
    <Section title={t("Suggested this week")} onAll={() => onNav("flows:all")}>
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">{suggested.map((f) => <TeammateBox key={f.id} f={f} onOpen={() => open(f)} />)}</div>
    </Section>
    {order.filter((a) => !a.demo.off && a.flows.length).map((a) => (
      <Section key={a.key} title={tx(a.name)} onAll={() => onNav("flows:all")}>
        <div className={grid3}>{a.flows.slice(0, 6).map((f) => <FlowRow key={f.id} f={f} onOpen={() => open(f)} onRun={() => run(f)} />)}</div>
      </Section>
    ))}
  </>;
  const railBtn = (k: string, l: string) => (
    <button key={k} type="button" aria-current={tab === k && !q ? "page" : undefined} onClick={() => { setQ(""); onNav(k === "discover" ? "flows" : `flows:${k}`); }}
      className={cx("flex h-9 shrink-0 cursor-pointer items-center rounded-lg px-3 text-start text-[14px] leading-5 font-medium whitespace-nowrap max-lg:h-11", tab === k && !q ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover/60")}>{tx(l)}</button>
  );
  return (
    <Dialog label={t("Plays")} onClose={onClose} overlayClassName="gtm-agent fixed inset-0 z-[100] flex items-center justify-center bg-black/50 sm:p-4" className="relative flex h-dvh w-full flex-col overflow-clip bg-background-full shadow-xs sm:h-[min(860px,calc(100dvh-32px))] sm:w-[min(1280px,calc(100vw-32px))] sm:rounded-3xl">
        <div className="flex shrink-0 items-center gap-4 px-4 pt-[max(1.25rem,env(safe-area-inset-top))] pb-3 sm:px-6 sm:pt-5">
          <h2 className="w-[176px] shrink-0 text-title-3-medium text-text-primary max-md:w-auto">{t("Plays")}</h2>
          {!detail && (
            <label className="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-xl bg-background-secondary-default px-3 max-lg:h-11">
              <RiSearchLine className="size-[18px] shrink-0 text-foreground-icon-tertiary" aria-hidden />
              <input aria-label={t("Find a play or a tool")} placeholder={t("Find a play")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent ps-1 text-[14px] leading-5 text-text-primary outline-none placeholder:text-text-tertiary" />
            </label>
          )}
          <button type="button" aria-label={t("Close")} onClick={onClose} className="ms-auto flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover sm:size-7"><RiCloseLine className="size-4" aria-hidden /></button>
        </div>
        <div className="flex min-h-0 flex-1 max-md:flex-col">
          {!detail && (
            <nav aria-label={t("Plays sections")} className="flex shrink-0 gap-0.5 overflow-x-auto px-4 pb-2 [scrollbar-width:none] md:w-[200px] md:flex-col md:overflow-visible md:px-3 md:pb-6">
              {RAIL.map(([k, l]) => railBtn(k, l))}
              <span className="my-1.5 hidden h-px bg-separator-border md:block" aria-hidden />
              {RAIL_MORE.map(([k, l]) => railBtn(k, l))}
            </nav>
          )}
          <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-8 sm:px-6">
            <div className="flex flex-col gap-6">{body}</div>
          </div>
        </div>
    </Dialog>
  );
}


/** A trigger as a dense row: its name, the When in words, who it runs (a playbook, or an agent and what it
 *  asks), its last run; on/off on the right; opens its page (the playbook's, or the agent trigger's). */
function TriggerRow({ t: translationValue }: { t: AgentTrigger }) {
  const [busy, setBusy] = useState(false);
  const a = translationValue.agent ? agentOf(translationValue.agent) : undefined;
  const href = translationValue.kind === "playbook" ? `/agent/playbooks/${translationValue.playbook!.id}` : `/agent/triggers/${translationValue.id}`;
  return (
    <div className="group/row flex min-h-[64px] min-w-0 items-center gap-3 rounded-xl px-2.5 py-2 transition-colors hover:bg-background-secondary-default">
      <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background-secondary-default ring-1 ring-inset ring-border-button-default group-hover/row:bg-background-primary-default">{a ? <AgentAvatar tint={a.tint} agent={a.key} size="xs" /> : <RiBookOpenLine className="size-[18px] text-foreground-icon-secondary" aria-hidden />}</span>
      <button type="button" onClick={() => window.location.assign(href)} className="flex min-w-0 flex-1 cursor-pointer flex-col text-start">
        <span className="truncate text-[14px] leading-5 font-medium text-text-primary">{tx(translationValue.name)}</span>
        <span className="truncate text-[13px] leading-[18px] text-text-tertiary" title={whenLine(translationValue.when)}>{whenLine(translationValue.when)}</span>
        <span className="truncate text-[13px] leading-[18px] text-text-secondary">{!translationValue.when.enabled ? t("Off") : translationValue.when.last ? t("Last: {value1}", { value1: translationValue.when.last }) : translationValue.kind === "playbook" ? t("Runs the playbook") : `${a?.name ?? translationValue.agent}: ${translationValue.say}`}</span>
      </button>
      <Switch aria-label={t("{value1} on", { value1: translationValue.name })} isSelected={translationValue.when.enabled} isDisabled={busy} onChange={(on) => { setBusy(true); void runAction("chief.setTriggerOn", { trigger: translationValue.id, on }).catch((e: Error) => toast(e.message || t("Couldn't switch that. Try again."), { status: "error" })).finally(() => setBusy(false)); }} />
    </div>
  );
}

/** A scheduled job as a dense row: what, when · usual cost, its note; on/off on the right; opens its schedule. */
/** A schedule's on/off switch saves (it used to change only on screen); it flips back if the save fails. */
function useSavedSwitch(s: Schedule): [boolean, (v: boolean) => void] {
  const [on, setOn] = useState(s.state !== "off");
  return [on, (v: boolean) => { setOn(v); void runAction("frame.saveSchedule", { id: s.id, state: v ? "on" : "off" }).catch((e: Error) => { setOn(!v); toast(t("Didn't save"), { description: e.message, status: "error" }); }); }];
}

function ScheduleRow({ s, onOpen }: { s: Schedule; onOpen?: () => void }) {
  const [on, setOn] = useSavedSwitch(s);
  const a = agentOf(s.agent)!;
  const price = (s.price ?? "").split(" ·")[0]!.replace(" a run", "");
  return (
    <div className="group/row flex min-h-[64px] min-w-0 items-center gap-3 rounded-xl px-2.5 py-2 transition-colors hover:bg-background-secondary-default">
      <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-background-secondary-default ring-1 ring-inset ring-border-button-default group-hover/row:bg-background-primary-default"><AgentAvatar tint={a.tint} agent={a.key} size="xs" /></span>
      <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 cursor-pointer flex-col text-start">
        <span className="truncate text-[14px] leading-5 font-medium text-text-primary">{s.what}</span>
        <span className="truncate text-[13px] leading-[18px] text-text-tertiary">{[s.when, paid(price) && price].filter(Boolean).join(" · ")}</span>
        <span className="truncate text-[13px] leading-[18px] text-text-secondary">{s.state === "locked" ? t("Our team set this up for you") : s.note ?? (on ? `${a.name}` : t("Paused"))}</span>
      </button>
      {s.state === "locked" ? null : <Switch aria-label={t("{value1} on", { value1: s.what })} isSelected={on} onChange={setOn} />}
    </div>
  );
}



/** Run a tool: its inputs, its price inside Run, the result as the shared table (pattern 2). */
function OpenToolPanel({ t: translationValue }: { t: ToolDef }) {
  useEffect(() => { window.location.assign(`/agent/${translationValue.agent}?open=${encodeURIComponent(translationValue.panel!)}`); }, [translationValue]);
  return <p className="px-2 text-[15px] text-text-secondary">{t("Opening {value1}…", { value1: translationValue.name })}</p>;
}

/** A tool a real company uses by asking: its agent does the search and shows the price first. */
function AskInChat({ t: tool, onBack }: { t: ToolDef; onBack: () => void }) {
  const agent = agentOf(tool.agent);
  return (
    <div className="flex flex-col items-start gap-4" data-ask-in-chat={tool.id}>
      <button type="button" onClick={onBack} className="-ms-2 flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-[15px] text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Tools")}</button>
      <div className="flex flex-col gap-1"><h3 className="text-title-3-medium text-text-primary">{tx(tool.name)}</h3><p className="text-[15px] text-text-tertiary">{tx(tool.line ?? "")}</p></div>
      <p className="text-[15px] text-text-secondary">{t("Ask {agent} in the chat, in your own words. It shows the price before anything runs.", { agent: tx(agent?.name ?? "") })}</p>
      <RunPill label={t("Ask {agent}", { agent: tx(agent?.name ?? "") })} onClick={() => window.location.assign(`/agent/${tool.agent}`)} />
    </div>
  );
}

function ToolRun({ t: translationValue, onBack }: { t: ToolDef; onBack: () => void }) {
  const [vals, setVals] = useState<Record<string, string>>(() => Object.fromEntries(translationValue.inputs.map((i) => [i.id, i.initial ?? i.options?.[0] ?? ""])));
  const [ran, setRan] = useState(false);
  const ready = translationValue.inputs.every((i) => (vals[i.id] ?? "").trim());
  const field = "h-10 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
  return (
    <div className="flex flex-col gap-5" data-tool-run={translationValue.id}>
      <button type="button" onClick={onBack} className="-ms-2 flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-[15px] text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Tools")}</button>
      <div className="flex flex-col gap-1"><h3 className="text-title-3-medium text-text-primary">{tx(translationValue.name)}</h3><p className="text-[15px] text-text-tertiary">{tx(translationValue.line ?? "")}</p></div>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        {translationValue.inputs.map((i) => (
          <label key={i.id} className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{tx(i.label)}</span>
            {i.options ? <select aria-label={tx(i.label)} value={vals[i.id]} onChange={(e) => setVals({ ...vals, [i.id]: e.target.value })} className={field}>{i.options.map((o) => <option key={o}>{tx(o)}</option>)}</select>
              : <input aria-label={tx(i.label)} value={vals[i.id]} placeholder={tx(i.placeholder ?? "")} onChange={(e) => setVals({ ...vals, [i.id]: e.target.value })} className={field} />}
          </label>
        ))}
      </div>
      <div className="max-w-[260px]"><RunPill label={ran ? t("Run again") : t("Run")} price={translationValue.price} onClick={() => ready && setRan(true)} /></div>
      {ran && <div className="min-h-[360px]">{translationValue.action ? <ToolResult key={JSON.stringify(vals)} action={translationValue.action} inputs={vals} /> : translationValue.run ? <ClayTable key={JSON.stringify(vals)} spec={translationValue.run(vals)} /> : null}</div>}
    </div>
  );
}

/** A tool's result: its action runs once with the inputs and answers a table (TablePage). */
function ToolResult({ action, inputs }: { action: ActionName; inputs: Record<string, string> }) {
  const run = useAction(action);
  const [page, setPage] = useState<TablePage | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => { let live = true; void run.run(inputs as never).then((r) => { if (live) setPage(r as unknown as TablePage); }).catch((e: unknown) => { if (live) setErr(e instanceof Error && e.message ? e.message : t("That didn't work. Try again.")); }); return () => { live = false; }; }, []); // eslint-disable-line react-hooks/exhaustive-deps
  if (err) return <p role="alert" className="text-[15px] text-text-secondary">{tx(err)}</p>;
  return page ? <ClayTable spec={tableSpecOf(page)} /> : <ViewSkeleton />;
}
