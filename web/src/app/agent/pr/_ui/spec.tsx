"use client";
import { msg, t, tx } from "@/lib/i18n";

// PR & Media in the chat-first frame (phase-a/pr/flows.md P1–P9, T and the shared states): flows, Work, greeting,
// typed-word routing, artifacts, and every state as a scene with its own address (/agent/pr?state=<id>).
import { RiArticleLine, RiAwardLine, RiFileList3Line, RiMailSendLine, RiMegaphoneLine, RiMicLine, RiNewspaperLine, RiQuillPenLine, RiTeamLine, RiUserLine } from "@remixicon/react";
import type { ReactNode } from "react";
import { useView, type FrameArtifact } from "@/components/agent-ui/kit";
import { AutoOpen } from "../../linkedin/_shared/auto-open";
import { AiConnect, Ask, Card, ConnectTool, FlowCard, Line, LockedCard, PickOne, Progress, StopCard } from "../../linkedin/_shared/cards";
import type { MediaSpec, MFlow, MMsg, MScene } from "../../linkedin/_shared/types";
import { CoverageView, IdeasView, JournalistsView, PodcastsView, ReviewsView } from "./find";
import { JournalistThing } from "./journalist";
import { GuestDocView, GuestView, PitchesView, PitchView } from "./pitch";
import { PrProfile } from "./profile";
import { MentionsView } from "./mentions";
import { registerPr } from "./patterns";
import { viewAsk } from "./views";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { livePrArtifact, livePrCard } from "./live-resolve";
import { asksLive } from "@/components/agent-frame/ask-reply";

const P = "pr" as const;
const pr = (say?: string | string[], node?: ReactNode, face?: "idle" | "thinking" | "needs" | "waiting" | "done" | "stopped" | "off"): MMsg => ({ from: P, say, node, face });
const you = (t: string): MMsg => ({ you: t });

export const FLOWS: MFlow[] = [ // data-ok: the agent's flow catalog is product config (names, steps, list prices), not company data
  { id: "ideas", group: msg("Find"), name: msg("Today's story ideas"), line: msg("Today's news that fits your topics, with an angle each"), price: msg("$0.01 a day"), ask: msg("What's worth pitching today?"), pic: msg("News worth pitching, with angles"), steps: [{ name: msg("Read today's news"), price: "$0.01" }, { name: msg("Your AI writes angles") }, { name: msg("Pick one") }, { name: msg("Draft a pitch") }] },
  { id: "journalists", group: msg("Find"), name: msg("Find journalists"), line: msg("Who wrote on your topic in the last 90 days"), price: "$0.03", ask: msg("Find journalists who cover CLM"), pic: msg("Who covers your space, with emails"), steps: [{ name: msg("Search articles"), price: "$0.03" }, { name: msg("Pick journalists") }, { name: msg("Add to a list") }, { name: msg("Find emails"), price: msg("$0.01 each") }] },
  { id: "podcasts", group: msg("Find"), name: msg("Get on podcasts"), line: msg("Shows your buyers listen to, the host's email, a pitch"), price: "$0.012", ask: msg("Find podcasts I could go on"), pic: msg("Shows your buyers listen to"), steps: [{ name: msg("Find shows"), price: "$0.012" }, { name: msg("Save hosts") }, { name: msg("Your AI writes the pitch") }, { name: msg("You send it") }] },
  { id: "lists", group: msg("Find"), name: msg("Get on best-of lists"), line: msg("Lists that leave you out, and who writes them"), price: "$0.025", ask: msg("Which best-of lists are we missing from?"), pic: msg("Best-of lists that miss you"), steps: [{ name: msg("Find lists"), price: "$0.025" }, { name: msg("Pitch the author") }] },
  { id: "guest", group: msg("Find"), name: msg("Guest-post sites"), line: msg("Sites that take guest posts, editor named, 3 topics each"), price: "$0.05", ask: msg("Find guest-post sites"), steps: [{ name: msg("Find sites"), price: "$0.05" }, { name: msg("Pick a topic") }, { name: msg("Pitch the editor") }, { name: msg("Editor says yes") }, { name: msg("Your AI writes") }, { name: msg("Live link checked") }] },
  { id: "pitch", group: msg("Write"), name: msg("Draft a pitch"), line: msg("One opening per journalist, approved one by one"), ask: msg("Draft a pitch for the EU AI Act story"), steps: [{ name: msg("Pick a story") }, { name: msg("Pick a list") }, { name: msg("Your AI writes openings") }, { name: msg("You approve each") }, { name: msg("Send from your mailbox") }] },
  { id: "write-guest", group: msg("Write"), name: msg("Write a guest post"), line: msg("In the article editor with Content Score"), price: "$0.06", ask: "Write the guest post for contractnerds.com", steps: [{ name: msg("Editor said yes") }, { name: msg("Your AI writes") }, { name: msg("Score it"), price: "$0.06" }, { name: msg("Send to the editor") }] },
  { id: "reviews", group: msg("Write"), name: msg("Ask for reviews"), line: msg("G2 and Capterra counts, and an email to happy customers"), price: "$0.006", ask: msg("How many reviews do we have?"), steps: [{ name: msg("Read G2 and Capterra"), price: "$0.006" }, { name: msg("Your AI writes the ask") }, { name: msg("You send it") }] },
  { id: "coverage", group: msg("Track"), name: msg("Check coverage"), line: msg("Mentions, the pitch that won each, AI answers"), price: "$0.02", ask: msg("Did we get any coverage?"), steps: [{ name: msg("Check mentions"), price: "$0.02" }] },
  { id: "setup", group: msg("Set up"), name: msg("Set up PR"), line: msg("Topics, spokespeople, sending rules"), ask: msg("Set up PR"), steps: [{ name: msg("Topics") }, { name: msg("Spokespeople") }, { name: msg("Sending rules") }, { name: msg("Mailbox (at first send)") }] },
  { id: "requests", group: msg("Set up"), name: msg("Answer press requests"), line: msg("Journalists asking for sources, fit-scored daily"), ask: msg("Answer press requests"), locked: true, steps: [{ name: msg("Read digests"), price: "$0.004" }, { name: msg("Answer") }] },
];
const flow = (id: string) => FLOWS.find((f) => f.id === id)!;


// ------------------------------------------------------------------ cards
const SendCard = (o: { state?: "open" | "done" | "readonly" | "waiting"; editor?: boolean } = {}) => (
  <Ask title={t("Pitch 6 journalists · “EU AI Act hits procurement”")} line="4 approved, 2 to check · from sarah@fernway.io · as Sarah Kim, Head of Marketing" state={o.state} result={o.state === "readonly" ? "Sarah decides this" : "Sent 4 from sarah@fernway.io · 2 wait for you"} waitingOn="Waiting for Marcus (spokesperson for product news) since 10:12 AM · reminded tomorrow 9:00"
    primary={{ label: o.editor ? t("Send 4 approved") : t("Send 4 approved"), disabled: o.editor ? t("Only people with approve access send pitches") : undefined }} secondary={{ label: t("Open"), open: "pitch" }} third={{ label: t("Not now") }} teammate={o.editor ? "Sarah" : "Marcus"} />
);
const IronCard = () => (
  <Ask title="OK to name Ironclad in this pitch?" line={<>{"In Ethan Brooks's opening:"} <span className="text-text-primary">{"“Legal ops startups are raising fast, and unlike Ironclad, Fernway grew without outside money.”"}</span></>} primary={{ label: t("Yes, name them"), result: "OK to name Ironclad in this pitch" }} secondary={{ label: t("Rewrite without"), result: "Your AI rewrote it without Ironclad" }} />
);
const MailCard = () => <ConnectTool tool="Gmail" title={t("Connect Gmail · 6 pitches waiting")} line={t("Pitches go from your own mailbox, up to 20 a day. We read replies to pitches only.")} alt={t("Connect Outlook")} />;
const AiCard = () => <AiConnect title={t("Connect your AI to write 6 openings")} line={t("Your Claude or ChatGPT writes each opening from the journalist's latest article.")} later={t("6 openings waiting for your AI")} />;
const PitchFlow = (at: number, line: string, fail?: boolean) => <FlowCard name="Draft a pitch · EU AI Act hits procurement" steps={flow("pitch").steps} at={at} line={tx(line)} fail={fail} open="pitch" openLabel={t("Open the pitch")} />;
function IdeasCard() {
  const d = useView("pr.ideas").data;
  if (!d) return null;
  return <Ask title={t("{value1} story ideas today", { value1: d.summary.total })} meta="freshest 2 h old" line={d.rows.slice(0, 2).map((i) => i.headline).join(" · ") + ` +${d.summary.total - 2}`} primary={{ label: t("Open story ideas"), open: "ideas" }} />;
}
const FollowUps = () => <Ask title="Send 4 follow-ups · Brightwell Legal" line={t("No reply after 4 working days. One follow-up each, then no more.")} rows={[["To", "Daniel Reyes, Hannah Liu, Ben Carter, Maya Okafor"], ["From", "sarah@fernway.io"]]} primary={{ label: t("Send 4 follow-ups"), result: t("Sent 4 follow-ups") }} secondary={{ label: t("Open"), open: "pitch:sent" }} third={{ label: t("Not now") }} />;

/** A real company's first jobs (live): never the demo's Fernway. */
function liveFirstJob(id: string): MMsg[] | null {
  if (!liveCompany()) return null;
  // Read from the company's own PR when the card shows (live.tsx PrCard); each opens its own panel (live-resolve.tsx).
  return ["setup", "ideas", "lists", "guest", "pitch", "write-guest", "requests", "journalists", "podcasts", "coverage", "reviews"].includes(id) ? [pr(undefined, livePrCard(id))] : null;
}
export const prSpec: MediaSpec = {
  key: P,
  fresh: msg("What should we pitch?"),
  attach: [{ id: "release", label: msg("Upload a press release"), hint: msg("Word or PDF · I'll find the angle"), accept: ".doc,.docx,.pdf,application/pdf" }],
  onAttach: (k) => (k.includes("release") ? "Got the press release. I'll find an angle and the journalists who covered it lately." : undefined),
  groups: [msg("Find"), msg("Write"), msg("Track"), msg("Set up")],
  flows: FLOWS,
  pictures: ["ideas", "journalists", "podcasts", "lists"],
  chips: ["ideas", "journalists", "pitch", "coverage"],
  scenes: [],
  row: {},

  start: (id) => {
    const live = liveFirstJob(id); if (live) return live;
    switch (id) {
      case "ideas": return [pr("4 story ideas today. The freshest is 2 hours old.", <><IdeasCard /><AutoOpen id="ideas" /></>)];
      case "journalists": return [pr(undefined, <Ask title={t("Find journalists")} meta="$0.03" line={t("“CLM” · articles from the last 90 days · journalist database")} primary={{ label: t("Find journalists"), price: "$0.03", open: "journalists", result: t("Found 24 journalists") }} />)];
      case "podcasts": return [pr(undefined, <Ask title={t("Find podcasts")} meta="$0.012" line={t("Shows on legal ops and contracts · from Spotify")} primary={{ label: t("Find podcasts"), price: "$0.012", open: "podcasts", result: t("Found 5 shows") }} />)];
      case "lists": return [pr(undefined, <Ask title={t("Find best-of lists")} meta="$0.025" line="Lists for contract software that don't name Fernway yet" primary={{ label: t("Find best-of lists"), price: "$0.025", open: "reviews:lists", result: t("2 lists miss you") }} />)];
      case "guest": return [pr(undefined, <Ask title={t("Find guest-post sites")} meta="$0.05" line={t("Sites on legal ops and contracts that take guest posts, editor named")} primary={{ label: t("Find guest-post sites"), price: "$0.05", open: "guest", result: t("Found 5 sites") }} />)];
      case "pitch": return [pr("Your AI writes one opening per journalist from their latest article.", <>{PitchFlow(2, "Your AI is writing 6 openings · 3 of 6…")}<AutoOpen id="pitch:writing" /></>, "thinking")];
      case "write-guest": return [pr(undefined, <FlowCard name="Write a guest post · contractnerds.com" steps={flow("write-guest").steps} at={1} line={t("Writing the guest post · usually 2–4 min…")} open="guestdoc:writing" />, "thinking")];
      case "reviews": return [pr("7 reviews on G2, 4 on Capterra. Most best-of lists want 10.", <Ask title={t("Ask 8 happy customers for a review")} line="From sarah@fernway.io, one email each." primary={{ label: t("Send 8 emails"), result: "Sent 8 from sarah@fernway.io" }} secondary={{ label: t("Open"), open: "reviews" }} />)];
      case "coverage": return [pr("1 new mention: “Fernway raises a seed round…” in TechCrunch, Dec 4 (from your Nov 24 pitch).", <Ask title={t("1 new mention")} primary={{ label: t("Open coverage"), open: "coverage" }} secondary={{ label: t("Share it"), result: "Drafts made: a LinkedIn post (Sarah) and an item for issue #8" }} />)];
      case "setup": return [pr("I find stories worth pitching and journalists who cover them. Two minutes to set up.", <TopicsCard steps={{ flow: "Set up PR", names: flow("setup").steps.map((x) => x.name), at: 0 }} />)];
      case "requests": return [pr(undefined, <LockedCard name="Press requests" line={t("Journalists asking for sources (HARO, Source of Sources, Help a B2B Writer), read daily and fit-scored.")} />)];
      default: return [];
    }
  },
  route: (text) => {
    const textLower = text.toLowerCase();
    const view = viewAsk(text);
    if (view) { view.go(); return [pr(`Opening ${view.label}.`)]; }
    const go = (id: string) => prSpec.start(id);
    if (/podcast/.test(textLower)) return go("podcasts");
    if (/journalist|reporter|who covers/.test(textLower)) return go("journalists");
    if (/best-of|list/.test(textLower)) return go("lists");
    if (/guest/.test(textLower)) return go("guest");
    if (/review|g2|capterra/.test(textLower)) return go("reviews");
    if (/coverage|mention|press about/.test(textLower)) return go("coverage");
    if (/pitch|draft/.test(textLower)) return go("pitch");
    if (/idea|news|story|today/.test(textLower)) return go("ideas");
    if (/request|haro/.test(textLower)) return go("requests");
    if (/set ?up|topic|spokes/.test(textLower)) return go("setup");
    if (/find news|news search/.test(textLower)) return liveCompany() ? go("ideas") : [pr(undefined, <ToolCard />)];
    if (/^(hi|hello|hey|thanks)/.test(textLower)) return liveCompany() ? go("ideas") : [pr("Want today's story ideas, or a pitch for the EU AI Act story?")];
    // A real company's questions go to its AI (the chat's ask path); the scripted answer is the demo's.
    if (/\?|why|what|which|should/.test(textLower) && asksLive()) return null;
    if (/\?|why|what|which|should/.test(textLower)) return [pr("Your AI says: Legaltech News and Artificial Lawyer reply most to data with a named customer. The EU AI Act angle is the freshest today.", <Ask title={t("Worth doing next")} primary={{ label: t("Draft a pitch"), flow: "pitch" }} secondary={{ label: t("Find journalists"), price: "$0.03", flow: "journalists" }} />)];
    return null;
  },
  resolve: (id): FrameArtifact | null => {
    const live = livePrArtifact(id); if (live) return live;
    const [k, v] = id.split(":");
    switch (k) {
      case "ideas": return { id, label: t("Story ideas"), icon: RiNewspaperLine, content: <IdeasView key={id} variant={v} />, wide: true };
      case "journalists": return { id, label: t("Journalists"), icon: RiTeamLine, content: <JournalistsView key={id} variant={v} />, wide: true };
      case "journalist": return { id, label: t("Journalist"), icon: RiUserLine, content: <JournalistThing key={id} id={v?.startsWith("j") ? v : "j1"} variant={id.split(":")[2] ?? (v?.startsWith("j") ? undefined : v)} /> };
      // Website pilot step A: mentions for a page Search grew, each email approved on its own.
      case "mentions": return { id, label: t("Earn mentions"), icon: RiMailSendLine, content: <MentionsView />, wide: true };
      case "pitch": return { id, label: t("Pitch"), icon: RiMailSendLine, content: <PitchView key={id} variant={v} />, wide: true };
      case "pitches": return { id, label: t("Pitches"), icon: RiFileList3Line, content: <PitchesView key={id} variant={v} />, wide: true };
      case "podcasts": return { id, label: t("Podcasts"), icon: RiMicLine, content: <PodcastsView key={id} variant={v} />, wide: true };
      case "reviews": return { id, label: t("Reviews and lists"), icon: RiAwardLine, content: <ReviewsView key={id} variant={v} />, wide: true };
      case "guest": return { id, label: t("Guest posts"), icon: RiArticleLine, content: <GuestView key={id} variant={v} />, wide: true };
      case "guestdoc": return { id, label: t("Guest post"), icon: RiQuillPenLine, content: <GuestDocView key={id} variant={v} />, wide: true, bleed: true };
      case "coverage": return { id, label: t("Coverage"), icon: RiMegaphoneLine, content: <CoverageView key={id} variant={v} />, wide: true };
      default: return null;
    }
  },
  profile: <PrProfile />,
};

const SetupFlow = (at: number, line: string) => <FlowCard name="Set up PR" steps={flow("setup").steps} at={at} line={tx(line)} />;
function TopicsCard({ steps }: { steps?: { flow: string; names: string[]; at: number } }) {
  return <Ask steps={steps} title={t("Your PR topics")} line="From your keyword plan and fernway.io." rows={[["Topics", "contract AI · legal ops · procurement"]]} primary={{ label: t("Use these topics"), result: t("Topics saved"), then: [pr(undefined, <SpokesCard />)] }} secondary={{ label: t("Edit") }} />;
}
function SpokesCard() {
  const spokes = useView("pr.spokes").data?.rows ?? [];
  return <Ask title={t("Who speaks to the press")} line={t("Pick one per pitch. Replies land in their own inbox.")} rows={spokes.map((s) => [s.name, `${s.title} · ${s.for}`] as [string, string])} primary={{ label: t("Use these spokespeople"), result: t("Saved"), then: [pr(undefined, <RulesCard />)] }} secondary={{ label: t("Add someone") }} />;
}
function RulesCard() {
  return <Ask title={t("Sending rules")} rows={[["Pitches a day", "20 (Google Workspace)"], ["Follow-up", "One, after 4 working days"], ["Cool-down", "30 days per journalist"]]} primary={{ label: t("Use these rules"), result: t("Set up"), then: [pr("Set up. Story ideas arrive every morning at 6:40 AM ($0.01 a day). Your mailbox is asked at your first send.", <Ask title={t("Read today's news now?")} meta="$0.01" primary={{ label: t("Read today's news"), price: "$0.01", result: t("Reading today's news…") }} third={{ label: t("Wait for tomorrow") }} />)] }} secondary={{ label: t("Change") }} />;
}
function ToolCard() {
  return <Ask title={t("News search")} meta="$0.01" line={t("“EU AI Act procurement” · last 7 days")} primary={{ label: t("Run"), price: "$0.01", open: "ideas", result: t("Found 12 stories") }} />;
}

// ------------------------------------------------------------------ every state
const S = (id: string, fl: string, title: string, msgs: MMsg[] = [], o: Partial<MScene> = {}): MScene => ({ id, flow: fl, title, msgs, greeting: "short", ...o });

export const SCENES: MScene[] = [
  S("new-chat", "Frame", "New chat: one question and 3 quiet suggestions", [], { greeting: "fresh" }),
  S("profile", "Frame", "Agent profile", [], { profile: true }),
  S("work", "Frame", "Work (PR): waiting on you, running, waiting on journalists, scheduled, done", [], { open: ["work"], dark: true }),
  S("work-empty", "Frame", "Work empty", [], { open: ["work:empty"], row: { needs: 0 } }),
  S("flows", "Frame", "Flows panel at full width (picture cards + every flow, press requests locked)", [], { open: ["flows"], x: true }),
  S("locked", "Frame", "Locked for the workspace: Ask for access (registry state)", [pr("PR & Media is locked for your workspace.", <Ask title="Ask for access" line="Finds journalists who cover your space, your AI writes pitches, tracks replies and coverage. From $0.05 a contact." primary={{ label: "Ask for access", result: "Asked. Your GTM Engineers team will reply." }} />, "off")], { greeting: "none", row: { needs: 0, off: "Locked" } }),
  S("offline", "Frame", "Offline: composer disabled", [], { offline: true, greeting: "full" }),
  // Website pilot step A: Search hands over a page it grew; every email approved on its own.
  S("grow-mentions", "Earned mentions", "From Search: earn mentions for fernway.com/agents/seo, each email approved", [pr("Search handed over /agents/seo: it kept its gains for 28 days. 4 sites and people should mention it.", <Ask title="Earn mentions · /agents/seo" line="A resource list, a newsletter, a guest spot and a site ChatGPT cites. You approve every email; at most 10 a week." primary={{ label: "Review the emails", open: "mentions" }} />)], { open: ["mentions"], x: true }),

  // shared states
  S("ai-not-connected", "Shared states", "AI not connected: 6 openings wait", [you("Draft a pitch for the EU AI Act story"), pr(undefined, AiCard())]),
  S("mailbox-not-connected", "Shared states", "Mailbox not connected (asked at first send)", [you("Send 4 approved"), pr(undefined, MailCard())]),
  S("mailbox-signed-out", "Shared states", "Gmail signed us out · 6 pitches held", [pr(undefined, <ConnectTool tool="Gmail" title="Gmail signed us out · 6 pitches held" line="They send by themselves when you reconnect, within today's 20." />, "stopped")], { row: { stopped: "Gmail signed out" } }),
  S("wallet-empty", "Shared states", "Wallet empty: finding journalists stopped", [you("Find journalists who cover contract AI"), pr(undefined, <StopCard job="finding journalists for “contract AI”" reason="Not enough in your wallet: it needs $0.03, the wallet has $0.01. Nothing was queued." fix="Add money" alt="Try again" altPrice="$0.03" open="settings" />, "stopped")]),
  S("competitor-named", "Shared states", "Competitor named: Name Ironclad?", [pr(undefined, IronCard(), "needs")], { open: ["pitch"] }),
  S("teammate-ask", "Shared states", "Ask Sarah (spokesperson) to approve: waiting", [pr(undefined, SendCard({ state: "waiting" }), "waiting")]),
  S("teammate-edit", "Shared states", "Teammate (edit only): send disabled, Ask Sarah", [pr(undefined, SendCard({ editor: true }))], { role: "editor" }),
  S("teammate-view", "Shared states", "Teammate (view only): read-only", [pr(undefined, SendCard({ state: "readonly" }))], { role: "viewer" }),
  S("refresh-mid-flow", "Shared states", "Refresh / back: approvals and sends from the server, never twice", [pr("Picking up where you were. 4 of 6 openings approved; nothing sent yet.", PitchFlow(3, "Step 4 of 5 · You approve each opening"))], { open: ["pitch"] }),
  S("huge", "Shared states", "Huge lists: journalists 25 a page, filters at full width", [], { open: ["journalists:huge"], x: true }),

  // P1 set up
  S("setup-empty", "P1 Set up PR", "Never set up", [pr("I find stories worth pitching and journalists who cover them. Two minutes to set up.", <Ask title="Set up PR" primary={{ label: "Set up PR", flow: "setup" }} />)], { row: { needs: 0, last: "Not set up" } }),
  S("setup-loading", "P1 Set up PR", "Loading: reading your keyword plan for topics", [you("Set up PR"), pr(undefined, SetupFlow(0, "Reading your keyword plan for topics…"), "thinking")]),
  S("setup-topics", "P1 Set up PR", "Waiting on you: Use these topics", [you("Set up PR"), pr(undefined, <TopicsCard steps={{ flow: "Set up PR", names: flow("setup").steps.map((x) => x.name), at: 0 }} />, "needs")]),
  S("setup-spokes", "P1 Set up PR", "Spokespeople (several, picked per pitch)", [pr(undefined, <SpokesCard />, "needs")]),
  S("setup-rules", "P1 Set up PR", "Sending rules: 20 a day, follow-up 4 days, cool-down 30 days", [pr(undefined, <RulesCard />, "needs")]),
  S("setup-done", "P1 Set up PR", "Done: story ideas every morning, or read today's news now · $0.01", [pr("Set up. Story ideas arrive every morning at 6:40 AM ($0.01 a day). Your mailbox is asked at your first send.", <Ask title="Read today's news now?" meta="$0.01" primary={{ label: "Read today's news", price: "$0.01" }} third={{ label: "Wait for tomorrow" }} />, "done")]),
  S("setup-failed", "P1 Set up PR", "Failed: topics didn't load", [pr("Topics didn't load. Type 3 topics.", <Ask title="Your PR topics" line="For example: contract AI, legal ops, procurement." primary={{ label: "Save topics" }} />, "stopped")]),
  S("press-desk", "P1 Set up PR", "Press requests: not on yet (profile)", [], { profile: true }),

  // P2 story ideas
  S("ideas-ready", "P2 Story ideas", "Waiting on you: 4 story ideas today", [pr("4 story ideas today. The freshest is 2 hours old.", <IdeasCard />, "needs")], { dark: true }),
  S("ideas", "P2 Story ideas", "Story ideas (brief doc)", [pr("4 story ideas today.", undefined, "done")], { open: ["ideas"], dark: true }),
  S("ideas-loading", "P2 Story ideas", "Loading: reading today's news", [pr(undefined, <FlowCard name="Today's story ideas" steps={flow("ideas").steps} at={0} line="Reading today's news…" />, "thinking")], { open: ["ideas:loading"] }),
  S("ideas-running", "P2 Story ideas", "Running: writing angles 2 of 4", [pr(undefined, <FlowCard name="Today's story ideas" steps={flow("ideas").steps} at={1} line="Writing angles · 2 of 4…" />, "thinking")]),
  S("ideas-empty", "P2 Story ideas", "Empty: no story fits today", [pr("No story fits your topics today. I'll look again tomorrow.")], { open: ["ideas:empty"] }),
  S("ideas-pick-list", "P2 Story ideas", "Draft pitch: pick a list or find journalists", [you("Draft a pitch for “EU AI Act hits procurement”"), pr(undefined, <PickOne title="Who should I pitch?" options={[{ label: "Legal tech press", sub: "4 journalists · last pitched Dec 3" }, { label: "Funding press", sub: "2 journalists" }, { label: "Find journalists", sub: "Who wrote on the EU AI Act lately", price: "$0.03" }]} then={() => [pr(undefined, PitchFlow(2, "Your AI is writing 6 openings · 3 of 6…"), "thinking")]} />)]),
  S("ideas-drafted", "P2 Story ideas", "Done: pitch drafted · 6 journalists", [pr("Pitch drafted for “EU AI Act hits procurement” · 6 journalists.", <Ask title="Review 6 openings" primary={{ label: "Open the pitch", open: "pitch" }} />, "done")]),
  S("ideas-ai-failed", "P2 Story ideas", "Failed: angles didn't write", [pr(undefined, <StopCard job="writing angles" reason="Angles didn't write (your AI didn't answer). The stories are kept." fix="Write angles again" />, "stopped")], { open: ["ideas:ai-failed"] }),
  S("ideas-source-failed", "P2 Story ideas", "Failed: the news search didn't answer", [pr(undefined, <StopCard job="today's story ideas" reason="The news search didn't answer. Nothing was charged." fix="Try again" fixPrice="$0.01" />, "stopped")]),
  S("ideas-wallet", "P2 Story ideas", "Wallet empty: daily scan pauses (one card)", [pr(undefined, <StopCard job="the daily news scan" reason="Not enough in your wallet. The morning scan pauses until you add money." fix="Add money" alt="Try again" altPrice="$0.01" open="settings" />, "stopped")]),

  // P3 find journalists
  S("journalists-ask", "P3 Find journalists", "Decision: Find journalists · $0.03", [you("Find journalists who cover CLM"), pr(undefined, <Ask title="Find journalists" meta="$0.03" line="“CLM” · articles from the last 90 days · journalist database" primary={{ label: "Find journalists", price: "$0.03" }} />)]),
  S("journalists-loading", "P3 Find journalists", "Loading: searching articles", [], { open: ["journalists:loading"] }),
  S("journalists", "P3 Find journalists", "Waiting on you: found 24 → Add to a list", [pr("Found 24 journalists who wrote on CLM in the last 90 days.", <Ask title="Found 24 journalists" primary={{ label: "Add to a list", open: "journalists:picked" }} />, "needs")], { open: ["journalists"], dark: true }),
  S("journalists-x", "P3 Find journalists", "Journalists full table with filters", [], { open: ["journalists"], x: true, dark: true }),
  S("journalists-running", "P3 Find journalists", "Running: finding emails 5 of 8", [pr(undefined, <Card title="Finding emails · 5 of 8"><Progress line="$0.01 each, refunded when none is found" value={5} max={8} /></Card>, "thinking")], { open: ["journalists:running"] }),
  S("journalists-added", "P3 Find journalists", "Done: 8 added to Legal tech press", [pr("8 added to Legal tech press.", undefined, "done")], { open: ["journalists:added"] }),
  S("journalists-empty", "P3 Find journalists", "Empty: no journalists yet", [], { open: ["journalists:empty"] }),
  S("journalists-none", "P3 Find journalists", "Failed: no one wrote about it lately", [pr("No one wrote about “clause analytics” lately. Try a wider topic.", undefined, "stopped")], { open: ["journalists:none"] }),
  S("journalist", "P3 Find journalists", "Journalist page: articles, pitch history, notes, Don't pitch", [], { open: ["journalist:j1"] }),
  S("journalist-noemail", "P3 Find journalists", "Failed: email not found · not charged", [pr("No email for Leah Okonkwo · not charged.", undefined, "stopped")], { open: ["journalist:j6:noemail"] }),
  S("journalist-delete", "P3 Find journalists", "Delete their data: no-undo card (owners and admins)", [you("Daniel Reyes asked us to delete his data")], { open: ["journalist:j1:delete"] }),

  // P4 pitch and follow up
  S("pitch-writing", "P4 Pitch and follow up", "Running: your AI is writing 6 openings", [pr(undefined, PitchFlow(2, "Your AI is writing 6 openings · 3 of 6…"), "thinking")], { open: ["pitch:writing"] }),
  S("pitch-send", "P4 Pitch and follow up", "Waiting on you: Pitch 6 journalists · 4 approved, 2 to check", [pr(undefined, SendCard(), "needs")], { dark: true }),
  S("pitch", "P4 Pitch and follow up", "Pitch: subject, shared body once, one opening each", [pr(undefined, SendCard(), "needs")], { open: ["pitch"], dark: true }),
  S("pitch-x", "P4 Pitch and follow up", "Pitch large view: openings side by side", [], { open: ["pitch"], x: true }),
  S("pitch-body", "P4 Pitch and follow up", "Editing the shared body takes back 4 approvals", [], { open: ["pitch:body"] }),
  S("pitch-number", "P4 Pitch and follow up", "Flag: a number not in Knowledge", [pr(undefined, <Ask title="“400 customers” isn't in Knowledge" line="Add it to Knowledge so every agent uses the same number, or take it out of the pitch." primary={{ label: "Add to Knowledge", result: "Added · 400 customers (you)" }} secondary={{ label: "Remove it", result: "Removed from the pitch" }} />, "needs")], { open: ["pitch"] }),
  S("pitch-loading", "P4 Pitch and follow up", "Loading: pitch skeleton", [], { open: ["pitch:loading"] }),
  S("pitch-mailbox", "P4 Pitch and follow up", "Send → Connect Gmail · 6 waiting", [you("Send 4 approved"), pr(undefined, MailCard())]),
  S("pitch-sent", "P4 Pitch and follow up", "Done: sent from sarah@fernway.io", [pr("Sent 6 pitches from sarah@fernway.io. I read replies to these pitches only.", undefined, "done")], { open: ["pitch:sent"] }),
  S("pitch-over-cap", "P4 Pitch and follow up", "Over cap: 20 today, 4 tomorrow 9:15 AM", [pr("20 sent today. 4 more go tomorrow at 9:15 AM.", undefined, "done")], { open: ["pitch:over"] }),
  S("pitch-refused", "P4 Pitch and follow up", "Failed: Gmail refused 1 email", [pr(undefined, <StopCard job="1 of 6 pitches" reason="Gmail refused 1 email: mailbox full at the other end (Ben Carter). Others sent." fix="Try Ben again tomorrow" />, "stopped")], { open: ["pitch:refused"] }),
  S("pitch-blocked", "P4 Pitch and follow up", "Blocked: cool-down, Don't pitch, opening doesn't use the latest article", [pr("Two openings can't be approved yet.", <Card title="Blocked"><ul className="flex list-disc flex-col gap-1 ps-5 text-body-regular text-text-secondary"><li>Grace Kim: opening doesn&apos;t mention her latest article</li><li>Tom Nguyen: 30-day cool-down until Dec 20</li><li>Leah Okonkwo: on Don&apos;t pitch</li></ul></Card>, "needs")], { open: ["pitch"] }),
  S("pitch-waiting", "P4 Pitch and follow up", "Waiting on journalists: sent Dec 3, follow-up due Dec 9", [pr(undefined, <Ask title="Brightwell Legal · sent Dec 3 to 6" line="1 replied (Daniel Reyes) · 5 haven't yet · one follow-up each is drafted on Dec 9" primary={{ label: "Open pitches", open: "pitches" }} secondary={{ label: "Draft follow-ups now", result: "Follow-ups drafted · they wait for your yes" }} />, "waiting")], { open: ["pitches"] }),
  S("pitch-reply", "P4 Pitch and follow up", "Reply read from Gmail (replies to pitches only)", [pr("Daniel Reyes replied: “Send me the list, I'm writing on this Thursday.”", <Ask title="Daniel Reyes replied" line="Legaltech News · to your Dec 3 pitch. It's in sarah@fernway.io." primary={{ label: "Reply in Gmail", result: "Opened Gmail" }} secondary={{ label: "Mark handled", result: "Handled" }} />, "needs")]),
  S("follow-ups", "P4 Pitch and follow up", "Day 4 no reply → Send 4 follow-ups (always a card)", [pr("4 journalists didn't reply in 4 working days. One follow-up each is drafted.", FollowUps(), "needs")]),
  S("pitches", "P4 Pitch and follow up", "Pitches list, grouped by week", [], { open: ["pitches"] }),
  S("pitches-empty", "P4 Pitch and follow up", "Empty: no pitches yet", [], { open: ["pitches:empty"] }),

  // P5–P7
  S("podcasts-empty", "P5 Podcasts", "Empty: Find podcasts · $0.012", [], { open: ["podcasts:empty"] }),
  S("podcasts-loading", "P5 Podcasts", "Loading: searching podcasts on Spotify", [], { open: ["podcasts:loading"] }),
  S("podcasts", "P5 Podcasts", "Podcasts: show, host, episodes, fit, email", [pr("5 shows. Two are a high fit.", undefined, "done")], { open: ["podcasts"] }),
  S("podcast-pitch", "P5 Podcasts", "Podcast pitch + guest sheet → send card", [pr("Your AI wrote the pitch and a guest sheet for Sarah.", <Ask title="Pitch Nina Alvarez · Legal Ops Leaders" line="From sarah@fernway.io · guest sheet attached (bio, 3 topics, past talks)" primary={{ label: "Send pitch", result: "Sent from sarah@fernway.io" }} secondary={{ label: "Open", open: "pitch" }} />, "needs")]),
  S("lists-empty", "P6 Reviews and best-of lists", "Empty: Find best-of lists · $0.025", [pr("We haven't looked yet.", <Ask title="Find best-of lists" meta="$0.025" primary={{ label: "Find best-of lists", price: "$0.025" }} />)]),
  S("reviews", "P6 Reviews and best-of lists", "Below 10 reviews → review-ask email (Send card)", [pr("7 reviews on G2, 4 on Capterra. Most best-of lists want 10.", undefined, "needs")], { open: ["reviews"] }),
  S("reviews-enough", "P6 Reviews and best-of lists", "Reviews ≥10: next, best-of lists", [pr("You have 14 reviews on G2. Next: get on 2 best-of lists.", undefined, "done")], { open: ["reviews:enough"] }),
  S("lists", "P6 Reviews and best-of lists", "Best-of lists missing you → Pitch the author", [], { open: ["reviews:lists"] }),
  S("launch", "P6 Reviews and best-of lists", "Product Hunt checklist and awards", [], { open: ["reviews:launch"] }),
  S("guest-empty", "P7 Guest posts", "Empty: Find guest-post sites · $0.05", [], { open: ["guest:empty"] }),
  S("guest", "P7 Guest posts", "Guest posts: pick a topic (3 ideas)", [pr("Pick a topic for g2.com/blog: 3 ideas.", undefined, "needs")], { open: ["guest"] }),
  S("guest-said-yes", "P7 Guest posts", "Editor said yes? Mark said yes", [pr(undefined, <Ask title="Did Sofia Ruiz say yes?" line="contractnerds.com · pitched Nov 28" primary={{ label: "Mark said yes", result: "Said yes · your AI can write it" }} third={{ label: "Not yet" }} />, "needs")]),
  S("guest-waiting", "P7 Guest posts", "Waiting for the editor since Dec 1", [pr(undefined, <Ask title="Guest post pitch · legaltechnews.com" state="waiting" teammate="the editor" waitingOn="Waiting for the editor at legaltechnews since Dec 1" primary={{ label: "Open" }} />, "waiting")]),
  S("guest-writing", "P7 Guest posts", "Running: writing the guest post", [pr(undefined, <FlowCard name="Write a guest post · contractnerds.com" steps={flow("write-guest").steps} at={1} line="Writing the guest post · usually 2–4 min…" />, "thinking")], { open: ["guestdoc:writing"] }),
  S("guest-doc", "P7 Guest posts", "Guest post in the article editor with Content Score", [], { open: ["guestdoc"], x: true }),
  S("guest-live", "P7 Guest posts", "Done: live, link back found", [pr("Guest post live · link back to fernway.io found. I check it every week ($0.003).", undefined, "done")], { open: ["guest"] }),
  S("guest-link-gone", "P7 Guest posts", "Failed: link back gone", [pr(undefined, <StopCard job="the link on legalopsblog.com" reason="The link back to fernway.io is gone from the guest post (checked Dec 6)." fix="Email the editor" />, "stopped")], { open: ["guest:link-gone"] }),

  // P8, P9, T
  S("requests-locked", "P8 Press requests", "Press requests: not on yet (Request access)", [you("Answer press requests"), pr(undefined, <LockedCard name="Press requests" line="Journalists asking for sources (HARO, Source of Sources, Help a B2B Writer), read daily and fit-scored." />)]),
  S("coverage-new", "P9 Coverage", "Monday: 1 new mention from your pitch", [pr("1 new mention: “Fernway raises a seed round…” in TechCrunch, Dec 4 (from your Nov 24 pitch).", <Ask title="1 new mention" primary={{ label: "Open coverage", open: "coverage" }} secondary={{ label: "Share it", result: "Drafts made" }} />, "done")], { dark: true }),
  S("coverage", "P9 Coverage", "Coverage: mentions linked to pitches, AI answers, 30 days", [], { open: ["coverage"] }),
  S("coverage-shared", "P9 Coverage", "Share it: LinkedIn draft + newsletter item made", [pr("Drafts made: a LinkedIn post (Sarah) and an item for issue #8. They wait for your review there.", undefined, "done")], { open: ["coverage:shared"] }),
  S("coverage-empty", "P9 Coverage", "Empty: no mentions yet", [], { open: ["coverage:empty"] }),
  S("coverage-loading", "P9 Coverage", "Loading: checking for mentions", [], { open: ["coverage:loading"] }),
  S("coverage-failed", "P9 Coverage", "Failed: check didn't finish", [pr(undefined, <StopCard job="the coverage check" reason="The coverage check didn't finish. Nothing was charged." fix="Check now" fixPrice="$0.02" />, "stopped")]),
  S("ask-free", "Ask about PR", "Free question: your AI answers + 2 buttons", [you("Which outlets reply to us most?"), ...(prRoute("which outlets reply to us most?"))]),
  S("ask-no-ai", "Ask about PR", "AI not connected: free questions", [you("Which outlets reply to us most?"), pr("Connect your AI to ask free questions.", <AiConnect title="Connect your AI to ask free questions" later="Free questions waiting for your AI" />)]),
  S("tool-card", "T Data tools", "Data tool: news search · $0.01", [you("Find news about the EU AI Act and procurement"), pr(undefined, <ToolCard />)]),
  S("tool-backup", "T Data tools", "Failed provider + backup with each cost", [pr("The journalist database didn't answer ($0.00); the backup found 24 journalists ($0.03).", <Line>Both are listed in Activity with their cost.</Line>, "done")], { open: ["journalists"] }),
  S("cards-mixed", "Shared states", "One decision card per job: send + follow-ups", [pr(undefined, SendCard(), "needs"), pr(undefined, FollowUps(), "needs")]),
];

function prRoute(t: string): MMsg[] { return prSpec.route(t) ?? []; }
prSpec.scenes = SCENES;

// Shared patterns: Library items, tools and typed asks.
registerPr(FLOWS);
