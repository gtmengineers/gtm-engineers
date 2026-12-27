"use client";
// Onboarding: one chat screen of fixed questions (components/setup-chat.tsx) in place of the form screens:
// website → what we read → who you sell to (one or more ICPs) → competitors → agents → your AI → Home. Managed customers
// (?managed=1) review what their team set up instead, then connect their AI.
import { Mark } from "@/components/tool-logo";
import { useRouter } from "next/navigation";
import { useEffect, type ReactNode } from "react";
import { act, useLoaded, useStore } from "@/lib/store";
import type { SetupStep } from "@/lib/types";
import { Favicon } from "@/components/datatable";
import { PACE } from "@/components/shell";
import { PageHeader, Skel, Status } from "@/components/ui";
import { AIConnect, aiLater } from "@/components/ai-connect";
import { useAI } from "@/lib/ai-connections";
import { gtm, useGtm } from "@/lib/gtm";
import { track } from "@/lib/analytics";
import { newSearchOn } from "@/lib/new-search";
import { SetupCompanySwitch } from "@/components/company-switcher";
import { CHAT_PHASES, DEFAULTS, ReadSteps, SETUP_AGENTS, SetupChat, chatStage, finishOnboarding, goChat, type Setup } from "@/components/setup-chat";

const AIMS: Record<string, string> = { press: "Press coverage", podcasts: "Podcasts", requests: "Journalist requests", listings: "Listings and reviews" };
const WHERE: Record<string, string> = { linkedin: "LinkedIn", meta: "Meta ads", google: "Google ads", email: "Newsletter" };

export default function Start() {
  const s = useStore(); const loaded = useLoaded(); const router = useRouter();
  const o = s.onboard ?? {};
  const step: SetupStep = s.setup;
  // Setup already finished: go to Home instead of an empty page.
  useEffect(() => { if (loaded && step === "done") router.replace("/home"); }, [loaded, step, router]);
  useEffect(() => { document.title = "Set up · GTM Engineers"; }, []);
  const managed = step === "review" || (!!o.managed && step === "ai");
  // New Search on (the demo by default): first run in the new frame. Only after the saved state has loaded (no flash or
  // wrong redirect), never for managed customers (their review screen stays here).
  // Managed customers too: their review is the new setup's last step.
  const goNew = loaded && step !== "done" && newSearchOn(s);
  const managedLink = false;
  useEffect(() => { if (goNew) location.replace(`/agent/start${location.search || (managed || o.managed ? "?managed=1" : "")}`); }, [goNew]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (loaded && managed) track("onboarding_step", { step }); }, [loaded, step, managed]);   // where people stop
  if (!loaded || step === "done" || (goNew && !managedLink)) return null;
  const stage = chatStage(s);
  // Phases, not raw steps, so the total never changes mid-flow.
  const phases: [string, string[]][] = managed ? [["Company", ["website"]], ["Review", ["review"]], ["Your AI", ["ai"]]] : CHAT_PHASES;
  const here = managed ? step : stage;
  const i = Math.max(0, phases.findIndex(([, st]) => st.includes(here)));
  return (
    <div className={`obd${managed ? "" : " obdchat"}`}>
      <div className="obdtop">
        <Mark size={24} />
        <ol className="obdsteps" aria-label="Setup steps">{phases.map(([k, st], n) => (
          <li key={k} className={n < i ? "done" : n === i ? "here" : ""} aria-current={n === i ? "step" : undefined}>
            {n < i && !managed ? <button type="button" onClick={() => goChat(st[0] as never)} title={`Back to ${k}`}><i /><span>{k}</span></button> : <span><i /><span>{k}</span></span>}
          </li>))}</ol>
        <SetupCompanySwitch />
      </div>
      {!managed && <SetupChat />}
      {step === "review" && <Review />}
      {managed && step === "ai" && <AI />}
    </div>
  );
}

/** One screen: title, one line, the decision, then Back and the next step. */
function Screen({ title, sub, hint, back, next, children }: { title: ReactNode; sub?: ReactNode; hint?: string; back?: ReactNode; next?: ReactNode; children?: ReactNode }) {
  return (
    <>
      <PageHeader title={<span title={hint}>{title}</span>} sub={sub} />
      {children && <div className="obdbody">{children}</div>}
      {(back || next) && <div className="obdfoot"><span>{back}</span>{next}</div>}
    </>
  );
}
const Back = ({ to, onClick }: { to?: SetupStep; onClick?: () => void }) => <button className="btn ghost" onClick={onClick ?? (() => to && act.goSetup(to))}>Back</button>;

/** Managed customers: the only connection asked for is their own AI; skipping is a real button (m16). */
function AI() {
  const s = useStore(); const o = s.onboard ?? {};
  const ai = useAI(); const writer = ai.view?.writer ?? null;
  useEffect(() => { if (writer && o.ai !== writer) act.setOnboard({ ai: writer }); }, [writer, o.ai]);
  const router = useRouter();
  const done = () => finishOnboarding(o, !!s.context, router.push);
  return (
    <Screen title="Connect your AI" sub="Claude, ChatGPT or your own API key · it writes on your own account" hint="Research, briefs and checks run without it; drafts wait until it's connected. Other tools are asked for when an agent first needs them."
      back={<Back to="review" />}
      next={<span className="row" style={{ gap: 12 }}>{!writer && <button className="btn" onClick={() => { aiLater(); done(); }} title="Connect it any time in Settings › Your AI">Do it later</button>}<button className="btn primary" onClick={done}>Open my workspace</button></span>}>
      <AIConnect compact />
      <a className="small" href="/settings/your-ai" target="_blank" rel="noreferrer" title="The address and steps to connect Claude Code, Cursor or ChatGPT to this workspace">Set up from Claude Code, Cursor or ChatGPT</a>
    </Screen>
  );
}

/** The read, as it arrives. */
function Reading() {
  return (
    <div className="col" style={{ gap: 16 }} aria-busy>
      <ReadSteps />
      <Skel h={64} r={12} /><Skel h={96} r={12} /><Skel h={180} r={12} />
    </div>
  );
}

/** Managed customers: their GTM Engineers team filled in the setup; the customer checks it in one screen. */
function Review() {
  const s = useStore(); const g = useGtm(); const c = s.context; const o = s.onboard ?? {};
  useEffect(() => {
    if (!o.agents) act.setOnboard({ goalKind: "pipeline", target: 250000, outcomes: ["demos", "outbound", "linkedin"], agents: [...SETUP_AGENTS], answers: DEFAULTS });
  }, [o.agents]);
  useEffect(() => { if (c && g.firstRun.stage === "idle") gtm.makeFirstRun(); }, [c, g.firstRun.stage]);
  const ans = { ...DEFAULTS, ...(o.answers ?? {}) };
  // Each row opens the step that owns it; managed customers can still change anything before they start.
  const editRow = (k: string) => {
    const agentKey: Record<string, Setup> = { "Search & AI": "search", LinkedIn: "social", Newsletter: "newsletter", Outbound: "outbound", Creatives: "creatives", "PR & Media": "pr", ABM: "abm" };
    act.setOnboard({ managed: false });
    goChat(agentKey[k] ? "agents" : k === "Competitors" ? "competitors" : k === "Target audience" ? "buyers" : "company");
  };
  const rows: [string, ReactNode][] = c ? [
    ["Company", `${c.company} · ${c.offerings.slice(0, 2).join(", ")}`],
    ["Target audience", c.buyers],
    ["Goal", o.goalKind === "meetings" ? `${o.target ?? 40} meetings this quarter` : `$${(o.target ?? 250000).toLocaleString("en-US")} pipeline this quarter`],
    ["Competitors", s.competitors.some((x) => x.on) ? <span className="row wrap" style={{ gap: 12 }}>{s.competitors.filter((x) => x.on).map((x) => <span key={x.domain} className="row" style={{ gap: 4 }}><Favicon domain={x.domain} size={14} />{x.domain}</span>)}</span> : "–"],
    ["Search & AI", PACE.find(([n]) => n === ans.search!.pace)?.[1] ?? "Twice a week"],
    ["LinkedIn", `${ans.social!.perWeek} posts a week each`],
    ["Newsletter", `${ans.newsletter!.every} · ${ans.newsletter!.list}`],
    ["Outbound", `${ans.outbound!.perWeek} new accounts a week`],
    ["Creatives", ans.creatives!.where.map((x) => WHERE[x] ?? x).join(", ")],
    ...(SETUP_AGENTS.includes("pr") ? [["PR & Media", (ans.pr?.aims ?? []).map((x) => AIMS[x] ?? x).join(", ")] as [string, ReactNode]] : []),
    ...(SETUP_AGENTS.includes("abm") ? [["ABM", `${ans.abm?.accounts ?? 30} target accounts · ${(ans.abm?.plays ?? []).length} plays`] as [string, ReactNode]] : []),
  ] : [];
  return (
    <Screen title="Your setup" sub={<span className="row" style={{ gap: 8 }}><Status tone="good">Set up by your GTM Engineers team</Status></span>} hint="Change anything later in each agent's settings."
      back={<Back to="website" />} next={<button className="btn primary" disabled={!c} onClick={() => act.goSetup("ai")}>Looks right</button>}>
      {!c ? <Reading /> : <div className="obreview">{rows.map(([k, v]) => <div key={k} className="obrow obrowedit"><span className="small dim">{k}</span><span className="small">{v}</span><button type="button" className="btn ghost small" title={`Change ${k.toLowerCase()}`} onClick={() => editRow(k)}>Edit</button></div>)}</div>}
    </Screen>
  );
}
