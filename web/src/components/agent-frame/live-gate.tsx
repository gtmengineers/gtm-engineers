"use client";
import { t, tx, msg } from "@/lib/i18n";
// A real company never sees the demo's Fernway. On the live adapter, a panel that isn't built on the
// company's own data yet shows an empty state with the step that fills it, instead of its demo content. Panels that
// read only the company's data (the walk of every panel as a new company: no demo text) pass through. The demo is
// untouched: this only acts when the session is live.
import { their } from "@/lib/possessive";
import { Primary } from "./ui";
import { flowById } from "./registry";
import { runFlowAnywhere } from "./flows-library";
import { liveCompany, savedSetup } from "./frame-api";
import { LiveRun, RUNS } from "./live-jobs";
import { LiveCompany, LiveConnections, LiveKeys, LiveSetup, SETUP_PANELS, SPECS } from "./live-setup";
import { EmptyState, libraryItem, type FrameArtifact } from "@/components/agent-ui/kit";
import { livePrArtifact } from "@/app/agent/pr/_ui/live-resolve";
import { liveNewsletterArtifact } from "@/app/agent/newsletter/_ui/live-resolve";

// Panel kinds (the id before the first ":") that show only the company's own data or an honest empty state.
const READY: Record<string, string[]> = {
  // "thing": a competitor's page, from any agent, on the company's own competitor data (agent-search/live-competitors.tsx).
  // "chats": Past chats, the person's own chats on the server, searched by title and every word said.
  all: ["posts", "library", "schedules", "schedule", "work", "activity", "board", "add-agent", "setup-form", "run", "thing", "landing", "proof", "ebook", "ad-pages", "chats", "draft", "drafts",
    // A team chat's own panels, on the company's own chats: a real company got "No thread for … yet" on every thread.
    "thread", "members", "notifications"],
  // : each kind below was opened as a new company and showed no demo text. Taken off after that
  // walk, because they showed the demo's content or crashed on a real company: chief/newsletter/linkedin "results"
  // (made-up $1.24M "From HubSpot"), search changes/outreach (fernway.io, "contract renewal", Ironclad, a pitch signed by
  // the demo owner), abm ads/ads-by-account/first-run/icp-bench/repick/plays (the owner's real ad account number with
  // made-up spend), outbound drafts (a fixed "Carriers Q1"), linkedin talk/tool, newsletter plan/subscribers ("The Clause"), creatives editor/presenter/video/
  // variants/recreate and ads meta (crashed). Each comes back when it's built on the company's own data.
  // "review": the weekly review on the company's own work (live-weekly.tsx, Mondays).
  chief: ["results", "review"],
  // the writing loop (page, new, refresh, repurpose) reads the company's own Search store; the tables
  // (tracked, prompts, prompt, comp-rankings, rankings-detail) are built from its own records (pipeline/views/search.ts).
  // : the tool panels (aisite, content audit, optimize, tool:keywords|serp|pagecheck) run on the
  // company's own data (components/agent-search/live-tools.tsx). "audit" opens as "content-audit" (agent-search/
  // artifacts.tsx patternId), so both kinds are listed: with only "audit" a real company got this gate's empty state.
  // Improve an existing page (grow*: live-improve.tsx) and link outreach (live-mentions.tsx).
  search: ["grow", "grow-review", "grow-edit", "grow-watch", "grow-ai", "grow-fixes", "outreach", "topical-map", "ai-connect", "ai", "audit", "content-audit", "aisite", "optimize", "tool", "answers", "competitors", "doc", "ideas", "import", "plan", "publish", "rankings", "report", "repurposed", "setup", "upload",
    "page", "new", "refresh", "repurpose", "tracked", "prompts", "prompt", "comp-rankings", "rankings-detail",
    // step 3: report:<domain> and changes now open the company's own competitor page and list (live-competitors.tsx).
    "changes"],
  // step 6: the company's own ABM (components/agent-abm/live-resolve.tsx, the old store and routes): accounts and
  // an account's page, buying groups and people, signals, website visits, stage changes, plays, hand-offs, drafts for
  // review, gifts and mail, Monday review, results, plan, ads (drafts), landing pages; set-up, plan/stage rules, the page
  // canvas, a play's steps and the ad maker show the old screen whole.
  // "sample" opens the company's own set-up (never the demo's sample plan). Work, notifications and history read the
  // company's own ABM (live-abm.tsx LiveWork) or say there's nothing yet.
  abm: ["accounts", "bg", "changes", "people", "play", "sample", "signals", "results", "notify", "history",
    "account", "brief", "compare", "bg-large", "group", "person", "visits", "plays", "playpage", "play-edit", "first-run", "handoff", "emails", "monday", "plan", "goal",
    "icp", "icp-bench", "scoring", "candidates", "repick", "mapping", "setup", "ads", "ads-by-account", "admaker", "ad", "lp", "lp-list", "lp-pick", "lp-editor", "abm-settings", "abm-connections"],
  // step 4: lists and tables (cells running), find (count free, price before saving), import, accounts and
  // people, plays (campaigns), saved AI columns, drafts with sending, replies, sending, meetings and results read the
  // company's own Outbound (agent-outbound/live-resolve.tsx, the old routes). "plays" and "results" showed the demo's
  // fixed lines ("4 plays · 2 live", "Nov 8 – Dec 7") before; they're the company's own now.
  // Then: "column" (Add column on a list, edit a column: the company's own catalog, prices and saved AI columns) and
  // "campaign" (a play's campaign plan from the old Review route; nothing saved = blank, never the demo's "Carriers Q1").
  outbound: ["profile", "ops", "lists", "list", "table", "column", "import", "find", "records", "record", "plays", "play", "camp", "campaign", "saved", "drafts", "replies", "sending", "meetings", "results",
    // Then: list plans (plan), set-up on the engine Outbound reads (icps, never, offers; before, the frame's set-up form
    // saved where Outbound never read), the sending plan and ramp (ramp), a list's segments (segments).
    "plan", "icps", "never", "offers", "ramp", "segments"],
  // LinkedIn's week, posts, voice and people read the company's own saved LinkedIn (app/agent/linkedin/_ui/live.tsx).
  linkedin: ["week", "post", "voice", "people", "pictures", "picture", "picture-new", "picture-look", "trending", "points", "comments", "results", "talk", "tool"],
  // step 7: the company's own issues (app/agent/newsletter/_ui/live-resolve.tsx, the saved agents' store the
  // old screens write); the issue editor, report, subscribers, set-up, settings and a new newsletter show the old screen
  // whole. Sending goes through the company's own Mailchimp or Kit after a second, explicit yes.
  newsletter: ["issues", "issue", "plan", "report", "results", "subscribers", "setup", "settings", "another"],
  // step 5: Make (ads from your words, the ways to start, drafts), a made creative's page, Approved, pictures
  // and carousels, styles, presenter, who pays read the company's own Creatives (app/agent/creatives/_ui/live-resolve.tsx);
  // the video editor, webinar clips, recreate, ads from the website, creative sets and swipe files show the old screen whole.
  creatives: ["adlib", "approved", "swipe", "make", "variants", "infographic", "pictures", "picture", "picture-new", "picture-look", "styles", "presenter", "editor", "video", "webinar", "recreate", "pays", "post"],
  // step 7: story ideas, journalists, pitches and coverage on the company's own PR (app/agent/pr/_ui/
  // live-resolve.tsx, /api/pr/*); a pitch, a journalist, podcasts, reviews and lists, guest posts and settings show the old
  // screen whole. "requests" (press desk off) keeps this gate's empty state. "mentions": earn mentions on the company's own
  // AI answers check, drafts by its own AI, sent from its own email (components/agent-search/live-mentions.tsx).
  pr: ["mentions", "ideas", "journalists", "journalist", "pitch", "pitches", "coverage", "podcasts", "reviews", "guest", "guestdoc", "setup"],
  // step 7: Google Ads campaigns read live (app/agent/ads/_ui/live-resolve.tsx); the keyword plan ("plans"
  // showed the demo's past plans and a New plan button that did nothing), a campaign, account picking and Meta show the old
  // screen whole. "brand": Protect my brand name on the company's own data (app/agent/ads/_ui/live-brand.tsx).
  ads: ["brand", "campaigns", "campaign", "planner", "plans", "variants", "accounts", "meta", "metaconnect"],
};
// The step that fills an agent's panels: its set-up flow (or first job).
const FILL: Record<string, { label: string; flow?: string; href?: string }> = {
  chief: { label: msg("Set up your workspace"), href: "/agent?settings=setup" },
  search: { label: msg("Set up Search"), href: "/agent?settings=setup" },
  outbound: { label: msg("Set up Outbound"), flow: "outbound.setup" },
  abm: { label: msg("Set up ABM"), href: "/agent/abm?open=setup" },
  linkedin: { label: msg("Set up LinkedIn"), flow: "linkedin.setup" },
  newsletter: { label: msg("Set up the newsletter"), flow: "newsletter.setup" },
  creatives: { label: msg("Make a carousel"), flow: "creatives.carousel" },
  pr: { label: msg("Set up PR"), flow: "pr.setup" },
  ads: { label: msg("Connect Google Ads"), flow: "ads.gads" },
};

// Panels whose content is a next step's results (a server job): the run panel shows them.
// (PR's ideas/journalists/podcasts and Newsletter's issue were here: the new app's own jobs, which read demo-style records.
// A real company's own panels answer those kinds now, and run:pr.* / run:newsletter.plan open them too: RUN_TO.)
const RUN_PANELS: Record<string, Record<string, string>> = {};
/** The new app's PR and Newsletter jobs, by run id, for a real company: its own panel instead (the jobs refuse it). */
const RUN_TO: Record<string, () => FrameArtifact | null> = {
  "pr.ideas": () => livePrArtifact("ideas"), "pr.journalists": () => livePrArtifact("journalists"), "pr.podcasts": () => livePrArtifact("podcasts"),
  "newsletter.plan": () => liveNewsletterArtifact("issues"),
};

const KIND: Record<string, string> = { account: msg("Accounts"), record: msg("Records"), list: msg("Lists"), table: msg("Tables"), person: msg("People"), post: msg("Posts"), issue: msg("Issues"), campaign: msg("Campaigns"), play: msg("Plays"), lp: msg("Landing pages"), "lp-editor": msg("Landing pages"), infographic: msg("Pictures"), make: msg("Pictures") };

// Lower-case a label for a sentence, keeping acronyms (ICPs, AI).
const low = (t: string) => (/^[A-Z][a-z]/.test(t) ? t[0]!.toLowerCase() + t.slice(1) : t);

export function gateArtifact(agent: string, art: FrameArtifact): FrameArtifact {
  const co = liveCompany(); if (!co) return art;
  const kind = art.id.split(":")[0]!;
  const runTo = kind === "run" ? RUN_TO[art.id.slice(4)]?.() : null;
  if (runTo) return { ...runTo, id: art.id };
  // "huge" is the review aid's demo-sized state, never a company's.
  // A Library item registered by an agent's demo (a fixed name and count) isn't the company's: only the index passes.
  // One with its own live screen (Approved creatives' grid) is the company's.
  const reg = kind === "library" ? libraryItem(art.id.split(":").slice(1).join(":")) : undefined;
  const demoItem = !!reg && !reg.view;
  // A demo item's link on a real company: say it isn't there and go back to the Library (it used to say "No library yet").
  if (demoItem) return { ...art, label: t("Library"), content: <div className="px-1 pt-2"><EmptyState icon={art.icon} title={t("“{value1}” isn't in {value2} library", { value1: reg!.name, value2: their(co.name) })} hint={t("Your Library has the lists and pages your agents made.")} action={<Primary label={t("Open the Library")} variant="secondary" onClick={() => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "library" }))} />} /></div>, wide: false, bleed: false };
  if ((READY.all!.includes(kind) || READY[agent]?.includes(kind)) && !art.id.endsWith(":huge") && !demoItem) return art;
  // An item's own name (a demo account, list or person) never shows: the panel is named by its kind.
  const label = KIND[kind] ?? (art.id.includes(":") ? kind.replace(/-/g, " ").replace(/^./, (c) => c.toUpperCase()) : art.label);
  // Set-ups save for real: the company's own form.
  const part = SETUP_PANELS[agent]?.[kind];
  if (part) return { ...art, label: SPECS[part]!.title, content: <LiveSetup id={part} />, wide: false, bleed: false };
  const run = RUN_PANELS[agent]?.[kind];
  if (run) return { ...art, label: RUNS[run]!, content: <LiveRun id={run} />, wide: false, bleed: false };
  if (kind === "company") { const [, section, variant] = art.id.split(":"); return { ...art, label: section === "competitors" ? t("Competitors") : art.label, content: <LiveCompany section={section} variant={variant} />, wide: section === "competitors", bleed: false }; }
  if (kind === "connections") return { ...art, content: <LiveConnections />, wide: false, bleed: false };
  if (kind === "keys") return { ...art, content: <LiveKeys />, wide: false, bleed: false };
  // The workspace's missing step is named (its website), not a generic "Set up your workspace".
  const fill = agent === "chief" || !FILL[agent] ? (co.site ? FILL.chief! : { label: t("Add your website"), href: "/agent?settings=setup" }) : FILL[agent]!;
  // Set-up wording only while set-up really isn't done (the workspace has its site; an agent has a saved part).
  const isSetUp = fill.href === "/agent?settings=setup" ? !!co.site : Object.values(SETUP_PANELS[agent] ?? {}).some((p) => !!savedSetup(agent, p));
  const stale = /^Set up\b/.test(fill.label) && isSetUp;
  const action = stale ? undefined : <Primary label={fill.label} variant="secondary" href={fill.href} onClick={fill.flow ? () => { const f = flowById(fill.flow!); if (f) runFlowAnywhere(f, agent); } : undefined} />;
  // Say why it's empty and the one step that fills it.
  const step = fill.label.charAt(0).toLowerCase() + fill.label.slice(1);
  const hint = stale ? t("It fills in once an agent does this work. Ask for it in the chat.") : t("It fills in after you {step}.", { step: tx(step) });
  return { ...art, content: <div className="px-1 pt-2"><EmptyState icon={art.icon} title={t("No {value1} for {value2} yet", { value1: low(tx(label)), value2: co.name })} hint={hint} action={action} /></div>, label, wide: false, bleed: false };
}
