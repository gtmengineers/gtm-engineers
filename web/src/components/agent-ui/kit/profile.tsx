"use client";
import { t, tx } from "@/lib/i18n";

// The agent profile: ONE component for every agent, in BoardUI's profile style — the face, then
// grey-labelled groups of label–value rows, in this order: who it is · weekly budget · does on its own · asks you first ·
// never does · skills · tools and connections · schedules · settings. Every value comes from the agent's own demo data
// (each agent's folder has a profile.ts); nothing here is a placeholder.
import { RiAddLine, RiCheckLine, RiCloseLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Meter } from "@/components/agent-ui/base/meter/meter";
import { NumberField } from "@/components/agent-ui/base/number-field/number-field";
import { cx } from "@/components/agent-ui/utils/cx";
import { AgentAvatar, type AgentDef } from "./chat";
import { useFrame } from "./frame";
import { Logo } from "./logo";
import { AlertsGroup } from "./patterns/alerts";
import type { AlertRule } from "./patterns/registry";
import { scheduleFrom, ScheduleEditor } from "./patterns/schedule";

export type ProfileSpec = {
  /** One line: what this agent is for. */
  job: string;
  budget: { approved: number; used: number; by: string; atLimit: string; per?: "week" | "month" };
  /** What it does by itself; each is reported in Work. */
  onOwn: string[];
  /** What waits for a person, and who. */
  asks: { what: string; who: string }[];
  never: string[];
  skills: { name: string; source: string }[];
  tools: { name: string; domain?: string; state: "connected" | "later" | "signedout"; for?: string }[];
  schedules: { what: string; when: string; price?: string; paused?: boolean }[];
  settings: { notifications: string; voice: string };
  /** "Tell me when…": what this agent can tell you about, and the rules already set. */
  alerts?: { events: string[]; rules: AlertRule[] };
  /** A line above everything (paused, view only). */
  notice?: string;
  readOnly?: boolean;
};

const money = (n: number) => (Number.isInteger(n) ? `$${n}` : `$${n.toFixed(2)}`);

function Group({ label, action, children }: { label: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <div className="flex min-h-6 items-center justify-between px-1">
        <h3 className="text-[13px] leading-[18px] font-medium text-text-tertiary">{label}</h3>
        {action}
      </div>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3">{children}</div>
    </section>
  );
}
function Row({ children, end, className }: { children: ReactNode; end?: ReactNode; className?: string }) {
  return <div className={cx("flex min-h-11 items-center gap-2.5 border-b border-separator-border py-2 text-[14px] leading-5 text-text-primary last:border-b-0", className)}>{children}{end && <span className="ms-auto flex shrink-0 items-center gap-2">{end}</span>}</div>;
}
function Quiet({ children, onClick }: { children: ReactNode; onClick?: () => void }) {
  return <button type="button" onClick={onClick} className="flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2 text-[13px] leading-[18px] font-medium text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary max-lg:h-11">{children}</button>;
}

export function ProfileCard({ agent, spec }: { agent: AgentDef; spec: ProfileSpec }) {
  const { openSettings, openArtifact } = useFrame();
  void openSettings;
  const [approved, setApproved] = useState(spec.budget.approved);
  const [editing, setEditing] = useState(false);
  const b = { ...spec.budget, approved };
  const per = b.per ?? "week";
  const edit = !spec.readOnly;
  return (
    <div className="flex flex-col gap-5 px-3 pt-1 pb-8">
      {spec.notice && <p className="rounded-xl bg-background-tertiary-default px-3 py-2 text-center text-body-2-medium text-text-secondary">{tx(spec.notice)}</p>}
      {/* 1. Who it is */}
      <div className="flex flex-col items-center gap-2 pt-2 text-center">
        <AgentAvatar tint={agent.tint} agent={agent.id} look={agent.look} size="lg" badge={false} />
        <p className="text-[16px] leading-6 font-semibold text-text-primary">{agent.name}</p>
        <p className="max-w-[300px] text-[14px] leading-5 text-text-tertiary">{tx(spec.job)}</p>
      </div>
      {/* 2. Weekly budget */}
      <Group label={t("Budget · a {per}", { per: tx(per) })} action={edit && !editing && <Quiet onClick={() => setEditing(true)}>{t("Change budget")}</Quiet>}>
        <div className="flex flex-col gap-2 py-3">
          {editing && (
            <div className="flex items-end gap-2">
              <NumberField label={t("Budget a {per}", { per: tx(per) })} value={approved} minValue={0} step={5} formatOptions={{ style: "currency", currency: "USD", currencyDisplay: "narrowSymbol", maximumFractionDigits: 0 }} onChange={(v) => setApproved(Number.isFinite(v) ? v : approved)} className="max-w-[180px]" />
              <Quiet onClick={() => setEditing(false)}>{t("Done")}</Quiet>
            </div>
          )}
          {b.approved ? <>
            <p className="text-[14px] leading-5 text-text-primary"><span className="font-medium">{t("{amount} a {per} approved", { amount: money(b.approved), per: tx(per) })}</span><span className="text-text-tertiary">{t(" · {amount} used", { amount: money(b.used) })}</span></p>
            <Meter aria-label={t("{value1} of {value2} used", { value1: money(b.used), value2: money(b.approved) })} value={b.used} maxValue={b.approved} size="sm" />
          </> : <p className="text-[14px] leading-5 text-text-primary">{t("No budget a {per} yet", { per: tx(per) })}</p>}
          <p className="text-[13px] leading-[18px] text-text-tertiary">{b.by ? t("Approved by {name} · at the limit: {limit}", { name: b.by, limit: tx(b.atLimit) }) : t("at the limit: {limit}", { limit: tx(b.atLimit) })}</p>
        </div>
      </Group>
      {/* 3. Does on its own */}
      <Group label={t("Does these without asking, and tells you in Work")}>
        {spec.onOwn.map((x) => <Row key={x}><RiCheckLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />{tx(x)}</Row>)}
      </Group>
      {/* 4. Asks you first */}
      <Group label={t("Asks you first")}>
        {spec.asks.map((x) => <Row key={x.what} end={<span className="text-[13px] text-text-secondary">{x.who}</span>}>{tx(x.what)}</Row>)}
      </Group>
      {/* 5. Never does */}
      <Group label={t("Never does")}>
        {spec.never.map((x) => <Row key={x}><RiCloseLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />{tx(x)}</Row>)}
      </Group>
      {/* 6. Skills */}
      <Group label={t("Skills")} action={edit && <Quiet onClick={() => openArtifact(`add-agent:addskill:${agent.id}`)}><RiAddLine className="size-4" aria-hidden />{t("Add a skill")}</Quiet>}>
        {spec.skills.map((x) => (
          <Row key={x.name}><span className="flex min-w-0 flex-col"><span className="truncate font-medium">{x.name}</span><span className="truncate text-[13px] leading-[18px] text-text-tertiary">{x.source}</span></span></Row>
        ))}
      </Group>
      {/* 7. Tools and connections */}
      <Group label={t("Tools and connections")}>
        {spec.tools.map((item) => (
          <Row key={item.name} end={item.state === "connected" ? <span className="text-[13px] text-text-tertiary">{t("Connected")}</span>
            : edit ? <Quiet onClick={() => openArtifact("connections")}>{item.state === "signedout" ? t("Reconnect") : t("Connect")}</Quiet> : <span className="text-[13px] text-text-tertiary">{t("Not connected")}</span>}>
            <Logo name={item.name} domain={item.domain} size={24} />
            <span className="flex min-w-0 flex-col"><span className="truncate">{item.name}</span>{item.for && <span className="truncate text-[13px] leading-[18px] text-text-tertiary">{item.state === "later" ? t("Connect later · {value1}", { value1: item.for }) : item.state === "signedout" ? t("Signed out") : item.for}</span>}</span>
          </Row>
        ))}
      </Group>
      {/* 8. Schedules: the shared Schedule editor (pattern 5) */}
      {spec.schedules.length > 0 && (
        <Group label={t("Schedules")}>
          {spec.schedules.map((s) => <ScheduleEditor key={s.what} name={s.what} price={s.price} value={scheduleFrom(s.when, s.paused)} readOnly={!edit} />)}
        </Group>
      )}
      {/* "Tell me when…" alerts (pattern 8) */}
      {spec.alerts && <AlertsGroup agent={agent.name} events={{ events: spec.alerts.events }} rules={spec.alerts.rules} readOnly={!edit} />}
      {/* 9. Settings */}
      <Group label={t("Settings")}>
        <Row end={edit && <Quiet onClick={() => openSettings("notifications")}>{t("Change")}</Quiet>}><span className="flex min-w-0 flex-col"><span>{t("Notifications")}</span><span className="truncate text-[13px] leading-[18px] text-text-tertiary">{tx(spec.settings.notifications)}</span></span></Row>
        <Row end={edit && <Quiet onClick={() => openArtifact("company:brand")}>{t("Change")}</Quiet>}><span className="flex min-w-0 flex-col"><span>{t("Voice")}</span><span className="truncate text-[13px] leading-[18px] text-text-tertiary">{tx(spec.settings.voice)}</span></span></Row>
        <Row><AgentAvatar tint={agent.tint} agent={agent.id} look={agent.look} size="xs" badge={false} /><span>{t("Name and color")}</span><span className="truncate text-text-tertiary">{agent.name}</span></Row>
      </Group>
    </div>
  );
}

