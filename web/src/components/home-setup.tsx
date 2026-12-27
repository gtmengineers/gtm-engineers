"use client";
// Home's setup checklist: one list of steps named by job, never one brand; each shows the logos of the tools that do it.
// The first open step is expanded with its choices and is the only blue button. Only steps for the company's agents
// show. When everything is done it shrinks to one line, then goes.
import Link from "next/link";
import { useEffect, useState } from "react";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { useStore, act } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import { useAI } from "@/lib/ai-connections";
import { useConnections } from "@/lib/connections";
import { useCredits, useLocked } from "@/components/credits";
import { isLive, walletOn } from "@/lib/mode";
import { openAIGate } from "@/components/ai-connect";
import { useSummary } from "@/components/outbound-pages";
import { useAbmFlow } from "@/lib/abm-flow-store";

type Choice = { name: string; href?: string; onClick?: () => void; soon?: boolean };
type Step = { key: string; title: string; line: string; done: boolean; optional?: boolean; logos: string[]; more?: number; choices?: Choice[]; href?: string; cta?: string };

const NEWSLETTER: Choice[] = [
  { name: "Mailchimp", href: "/connections#mailchimp" }, { name: "Kit", href: "/connections#kit" },
  { name: "Beehiiv", soon: true }, { name: "Brevo", soon: true }, { name: "Loops", soon: true },
];
const CRM: Choice[] = [
  { name: "HubSpot", href: "/connections#hubspot" }, { name: "Salesforce", href: "/connections#salesforce" },
  { name: "Pipedrive", soon: true }, { name: "Attio", soon: true }, { name: "Zoho", soon: true },
];
const SENDER: Choice[] = [{ name: "Smartlead", href: "/connections#smartlead" }, { name: "Instantly", href: "/connections#instantly" }];
const GOOGLE: Choice[] = [{ name: "Search Console", href: "/connections#search-console" }, { name: "Google Analytics", href: "/connections#analytics" }];

export function useSetupSteps(): Step[] {
  const s = useStore(); const g = useGtm(); const ai = useAI(); const c = useConnections(); const locked = useLocked();
  const { s: ob } = useSummary(); const abm = useAbmFlow(); const cr = useCredits();
  const on = (k: string) => c.list.find((t) => t.key === k)?.status === "on";
  const agents = (s.onboard?.agents ?? []).filter((a) => !locked.has(a as never)) as string[];
  const has = (a: string) => agents.includes(a);
  // The first ICP's name, for "Build the first list for …".
  const [firstIcp, setFirstIcp] = useState<string | null>(null);
  const wantIcp = has("outbound") && !ob?.setup?.done;
  useEffect(() => {
    if (!wantIcp) return; let live = true;
    fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { const f = (j?.icps ?? []).find((x: { archived: boolean }) => !x.archived); if (live && f?.name) setFirstIcp(f.name); }).catch(() => {});
    return () => { live = false; };
  }, [wantIcp]);
  const aiOn = ai.view ? ai.view.claude.status === "connected" || ai.view.chatgpt.status === "connected" : !!s.connections.claude;
  const steps: Step[] = [
    { key: "agents", title: "Pick your agents", line: "", done: true, logos: [] },
  ];
  // Live: research and data are paid from the wallet, at cost; with nothing in it no agent can start.
  if (isLive() && walletOn() && cr) steps.push({ key: "wallet", title: "Add money to your wallet", line: "Data and research are paid from it at cost · $49 to start", done: !cr.out, logos: [], href: "/settings/plan?add=1", cta: "Add money" });
  if (has("social")) steps.push({ key: "linkedin", title: "Connect LinkedIn", line: "Posts go out from your own profile", done: g.social.accounts.profile.connected || g.social.accounts.page.connected, logos: ["LinkedIn"], href: "/connections#linkedin", cta: "Connect" });
  if (has("newsletter")) steps.push({ key: "newsletter", title: "Connect your newsletter tool", line: "Issues go out from your own tool", done: !!g.newsletter.tool || on("mailchimp") || on("kit"), logos: ["Mailchimp", "Kit", "Beehiiv"], more: 2, choices: NEWSLETTER });
  if (has("outbound")) steps.push(ob?.setup?.done
    ? { key: "sender", title: "Connect your email sender", line: "Sends approved messages from your inboxes", done: on("smartlead") || on("instantly"), logos: ["Smartlead", "Instantly"], choices: SENDER }
    // The first job after setup: the first list for the first ICP.
    : { key: "outbound", title: firstIcp ? `Build the first list for ${firstIcp}` : "Build your first list", line: "About 2 minutes · 25 companies that fit", done: false, logos: [], href: "/outbound/setup", cta: "Build the list" });
  if (has("abm") && !abm.setup.done) steps.push({ key: "abm", title: "Set up ABM", line: "About 15 minutes · accounts agreed with sales", done: false, logos: [], href: "/abm", cta: "Set up" });
  // Their AI comes after the first jobs: research and lists run without it; it's needed once something is written.
  steps.push(
    { key: "ai", title: "Connect your AI", line: "Needed when drafts are written · about 1 minute", done: aiOn, logos: ["Claude", "ChatGPT"],
      choices: [{ name: "Claude", onClick: () => openAIGate("claude") }, { name: "ChatGPT", onClick: () => openAIGate("chatgpt") }] });
  steps.push({ key: "crm", optional: true, title: "Connect your CRM", line: "Pipeline and meetings on Home", done: on("hubspot") || on("salesforce"), logos: ["HubSpot", "Salesforce", "Pipedrive"], more: 2, choices: CRM });
  if (has("search")) steps.push({ key: "google", optional: true, title: "Connect your Google numbers", line: "Clicks and conversions", done: on("search-console") || on("analytics"), logos: ["Search Console", "Google Analytics"], choices: GOOGLE });
  return steps;
}

/** Needed = their AI and the tool each picked agent publishes through; optional = CRM and Google, which only feed
 *  Home's numbers. */
export function useSetup() {
  const s = useStore(); const steps = useSetupSteps();
  const need = steps.filter((x) => !x.optional); const opt = steps.filter((x) => x.optional);
  return { steps, need, opt, needDone: need.every((x) => x.done), allDone: steps.every((x) => x.done), hidden: !!s.onboard?.setupHidden };
}

/** Needed steps done: one green line with the optional ones as chips, then gone once those are done or hidden. */
export function SetupLine() {
  const { opt, allDone, hidden } = useSetup();
  if (hidden || allDone) return null;
  return (
    <div className="hs-line1" role="status">
      <span className="hs-chk on"><Icon name="check2" size={12} /></span><b>Set up</b>
      <span className="hs-optlab">Optional:</span>
      {opt.filter((x) => !x.done).map((x) => <Link key={x.key} className="hs-optchip" href={x.choices?.[0]?.href ?? "/connections"}><span className="hs-stack">{x.logos.slice(0, 2).map((l) => <ToolLogo key={l} name={l} size={16} />)}</span>{x.title}</Link>)}
      <button type="button" className="linkbtn small hs-hide" onClick={() => act.setOnboard({ setupHidden: true })}>Hide</button>
    </div>
  );
}

/** Home's header pill: "Set up 3 of 6 · Next: Connect your AI"; it opens the checklist. */
export function SetupPill({ open, onClick }: { open: boolean; onClick: () => void }) {
  const { need, needDone } = useSetup();
  if (needDone) return null;
  const done = need.filter((x) => x.done).length; const next = need.find((x) => !x.done);
  return (
    <button type="button" className="ah-setpill" aria-expanded={open} onClick={onClick}>
      <b>Set up {done} of {need.length}</b><span className="hs-bar"><i style={{ width: `${Math.round((done / need.length) * 100)}%` }} /></span>
      {next && <span className="dim">Next: {next.title}</span>}<Icon name="chevron" size={14} />
    </button>
  );
}

export function SetupChecklist() {
  // Only the needed steps show and count; the optional ones come after, on SetupLine.
  const { need, needDone } = useSetup();
  const [openKey, setOpenKey] = useState<string | null>(null);
  if (needDone) return null;
  const done = need.filter((x) => x.done).length;
  const next = need.find((x) => !x.done);
  const open = openKey ?? next?.key ?? null;
  const item = (st: Step) => {
    const isOpen = !st.done && open === st.key; const isNext = st === next;
    return (
      <li key={st.key} className={`hs-item ${st.done ? "ok" : ""} ${isOpen ? "open" : ""} ${st.optional ? "opt" : ""}`}>
        <button type="button" className="hs-row" disabled={st.done} aria-expanded={st.done ? undefined : isOpen} onClick={() => setOpenKey(isOpen ? "" : st.key)}>
          <span className={`hs-chk ${st.done ? "on" : ""}`}>{st.done && <Icon name="check2" size={12} />}</span>
          <span className="hs-tx"><span className="hs-t">{st.title}</span>{isOpen && st.line && <span className="hs-line">{st.line}</span>}</span>
          {st.logos.length > 0 && !isOpen && <span className="hs-stack">{st.logos.map((l) => <ToolLogo key={l} name={l} size={18} />)}{st.more ? <span className="hs-more">+{st.more}</span> : null}</span>}
        </button>
        {isOpen && (
          <div className="hs-choices">
            {st.choices ? st.choices.map((ch, i) => ch.soon
              ? <span key={ch.name} className="hs-choice soon" title="Coming soon · tell us if you use it"><ToolLogo name={ch.name} size={16} />{ch.name}<span className="hs-soon">Soon</span></span>
              : ch.href ? <Link key={ch.name} href={ch.href} className={`btn small ${isNext && i === 0 ? "primary" : ""}`}><ToolLogo name={ch.name} size={16} />{ch.name}</Link>
              : <button key={ch.name} type="button" className={`btn small ${isNext && i === 0 ? "primary" : ""}`} onClick={ch.onClick}><ToolLogo name={ch.name} size={16} />{ch.name}</button>)
              : st.href && <Link href={st.href} className={`btn small ${isNext ? "primary" : ""}`}>{st.cta}</Link>}
          </div>
        )}
      </li>
    );
  };
  return (
    <section className="hs-list" aria-label="Get set up">
      <div className="hs-head"><b>Needed to start</b><span className="hs-prog">{done} of {need.length}<span className="hs-bar"><i style={{ width: `${Math.round((done / need.length) * 100)}%` }} /></span></span></div>
      <ol>{need.map(item)}</ol>
    </section>
  );
}
