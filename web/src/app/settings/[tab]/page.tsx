"use client";
// One Settings section: the same frame, column and header shape on every section; the sidebar
// (components/shell.tsx) is the menu. Connections live on their own page (/connections).
import { useParams, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { AccountTab } from "@/components/account";
import { UsageBar, UsageByDay } from "@/components/credits";
import { BudgetsPanel } from "@/components/budgets";
import { WalletCard, WalletHistory } from "@/components/wallet";
import { ProviderSettings } from "@/components/provider-settings";
import { Icon } from "@/components/icons";
import { useStore } from "@/lib/store";
import { walletOn } from "@/lib/mode";
import { AIConnect } from "@/components/ai-connect";
import { AgentAccess } from "@/components/agent-access";
import { SkillsSection } from "@/components/skills";
import { OrgSettings, Workspaces, useOrg } from "@/components/settings-org";
import { ApiKeys } from "@/components/own-accounts";
import { TeamSettings } from "@/components/settings-team";
import { SPage, SSection } from "@/components/settings-ui";
import { SETTINGS_ALIAS, SETTINGS_TABS, type SettingsTab } from "@/lib/settings-nav";

export default function SettingsSection() {
  const raw = String(useParams().tab ?? "");
  const router = useRouter();
  const tab = (SETTINGS_ALIAS[raw] ?? raw) as SettingsTab;
  const ok = (SETTINGS_TABS as string[]).includes(tab);
  useEffect(() => { if (tab === "context") router.replace("/company/icp"); else if (!ok) router.replace("/settings/team"); else if (tab !== raw) router.replace(`/settings/${tab}`); }, [ok, tab, raw, router]);
  const s = useStore(); const company = s.context?.company ?? "your company";
  const { d: org } = useOrg();
  const [inviting, setInviting] = useState(false);
  // Plan & usage has three tabs: Usage, Budgets, History. ?view=budgets opens Budgets (Home's asks link there).
  const [view, setView] = useState<"usage" | "budgets" | "history">("usage");
  useEffect(() => { const v = new URLSearchParams(location.search).get("view"); if (v === "budgets" || v === "history") setView(v); }, []);
  if (!ok || tab === "context") return null;
  const oname = org?.org.name ?? s.context?.company ?? "your organization";

  switch (tab) {
    case "team": return (
      <SPage title="Team" sub={`People in ${company} and the agents each one can use`}
        action={<button className="btn primary" onClick={() => setInviting(true)}><Icon name="plus" size={14} />Invite a teammate</button>}>
        <TeamSettings company={company} inviteOpen={inviting} onInviteClose={() => setInviting(false)} />
      </SPage>);
    case "plan": return (
      <SPage title={walletOn() ? "Plan & usage" : "Spend & budgets"} sub={walletOn() ? "Your wallet, team budgets and this month's spend" : "Team budgets and this month's spend"}>
        <div className="chips apchips" role="tablist" aria-label="Plan and usage" style={{ marginBottom: 18 }}>
          {([["usage", "Usage", "bars"], ["budgets", "Budgets", "layers"], ["history", "History", "history"]] as const).map(([k, l, i]) => <button key={k} role="tab" aria-selected={view === k} className={view === k ? "on" : ""} onClick={() => { setView(k); history.replaceState(null, "", k === "usage" ? "/settings/plan" : `/settings/plan?view=${k}`); }}><Icon name={i} size={13} />{l}</button>)}
        </div>
        {view === "usage" && <>
          <WalletCard />
          <SSection title="Usage"><UsageBar /></SSection>
        </>}
        {/* Budgets replace the single spend limit: each is a monthly limit for some people and areas. */}
        {view === "budgets" && <BudgetsPanel />}
        {view === "history" && <SSection title="History" bare><div className="col" style={{ gap: 20 }}><UsageByDay /><WalletHistory /></div></SSection>}
      </SPage>);
    case "profile": return <SPage title="Profile" sub="Your name, sign-in and how the app looks"><AccountTab /></SPage>;
    case "your-ai": return <SPage title="Your AI" sub="Your own Claude or ChatGPT writes your drafts, on your plan or your own API key. Each person connects their own."><AIConnect /><AgentAccess /><SkillsSection /></SPage>;
    case "organization": return <SPage title="Organization" sub={`${oname} holds your workspaces and billing`}><OrgSettings /></SPage>;
    case "providers": return <SPage title="Providers" sub="Who answers each job, and what it costs"><ProviderSettings /></SPage>;
    case "workspaces": return <SPage title="Workspaces" sub={`Every workspace in ${oname}`}><Workspaces /></SPage>;
    case "developers": return <SPage title="For developers" sub="API keys let another tool, like Zapier, read or edit your Outbound tables"><ApiKeys /></SPage>;
  }
}
