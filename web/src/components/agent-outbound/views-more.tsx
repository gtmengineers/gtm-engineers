"use client";
import { t, msg, tx } from "@/lib/i18n";
// Work (Outbound only: Needs you · Running · Waiting on someone · Scheduled · Done this week), Flows (every flow, grouped,
// with the picture cards at full width), the Outbound profile (autonomy per action, rules, connections, schedules,
// Pause Outbound) and Operators (Admin, our team only). flows.md §3, F20, F21.
import { RiLoader4Line, RiPauseLine, RiPlayLine, RiSkipForwardLine } from "@remixicon/react";
import { useContext, useState } from "react";
import { AgentAvatar, Loaded, useFrame, useView, scheduleFrom, ScheduleEditor } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row, Toggle, ToolLogo, Warn, Skeleton } from "@/components/agent-frame/ui";
import { ChatCtx } from "./cards";
import type { ObFlowGroup, ObFlowsView, ObOpsView, ObWorkView } from "@/contracts/outbound";
import { Act, Blank, CopyButton, Money, PanelTitle, Primary, Status } from "./ui";

const GROUPS: [string, string][] = [["needs", msg("Needs you")], ["running", msg("Running")], ["waiting", msg("Waiting on someone")], ["scheduled", msg("Scheduled")], ["done", msg("Done this week")]];

export function WorkView({ variant }: { variant?: string }) {
  return <Loaded q={useView("outbound.work", variant === "empty" ? { variant } : undefined)} skeleton={<Skeleton rows={4} />}>{(d) => <WorkBody d={d} variant={variant} />}</Loaded>;
}
function WorkBody({ d, variant }: { d: ObWorkView; variant?: string }) {
  const { openArtifact } = useFrame();
  const [done, setDone] = useState<Set<string>>(new Set());
  const [paused, setPaused] = useState<Set<string>>(new Set());
  const items = d.rows;
  const count: Record<string, number> = { needs: d.summary.needs, running: d.summary.running, waiting: d.summary.waiting, scheduled: d.summary.scheduled, done: d.summary.done };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Work · Outbound")} sub={variant === "huge" ? t("140 need you · 6 running · grouped by job") : variant === "empty" ? t("Nothing needs you · 2 running") : t("3 need you · 2 running · 3 waiting")} />
      {variant === "huge" && (
        <Group title={t("Needs you · 140")}>
          <Row label={t("Approve 120 emails · 4 campaigns")} sub={t("Oldest first · 9 held for fixes")} value={<Primary label={t("Open drafts")} onClick={() => openArtifact("drafts")} />} />
          <Row label={t("Answer 14 replies")} sub={t("Oldest waiting 3 h")} value={<Primary label={t("Open replies")} variant="secondary" onClick={() => openArtifact("replies:list")} />} />
          <Row label={t("Turn on 6 plays")} sub={t("Tested · $26 a month together")} value={<Primary label={t("Review")} variant="secondary" onClick={() => openArtifact("plays")} />} />
        </Group>
      )}
      {variant === "empty" && <Blank title={t("Nothing needs you right now.")} line={t("Everything running is on its way.")} state="done" />}
      {GROUPS.filter(([g]) => variant !== "huge" || g !== "needs").map(([g, label]) => {
        const rows = items.filter((w) => w.group === g);
        if (!count[g]) return null;
        // Scheduled jobs are the kit's ScheduleEditor (one way per task): when, how often, on/off, Run now.
        if (g === "scheduled") return (
          <Group key={g} title={`${label} · ${count[g]}`}>
            {rows.map((w) => { const [when, price] = w.meta.split(" · "); return <div key={w.id} className="py-1 pe-3"><ScheduleEditor name={w.title} price={price} value={scheduleFrom(when ?? "")} /></div>; })}
          </Group>
        );
        return (
          <Group key={g} title={`${label} · ${count[g]}`}>
            {rows.map((w) => (
              <Row key={w.id} label={w.title} onClick={w.open && g !== "needs" ? () => openArtifact(w.open!) : undefined}
                sub={<span className="flex items-center gap-1.5">{g === "running" && <RiLoader4Line className="size-3.5 motion-safe:animate-spin motion-reduce:animate-none" aria-hidden />}{paused.has(w.id) ? t("Paused · nothing runs until you turn it on") : w.meta}</span>}
                value={g === "needs" ? (done.has(w.id) ? <Done>{t("Done")}</Done> : <Primary label={w.action!} price={w.price} variant={w.id === "w1" ? "primary" : "secondary"} onClick={() => (w.open && /^(Open|Answer)/.test(w.action!) ? openArtifact(w.open) : setDone(new Set([...done, w.id])))} />)
                  : w.controls ? (
                    <span className="flex items-center gap-0.5">
                      <IconBtn label={t("Run now")} icon={RiPlayLine} />
                      <IconBtn label={t("Skip next")} icon={RiSkipForwardLine} />
                      <IconBtn label={paused.has(w.id) ? t("Turn on") : t("Pause")} icon={paused.has(w.id) ? RiPlayLine : RiPauseLine} onClick={() => setPaused((p) => { const n = new Set(p); if (n.has(w.id)) n.delete(w.id); else n.add(w.id); return n; })} />
                    </span>
                  ) : undefined} />
            ))}
          </Group>
        );
      })}
      <Group title={t("Lists")}>
        {d.summary.lists.map((l) => <Row key={l.id} label={l.name} sub={t("{value} rows · last run {lastRun}", { value: l.rows.toLocaleString("en-US"), lastRun: l.lastRun })} value={<Primary label={t("Open table")} variant="secondary" onClick={() => openArtifact(l.id === "webinar" ? "list:huge" : l.id === "carriers" ? "list:carriers" : "list", { expand: true })} />} />)}
      </Group>
      <Line>{t("\"Needs you\" = nothing moves until you press something, counted once per job. Rows waiting on a tool that's coming soon sit under Waiting.")}</Line>
    </div>
  );
}

function IconBtn({ label, icon: I, onClick }: { label: string; icon: typeof RiPlayLine; onClick?: () => void }) {
  return <button type="button" aria-label={tx(label)} data-hint={label} onClick={onClick} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary outline-none hover:bg-background-tertiary-default focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:size-11"><I className="size-4" aria-hidden /></button>;
}

export function FlowsView(_: { expanded: boolean }) {
  return <Loaded q={useView("outbound.flows")} skeleton={<Skeleton rows={4} />}>{(d) => <FlowsBody d={d} />}</Loaded>;
}
function FlowsBody({ d }: { d: ObFlowsView }) {
  const { start } = useContext(ChatCtx);
  const groups: ObFlowGroup[] = ["Find", "Work the list", "Write & send", "Answer", "Track", "Set up"];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Outbound flows")} sub={t("22 jobs. Anything that costs money asks first.")} />
      {groups.map((g) => (
        <Group key={g} title={tx(g)}>
          {d.rows.filter((f) => f.group === g && !f.admin).map((f) => (
            <Row key={f.id} label={f.name} sub={f.line} value={<Primary label={t("Run")} variant="secondary" onClick={() => start(f.id)} />} />
          ))}
        </Group>
      ))}
    </div>
  );
}

const AUTONOMY: [string, string, string?][] = [
  [msg("Sort replies, check domains, dedupe, write back records"), msg("Runs by itself, reported")],
  [msg("Enrich and find emails inside an approved plan"), msg("Runs up to its quoted max"), msg("Ask each time")],
  [msg("New spend outside a plan"), msg("Asks with the amount"), msg("Spend up to $X a week")],
  [msg("Drafts (emails, replies, first lines)"), msg("Your AI writes, then reaches you")],
  [msg("Send emails or LinkedIn messages"), msg("Always asks")],
  [msg("Turn on a play or schedule"), msg("Asks with $ a week and $ a month")],
  [msg("Protective pauses (bounce > 10%, spam replies > 0.5%)"), msg("Does it, with Undo"), msg("Ask first")],
  [msg("Scale a segment (find more)"), msg("Asks with the quote")],
  [msg("Naming a competitor in copy"), msg("Always asks")],
];

export function ProfileView({ variant }: { variant?: string }) {
  const order = useView("outbound.columns").data?.summary.order ?? "";
  const [budget, setBudget] = useState(variant === "saved");
  const [paused, setPaused] = useState(variant === "paused");
  const [ask, setAsk] = useState(false);
  const teammate = variant === "teammate";
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col items-center gap-2 py-2 text-center">
        <AgentAvatar tint="purple" size="lg" state={paused ? "off" : "idle"} />
        <p className="text-headline-medium text-text-primary">Outbound</p>
        <p className="max-w-xs text-body-regular text-text-secondary">{t("Finds the people to email, finds their emails, and writes to them with your AI. Sends only after you approve.")}</p>
        {paused && <Status tone="amber">{t("Paused since Dec 6")}</Status>}
      </div>
      {teammate && <Warn>{t("Only admins change what Outbound may do. You can read it.")}</Warn>}
      <Group title={t("What it may do")}>
        {AUTONOMY.map(([a, d, alt]) => <Row key={a} label={a} sub={a.startsWith("New spend") && budget ? t("Spends up to $20 a week without asking") : d} value={alt && !teammate ? <span className="text-body-2-regular text-text-tertiary">{alt}</span> : undefined} />)}
        <Row label={t("Spend up to $20 a week without asking")} sub={t("Off by default")}><Toggle label={t("Spend without asking")} on={budget} onChange={setBudget} disabled={teammate} /></Row>
      </Group>
      {budget && !teammate && <Done onUndo={() => setBudget(false)}>{t("Outbound now spends up to $20 a week without asking")}</Done>}
      <Group title={t("ICPs it uses")} action={<span className="text-body-2-regular text-text-tertiary">{t("Company › ICPs")}</span>}><Row label={t("Legal ops")} sub={t("Head of Legal Ops, GC · 200–2,000 · US")} /><Row label={t("Procurement")} sub={t("VP / Head of Procurement · 500–5,000 · US")} /></Group>
      <Group title={t("Email finding order")}><Row label={t("Automatic order")} sub={order + " → verify with MillionVerifier"} /></Group>
      <Group title={t("Rules")}><Row label={t("Pause a segment when bounces pass")} value="10%" /><Row label={t("Pause when spam replies pass")} value="0.5%" /><Row label={t("Alert when cost per lead passes")} value="$40" /><Row label={t("One email per person per")} value="7 days" /></Group>
      <Group title={t("Connections it uses")}>
        {[["Smartlead", t("Coming soon")], ["Instantly", t("Your key · not added")], ["Slack", t("Coming soon")], ["HubSpot", t("Coming soon")], ["Calendly", t("Connected · webhook")], ["Your AI", t("Claude · connected")]].map(([textValue, s]) => <Row key={textValue} label={<span className="flex items-center gap-2"><ToolLogo name={textValue!} size={24} />{textValue}</span>} value={<Status tone={/Connected|connected/.test(s!) ? "good" : "neutral"} size="sm">{s}</Status>} />)}
      </Group>
      <Group title={t("Schedules")}><Row label={"Hiring-signal outbound"} sub={t("Mondays 8:00")} /><Row label={t("Post engagers · redlines")} sub={t("Daily 8:00")} /><Row label={t("Domain checks")} sub={t("Daily 05:30")} /></Group>
      <Group title={t("Tell me")}><Row label={t("Hot replies")} value="Phone and email" /><Row label={t("Weekly results")} value="Mondays 8:00" /></Group>
      {paused ? <Done onUndo={() => setPaused(false)}>{t("Outbound is paused · 2 plays and 1 schedule stopped · drafts stay")}</Done>
        : ask ? <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-4"><p className="text-body-medium text-text-primary">{t("Pause Outbound?")}</p><Line>{t("2 plays and 1 schedule stop; drafts stay.")}</Line><div className="flex flex-wrap items-center gap-2"><Primary label={t("Pause")} onClick={() => setPaused(true)} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setAsk(false)} /></div></div>
        : <Primary label={t("Pause Outbound")} variant="secondary" disabled={teammate} onClick={() => setAsk(true)} />}
    </div>
  );
}

export function OperatorsView({ variant }: { variant?: string }) {
  return <Loaded q={useView("outbound.ops")} skeleton={<Skeleton rows={4} />}>{(d) => <OperatorsBody d={d} variant={variant} />}</Loaded>;
}
const MCP_CMD = "claude mcp add outbound -e OPERATOR_KEY=… -- npx tsx pipeline/mcp.ts";
function OperatorsBody({ d, variant }: { d: ObOpsView; variant?: string }) {
  const [key, setKey] = useState(variant === "key");
  if (variant === "404") return <Blank title={t("This page isn't here.")} line={t("Admin is for the GTM Engineers team.")} state="off" />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Admin · Outbound")} sub={t("GTM Engineers team only · customers never see this")} />
      <Group title={t("Clients")}>
        {d.rows.map((c) => <Row key={c.name} label={c.name} sub={t("{plays} live plays · {hold} on hold · {failing} failing in 7 days", { plays: c.plays, hold: c.hold, failing: c.failing })} value={<span className="flex items-center gap-2"><Money>{c.wallet}</Money><Act label={t("Top up")} variant="secondary" done={t("Topped up {name}", { name: c.name })} /></span>} />)}
      </Group>
      <Group title={t("Play requests")}>
        {d.summary.requests.map((r) => <Row key={r.name} label={r.name} sub={t("{who} · since {since}", { who: r.who, since: r.since })} value={<Status tone={r.state === "Done" ? "good" : r.state === "Building" ? "blue" : "neutral"} size="sm">{r.state}</Status>} />)}
      </Group>
      <Group title={t("Build from Claude Code")}>
        {key ? <Row label={<code className="text-body-2-regular">{t("op_live_7Kq2…")}</code>} sub={t("Copy it now; we won't show it again.")} value={<CopyButton variant="primary" text={t("op_live_7Kq2…")} />} />
          : <Row label={t("Operator key")} sub={t("Created once, shown once")} value={<Primary label={t("Create a key")} variant="secondary" onClick={() => setKey(true)} />} />}
        <Row label={<code className={cx("text-body-2-regular break-all")}>{MCP_CMD}</code>} value={<CopyButton label={t("Copy command")} variant="ghost" text={MCP_CMD} />} />
      </Group>
    </div>
  );
}
