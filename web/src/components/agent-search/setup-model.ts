"use client";
import { t, msg } from "@/lib/i18n";

// The first run's store steps (website → company → buyers → ICPs → competitors → agents), kept inside the agent so
// /agent/start imports nothing from the old setup screen (coordinator, 7 Dec). Same actions and server calls as the
// old setup chat; finishing lands in the new frame only: Search's chat when Search was picked, else the Chief of staff.
import { isLive } from "@/lib/mode";
import { flushState } from "@/lib/state-sync";
import { type useStore } from "@/lib/store";
import { act, sentSteps } from "./workspace";
import { runAction } from "@/lib/data/hooks";
import { followSiteRead } from "@/lib/site-read-client";
import { normalizeSiteUrl } from "@/lib/site-read";
import { shortIcpName, splitIcps } from "@/lib/icp-split";
import type { AgentId, Onboard } from "@/lib/types";
import { gtm } from "@/lib/gtm";
import { track } from "@/lib/analytics";

import { live } from "./live";
export type Setup = "search" | "social" | "newsletter" | "outbound" | "creatives" | "pr" | "abm";
// PR & Media is demo only, so live onboarding doesn't offer it.
export const SETUP_AGENTS: Setup[] = isLive() ? ["outbound", "abm", "search", "social", "newsletter", "creatives"] : ["outbound", "abm", "search", "social", "newsletter", "creatives", "pr"];
export const WHAT: Record<Setup, string> = {
  search: msg("Pages that rank on Google and get named in AI answers"),
  social: msg("Posts for your founder, team and company page"),
  newsletter: msg("An issue to your list on a schedule"),
  outbound: msg("Finds accounts that fit and drafts the first message"),
  creatives: msg("On-brand images for posts, emails and ads"),
  pr: msg("Pitches journalists and podcasts, and gets you listed"),
  abm: msg("Works your target accounts: signals, plays, pages and LinkedIn ads"),
};
/** Agent names as the first run says them. */
export const SETUP_NAMES: Record<Setup, string> = { search: msg("Search & AI answers"), social: "LinkedIn", newsletter: msg("Newsletter"), outbound: msg("Outbound"), creatives: msg("Creatives"), pr: msg("PR & Media"), abm: "ABM" };
const DEFAULTS: NonNullable<Onboard["answers"]> = {
  search: { pace: 9 }, social: { who: ["founder", "page"], perWeek: 3 }, newsletter: { every: "Every 2 weeks", list: "Your customer list" },
  outbound: { icp: "", perWeek: 50 }, creatives: { where: ["linkedin", "meta"] }, pr: { aims: ["press", "listings"] }, abm: { accounts: 30, plays: ["pricing", "champion", "multi", "ads"] },
};

/** One clear line when the website read can't run: the wallet, not connected, or the site itself. */
export function readFailLine(error: string | undefined, domain: string | undefined) {
  if (error && /credit|wallet/i.test(error)) return t("Reading your site needs money in your wallet. Add money, then read it again, or fill these in yourself.");
  if (error && /isn't connected/i.test(error)) return t("Reading websites isn't switched on yet. Fill these in yourself.");
  return t("We couldn't read {value1}. Check the address, or fill these in yourself.", { value1: domain ?? "your site" });
}

const LATER = "gtm-ai-later";
/** "Connect your AI later": remembered so nothing asks again before the first draft. */
export function aiLater() { try { localStorage.setItem(LATER, "1"); sessionStorage.setItem(LATER, "1"); } catch { /* private window */ } }

/** Finish: every picked agent starts on its defaults; the next screen is in the new frame (Search's chat, or Home). */
const welcomeSave: Promise<unknown>[] = [];
const track2 = (p: Promise<unknown>) => { welcomeSave.push(p.catch(() => {})); };
export function finishOnboarding(o: Onboard, read: boolean, then = "") {
  const picked = (o.agents ?? []).filter((a): a is Setup => (SETUP_AGENTS as AgentId[]).includes(a));
  for (const a of picked) if (!o.answers?.[a]) act.setOnboardAnswer(a, (a === "outbound" ? { ...DEFAULTS.outbound!, icp: o.buyersText ?? "" } : DEFAULTS[a]) as never);
  track("onboarding_done", { agents: picked.length, site_read: read, icps: o.icps?.length ?? 0 });
  act.finishOnboarding(); if (read) gtm.finishFirstRun();
  // Chief of staff's welcome counts as done too: this set-up already asked the same questions, and Search waits for it.
  if (isLive()) track2(runAction("frame.saveSetup", { agent: "chief", part: "welcome", value: { done: true, skipped: false, at: new Date().toISOString() } }));
  // Save first, and let every step reach the server, or the next page loads the old copy (set-up never finished).
  void Promise.all([flushState(), sentSteps(), ...welcomeSave]).then(() => location.assign(picked.includes("search") ? `/agent/search${then}` : `/agent${then}`));
}

type Stage = NonNullable<Onboard["chat"]>;
/** Where the first run is: saved, else worked out from what's there. */
export function chatStage(s: ReturnType<typeof useStore>): Stage {
  const o = s.onboard ?? {};
  // Managed customers (?managed=1): their team filled the setup in, so they land on the last step with all of it shown,
  // and change any row from there.
  if (o.managed && s.context) return "ai";
  if (o.chat) return o.chat;
  return s.siteRead || s.context ? "company" : "website";
}
export function goChat(stage: Stage) {
  act.setOnboard({ chat: stage });
  act.goSetup(stage === "website" ? "website" : stage === "competitors" ? "competitors" : stage === "agents" ? "agents" : stage === "ai" ? "ai" : "found");
}
/** Start reading the site; returns the error to show, or "". */
export function startSetupSite(url: string): string {
  const v = normalizeSiteUrl(url); if (!v.ok) return v.error;
  track("website_entered", { domain: v.domain });
  // A managed link with nothing filled in yet is the usual setup: they check what the read found, step by step.
  act.startWithWebsite(v.domain); void followSiteRead(v.domain);
  act.setOnboard({ chat: "company", managed: false });
  return "";
}
export function sendSetupBuyers(raw: string, o: Onboard, country?: string) {
  const text = raw.trim(); if (!text) return;
  const drafts = splitIcps(text, { country });
  const cards = (drafts.length ? drafts : [{ name: text, titles: [] }]).map((d) => ({ ...d, name: shortIcpName(d as never) || d.name }));
  const ids = (o.icps ?? []).map((x) => x.id);
  act.editContext({ buyers: text });
  act.setOnboard({ buyersText: text, icps: cards.map((x, i) => ({ ...x, ...(ids[i] ? { id: ids[i] } : {}) })) });
  goChat("icps");
}
export type SetupIcp = NonNullable<Onboard["icps"]>[number];
/** Each card saved as an ICP; returns the error to show, or "". */
export async function saveSetupIcps(cards: SetupIcp[], c: { offerings?: string[]; pitch?: string } | null | undefined): Promise<string> {
  const named = cards.map((x) => ({ ...x, name: x.name.trim() || shortIcpName(x) }));
  try {
    const r = await live("search.live.setupIcps", { icps: named, offer: (c?.offerings ?? []).slice(0, 3).join(", ") || c?.pitch || undefined });
    const j = r.body ?? {};
    if (r.ok && Array.isArray(j.ids)) act.setOnboard({ icps: named.map((x, i) => ({ ...x, id: j.ids[i] })) });
    else if (r.status === 400) return j.error ?? t("That didn't save · try again");
    else act.setOnboard({ icps: named });
  } catch { act.setOnboard({ icps: named }); }
  return "";
}
/** Tick or untick an agent, kept in SETUP_AGENTS order. */
export const toggleSetupAgent = (a: Setup, agents: Setup[]) => act.setOnboard({ agents: agents.includes(a) ? agents.filter((x) => x !== a) : SETUP_AGENTS.filter((x) => x === a || agents.includes(x)) });
