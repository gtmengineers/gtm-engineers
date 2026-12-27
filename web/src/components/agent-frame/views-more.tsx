"use client";
import { t, tx, msg } from "@/lib/i18n";
// Connections (F12), the weekly review document (F3), Tools (F20), Flows (all agents), Setup (F1), agent profiles and
// locked / add-an-agent (F21).
import { liveCompany, useCompanyData, useConnections, useResultsData, useSchedules, useSession } from "./frame-api";
import { SlackChat } from "./live-slack";
import { useState } from "react";
import { AgentAvatar, agentFace } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import type { Conn } from "@/contracts/frame";
import { AGENTS, agentOf, frameAgents, type AgentKey, type FlowGroup } from "./registry";
import { AgentTag, Card, DemoAct, Done, Group, Line, Primary, Row, Toggle, ToolLogo, Warn } from "./ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";

/* ================================================================ Connections */

function ConnRow({ c, variant }: { c: Conn; variant?: string }) {
  const [st, setSt] = useState<"show" | "confirm" | "gone">(variant === "disconnect" && c.id === "linkedin" ? "confirm" : "show");
  const [told, setTold] = useState(false);
  // Demo rows (a real company sees LiveConnections): Connect and Reconnect show it connected, with Undo.
  const [fixed, setFixed] = useState(false);
  const line = c.state === "on" ? `${c.who} · ${c.sync}` : c.state === "failing" ? c.sync : c.state === "signedout" ? c.sync : c.state === "soon" ? t("Not connectable yet") : t("Not connected");
  return (
    <div className="flex min-w-0 flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0">
      <div className="flex min-w-0 flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
        <span className="flex min-w-0 flex-1 items-center gap-3">
          <ToolLogo name={c.tool} />
          <span className="flex min-w-0 flex-col">
            <span className="text-body-medium text-text-primary">{c.tool}{st === "gone" && <span className="ms-2 text-body-2-regular text-text-tertiary">{t("Disconnected")}</span>}</span>
            <span className={cx("line-clamp-2 text-body-2-regular", c.state === "failing" || c.state === "signedout" ? "text-text-secondary" : "text-text-tertiary")}>{st === "gone" ? t("Undo within 10 seconds") : line} {t("· used by")} {c.used}</span>
          </span>
        </span>
        {st === "gone" ? <Primary label={t("Undo")} variant="secondary" onClick={() => setSt("show")} />
          : fixed ? <Done onUndo={() => setFixed(false)}>{t("Connected")}</Done>
          : c.state === "on" ? <span className="flex gap-2">{!["claude", "github"].includes(c.id) && <DemoAct label={t("Sync now")} done={t("Synced just now")} />}<Primary label={t("Disconnect")} variant="ghost" onClick={() => setSt("confirm")} /></span>
          : c.state === "failing" || c.state === "signedout" ? <Primary label={t("Reconnect {value1}", { value1: c.tool })} onClick={() => setFixed(true)} />
          : c.state === "soon" ? (told ? <Done>{t("We'll tell you")}</Done> : <Primary label={t("Tell me when it's ready")} variant="secondary" onClick={() => setTold(true)} />)
          : <Primary label={c.how === "key" ? t("Paste an API key") : t("Connect {value1}", { value1: c.tool })} variant="secondary" onClick={() => setFixed(true)} />}
      </div>
      {st === "confirm" && (
        <div className="flex flex-col gap-2 rounded-xl bg-background-primary-default p-3 shadow-xs">
          <Line>{t("Disconnecting {value1} stops: 2 scheduled posts, the trending read.", { value1: c.tool })}</Line>
          <div className="flex flex-wrap gap-2"><Primary label={t("Disconnect")} variant="danger" onClick={() => setSt("gone")} /><Primary label={t("Disconnect after the current run")} variant="secondary" onClick={() => setSt("gone")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setSt("show")} /></div>
        </div>
      )}
    </div>
  );
}

export function ConnectionsView({ variant }: { variant?: string }) {
  const CONNECTIONS = useConnections();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Connections")} sub={t("Asked when a job needs them · each says what it's used for")} />
      {liveCompany() && <SlackChat />}
      {variant === "cancelled" && <Warn>{t("You didn't finish signing in to HubSpot. · Connect HubSpot · Later")}</Warn>}
      {variant === "wrong" && <Warn>{"Connected as sarah@gmail.com. Fernway's Search Console isn't on this account. · Use another account"}</Warn>}
      {variant === "keyinvalid" && <Warn>{t("That key didn't work (Mailchimp said: unauthorised). Paste a new key.")}</Warn>}
      <Group title={t("Connected")}>{CONNECTIONS.filter((c) => c.state !== "off" && c.state !== "soon").map((c) => <ConnRow key={c.id} c={c} variant={variant} />)}</Group>
      <Group title={t("Not connected")}>{CONNECTIONS.filter((c) => c.state === "off" || c.state === "soon").map((c) => <ConnRow key={c.id} c={c} variant={variant} />)}</Group>
    </div>
  );
}

/* ================================================================ Review document (Ghost-style, Inter) */

const NEXT: Partial<Record<AgentKey, string>> = {
  search: "Next: refresh the three pages that lost clicks for four weeks.",
  abm: "Next: proof ads for the four accounts now Evaluating.",
  outbound: "Next: pause the agencies play; its replies are under 1%.",
  linkedin: "Next: two more checklist carousels once LinkedIn is reconnected.",
};

export function ReviewDoc({ variant }: { variant?: string }) {
  const { AGENT_CARDS } = useResultsData();
  const numbers = variant === "numbers";
  return (
    <article className="mx-auto flex w-full max-w-[720px] flex-col gap-5 px-2 py-2">
      <header className="flex flex-col gap-2">
        <p className="text-body-2-regular text-text-tertiary">{t("Weekly review · Mon Dec 1 ·")} {numbers ? t("numbers only") : t("written by your AI (Claude)")}</p>
        <h1 className="text-[28px] leading-9 font-semibold tracking-tight text-text-primary">{t("Week of Dec 1: $212K pipeline, up 18%")}</h1>
      </header>
      {numbers ? <Warn>{t("Here are the numbers. Connect your AI and I'll write what to do next.")}</Warn> : (
        <p className="text-[16px] leading-7 text-text-primary">{"A strong week. ABM moved Brightwell Legal to an opportunity ($80K), Search's clause library page reached #3, and Outbound booked 5 meetings from the legal-ops play. Spend is on pace: $412 of $2,500 for December."}</p>
      )}
      {AGENT_CARDS.slice(0, 4).map((c) => (
        <section key={c.agent} className="flex flex-col gap-2">
          <h2 className="flex items-center gap-2 text-headline-medium text-text-primary"><AgentTag agent={c.agent} name={false} />{tx(agentOf(c.agent)?.name ?? "")}</h2>
          <p className="text-[16px] leading-7 text-text-secondary">{c.nums.map((n) => `${n.label} ${n.missing ?? n.value}${n.delta ? ` (${n.delta})` : ""}`).join(" · ")}</p>
          {!numbers && <p className="text-[16px] leading-7 text-text-primary">{c.moved}. {NEXT[c.agent]}</p>}
        </section>
      ))}
      {!numbers && <>
        <section className="flex flex-col gap-2"><h2 className="text-headline-medium text-text-primary">{t("Three moves")}</h2>
          <ol className="list-decimal ps-5 text-[16px] leading-7 text-text-primary"><li>{t("Refresh the 3 pages losing clicks · $0.12")}</li><li>{t("Move 4 Evaluating accounts to proof ads · $0.30")}</li><li>{t("Pause the agencies play (0.8% replies) · free")}</li></ol></section>
        <section className="flex flex-col gap-2"><h2 className="text-headline-medium text-text-primary">{t("What changed")}</h2><p className="text-[16px] leading-7 text-text-primary">{t("Your pricing page now says “from $49/month”. Juro launched a renewals page that ranks #6 for “contract renewal software”.")}</p></section>
        <section className="flex flex-col gap-2"><h2 className="text-headline-medium text-text-primary">{t("Not now")}</h2><p className="text-[16px] leading-7 text-text-secondary">{t("A G2 profile refresh: waits for your own G2 key.")}</p></section>
      </>}
    </article>
  );
}

/* ================================================================ Tools */

export function ToolsView({ variant }: { variant?: string }) {
  const [ran, setRan] = useState(variant === "result" || variant === "partial" || variant === "noresult");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Run a data tool")} sub={t("One-off lookups · the price shows on Run")} />
      {variant === "notool" ? <Card title={t("No tool does that yet.")}><Line>{t("These are closest: Find people who engaged with a post · Company lookup · Who visited the site")}</Line></Card> : <>
        <Group title={t("Find who engaged with a LinkedIn post")}>
          <Row label={t("Post link")} sub={t("linkedin.com/posts/fernway_contract-renewals…")} />
          <Row label={t("Up to")} value="40 people" />
          <Row label={t("Tool")} value="Best pick (Apify)" sub={t("Try next on a miss: on")} />
        </Group>
        <div className="px-1"><Primary label={t("Run")} price="$0.40" onClick={() => setRan(true)} /></div>
      </>}
      {ran && (variant === "noresult" ? <Card title={t("Nothing found for that input.")}><Line>{t("Nothing was charged.")}</Line></Card> : (
        <Card title={variant === "partial" ? t("Found 18 of 40") : t("Found 40 people")} meta={variant === "partial" ? t("Charged $0.18") : "$0.40"} footer={<><Primary label={t("Put them in a table")} href="/agent/outbound?open=lists" /><DemoAct label={t("Watch weekly")} price="$0.40 a week" variant="secondary" done={t("Watching weekly. It's in Activity under Schedules.")} /></>}>
          <Line>{variant === "partial" ? t("Found 18 of 40. Charged $0.18 for what came back.") : t("12 match your legal-ops ICP. Outbound can add them to a list.")}</Line>
        </Card>
      ))}
    </div>
  );
}

/* ================================================================ Flows (all agents) */

const GROUP_ORDER: FlowGroup[] = [msg("Review"), msg("Write"), msg("Find"), msg("Track"), msg("Set up")];
export function FlowsView({ agent }: { agent?: AgentKey }) {
  const list = AGENTS.filter((a) => !agent || a.key === agent);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plays")} sub={agent ? t("What {value1} runs", { value1: agentOf(agent)?.name }) : t("Every agent's plays · paid steps priced")} />
      {list.map((a) => (
        <Group key={a.key} title={<span className="flex items-center gap-2"><AgentAvatar tint={a.tint} size="xs" state={a.demo.off ? "off" : "idle"} />{tx(a.name)}</span>}>
          {[...a.flows].sort((x, y) => GROUP_ORDER.indexOf(x.group) - GROUP_ORDER.indexOf(y.group)).map((f) => (
            <Row key={f.id} label={f.name} sub={t("{value1} · {value2} steps", { value1: f.line, value2: f.steps.length })}>
              {a.demo.off ? <span className="text-body-2-regular text-text-tertiary">{tx(a.demo.off)}</span> : <Primary label={t("Run")} price={f.price} variant="secondary" onClick={() => window.dispatchEvent(new CustomEvent("agent-frame:flow", { detail: f.id }))} />}
            </Row>
          ))}
        </Group>
      ))}
    </div>
  );
}

/* ================================================================ Setup (first run artifact) */

export function SetupView({ step = 4 }: { step?: number }) {
  const { ICPS } = useCompanyData();
  const { company: COMPANY } = useSession();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Setup")} sub={"Filling in as we read fernway.io"} />
      <Group title={t("Company")}>{step >= 2 ? <><Row label={t("Name")} value={COMPANY.name} /><Row label={t("What we do")} sub={COMPANY.pitch} /><Row label={t("What we sell")} sub={"Fernway Core · Renewal reminders · Approvals"} /><Row label={t("Main market")} value={COMPANY.market} /></> : <Row label={t("Reading…")} sub={t("products, buyers, brand, competitors")} />}</Group>
      {step >= 3 && <Group title={t("Who you sell to")}>{ICPS.map((i) => <Row key={i.id} label={i.name} sub={`${i.titles} · ${i.size}`} />)}</Group>}
      {step >= 4 && <Group title={t("Competitors")}>{["Ironclad", "Juro", "ContractWorks", "PandaDoc"].map((c) => <Row key={c} label={<span className="flex items-center gap-2"><ToolLogo name={c} size={24} />{c}</span>} value="Track" />)}</Group>}
      {step >= 5 && <Group title={t("Team")}>{step >= 6 ? <><Row label={t("Search & AI answers")} value="Picked" /><Row label="LinkedIn" value="Picked" /><Row label="ABM" value="Picked" /></> : <Row label={t("Nothing picked yet")} sub={t("Pick who starts on the left")} />}</Group>}
    </div>
  );
}

/* ================================================================ Profiles */

export function AgentProfile({ agent }: { agent: AgentKey }) {
  const SCHEDULES = useSchedules();
  const a = agentOf(agent)!;
  const def = frameAgents().find((x) => x.id === agent)!;
  const [paused, setPaused] = useState(false);
  const [asked, setAsked] = useState(false);
  const locked = a.demo.off === "Locked";
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col items-center gap-2 py-2 text-center">
        <AgentAvatar tint={a.tint} size="lg" state={paused ? "off" : agentFace(def)} count={def.needs} />
        <p className="text-headline-medium text-text-primary">{tx(a.name)}</p>
        <p className="text-body-2-regular text-text-tertiary">{paused ? t("Paused") : a.demo.off ?? (def.needs ? t("{value1} need you", { value1: def.needs }) : def.running ? `${def.running} running` : def.stopped ? t("Stopped: {value1}", { value1: def.stopped }) : def.waiting ?? t("Up to date"))}</p>
      </div>
      <Group title={t("What it does")}>{a.does.map((d) => <Row key={d} label={tx(d)} />)}</Group>
      {locked ? (
        <Card title={t("PR & Media is locked for your workspace")} footer={asked ? <Done>{t("Asked. Your GTM Engineers team will reply.")}</Done> : <Primary label={t("Ask for access")} onClick={() => setAsked(true)} />}><Line>{t("{value1}. Your GTM Engineers team unlocks it.", { value1: a.start })}</Line></Card>
      ) : a.demo.off ? (
        <Card title={t("Set up {value1}", { value1: a.name })} footer={<Primary label={t("Set up {value1}", { value1: a.name })} price={a.start} href={a.href} />}><Line>{t("It needs: your Google Ads account (asked when you push a draft) and a monthly cap.")}</Line></Card>
      ) : <>
        <Group title={t("By itself")}>
          <Row label={t("Research and reading")} value="Runs itself" />
          <Row label={t("Spending")} value="Asks first" sub={t("With the amount, every time")} />
          <Row label={t("Sending, posting, publishing")} value="Always asks" />
          <Row label={t("Naming a competitor")} value="Asks" />
        </Group>
        <Group title={t("Reads from Company")}><Row label={t("Brain, Brand, Knowledge")} sub={t("Preview what it reads")} /></Group>
        <Group title={t("Schedules")}>{SCHEDULES.filter((s) => s.agent === agent).map((s) => <Row key={s.id} label={`${s.what} · ${s.when}`} sub={s.note ?? s.price} />)}{!SCHEDULES.some((s) => s.agent === agent) && <Row label={t("None yet")} sub={t("It offers one when there's something to watch")} />}</Group>
        <Group><Row label={t("Pause {value1}", { value1: a.short ?? a.name })} sub={t("Running jobs finish; nothing new starts")}><Toggle label={t("Pause {value1}", { value1: a.name })} on={paused} onChange={setPaused} /></Row></Group>
      </>}
    </div>
  );
}

export function AddAgentView() {
  const [asked, setAsked] = useState<Set<string>>(new Set());
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Add an agent")} sub={t("Each says what it needs and what starting costs")} />
      <Group>
        {AGENTS.filter((a) => a.demo.off).map((a) => (
          <Row key={a.key} label={<span className="flex items-center gap-2"><AgentAvatar tint={a.tint} size="sm" state="off" />{tx(a.name)}</span>} sub={`${a.does[0]} · ${a.start}`}>
            {a.demo.off === "Locked" ? (asked.has(a.key) ? <Done>{t("Asked")}</Done> : <Primary label={t("Ask for access")} variant="secondary" onClick={() => setAsked(new Set([...asked, a.key]))} />)
              : <Primary label={t("Set up {value1}", { value1: a.name })} variant="secondary" href={a.href} />}
          </Row>
        ))}
      </Group>
    </div>
  );
}
