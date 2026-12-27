"use client";
import { msg, t, tx } from "@/lib/i18n";
// Right-panel pieces for the media agents: this agent's Work (Waiting on you · Running · Waiting on someone · Scheduled ·
// Done this week), its Flows (picture cards at full width + grouped rows with prices), the profile head, and the stage
// line (one line + slim bar, never a row of pills). Same recipes as the shared frame (soft grey groups, label/value rows).
import { RiSearchLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { AgentAvatar, agentFace, RunningDot, ScheduleEditor, scheduleFrom, useFrame } from "@/components/agent-ui/kit";
import { agentOf, type AgentKey } from "@/components/agent-frame/registry";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { Done, Empty, Group, Row, Skeleton, Toggle } from "@/components/agent-frame/ui";
import { cx } from "@/components/agent-ui/utils/cx";
import { tabIndexFor, tabKeys } from "@/components/agent-ui/kit/a11y";
import { startFlow } from "./chat";
import { Primary } from "./cards";
import { useMediaHome } from "./home";
import { MEDIA_ROWS } from "./rows";
import type { MediaSpec, MWork } from "./types";

export { Done, Empty, Group, Primary, Row, Skeleton, Toggle };

// Panel names the frame's header already shows centred: a panel repeats them only as its quiet focus line.
const GENERIC = /^(Work|Flows|Post|New post|Next week|Trending posts|Talking points|Comments|How my posts did|Voice and topics|Set up the newsletter|Newsletter settings|Set up PR|PR settings|Set up ABM|Turn a talk into posts|LinkedIn post search|Issues|Issue plan|Report|Subscribers|Approved creatives|Ad library|Swipe files|Our styles|Ad variants|Webinar clips|Presenter video|Journalists|Pitches|Podcasts|Coverage|Reviews and lists|Guest posts|Today's story ideas|Story ideas|Campaigns|Keyword plans?|Meta results|Brand name|Past plans|Make ads|Video|Carousel|Infographic|Recreate a video ad|New post|Repurpose|Topical map|Proof library|Details|Ad from your website|Every size|Talking-head video|Meta ads|Google Ads accounts|New newsletter|Next issue|Plan your accounts|Plan and sign-off|Journey stages|Hand-off to sales|Contact limits|Team and notifications|ABM connections|Ad maker|New campaign|Make an ad|Make a picture|New style|Pictures|Picture|Creative|Research|Who pays|Protect my brand name|Pitch|Trending|Who posts|Set up LinkedIn|Company|Company brain|Brand|ICPs|Style|Knowledge|Connections|Run a data tool|Plays|Setup|Add an agent|Results|Board|Activity|Find leads|This week's posts|Never contact|Offers & proof|Sending|ICPs for ABM|Scoring & stages|Website visits|Goal|Voice|Posting days|Newsletter|Styles|PR topics|Proof library|Ebook|Competitors)$/;

/** A panel's opening (calm pass): the frame header already names the panel, so a generic name becomes a quiet grey
 *  label; a specific title (a post, a pitch, a person) stays at 17px medium. One quiet action on the right. */
export function PanelTitle({ title, sub, right }: { title: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  const generic = typeof title === "string" && GENERIC.test(title);
  return (
    <div className="flex flex-wrap items-start gap-3 px-1">
      <div className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
        {!generic && <h2 className="text-body-medium text-text-primary">{typeof title === "string" ? tx(title) : title}</h2>}
        {sub ? <p className="text-body-2-regular text-text-tertiary">{sub}</p> : generic ? <p className="sr-only">{typeof title === "string" ? tx(title) : title}</p> : null}
      </div>
      {right}
    </div>
  );
}

/** Tabs (calm pass): at most 4 shown, the rest under More; the selected tab is grey, never blue. Scrolls with a fade on
 *  narrow screens so labels never look cut off. */
export function Tabs({ items, value, onChange }: { items: [string, string][]; value: string; onChange: (v: string) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [edge, setEdge] = useState({ l: false, r: false });
  const [more, setMore] = useState(false);
  useEffect(() => {
    const el = ref.current; if (!el) return;
    const f = () => setEdge({ l: el.scrollLeft > 2, r: el.scrollLeft + el.clientWidth < el.scrollWidth - 2 });
    f(); el.addEventListener("scroll", f, { passive: true });
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(f) : null; ro?.observe(el);
    return () => { el.removeEventListener("scroll", f); ro?.disconnect(); };
  }, [items.length]);
  const over = items.length > 4;
  const head = over ? items.slice(0, 3) : items;
  const rest = over ? items.slice(3) : [];
  const restOn = rest.find(([k]) => k === value);
  const mask = edge.l && edge.r ? "linear-gradient(to right, transparent, black 28px, black calc(100% - 40px), transparent)" : edge.r ? "linear-gradient(to right, black calc(100% - 40px), transparent)" : edge.l ? "linear-gradient(to right, transparent, black 28px)" : undefined;
  const any = head.some(([k]) => k === value) || !!restOn;
  const tab = (k: string, l: string, first = false) => (
    <button key={k} type="button" role="tab" aria-selected={value === k} tabIndex={tabIndexFor(value === k, first, any)} onClick={() => { onChange(k); setMore(false); }}
      className={cx("flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium whitespace-nowrap transition-colors max-lg:h-11", value === k ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(l)}</button>
  );
  return (
    <div className="relative min-w-0">
      <div ref={ref} className="flex min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none]" style={mask ? { maskImage: mask, WebkitMaskImage: mask } : undefined}>
        {/* Only tabs inside the tablist (arrow keys walk them); More sits beside it. */}
        <div role="tablist" onKeyDown={tabKeys} className="flex shrink-0 gap-1">
          {head.map(([k, l], i) => tab(k, l, i === 0))}
          {restOn && tab(restOn[0], restOn[1])}
        </div>
        {over && <button type="button" aria-expanded={more} onClick={() => setMore(!more)} className="flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-secondary-hover max-lg:h-11">{t("More")}</button>}
      </div>
      {more && (
        <div role="menu" className="absolute end-1 top-full z-10 mt-1 flex min-w-44 flex-col rounded-xl bg-background-primary-default p-1 shadow-lg ring-1 ring-separator-border">
          {rest.filter(([k]) => k !== value).map(([k, l]) => <button key={k} type="button" role="menuitem" onClick={() => { onChange(k); setMore(false); }} className="flex min-h-10 cursor-pointer items-center rounded-lg px-3 text-start text-body-regular text-text-primary hover:bg-background-secondary-hover">{tx(l)}</button>)}
        </div>
      )}
    </div>
  );
}

const GROUPS: [MWork["group"], string][] = [["needs", msg("Waiting on you")], ["running", msg("Running")], ["waiting", msg("Waiting on someone")], ["scheduled", msg("Scheduled")], ["done", msg("Done this week")]];

function WorkLine({ w }: { w: MWork }) {
  const { openArtifact } = useFrame();
  const [done, setDone] = useState(false);
  const [stopped, setStopped] = useState(false);
  const go = (a?: { label: string; open?: string }) => (a?.open ? openArtifact(a.open) : setDone(true));
  // A recurring job in Scheduled uses the kit's ScheduleEditor (pattern 5): when, how often, on/off, Run now.
  if (w.group === "scheduled" && /every|daily|weekly|monthly|mornings?|hourly|\b(mon|tues|wednes|thurs|fri|satur|sun)days\b/i.test(w.sub ?? "")) {
    return <div className="border-b border-separator-border py-2 pe-3 last:border-b-0"><ScheduleEditor name={w.title} price={w.sub?.match(/\$[\d.]+(?: a [a-z]+)?/)?.[0]} value={{ ...scheduleFrom(w.sub ?? ""), on: !/\bOff\b/.test(w.sub ?? "") }} /></div>;
  }
  return (
    <div className="flex min-w-0 flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0 sm:flex-row sm:items-center sm:gap-3">
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="text-body-medium text-text-primary">{tx(w.title)}</span>
        {w.sub && <span className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary">{w.group === "running" && <RunningDot />}{tx(w.sub)}</span>}
        {w.progress && <span className="mt-1.5 block h-1 w-40 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-text-tertiary" style={{ width: `${(w.progress[0] / w.progress[1]) * 100}%` }} /></span>}
      </span>
      {stopped ? <Done onUndo={() => setStopped(false)}>{t("Stopped")}</Done> : done ? <Done onUndo={() => setDone(false)}>{t("Done")}</Done> : (
        <div className="flex shrink-0 flex-wrap items-center gap-2">
          {w.primary && <Primary label={tx(w.primary.label)} price={w.primary.price} variant="secondary" onClick={() => go(w.primary)} />}
          {w.secondary && <Primary label={tx(w.secondary.label)} price={w.secondary.price} variant="ghost" onClick={() => go(w.secondary)} />}
          {/* Demo only: a real company's running job has no stop action yet, so no button that pretends. */}
          {!w.primary && w.group === "running" && !liveCompany() && <Primary label={t("Stop")} variant="ghost" onClick={() => setStopped(true)} />}
          {!w.primary && w.group === "waiting" && <Primary label={t("Remind {value1}", { value1: w.who ?? "them" })} variant="secondary" onClick={() => setDone(true)} />}
        </div>
      )}
    </div>
  );
}

/** This agent's Work. Variants: empty · loading · huge (5 a group, then +N more). */
export function WorkPanel({ spec, variant }: { spec: MediaSpec; variant?: string }) {
  const a = agentOf(spec.key)!;
  const home = useMediaHome(spec);
  if (variant === "loading") return <><PanelTitle title={t("Work")} sub={a.name} /><Skeleton rows={5} /></>;
  const work = variant === "empty" ? [] : home.work;
  const needs = variant === "empty" ? 0 : home.counts.needs, running = variant === "empty" ? 0 : home.counts.running;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Work")} sub={t("{value1} · {needs} waiting on you · {running} running", { value1: a.name, needs, running })} />
      {!work.length && <Empty agent={spec.key as AgentKey} title={t("Nothing waiting on you.")} line={t("Everything running is on its way.")} action={<Primary label={spec.flows[0]!.name} price={spec.flows[0]!.price} onClick={() => startFlow(spec.flows[0]!.id)} />} />}
      {GROUPS.map(([g, label]) => {
        const list = work.filter((w) => w.group === g);
        if (!list.length) return null;
        const big = variant === "huge" && list.length > 5;
        return (
          <Group key={g} title={<span className="flex items-center gap-2">{tx(label)}<span className="text-text-tertiary tabular-nums">{list.length}</span></span>}>
            {(big ? list.slice(0, 5) : list).map((w) => <WorkLine key={w.id} w={w} />)}
            {big && <button type="button" className="min-h-11 cursor-pointer py-2 pe-3 text-start text-body-2-medium text-accent-600 hover:underline">{t("+{value1} more", { value1: list.length - 5 })}</button>}
          </Group>
        );
      })}
    </div>
  );
}

/** This agent's flows: picture cards at full width, rows grouped with prices; Run starts it in the chat. */
export function FlowsPanel({ spec }: { spec: MediaSpec }) {
  const [q, setQ] = useState("");
  const list = spec.flows.filter((f) => `${f.name} ${f.line} ${f.group}`.toLowerCase().includes(q.toLowerCase()));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Flows")} sub={t("Run one and I walk it with you in the chat, step by step.")} />
      <label className="mx-1 flex h-11 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10">
        <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
        <input aria-label={t("Search flows")} placeholder={t("Search flows")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
      </label>
      <div className="grid grid-cols-1 gap-x-6 gap-y-3 @3xl:grid-cols-2">
        {spec.groups.map((g) => {
          const inGroup = list.filter((f) => f.group === g);
          if (!inGroup.length) return null;
          return (
            <section key={g} className="flex flex-col">
              <h3 className="px-1 pb-0.5 text-caption-1-medium tracking-wide text-text-tertiary uppercase">{tx(g)}</h3>
              {inGroup.map((f) => (
                <button key={f.id} type="button" onClick={() => startFlow(f.id)} className="group flex min-h-12 cursor-pointer items-center gap-3 rounded-xl px-1 py-1.5 text-start hover:bg-background-tertiary-default">
                                    <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{tx(f.name)}</span><span className="truncate text-body-2-regular text-text-tertiary" title={tx(f.line)}>{tx(f.line)}</span></span>
                  <span className="shrink-0 text-body-2-medium text-accent-600 group-hover:underline">{f.locked ? t("Request access") : t("Run")}{f.price && !f.locked && <span className="ms-1.5 text-[12px] font-normal text-text-tertiary tabular-nums">{f.price}</span>}</span>
                </button>
              ))}
            </section>
          );
        })}
        {!list.length && <p className="px-1 text-body-2-regular text-text-tertiary">{t("No flow called that.")}</p>}
      </div>
    </div>
  );
}

/** The profile's head: big blob, name, status line. */
export function ProfileHead({ agent, line }: { agent: AgentKey; line?: string }) {
  const a = agentOf(agent)!;
  const row = liveCompany() ? {} : MEDIA_ROWS[agent as keyof typeof MEDIA_ROWS] ?? {};
  return (
    <div className="flex flex-col items-center gap-2 py-2 text-center">
      <AgentAvatar tint={a.tint} size="lg" state={agentFace({ id: a.key, name: a.name, tint: a.tint, href: a.href, preview: "", ...row })} />
      <p className="text-headline-medium text-text-primary">{a.name}</p>
      {line && <p className="text-body-2-regular text-text-tertiary">{tx(line)}</p>}
    </div>
  );
}

/** A row's right side when it always asks / runs itself. */
export function Pill({ children }: { children: ReactNode }) {
  return <span className="shrink-0 rounded-md bg-background-tertiary-default px-2 py-0.5 text-body-2-regular text-text-secondary">{children}</span>;
}

/** Stages as one line + a slim bar ("Ideas · step 2 of 5"), never a row of pills. */
export function StepLine({ steps, at, onPick }: { steps: string[]; at: number; onPick?: (i: number) => void }) {
  return (
    <div className="flex flex-col gap-2 px-1">
      <div className="flex flex-wrap items-baseline gap-x-1.5 text-body-2-regular">
        {steps.map((s, i) => (
          <span key={s} className="flex items-baseline gap-1.5">
            {i > 0 && <span className="text-text-tertiary" aria-hidden>·</span>}
            <button type="button" disabled={!onPick || i > at} onClick={() => onPick?.(i)} className={cx("cursor-pointer disabled:cursor-default", i === at ? "text-body-2-medium text-text-primary" : i < at ? "text-text-secondary hover:text-text-primary" : "text-text-tertiary")}>{tx(s)}</button>
          </span>
        ))}
        <span className="ms-auto text-text-tertiary tabular-nums">{t("step {value1} of {value2}", { value1: Math.min(at + 1, steps.length), value2: steps.length })}</span>
      </div>
      <span className="block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500 transition-[width]" style={{ width: `${((at + 1) / steps.length) * 100}%` }} /></span>
    </div>
  );
}

/** Soft segmented text tabs inside a panel (Comment today · Replies · People you watch). */
export function TextTabs({ items, value, onChange }: { items: string[]; value: string; onChange: (v: string) => void }) {
  return <Tabs items={items.map((i) => [i, i] as [string, string])} value={value} onChange={onChange} />;
}

/** A small label/value number row with a right-aligned tabular value. */
export function Stat({ label, value, sub }: { label: ReactNode; value: ReactNode; sub?: ReactNode }) {
  return <Row label={typeof label === "string" ? tx(label) : label} sub={sub} value={value} />;
}
