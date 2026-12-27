"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM's guidance.
// A: one Next step bar on Overview, worked out from where the company is. B: How ABM works, above setup.
// C: what ABM is doing right after Start. F: the pages before setup say what fills them and link to the step.
import Link from "next/link";
import { useEffect, useState } from "react";
import { Icon } from "@/components/icons";
import { approvals, writingCount } from "@/lib/abm-flow";
import { aiCachedView, aiWriter } from "@/lib/ai-connections";
import { isLive } from "@/lib/mode";
import { abmLoaded, useAbmFlow } from "@/lib/abm-flow-store";

type Flow = ReturnType<typeof useAbmFlow>;
const SKIP_ADS = "gtm-abm-skip-ads";
const get = (k: string) => { try { return localStorage.getItem(k); } catch { return null; } };
const put = (k: string, v: string) => { try { localStorage.setItem(k, v); } catch { /* private window */ } };

export type AbmStep = { n: number; of: number; title: string; why: string; href?: string; cta?: string; skip?: () => void };

/** The one thing to do next, in order: approve what's waiting → LinkedIn Ads (or skip) → start a campaign → the weekly
 *  review. While nothing waits and ABM is still preparing, the step says what it's doing instead of a button. */
export function abmNext(s: Flow, skipAds: boolean, writerOn = true): AbmStep | null {
  if (!s.setup.done) return null;
  const of = 4; const n = s.accounts.length;
  const agreed = s.candidates.filter((c) => c.decision === "agreed").length, open = s.candidates.filter((c) => !c.decision).length;
  if (agreed || open) return { n: 1, of, title: agreed ? tn(agreed, "Add {count} agreed account to the list", "Add {count} agreed accounts to the list") : tn(open, "Agree {count} proposed account with sales", "Agree {count} proposed accounts with sales"), why: t("They start at Target once they're on the list."), href: "/abm/list", cta: agreed ? t("Add them") : t("Open the list") };
  const wait = approvals(s); const writing = writingCount(s);
  // Drafts the customer's AI is still writing aren't approvals yet.
  if (writing && !writerOn) return { n: 1, of, title: tn(writing, "Connect your AI: {count} draft wait for it", "Connect your AI: {count} drafts wait for it"), why: t("Your own Claude or ChatGPT writes every post, brief and page. Nothing is written until it’s connected."), href: "/settings/your-ai", cta: t("Connect your AI") };
  if (wait.length) return { n: 1, of, title: wait.length === 1 ? t("Approve: {title}", { title: wait[0]!.title }) : t("Approve {length} things ABM made", { length: wait.length }), why: t("Pages, ads and messages wait for your yes before any buyer sees them.{value1}", { value1: writing ? t(" Writing ({writing})", { writing }) : "" }), href: wait[0]!.href, cta: wait.length === 1 ? t("Review") : t("Review the first") };
  if (writing) return { n: 1, of, title: t("Writing ({writing})", { writing }), why: t("Your AI is writing the first drafts. Each one comes here for your yes.") };
  const li = s.setup.connected.linkedin;
  if (!li && !skipAds) return { n: 2, of, title: t("Connect LinkedIn Ads"), why: t("Ads warm the buying groups at your {n} accounts. Without it, ad steps in plays wait.", { n }), href: "/abm/connections", cta: t("Connect LinkedIn Ads"), skip: () => put(SKIP_ADS, "1") };
  if (li && !s.campaigns.some((c) => c.status === "live")) return { n: 3, of, title: t("Start your first campaign"), why: t("One campaign per stage is drafted. Check the budget and start it."), href: "/abm/ads", cta: t("Open campaigns") };
  if (!s.weekly.sent) return { n: 4, of, title: t("Run the weekly review"), why: t("Each week: what moved, what's stuck, and notes for sales. About 10 minutes."), href: "/abm/weekly", cta: t("Start review") };
  return null;
}

export function AbmNextBar() {
  const s = useAbmFlow(); const [skip, setSkip] = useState(false);
  useEffect(() => setSkip(get(SKIP_ADS) === "1"), []);
  const x = abmNext(s, skip, !isLive() || !aiCachedView() || !!aiWriter());   // unknown until the first status loads
  if (!x) return null;
  return (
    <div className="abmnext" role="region" aria-label={t("Next step")}>
      <span className="abmnext-n" aria-hidden><Icon name="arrow" size={18} /></span>
      <span className="grow col" style={{ gap: 2, minWidth: 0 }}><b>{t("Next: {title}", { title: tx(x.title) })}</b><span className="small dim">{tx(x.why)}</span></span>
      {x.skip && <button className="btn ghost small" onClick={() => { x.skip!(); setSkip(true); }}>{t("Skip ads for now")}</button>}
      {x.href && <Link className="btn primary" href={x.href}>{x.cta ? tx(x.cta) : x.cta}</Link>}
    </div>
  );
}

/** B: how ABM works, as one quiet line above setup. */
export function AbmHowItWorks() {
  return <p className="abmhow small dim" aria-label={t("How ABM works")}><b>{t("You")}</b> {t("pick about 10 accounts with sales")} <span aria-hidden>→</span> <b>ABM</b> {t("warms them; you approve each ad, page and message")} <span aria-hidden>→</span> {t("hot accounts go to the rep.")}</p>;
}

/** C: right after Start, what ABM is doing for the accounts, until each part is done. */
export function AbmWorking() {
  const s = useAbmFlow(); const n = s.accounts.length;
  if (!s.setup.done || !n) return null;
  const people = s.accounts.filter((a) => a.people.length > 0).length;
  // Live: only a real research report counts, never a finding from a play or "who we found".
  const research = s.accounts.filter((a) => isLive() ? !!a.report : a.findings.length > 0 || (a.checks ?? []).length > 0).length;
  const drafts = s.pages.length + s.creatives.length;
  const waiting = approvals(s).length;
  if (people === n && research === n && drafts > 0) return null;
  const rows: [string, string, boolean][] = [
    [t("Buying groups found"), t("{people} of {n} accounts", { people, n }), people === n],
    [t("Research checked"), t("{research} of {n} accounts", { research, n }), research === n],
    [t("Ads and pages drafted"), drafts ? t("{drafts} so far{value2}", { drafts, value2: waiting ? t(" · {waiting} waiting for you", { waiting }) : "" }) : t("Starts once the buying groups are in"), drafts > 0],
  ];
  return (
    <section className="abmwork" aria-label={t("What ABM is doing")}>
      <div className="spread"><b>{t("ABM is working on your {n} accounts", { n })}</b><span className="small dim">{t("Anything that needs your yes shows above")}</span></div>
      <ul>{rows.map(([itemText, v, ok]) => <li key={itemText}><span className={`abmwork-dot ${ok ? "on" : ""}`}>{ok ? "✓" : ""}</span><span className="grow">{tx(itemText)}</span><span className="small dim">{v}</span></li>)}</ul>
    </section>
  );
}

/** F: ABM's pages before setup: what fills this page, and the way to the step. Overview, Settings and Connections stay open. */
const OPEN = /^\/abm(\/(setup|settings|connections)(\/.*)?)?$/;
const FILLS: [RegExp, string, string][] = [
  [/^\/abm\/(accounts|list)/, msg("Your target accounts"), msg("The accounts you agree with sales in setup land here, each on a stage.")],
  [/^\/abm\/people/, msg("The buying groups"), msg("ABM finds 3–5 people at each account once it starts.")],
  [/^\/abm\/(ads|creatives|pages)/, msg("Ads and pages"), msg("ABM drafts a campaign per stage and pages for your top accounts. You approve each one.")],
  [/^\/abm\/plays/, msg("Plays"), msg("The steps ABM runs for each account, by stage. They start when ABM starts.")],
  [/^\/abm\/handoffs/, msg("Hand-offs to sales"), msg("When an account is ready, its rep gets it with the why.")],
  [/^\/abm\/(results|command|changes|weekly)/, msg("Results"), msg("Where your accounts are and what moved, from week 1.")],
];
export function useAbmGate(path: string): { title: string; text: string } | null {
  const s = useAbmFlow();
  if (!path.startsWith("/abm") || OPEN.test(path) || !abmLoaded() || s.setup.done || s.sample) return null;
  const f = FILLS.find(([re]) => re.test(path));
  return { title: f?.[1] ?? "ABM", text: f?.[2] ?? t("This fills in once ABM starts.") };
}
export function AbmGate({ title, text }: { title: string; text: string }) {
  const s = useAbmFlow();
  return (
    <div className="abmgate">
      <span className="emicon"><Icon name="target" size={20} /></span>
      <b>{t("{title} · after setup", { title: tx(title) })}</b>
      <span className="dim small">{tx(text)}</span>
      <Link className="btn primary" href="/abm">{s.setup.step > 1 ? t("Continue setup · step {step} of 5", { step: s.setup.step }) : t("Set up ABM")}</Link>
    </div>
  );
}
