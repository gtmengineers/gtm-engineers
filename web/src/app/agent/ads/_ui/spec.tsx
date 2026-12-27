"use client";
import { msg, t, tx } from "@/lib/i18n";

// Ads in the chat-first frame (phase-a/ads/flows.md AD1–AD7 and the shared states): Google Ads keyword plans copying
// Keyword Planner, ads and pages, paused campaigns (budget and start are their own decisions), Meta publishing and the
// media buyer. Every state has its own address: /agent/ads?state=<id>.
import { greetingLine, peekView } from "@/components/agent-ui/kit";
import { RiFileList3Line, RiGoogleLine, RiHistoryLine, RiKey2Line, RiMetaLine, RiShieldCheckLine } from "@remixicon/react";
import type { ReactNode } from "react";
import type { FrameArtifact } from "@/components/agent-ui/kit";
import { AutoOpen } from "../../linkedin/_shared/auto-open";
import { AiConnect, Ask, Card, ConnectTool, Done, FlowCard, Line, PickOne, Progress, Spend, StopCard } from "../../linkedin/_shared/cards";
import type { MediaSpec, MFlow, MMsg, MScene } from "../../linkedin/_shared/types";
import { CampaignsView } from "./campaigns";
import { ChangeCard, CreateCard, MetaStartCard, RsaPreview, StartCard, UploadMetaCard } from "./cards";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liveAdsArtifact, liveAdsCard } from "./live-resolve";
import { BrandView, MetaView, PastPlansView, VariantsView } from "./more";
import { PlannerView } from "./planner";
import { AdsProfile } from "./profile";
import { registerAds } from "./patterns";
import { GoogleCampaignThing, MetaSetThing } from "./campaign";
// The header menu's views (Campaigns, Keyword plan, Results) register when this module loads.
import "./views";

const A = "ads" as const;
const ad = (say?: string | string[], node?: ReactNode, face?: "idle" | "thinking" | "needs" | "waiting" | "done" | "stopped" | "off"): MMsg => ({ from: A, say, node, face });
const you = (t: string): MMsg => ({ you: t });

export const FLOWS: MFlow[] = [ // data-ok: the agent's flow catalog is product config (names, steps, list prices), not company data
  { id: "keywords", group: msg("Plan"), name: msg("Plan Google Ads keywords"), line: msg("What competitors bid on → fit check → campaigns and ad groups"), price: "$0.90", ask: msg("Plan Google Ads keywords"), pic: msg("From what competitors bid on"), steps: [{ name: msg("Site and competitors") }, { name: msg("Build the keyword list"), price: "$0.90" }, { name: msg("Pick keywords") }, { name: msg("Organize with your AI") }, { name: msg("Forecast") }] },
  { id: "brand", group: msg("Plan"), name: msg("Protect my brand name"), line: msg("A brand campaign when competitors bid on your name"), ask: msg("Protect my brand name"), pic: msg("When competitors bid on your name"), steps: [{ name: "Read who bids on Fernway" }, { name: msg("Brand keywords") }, { name: msg("Your AI writes the ads") }, { name: msg("Create paused") }] },
  { id: "ads", group: msg("Write"), name: msg("Ads and pages for my plan"), line: msg("Your AI writes ads for every ad group; a page for each"), ask: msg("Write the ads and pages for my plan"), steps: [{ name: msg("Your AI writes ads") }, { name: msg("Make a page for each ad group") }, { name: msg("Publish the pages") }] },
  { id: "create", group: msg("Launch"), name: msg("Create paused campaigns"), line: msg("Check with Google → create paused → start is its own decision"), ask: msg("Create the campaigns"), steps: [{ name: msg("Check with Google") }, { name: msg("You approve the budget") }, { name: msg("Created paused") }, { name: msg("Start") }] },
  { id: "meta", group: msg("Launch"), name: msg("Put ads live on Meta"), line: msg("Approved creatives uploaded paused, started with a daily budget"), ask: msg("Put my approved ads live on Meta"), pic: msg("Approved creatives, live on Meta"), steps: [{ name: msg("Upload paused") }, { name: msg("Start at $X/day") }, { name: msg("Media buyer watches") }] },
  { id: "campaigns", group: msg("Track"), name: msg("How my campaigns are doing"), line: msg("Cost, clicks, conversions in Google's own columns"), ask: msg("How are my campaigns doing?"), pic: msg("Google Ads numbers, read every 15 min"), steps: [{ name: msg("Read Google Ads") }] },
  { id: "metaresults", group: msg("Track"), name: msg("Meta results"), line: msg("Spend, leads, cost per lead by week; every change"), ask: msg("How are my Meta ads doing?"), steps: [{ name: msg("Read Meta") }] },
  { id: "buyer", group: msg("Track"), name: msg("Media buyer check"), line: msg("Check Meta ads against your target cost per lead now"), ask: msg("Check my Meta ads now"), steps: [{ name: msg("Check 6 ads") }, { name: msg("Suggest changes") }, { name: msg("You approve") }] },
  { id: "gads", group: msg("Set up"), name: msg("Connect Google Ads"), line: msg("Free keyword ideas and forecast; read-only until you create"), ask: msg("Connect Google Ads"), steps: [{ name: msg("Sign in with Google") }, { name: msg("Pick accounts") }] },
  { id: "metaconnect", group: msg("Set up"), name: msg("Connect Meta"), line: msg("Paste a key from your Meta Business account (admins)"), ask: msg("Connect Meta"), steps: [{ name: msg("Paste key") }, { name: msg("Ad account, Page, Pixel, cap") }] },
];
const flow = (id: string) => FLOWS.find((f) => f.id === id)!;


const KwFlow = (at: number, line: string, fail?: boolean) => <FlowCard name="Plan Google Ads keywords" steps={flow("keywords").steps} at={at} line={tx(line)} fail={fail} open={at >= 2 ? "planner" : undefined} openLabel={t("Open the planner")} />;
const PlanSetup = () => <Ask title={t("Plan Google Ads keywords")} rows={[["Your site", "fernway.io"], ["Competitors", "ironclad.com, linksquares.com, spotdraft.com"], ["Country", "United States"]]} line={t("Up to 8 competitors. Say “add docusign.com” to change it.")} primary={{ label: t("Use these"), then: [ad(undefined, <PlanSpend />)] }} secondary={{ label: t("Change competitors") }} />;
const PlanSpend = ({ done }: { done?: boolean } = {}) => <Spend title={t("Build my keyword list")} price="$0.90" line={t("$0.90 for 3 competitors: their bids from SpyFu ($0.30 each), volumes from DataForSEO. Ideas from Google Keyword Planner are free with your account. About 2 minutes.")} primary="Build my keyword list" running="Reading 3 competitors' bids (SpyFu) · 1 of 4 · about 2 min" done={done ? t("Built · 812 keywords") : undefined} />;
const ReviewKw = () => <Ask title={t("812 keywords to review")} line={t("214 good fits · 38 to check · 560 dropped as junk or poor fit")} primary={{ label: t("Add 214 good fits"), result: t("Added 214 to your plan · organize next") }} secondary={{ label: t("Open"), open: "planner", expand: true }} teammate />;
const GadsConnect = (title = "Connect Google Ads · free keyword ideas and forecast") => <ConnectTool tool="Google Ads" title={title} line={t("Read-only until you create campaigns. Campaigns go up paused.")} alt={t("Plan without it")} who="ads@fernway.io" />;

/** A real company's first jobs (live): read from its own ad accounts when the card shows (live.tsx AdsCard), never the
 *  demo's; each opens the company's own panel (live-resolve.tsx). */
function liveFirstJob(id: string): MMsg[] | null {
  if (!liveCompany()) return null;
  return FLOWS.some((f) => f.id === id) ? [ad(undefined, liveAdsCard(id))] : null;
}
export const adsSpec: MediaSpec = {
  key: A,
  fresh: msg("What should we do with your ads?"),
  attach: [{ id: "keywords", label: msg("Upload a keyword list"), hint: msg("CSV or Google Ads Editor export"), accept: ".csv,text/csv" }],
  onAttach: (k) => (k.includes("keywords") ? "Got the keyword list. I'll add it to the plan's To review tab with a fit check." : undefined),
  opening: (scene) => (scene?.id === "not-set-up" || scene?.id === "gads-not-connected" ? [{ from: "ads", say: `${greetingLine("Sarah")} I plan Google Ads keywords from what competitors bid on and set campaigns up paused.` }] : null),
  groups: [msg("Plan"), msg("Write"), msg("Launch"), msg("Track"), msg("Set up")],
  flows: FLOWS,
  pictures: ["keywords", "campaigns", "meta", "brand"],
  chips: ["keywords", "campaigns", "metaresults", "buyer"],
  scenes: [],
  row: {},

  start: (id) => {
    const live = liveFirstJob(id); if (live) return live;
    switch (id) {
      case "keywords": return [ad("I'll plan from what your competitors bid on. Check these first.", <PlanSetup />)];
      case "brand": return [ad("ironclad.com bid on “fernway” 4 times this month. Your brand campaign covers 3 keywords; I'd add 2.", <><Ask title={t("Add 2 brand keywords")} line={t("fernway reviews · fernway vs ironclad. Your AI writes the ads; they go up paused.")} primary={{ label: t("Add them"), result: t("Added · ads next") }} secondary={{ label: t("Open"), open: "brand" }} /><AutoOpen id="brand" /></>)];
      case "ads": return [ad("Your AI writes 15 headlines and 4 descriptions for each of the 9 ad groups, then makes a page for each.", <Ask title={t("Write ads for 9 ad groups")} line={t("On your AI (Claude). Pages are made as drafts in Pages, kept off search.")} primary={{ label: t("Write ads for 9 ad groups"), open: "planner:ads-writing", result: t("Writing ads · 4 of 9") }} />)];
      case "create": return [ad("I checked the plan with Google first. Budget is its own decision.", <CreateCard />)];
      case "meta": return [ad("4 approved creatives are ready. Each goes up paused.", <UploadMetaCard />)];
      case "campaigns": return [ad("Last 30 days: $1,240 spent, 382 clicks (3.1% CTR), 14 conversions at $88.57. Brand does most of the work; CLM software is the biggest spend.", <><Ask title="Fernway US · 4 campaigns" line={t("Read 4 min ago from Google Ads")} primary={{ label: t("Open campaigns"), open: "campaigns" }} /><AutoOpen id="campaigns" /></>)];
      case "metaresults": return [ad("Last 4 weeks on Meta: $945 spent, 20 leads at $47.25 (target $60). “Clause chaos” is the loser.", <Ask title={t("Meta results")} primary={{ label: t("Open Meta results"), open: "meta" }} />)];
      case "buyer": return [ad(undefined, <Card title={t("Checking 6 Meta ads against your rules…")}><Progress line={t("Target $60 per lead · 2 of 6")} value={2} max={6} /></Card>, "thinking")];
      case "gads": return [ad(undefined, GadsConnect("Connect Google Ads"))];
      case "metaconnect": return [ad(undefined, <ConnectTool tool="Meta" title={t("Connect Meta")} line={t("Paste a key from your Meta Business account (guide). Admins only.")} who="Fernway Business" />)];
      default: return [];
    }
  },
  route: (text) => {
    const textLower = text.toLowerCase();
    const go = (id: string) => adsSpec.start(id);
    // A view's own name opens that view (the header menu's Campaigns, Keyword plan, Results), not a flow.
    if (/^(show |open |see )?(my |the )?(campaigns|keyword plan|results)$/.test(textLower.trim())) return null;
    // Landing pages for the ad groups, before "create" and "plan" catch the same words.
    if (/landing|pages? (for|per) (each |every |my |the )?ad ?groups?|page per ad group/.test(textLower)) { window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "ad-pages" })); return [ad("Opening Pages for ad groups: agree the structure once, then every ad group gets its page.")]; }
    if (/brand/.test(textLower)) return go("brand");
    if (/keyword|plan/.test(textLower)) return go("keywords");
    if (/check my meta|media buyer/.test(textLower)) return go("buyer");
    if (/meta|facebook|instagram/.test(textLower)) return /live|upload|put/.test(textLower) ? go("meta") : go("metaresults");
    if (/create|launch/.test(textLower)) return go("create");
    if (/write|headline|ads and pages/.test(textLower)) return go("ads");
    // A real company's own campaigns (the demo's scripted changes below name made-up campaigns).
    if (liveCompany() && /pause|negative|undo|^(hi|hello|hey|thanks)/.test(textLower)) return go("campaigns");
    if (/pause/.test(textLower)) return [ad(undefined, <ChangeCard kind="pause" name="CLM software" />)];
    if (/negative/.test(textLower)) return [ad(undefined, <ChangeCard kind="negative" name="free contract template" />)];
    if (/undo/.test(textLower)) return [ad("Undone: “SOC 2 in a day” is back to $25/day.", undefined, "done")];
    if (/how|doing|campaign|spend|cost|clicks/.test(textLower)) return go("campaigns");
    if (/^(hi|hello|hey|thanks)/.test(textLower)) return [ad("Want to see your campaigns, or plan new keywords?")];
    return null;
  },
  resolve: (id): FrameArtifact | null => {
    const live = liveAdsArtifact(id); if (live) return live;
    const [k, v] = id.split(":");
    switch (k) {
      case "campaigns": return { id, label: t("Campaigns"), icon: RiGoogleLine, content: <CampaignsView key={id} variant={v} />, wide: true };
      case "campaign": return v?.startsWith("meta")
        ? { id, label: peekView("ads.campaigns")?.rows.find((c) => c.id === v)?.name ?? t("Ad set"), icon: RiMetaLine, content: <MetaSetThing key={id} id={v} />, wide: true }
        : { id, label: peekView("ads.campaigns")?.rows.find((c) => c.id === v)?.name ?? t("Campaign"), icon: RiGoogleLine, content: <GoogleCampaignThing key={id} id={v ?? "c2"} />, wide: true };
      case "planner": return { id, label: t("Keyword plan"), icon: RiKey2Line, content: <PlannerView key={id} variant={v} />, wide: true, bleed: true };
      case "variants": return { id, label: t("Ad variants"), icon: RiFileList3Line, content: <VariantsView key={id} variant={v} />, wide: true };
      case "meta": return { id, label: t("Meta results"), icon: RiMetaLine, content: <MetaView key={id} variant={v} />, wide: true };
      case "plans": return { id, label: t("Keyword plans"), icon: RiHistoryLine, content: <PastPlansView key={id} /> };
      case "brand": return { id, label: t("Brand name"), icon: RiShieldCheckLine, content: <BrandView key={id} variant={v} /> };
      default: return null;
    }
  },
  profile: <AdsProfile />,
};

const S = (id: string, flow: string, title: string, msgs: MMsg[] = [], o: Partial<MScene> = {}): MScene => ({ id, flow, title, msgs, greeting: "short", ...o });

adsSpec.scenes = [
  // frame
  S("new-chat", "Frame", "New chat: one question and 3 quiet suggestions", [], { greeting: "fresh" }),
  S("profile", "Frame", "Agent profile: accounts, Meta, media buyer rules, conversions map", [], { profile: true }),
  S("work", "Frame", "Work (Ads)", [], { open: ["work"], dark: true }),
  S("work-empty", "Frame", "Work empty", [ad(undefined, <Card title={t("Nothing waiting on you.")}><Line>{t("Campaigns are read every 15 minutes. Plan new keywords any time.")}</Line></Card>)], { open: ["work:empty"], row: { needs: 0 } }),
  S("flows", "Frame", "Flows panel at full width", [], { open: ["flows"], x: true }),
  S("offline", "Frame", "Offline: composer disabled", [], { offline: true, greeting: "full" }),
  S("not-set-up", "Frame", "Not set up: the not-connected greeting", [ad(undefined, GadsConnect())], { row: { needs: 0, last: "Set up" } }),

  // shared
  S("gads-not-connected", "Shared states", "Google Ads not connected (plan still allowed)", [you("How are my campaigns doing?"), ad(undefined, GadsConnect())], { row: { needs: 0 } }),
  S("gads-signed-out", "Shared states", "Google signed out", [ad(undefined, <ConnectTool tool="Google Ads" title={t("Reconnect Google Ads")} line={t("Google Ads signed us out (Dec 3). Campaign numbers stopped.")} who="ads@fernway.io" />, "stopped")], { open: ["campaigns:signedout"], row: { stopped: "Google Ads signed out" } }),
  S("pick-accounts", "Shared states", "No accounts picked", [ad(undefined, <PickOne title={t("Pick which accounts I read")} line={t("Manager accounts are fine. I only read until you create campaigns.")} options={[{ label: "Fernway US", sub: msg("123-456-7890 · 4 campaigns") }, { label: "Fernway EU", sub: msg("987-654-3210 · 1 campaign") }]} then={(l) => [ad(`Reading ${l}.`, undefined, "done")]} />, "needs")]),
  S("ai-not-connected", "Shared states", "AI not connected: writing ads waits", [you("Write the ads for my plan"), ad(undefined, <AiConnect title={t("Connect your AI to write ads for 9 ad groups")} later={t("Ads for 9 ad groups waiting for your AI")} />)]),
  S("wallet-empty", "Shared states", "Wallet empty: keyword list stopped", [you("Build my keyword list"), ad(undefined, <StopCard job="building your keyword list" reason={t("Not enough in your wallet (needs $0.90, has $0.80). Nothing was queued.")} fix={t("Add money")} alt={t("Try again")} altPrice="$0.90" open="settings" />, "stopped")]),
  S("meta-not-connected", "Shared states", "Meta not connected (admins)", [you("Put my approved ads live on Meta"), ad(undefined, <ConnectTool tool="Meta" title={t("Connect Meta · 4 approved creatives waiting")} line={t("Paste a key from your Meta Business account (guide).")} who="Fernway Business" />)]),
  S("meta-teammate", "Shared states", "Teammate: Ask an admin to connect Meta", [ad(undefined, <Ask title={t("Connect Meta · 4 approved creatives waiting")} line={t("Only admins connect Meta.")} primary={{ label: msg("Ask an admin to connect Meta"), result: "Asked Sarah" }} />)], { role: "editor" }),
  S("role", "Shared states", "Role: Ask Sarah to create these", [ad(undefined, <CreateCard teammate />)], { role: "editor" }),
  S("teammate-waiting", "Shared states", "Waiting on Sarah to create 3 campaigns", [ad(undefined, <Ask title="Create 3 paused campaigns in Fernway US" state="waiting" waitingOn="Waiting for Sarah to create 3 campaigns since 2:40 PM" primary={{ label: msg("Create") }} teammate="Sarah" />, "waiting")], { role: "editor" }),
  S("teammate-view", "Shared states", "Teammate (view only)", [ad(undefined, <Ask title="Create 3 paused campaigns in Fernway US" state="readonly" result="Sarah decides this" />)], { role: "viewer" }),
  S("refresh", "Shared states", "Refresh / back: plan step from the server, create never twice", [ad("Picking up where you were.", KwFlow(4, "Step 5 of 5 · Forecast · checked with Google"))], { open: ["planner:forecast"] }),
  S("huge", "Shared states", "Huge lists: 300 ideas, then Show 300 more", [], { open: ["planner:huge"], x: true }),

  // AD1/AD2 campaigns
  S("campaigns-chat", "AD2 See campaigns", "Ask: how are my campaigns doing", [you("How are my campaigns doing?"), ...adsSpec.start("campaigns").map((m) => ("node" in m ? { ...m, node: <Ask title="Fernway US · 4 campaigns" line={t("Read 4 min ago from Google Ads")} primary={{ label: t("Open campaigns"), open: "campaigns" }} /> } : m))], { open: ["campaigns"], dark: true }),
  S("campaigns-x", "AD2 See campaigns", "Campaigns at full width: all of Google's columns", [], { open: ["campaigns"], x: true, dark: true }),
  S("campaign-detail", "AD2 See campaigns", "One campaign: ad groups", [], { open: ["campaigns:detail"] }),
  S("campaign-keywords", "AD2 See campaigns", "One campaign: keywords with match type and Quality Score", [], { open: ["campaigns:keywords"], x: true }),
  S("campaign-terms", "AD2 See campaigns", "One campaign: search terms → keyword or negative", [], { open: ["campaigns:terms"] }),
  S("campaigns-empty", "AD2 See campaigns", "Empty: no campaigns yet", [], { open: ["campaigns:empty"] }),
  S("campaigns-loading", "AD2 See campaigns", "Loading: reading Fernway US", [], { open: ["campaigns:loading"] }),
  S("campaigns-failed", "AD2 See campaigns", "Failed: quota, older numbers shown", [ad("Google Ads didn't answer (quota). Numbers from 9:10 AM are shown.", <Ask title={t("Read again")} primary={{ label: msg("Read again") }} />, "stopped")], { open: ["campaigns:failed"] }),
  S("change-pause", "AD2 See campaigns", "Change a live ad: pause a campaign (undo)", [you("Pause CLM software"), ad(undefined, <ChangeCard kind="pause" name="CLM software" />, "needs")]),
  S("change-resume", "AD2 See campaigns", "Change a live ad: resume a campaign", [ad(undefined, <ChangeCard kind="resume" name="Clause library" />, "needs")]),
  S("change-negative", "AD2 See campaigns", "Change a live ad: add a negative", [ad(undefined, <ChangeCard kind="negative" name="free contract template" />, "needs")], { open: ["campaigns:terms"] }),
  S("change-keyword", "AD2 See campaigns", "Change a live ad: search term → keyword", [ad(undefined, <ChangeCard kind="keyword" name="best clm software for small legal team" />, "needs")], { open: ["campaigns:terms"] }),
  S("change-done", "AD2 See campaigns", "Done: changed, with Undo", [ad(undefined, <ChangeCard kind="pause" name="CLM software" state="done" />, "done")]),

  // AD3 keyword plan
  S("plan-empty", "AD3 Keyword plan", "Empty: no plan yet", [you("Plan Google Ads keywords"), ad("No plan yet. Tell me your competitors, or use the three from Company.", <Ask title={t("Use your competitors")} primary={{ label: msg("Use these 3 competitors"), price: "$0.90" }} />)], { open: ["planner:empty"] }),
  S("plan-setup", "AD3 Keyword plan", "Site, competitors (up to 8), country", [you("Plan Google Ads keywords"), ad("I'll plan from what your competitors bid on. Check these first.", <PlanSetup />, "needs")]),
  S("plan-spend", "AD3 Keyword plan", "Decision: Build my keyword list · $0.90 for 3 competitors", [ad(undefined, <PlanSpend />, "needs")], { dark: true }),
  S("plan-loading", "AD3 Keyword plan", "Loading: opening the planner", [], { open: ["planner:loading"] }),
  S("plan-running", "AD3 Keyword plan", "Running: SpyFu bids, DataForSEO volumes, Keyword Planner ideas", [ad(undefined, KwFlow(1, "Building your keyword list · reading 3 competitors' bids (SpyFu) · 1 of 4 · about 2 min…"), "thinking")], { open: ["planner:running"], row: { running: 1 } }),
  S("plan-review", "AD3 Keyword plan", "Waiting on you: 812 keywords · Add 214 good fits", [ad("Your keyword list is built: $0.88 (SpyFu $0.84, DataForSEO $0.04).", <ReviewKw />, "needs")], { open: ["planner"] }),
  S("planner-ideas", "AD3 Keyword plan", "Keyword planner: Ideas (full width, Google's columns)", [], { open: ["planner"], x: true, dark: true }),
  S("planner-plan", "AD3 Keyword plan", "Ideas: In your plan", [], { open: ["planner:plan"], x: true }),
  S("planner-discarded", "AD3 Keyword plan", "Ideas: Discarded", [], { open: ["planner:discarded"], x: true }),
  S("planner-check", "AD3 Keyword plan", "Ideas: Check these (fit 0.3–0.7)", [], { open: ["planner:check"], x: true }),
  S("planner-organize", "AD3 Keyword plan", "Organize: campaign accordions + loose keywords", [], { open: ["planner:organize"], x: true, dark: true }),
  S("planner-organize-panel", "AD3 Keyword plan", "Organize in the panel", [ad("Organized by your AI: 3 campaigns, 9 ad groups.", undefined, "done")], { open: ["planner:organize"] }),
  S("planner-negatives", "AD3 Keyword plan", "Negatives", [], { open: ["planner:negatives"], x: true }),
  S("planner-forecast", "AD3 Keyword plan", "Forecast: Google's numbers, suggested daily budgets", [], { open: ["planner:forecast"], x: true }),
  S("planner-forecast-nogads", "AD3 Keyword plan", "Forecast without Google Ads: Connect", [], { open: ["planner:forecast-nogads"], x: true }),
  S("plan-waiting-marcus", "AD3 Keyword plan", "Waiting on Marcus to review keywords", [ad(undefined, <Ask title={t("812 keywords to review")} state="waiting" waitingOn="Waiting for Marcus to review keywords since Fri 3:10 PM" primary={{ label: msg("Add 214 good fits") }} teammate />, "waiting")]),
  S("plan-done", "AD3 Keyword plan", "Done: 3 campaigns · 9 ad groups · 186 keywords · 42 negatives", [ad("Plan: 3 campaigns · 9 ad groups · 186 keywords · 42 negatives.", <Ask title={t("Next: ads and pages")} primary={{ label: msg("Write ads for 9 ad groups"), open: "planner:ads-writing" }} secondary={{ label: msg("Open the plan"), open: "planner:organize", expand: true }} />, "done")]),
  S("plan-source-failed", "AD3 Keyword plan", "Failed: SpyFu didn't answer for one competitor", [ad("SpyFu didn't answer for spotdraft.com ($0 charged for it). Others are done.", <StopCard job="spotdraft.com's bids" reason={t("SpyFu didn't answer. Nothing was charged for it.")} fix={t("Try spotdraft.com again")} fixPrice="$0.30" />, "stopped")], { open: ["planner:source-failed"] }),
  S("plan-organize-failed", "AD3 Keyword plan", "Failed: your AI didn't finish naming groups", [ad(undefined, <StopCard job="organizing 214 keywords" reason={t("Your AI didn't finish naming groups. Your moves are kept.")} fix={t("Organize again")} />, "stopped")], { open: ["planner:organize-failed"] }),
  S("plan-organize-warning", "AD3 Keyword plan", "Organize again: replaces your moves (warning)", [you("Organize again"), ad(undefined, <Ask title={t("Organize again?")} line={t("This replaces your moves and names.")} primary={{ label: msg("Organize again"), result: msg("Organizing · your AI") }} secondary={{ label: msg("Cancel") }} />)], { open: ["planner:organize-warning"] }),
  S("plan-ai-not-connected", "AD3 Keyword plan", "AI not connected at Organize", [you("Organize the keywords"), ad(undefined, <AiConnect title={t("Connect your AI to organize 214 keywords")} later={t("214 keywords waiting for your AI")} />)]),
  S("past-plans", "AD3 Keyword plan", "Past keyword plans", [you("Show my past keyword plans")], { open: ["plans"] }),

  // AD4 ads and pages
  S("ads-empty", "AD4 Ads and pages", "Empty: ads aren't written yet", [ad(undefined, <Ask title={t("Ads aren't written yet")} primary={{ label: msg("Write ads for 9 ad groups") }} />)], { open: ["variants:empty"] }),
  S("ads-writing", "AD4 Ads and pages", "Running: writing ads 4 of 9", [ad(undefined, <FlowCard name="Ads and pages" steps={flow("ads").steps} at={0} line={t("Writing ads · 4 of 9…")} />, "thinking")], { open: ["planner:ads-writing"], row: { running: 1 } }),
  S("ad-variants", "AD4 Ads and pages", "Ad variants: Google's preview, 15 headlines, 4 descriptions", [ad("Ads written for 9 ad groups.", <Ask title="Ironclad alternative" primary={{ label: msg("Open ad variants"), open: "variants" }}><RsaPreview /></Ask>, "done")], { open: ["variants"], dark: true }),
  S("ad-edit", "AD4 Ads and pages", "Editing a headline: live 30-character check", [], { open: ["variants:edit"] }),
  S("ads-pages-drafts", "AD4 Ads and pages", "Waiting on you: 9 pages, 2 drafts to publish", [ad("9 pages are made. 2 are drafts: publish them before creating campaigns.", <Ask title={t("Publish 2 draft pages")} line="LinkSquares pricing · Clause library · kept off search" primary={{ label: msg("Publish 2 pages"), result: msg("Published · 9 pages live") }} secondary={{ label: msg("Open"), open: "planner:ads" }} />, "needs")], { open: ["planner:ads"] }),
  S("ads-pages-running", "AD4 Ads and pages", "Running: making pages 2 of 9", [ad(undefined, <FlowCard name="Ads and pages" steps={flow("ads").steps} at={1} line={t("Making pages · 2 of 9…")} />, "thinking")], { row: { running: 1 } }),
  S("ads-done", "AD4 Ads and pages", "Done: 9 ad groups have ads and live pages", [ad("9 ad groups have ads and live pages.", <Ask title={t("Next: create the campaigns")} primary={{ label: msg("Check with Google"), open: "planner:create" }} />, "done")]),
  S("ads-failed", "AD4 Ads and pages", "Failed: ads for one group didn't write", [ad(undefined, <StopCard job="ads for “Clause library”" reason={t("Your AI didn't answer. The other 8 are written.")} fix={t("Write again")} />, "stopped")], { open: ["variants:failed"] }),
  S("ads-page-check", "AD4 Ads and pages", "Failed: page check (not live yet)", [ad("Page check: /lp/clause-library isn't live yet.", <Ask title={t("Publish /lp/clause-library")} primary={{ label: msg("Publish the page"), result: msg("Published") }} />, "stopped")]),

  // AD5 create
  S("create-ready", "AD5 Create paused campaigns", "Waiting on you: Create 3 paused campaigns · $120/day total", [ad("Checked with Google: no problems. Budget is its own decision.", <CreateCard />, "needs")], { dark: true }),
  S("create-checking", "AD5 Create paused campaigns", "Loading: checking with Google (dry run)", [ad(undefined, <CreateCard st="checking" />, "thinking")]),
  S("create-problems", "AD5 Create paused campaigns", "Dry run found problems: Fix", [ad(undefined, <CreateCard st="problems" />, "needs")]),
  S("create-no-ads", "AD5 Create paused campaigns", "Blocked: write ads for every ad group first", [ad(undefined, <CreateCard st="no-ads" />)]),
  S("create-pages", "AD5 Create paused campaigns", "Blocked: 2 landing pages aren't live", [ad(undefined, <CreateCard st="pages" />, "needs")], { open: ["planner:create-pages"], x: true }),
  S("create-running", "AD5 Create paused campaigns", "Running: creating 3 campaigns", [ad(undefined, <CreateCard st="running" />, "thinking")]),
  S("create-done", "AD5 Create paused campaigns", "Created paused → Start at $120/day (its own decision)", [ad("Created, paused, in Fernway US.", <StartCard />, "needs")]),
  S("started", "AD5 Create paused campaigns", "Started at $120/day", [ad(undefined, <StartCard state="done" />, "done")], { open: ["campaigns"] }),
  S("create-failed", "AD5 Create paused campaigns", "Failed: Google refused the whole request", [ad("Google refused the whole request. Nothing was created.", <CreateCard st="failed" />, "stopped")]),

  // AD6 Meta
  S("meta-empty", "AD6 Put ads live on Meta", "Empty: no Meta ads yet", [], { open: ["meta:empty"] }),
  S("meta-connect", "AD6 Put ads live on Meta", "Checking your Meta key", [ad(undefined, <Card title={t("Checking your Meta key…")}><Progress line={t("Key …8c1d · reading ad accounts")} value={1} max={2} /></Card>, "thinking")]),
  S("meta-pick", "AD6 Put ads live on Meta", "Pick ad account · Page · Pixel · daily cap", [ad(undefined, <Ask title={t("Use this Meta account")} rows={[["Ad account", "Fernway Ads (act_2219)"], ["Page", "Fernway"], ["Pixel", "Fernway site pixel"], ["Daily cap", "$100/day"]]} primary={{ label: msg("Use this account"), result: msg("Meta ready · 4 creatives can go up paused") }} secondary={{ label: msg("Change") }} />, "needs")]),
  S("meta-upload", "AD6 Put ads live on Meta", "Decision: Upload paused (ad set, button, text, page)", [ad("4 approved creatives are ready. Each goes up paused.", <UploadMetaCard />, "needs")], { dark: true }),
  S("meta-uploading", "AD6 Put ads live on Meta", "Running: uploading to Meta (queued)", [ad(undefined, <Card title={t("Uploading to Meta")}><Progress line={t("Queued · runs every minute")} value={1} max={3} /></Card>, "thinking")], { row: { running: 1 } }),
  S("meta-start", "AD6 Put ads live on Meta", "Waiting on you: Start at $30/day", [ad("Uploaded paused.", <MetaStartCard />, "needs")]),
  S("meta-live", "AD6 Put ads live on Meta", "Done: live at $30/day · Undo", [ad(undefined, <MetaStartCard state="done" />, "done")], { open: ["meta:changes"] }),
  S("meta-failed", "AD6 Put ads live on Meta", "Failed: Meta refused (Page not linked)", [ad(undefined, <StopCard job="starting “Clause chaos v2”" reason={t("Meta refused: the Page isn't linked to the ad account. Fix it in Meta Business, then try again.")} fix={t("Try again")} />, "stopped")], { open: ["meta:changes"] }),
  S("meta-over-cap", "AD6 Put ads live on Meta", "Over cap: raise the cap in the profile", [ad(undefined, <Ask title={t("That would go over your Meta daily cap ($100)")} line={t("$70 in use + $45 = $115/day.")} primary={{ label: msg("Raise the cap") }} secondary={{ label: msg("Start at $30/day instead"), result: msg("Started at $30/day") }} />, "needs")]),
  S("meta-results", "AD6 Put ads live on Meta", "Meta results by week", [], { open: ["meta"], x: true }),
  S("meta-changes", "AD6 Put ads live on Meta", "Change log: queued, done, failed + reason, Undo", [], { open: ["meta:changes"] }),
  S("meta-conversions", "AD6 Put ads live on Meta", "Conversions to Meta: CRM stage → Meta event (profile)", [], { profile: true }),

  // AD7 media buyer
  S("buyer-off", "AD7 Media buyer (Meta)", "Empty: media buyer is off", [ad("Media buyer is off.", <Ask title={t("Turn on the media buyer")} line={t("With a target cost per lead. Every pause is a card until you let it pause on its own.")} rows={[["Target", "$60 per lead"], ["Pause losers without asking", "Off"]]} primary={{ label: msg("Turn on"), result: msg("On · checks every hour") }} />)], { profile: false }),
  S("buyer-running", "AD7 Media buyer (Meta)", "Running: checking 6 ads", [you("Check my Meta ads now"), ad(undefined, <Card title={t("Checking 6 Meta ads against your rules…")}><Progress line={t("Target $60 per lead · 2 of 6")} value={2} max={6} /></Card>, "thinking")]),
  S("buyer-raise", "AD7 Media buyer (Meta)", "Waiting on you: raise a budget (always asks)", [ad("“SOC 2 in a day” is your best ad.", <ChangeCard kind="meta-raise" name="SOC 2 in a day" />, "needs")], { dark: true }),
  S("buyer-pause", "AD7 Media buyer (Meta)", "Suggestion: pause a loser", [ad(undefined, <ChangeCard kind="meta-pause" name="Clause chaos" />, "needs")], { open: ["meta:ads"] }),
  S("buyer-auto-paused", "AD7 Media buyer (Meta)", "Done: auto-paused (when allowed) · Undo", [ad(undefined, <Card title={t("Paused “Clause chaos” ($142 per lead)")}><Done onUndo={() => {}}>{t("Paused by your rule · 10:00 AM")}</Done></Card>, "done")]),
  S("buyer-failed", "AD7 Media buyer (Meta)", "Failed: Meta token expired", [ad(undefined, <StopCard job="changing “Clause chaos”" reason={t("Meta didn't take the change (token expired).")} fix={t("Reconnect Meta")} />, "stopped")]),

  // brand
  S("brand", "Protect my brand name", "Brand campaign from Competitors", [you("Protect my brand name"), ad("ironclad.com bid on “fernway” 4 times this month.", <Ask title={t("Add 2 brand keywords")} primary={{ label: msg("Add them"), result: msg("Added · ads next") }} secondary={{ label: msg("Open"), open: "brand" }} />, "needs")], { open: ["brand"] }),
];

// Shared patterns: Library items, tools and typed asks.
registerAds(FLOWS);
