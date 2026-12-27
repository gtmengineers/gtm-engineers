"use client";
import { msg, t, tx } from "@/lib/i18n";

// Creatives in the chat-first frame (phase-a/creatives/flows.md CR0–CR12 and the shared states): flows, Work, greeting,
// typed-word routing, artifacts and large views, and every state as a scene (/agent/creatives?state=<id>).
// Making ads is one large view that starts from the ad library; chat proposes and opens it.
import { RiBookmarkLine, RiCheckboxMultipleLine, RiFilmLine, RiImageLine, RiLayoutMasonryLine, RiMovieLine, RiPaletteLine, RiSlideshowLine, RiUserVoiceLine, RiVideoLine } from "@remixicon/react";
import type { ReactNode } from "react";
import { peekView, useView, type FrameArtifact } from "@/components/agent-ui/kit";
import { AutoOpen } from "../../linkedin/_shared/auto-open";
import { AiConnect, Ask, Card, Done, FlowCard, Line, LockedCard, PickOne, Primary, Progress, Spend, StopCard } from "../../linkedin/_shared/cards";
import { Ad, SlideStrip } from "../../linkedin/_shared/visuals";
import type { MediaSpec, MFlow, MMsg, MScene } from "../../linkedin/_shared/types";
import { AdLibrary, ApprovedView, InfographicView, StylesView, SwipeView } from "./galleries";
import { LibTile } from "./lib-tile";
import { AdVariants, MakeAds } from "./make";
import { CreativesProfile } from "./profile";
import { Frame, Presenter, Recreate, VideoEditor, VideoView, Webinar } from "./video";
import { registerCreatives } from "./patterns";
import { viewAsk } from "./views";
import { runFlow } from "../../linkedin/_shared/patterns";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liveCreativesArtifact } from "./live-resolve";

const C = "creatives" as const;
const cr = (say?: string | string[], node?: ReactNode, face?: "idle" | "thinking" | "needs" | "waiting" | "done" | "stopped" | "off"): MMsg => ({ from: C, say, node, face });
const you = (t: string): MMsg => ({ you: t });

export const FLOWS: MFlow[] = [ // data-ok: the agent's flow catalog is product config (names, steps, list prices), not company data
  { id: "ads", group: msg("Make"), name: msg("Make ads"), line: msg("From the ad library, your site, your words, or one message in every size"), price: msg("$0.01 a picture"), ask: "Make ads for SOC 2 in a day", pic: msg("Pictures and 6-s videos, checked"), steps: [{ name: msg("Start") }, { name: msg("Ideas") }, { name: msg("Make pictures"), price: msg("$0.01 each") }, { name: msg("You approve") }] },
  { id: "carousel", group: msg("Make"), name: msg("Make a carousel"), line: msg("8–12 slides in your main style · posts on LinkedIn · 10–15 min"), price: "$0.28", ask: msg("Make a carousel"), pic: msg("Slides in your saved style"), steps: [{ name: msg("Topic") }, { name: msg("Make 10 slides"), price: "$0.28" }, { name: msg("You approve") }] },
  { id: "infographic", group: msg("Make"), name: msg("Make an infographic"), line: msg("One 4:5 picture from a post, your text or an idea · lands in LinkedIn"), price: "$0.04", ask: msg("Make an infographic"), steps: [{ name: msg("Topic") }, { name: msg("Make it"), price: "$0.04" }, { name: msg("You approve") }] },
  { id: "recreate", group: msg("Make"), name: msg("Recreate a video ad"), line: msg("A library video's shots, made for your brand"), price: "$3.60", ask: msg("Recreate this video ad"), steps: [{ name: msg("Storyboard") }, { name: msg("Shoot AI shots"), price: "$3.60" }, { name: msg("Check") }, { name: msg("You approve") }] },
  { id: "presenter", group: msg("Make"), name: msg("Presenter video"), line: msg("A presenter reads your script · you pay what it costs"), price: "$3.10", ask: msg("Make a presenter video for SOC 2"), steps: [{ name: msg("Presenter") }, { name: msg("Script") }, { name: msg("Film"), price: "$3.10" }, { name: msg("You approve") }] },
  { id: "short", group: msg("Make"), name: msg("Make a short video"), line: msg("An ad with motion graphics, a product demo, an explainer, or your own recording"), price: "$0.08", ask: msg("Make a short video"), pic: msg("Pick the kind, then make it"), steps: [{ name: msg("Look") }, { name: msg("Your clip") }, { name: msg("Claude plans it") }, { name: msg("Pick a hook") }, { name: msg("Edit and make"), price: "$0.08" }] },
  { id: "video15", group: msg("Make"), name: msg("15-second video ad"), line: msg("3 scenes of 5 seconds, made and joined · no footage needed"), price: "$0.66", ask: msg("Make a 15-second video ad"), toAi: true, steps: [{ name: msg("Write 3 scenes") }, { name: msg("Make and join"), price: "$0.66" }, { name: msg("You approve") }] },
  { id: "webinar", group: msg("Make"), name: msg("Webinar clips"), line: msg("4–8 short clips from a recording"), ask: msg("Make clips from our webinar"), steps: [{ name: msg("Upload") }, { name: msg("Find moments"), price: msg("$0.22 an hour") }, { name: msg("Make clips") }] },
  { id: "library", group: msg("Find"), name: msg("Find ad ideas"), line: msg("1,067 LinkedIn ads from 92 B2B companies, by stage"), ask: msg("Show me ad ideas"), pic: msg("1,067 real B2B ads by stage"), steps: [{ name: msg("Browse") }, { name: msg("Make one like this") }] },
  { id: "swipe", group: msg("Find"), name: msg("Browse swipe files"), line: msg("Ads and posts you saved, with why they work"), ask: msg("Open my swipe files"), steps: [{ name: msg("Save") }, { name: msg("Use it") }] },
  { id: "approved", group: msg("Keep"), name: msg("Approved creatives"), line: msg("Everything approved, with where it runs"), ask: msg("Show approved creatives"), steps: [{ name: msg("Open") }] },
  { id: "styles", group: msg("Keep"), name: msg("Our styles"), line: msg("Your main style and the others"), ask: msg("Show our styles"), steps: [{ name: msg("Open") }] },
  { id: "brand", group: msg("Set up"), name: msg("Brand check"), line: msg("Logo, colors, fonts from your site"), ask: msg("Check our brand"), steps: [{ name: msg("Read the site") }, { name: msg("You confirm") }] },
  { id: "pays", group: msg("Set up"), name: msg("Who pays"), line: msg("Wallet, or your own fal or Higgsfield key"), ask: msg("Use my fal key"), steps: [{ name: msg("Paste a key") }, { name: msg("Checked free") }] },
];
const flow = (id: string) => FLOWS.find((f) => f.id === id)!;


// ------------------------------------------------------------------ cards reused across states
const usePics = () => useView("creatives.maker").data?.summary.pics ?? [];
function Thumbs({ n = 3 }: { n?: number }) { const PICS = usePics(); return <div className="grid grid-cols-3 gap-2 sm:max-w-[420px]">{PICS.slice(0, n).map((p, i) => <Ad key={i} ad={p.ad} ratio="4:5" />)}</div>; }
function PicsGrid({ from, to }: { from: number; to: number }) { const PICS = usePics(); return <div className="grid grid-cols-4 gap-1.5">{PICS.slice(from, to).map((p, i) => <Ad key={i} ad={p.ad} ratio="4:5" />)}</div>; }
function LibAt({ i }: { i: number }) { const ad = useView("creatives.library", { group: t("All"), stage: "All", proven: false }).data?.rows[i]; return ad ? <LibTile ad={ad} /> : null; }
const ApproveCard = (o: { state?: "open" | "done" | "waiting" | "readonly"; editor?: boolean } = {}) => (
  <Ask title="Approve 3 draft ads · SOC 2 in a day" meta="4:5 · LinkedIn" state={o.state} result={t("Approved 3 · in Approved creatives · Undo for 10 s")} waitingOn="Waiting for Marcus since 11:20 AM · reminded tomorrow 9:00"
    primary={{ label: o.editor ? t("Send to Jordan to approve") : t("Approve 3"), result: o.editor ? t("Waiting for Jordan") : undefined }} secondary={{ label: t("Open"), open: "make:pictures", expand: true }} third={{ label: t("Not now") }} teammate={!o.editor}>
    <Thumbs />
  </Ask>
);
const MakeStrip = (step: number, line: string, fail?: boolean) => <FlowCard name="Make ads · SOC 2 in a day" steps={flow("ads").steps} at={step} line={line ? tx(line) : line} fail={fail} open="make" openLabel={t("Open the maker")} />;
const SpendPics = (o: { done?: boolean } = {}) => <Spend title="Make 6 pictures · SOC 2 in a day" price="$0.06" line={t("3 ideas × 2 versions · LinkedIn 4:5 · GPT Image · checked for spelling, color and logo")} payFrom="Pay from wallet ($18.40 left) · or your fal key" primary="Make 6 pictures" running="Making 6 pictures · 2 of 6 · about 30 s each" done={o.done ? t("Made 6 pictures") : undefined} />;
/** A real company's first jobs (live): its own name, never the demo's Fernway; each opens the company's own panel. */
function liveFirstJob(id: string): MMsg[] | null {
  const co = liveCompany(); if (!co) return null;
  // Each first job opens the company's own panel (live-resolve.tsx); pictures use its saved main style.
  const go = (title: string, open: string, line?: string, expand?: boolean) => [cr(undefined, <><Ask title={title} line={line ? tx(line) : line} primary={{ label: t("Open {value1}", { value1: title.toLowerCase() }), open, expand }} /><AutoOpen id={open} expand={expand} /></>)];
  switch (id) {
    case "carousel": return go(t("Make a carousel"), "picture-new::carousel", t("8–12 slides in your main style · your AI writes the words"));
    case "infographic": return go(t("Make an infographic"), "picture-new", t("One 4:5 picture in your main style"));
    case "ads": return go(t("Make"), "make");
    case "recreate": return go(t("Recreate a video ad"), "recreate", undefined, true);
    case "presenter": return go(t("Presenter video"), "presenter");
    // Which kind first: an ad with motion, a demo, an explainer, or a talking head; never straight into an
    // upload-only screen, and never full screen over the sidebar.
    case "short": return go(t("Short video"), "make:video", t("An ad with motion graphics, a product demo, an explainer, or your own recording"));
    case "webinar": return go(t("Webinar clips"), "webinar", undefined, true);
    case "library": return go(t("Ad library"), "adlib", undefined, true);
    case "swipe": return go(t("Swipe files"), "swipe", undefined, true);
    case "approved": return go(t("Approved creatives"), "approved");
    case "styles": return go(t("Our styles"), "styles");
    case "pays": return go(t("Who pays"), "pays", t("Your wallet at cost, or your own fal or Higgsfield key"));
    case "brand": return [cr(`${co.name}'s brand and styles.`, <Ask title={t("Your brand")} line={t("Logo, colors and fonts{value1} from you. Every picture uses them.", { value1: co.site ? ` from ${co.site} or` : "" })} primary={{ label: t("Edit brand"), open: "company:brand" }} secondary={{ label: t("Open our styles"), open: "styles" }} />)];
    default: return null;
  }
}
const WalletCard = () => <Ask title={t("Not enough in your wallet for 10 pictures ($0.10)")} line={t("Wallet: $0.04. Nothing was queued.")} primary={{ label: t("Add money"), open: "settings" }} secondary={{ label: t("Use your fal key"), result: t("Using your fal key · $0 from the wallet") }} third={{ label: t("Make 4 instead ($0.04)"), result: t("Making 4 pictures") }} />;
const BrandCard = () => <Ask title={t("Check your brand first")} line="Logo, colors and fonts from fernway.io. Pictures use them from now on." rows={[["Logo", "Fernway wordmark"], ["Colours", "Navy #1e2a5a · coral #ff6b57 · cream"], ["Fonts", "Inter"]]} primary={{ label: t("Looks right"), result: t("Brand confirmed") }} secondary={{ label: t("Edit brand"), open: "company:brand" }} />;

// ------------------------------------------------------------------ the spec
export const creativesSpec: MediaSpec = {
  key: C,
  fresh: msg("What should we make?"),
  attach: [{ id: "video", label: msg("Upload a video"), hint: msg("Your clip · vertical, up to about 2 min"), accept: "video/*", maxBytes: 500 * 1024 * 1024 }],
  onAttach: (k) => (k.includes("video") ? "Got your clip. Open Make a short video and I'll plan every moment like a reel you love." : undefined),
  groups: [msg("Make"), msg("Find"), msg("Keep"), msg("Set up")],
  flows: FLOWS,
  pictures: ["ads", "carousel", "short", "library"],
  chips: ["ads", "carousel", "library", "approved"],
  scenes: [],
  row: {},

  start: (id) => {
    const live = liveFirstJob(id); if (live) return live;
    switch (id) {
      case "ads": return [cr("Making ads for SOC 2 in a day. I'll open the maker; pick how to start.", <>{MakeStrip(0, "Step 1 of 4 · Start")}<AutoOpen id="make" expand /></>)];
      case "carousel": return [cr("Your main style (Fernway navy) is picked; others are one click away.", <Spend title={t("Make a 10-slide carousel · 5 clauses to check before a contract renews")} price="$0.28" line={t("Your AI writes the words fitted to the style; slides are drawn with GPT Image and checked. 10–15 minutes; you can leave.")} primary="Make the carousel" running="Making slide 4 of 10 · about 8 min left" />)];
      case "infographic": return [cr(undefined, <Spend title={t("Make an infographic · The 90-day renewal list")} price="$0.04" line="One 4:5 picture in Fernway navy · GPT Image" primary="Make it" running="Making it · about 1 min" />)];
      case "recreate": return [cr("Tell me what it's for and I'll copy the reference's shots.", <Ask title="Recreate “38 receipts” for Fernway" rows={[["Product", "Fernway CLM"], ["About", "SOC 2 in a day"], ["Button", "Book a demo"], ["Website", "fernway.io/security"]]} primary={{ label: t("Write the storyboard"), open: "recreate", expand: true }} />)];
      case "presenter": return [cr(undefined, <PickOne title={t("Pick a presenter")} line={t("Made up, or your own person with their permission.")} options={[{ label: t("Maya"), sub: t("Made up · calm, 30s") }, { label: t("Daniel"), sub: t("Made up · warm, 40s") }, { label: "Sarah Kim", sub: t("Your own · permission given Dec 2") }, { label: t("Make up a new presenter"), price: "$0.01" }]} then={() => [cr("Write the script (6–120 words). It shows the cost as you type.", <><Ask title="Presenter video · SOC 2 in a day" primary={{ label: t("Open the script"), open: "presenter" }} /><AutoOpen id="presenter" /></>)]} />)];
      case "short": return [cr(undefined, <PickOne title={t("Pick one: how should it look?")} options={[{ label: t("Like a reel I love"), sub: t("Paste a link · $0.0015 to read it") }, { label: t("Like my last video") }, { label: t("Let Claude decide") }, { label: "Saved look: Fernway bold" }]} then={() => [cr("Now upload your clip (vertical, up to about 2 minutes).", <><Ask title={t("Upload your clip")} primary={{ label: t("Upload a clip"), open: "editor:clip", expand: true }} /></>)]} />)];
      case "webinar": return [cr(undefined, <LockedCard name="Webinar clips" line={t("Upload a webinar and get 4–8 short clips with captions.")} />)];
      case "library": return [cr("1,067 LinkedIn ads from 92 B2B companies, by funnel stage. Picked by Understory.", <><Ask title={t("Ad library")} primary={{ label: t("Open the ad library"), open: "adlib", expand: true }} /><AutoOpen id="adlib" expand /></>)];
      case "swipe": return [cr(undefined, <Ask title={t("Swipe files · {value1} saves", { value1: peekView("creatives.swipes")?.summary.total ?? "" })} primary={{ label: t("Open swipe files"), open: "swipe" }} />)];
      case "approved": return [cr(`${peekView("creatives.approved")?.summary.total ?? ""} approved so far, latest ${peekView("creatives.approved")?.summary.latest ?? ""}.`, <Ask title={t("Approved creatives")} primary={{ label: t("Open approved creatives"), open: "approved" }} />)];
      case "styles": return [cr(undefined, <Ask title={t("Our styles · 3")} line="Main style: Fernway navy" primary={{ label: t("Open our styles"), open: "styles" }} />)];
      case "brand": return [cr("From fernway.io:", BrandCard())];
      case "pays": return [cr(undefined, <Ask title={t("Use your own fal key")} line={t("Paste it once; it's checked free and only the last 4 are shown. Pictures then cost $0 from your wallet.")} primary={{ label: t("Paste a key"), result: t("fal key saved · …3f9a · pictures now cost $0 from your wallet") }} secondary={{ label: t("Get a key"), result: t("Opens fal.ai") }} />)];
      default: return [];
    }
  },
  route: (text) => {
    const textLower = text.toLowerCase();
    const view = viewAsk(text);
    if (view) { view.go(); return [cr(`Opening ${view.label}.`)]; }
    const go = (id: string) => creativesSpec.start(id);
    if (/carousel|slides/.test(textLower)) return go("carousel");
    if (/infographic/.test(textLower)) return go("infographic");
    if (/recreate|copy (this|that) video/.test(textLower)) return go("recreate");
    if (/presenter|avatar|talking/.test(textLower)) return go("presenter");
    if (/webinar/.test(textLower)) return go("webinar");
    if (/short video|reel|clip/.test(textLower)) return go("short");
    if (/library|ideas|inspiration/.test(textLower)) return go("library");
    if (/swipe|saved/.test(textLower)) return go("swipe");
    if (/approved/.test(textLower)) return go("approved");
    if (/style/.test(textLower)) return go("styles");
    if (/brand|logo|colou?r/.test(textLower)) return go("brand");
    if (/fal|higgsfield|key|who pays/.test(textLower)) return go("pays");
    if (/headline|shorter|#\d/.test(textLower) && !liveCompany()) return [cr("Done on #3: the headline is now “SOC 2 in a day.” Remade for $0.01.", <Ask title={t("Picture #3 remade")} primary={{ label: t("Open the maker"), open: "make:pictures", expand: true }} />)];
    if (/ad|picture|image|creative/.test(textLower)) return go("ads");
    if (/^(hi|hello|hey|thanks)/.test(textLower)) return [cr("Want to make ads, or look at the ad library first?")];
    return null;
  },
  resolve: (id): FrameArtifact | null => {
    const live = liveCreativesArtifact(id); if (live) return live;
    const [k, v] = id.split(":");
    switch (k) {
      case "make": return { id, label: t("Make ads"), icon: RiImageLine, content: <MakeAds key={id} variant={v} />, wide: true, bleed: true };
      case "variants": return { id, label: t("Ad variants"), icon: RiCheckboxMultipleLine, content: <AdVariants key={id} variant={v} />, wide: true };
      case "recreate": return { id, label: t("Recreate"), icon: RiFilmLine, content: <Recreate key={id} variant={v} />, wide: true, bleed: true };
      case "editor": return { id, label: t("Short video"), icon: RiMovieLine, content: <VideoEditor key={id} variant={v} />, wide: true, bleed: true };
      case "presenter": return { id, label: t("Presenter"), icon: RiUserVoiceLine, content: <Presenter key={id} variant={v} />, wide: true };
      case "video": return { id, label: t("Video"), icon: RiVideoLine, content: <VideoView key={id} />, wide: true };
      case "webinar": return { id, label: t("Webinar clips"), icon: RiVideoLine, content: <Webinar key={id} variant={v} />, wide: true };
      case "approved": return { id, label: t("Approved"), icon: RiCheckboxMultipleLine, content: <ApprovedView key={id} variant={v} />, wide: true };
      // "adlib", not "library": the frame's Library owns that id (the ad library was hidden behind it).
      case "adlib": return { id, label: t("Ad library"), icon: RiLayoutMasonryLine, content: <AdLibrary key={id} variant={v} />, wide: true, bleed: true };
      case "swipe": return { id, label: t("Swipe files"), icon: RiBookmarkLine, content: <SwipeView key={id} variant={v} />, wide: true, bleed: true };
      case "infographic": return { id, label: t("Carousel"), icon: RiSlideshowLine, content: <InfographicView key={id} variant={v} />, wide: true };
      case "styles": return { id, label: t("Our styles"), icon: RiPaletteLine, content: <StylesView key={id} variant={v} />, wide: true };
      default: return null;
    }
  },
  profile: <CreativesProfile />,
};

// ------------------------------------------------------------------ every state
const S = (id: string, flow: string, title: string, msgs: MMsg[] = [], o: Partial<MScene> = {}): MScene => ({ id, flow, title, msgs, greeting: "short", ...o });
const vids = <div className="grid grid-cols-3 gap-2 sm:max-w-[300px]">{["/video/fx/headline-slam.jpg", "/video/fx/k-behind.jpg", "/video/fx/count-up.jpg"].map((i, n) => <Frame key={i} img={i} caption={["Renewals don't", "Your calendar", "$84K found"][n]} small />)}</div>;

export const SCENES: MScene[] = [
  // frame + shared
  S("new-chat", "Frame", "New chat: one question and 3 quiet suggestions", [], { greeting: "fresh" }),
  S("profile", "Frame", "Agent profile", [], { profile: true }),
  S("work", "Frame", "Work (Creatives)", [], { open: ["work"], dark: true }),
  S("work-empty", "Frame", "CR0 empty: Nothing waiting · Make ads", [cr(undefined, <Card title="Nothing waiting."><Line>Make ads from the library, your site or your words.</Line><div className="pt-2"><Primary label="Make ads" price="$0.01 a picture" onClick={runFlow(C, "ads")} /></div></Card>)], { open: ["work:empty"], row: { needs: 0, running: 0 } }),
  S("flows", "Frame", "Flows panel at full width", [], { open: ["flows"], x: true }),
  S("offline", "Frame", "Offline: composer disabled", [], { offline: true, greeting: "full" }),
  S("approve-card", "CR0 What's waiting", "Approve 3 draft ads (undo 10 s after Approve)", [cr(undefined, ApproveCard(), "needs")], { dark: true }),
  S("wallet-empty", "Shared states", "Wallet empty: spend card (Add money · fal key · Make 4 instead)", [you("Make 10 pictures"), cr(undefined, <WalletCard />, "stopped")]),
  S("key-failed", "Shared states", "Own key failed", [cr(undefined, <Ask title="Your fal key was refused" line="fal said: invalid key. Nothing was charged." primary={{ label: "Paste a new key" }} secondary={{ label: "Pay from wallet instead ($0.10)", result: "Making 10 pictures from your wallet" }} />, "stopped")]),
  S("ai-not-connected", "Shared states", "AI not connected: ideas and words wait", [cr(undefined, <AiConnect title="Connect your AI to write 5 ad ideas" line="Pictures don't need it; ideas and words do." later="5 ad ideas waiting for your AI" />)]),
  S("job-stopped", "Shared states", "Job stopped (durable): Make the other 2", [cr(undefined, <StopCard job="6 pictures for SOC 2 in a day" reason="It stopped before it finished (3 of 5 pictures made)." fix="Make the other 2" fixPrice="$0.02" />, "stopped")], { open: ["make:stopped"], x: true }),
  S("brand-check", "Shared states", "Brand not checked: once, before the first paid make", [you("Make ads for SOC 2 in a day"), cr("Before the first paid picture:", BrandCard(), "needs")]),
  S("teammate-ask", "Shared states", "Ask a teammate: waiting for Marcus", [cr(undefined, ApproveCard({ state: "waiting" }), "waiting")]),
  S("teammate-edit", "Shared states", "Teammate (edit only): Send to Jordan to approve", [cr(undefined, ApproveCard({ editor: true }))], { role: "editor" }),
  S("teammate-view", "Shared states", "Teammate (view only): read-only", [cr(undefined, ApproveCard({ state: "readonly" }))], { role: "viewer" }),
  S("refresh", "Shared states", "Refresh / back: the maker reopens on its step", [cr("Picking up where you were: pictures are made.", MakeStrip(3, "Step 4 of 4 · You approve"))], { open: ["make:pictures"], x: true }),
  S("phone-approve", "Shared states", "Phone: approve card with 4 thumbs (large views read-only)", [cr(undefined, <Ask title="Approve 4 pictures · Clause library launch" primary={{ label: "Approve 4" }} secondary={{ label: "Not now" }}><PicsGrid from={2} to={6} /></Ask>, "needs")]),

  // CR1 set up
  S("setup-spend", "CR1 Set up Creatives", "Spend card: pay from wallet or your fal / Higgsfield key", [cr(undefined, SpendPics())]),
  S("key-checking", "CR1 Set up Creatives", "Loading: checking your key", [you("Use my fal key"), cr(undefined, <Card title="Checking your key…"><Progress line="Checking with fal · free" value={1} max={2} /></Card>, "thinking")]),
  S("key-saved", "CR1 Set up Creatives", "Done: fal key saved · …3f9a", [cr(undefined, <Card title="fal key saved"><Done>…3f9a · pictures now cost $0 from your wallet</Done></Card>, "done")], { profile: true }),
  S("key-wrong", "CR1 Set up Creatives", "Failed: fal didn't accept that key", [cr(undefined, <Ask title="fal didn't accept that key" primary={{ label: "Paste it again" }} secondary={{ label: "Get a key", result: "Opens fal.ai" }} />, "stopped")]),
  S("who-pays-empty", "CR1 Set up Creatives", "Empty: wallet is the default (profile › Who pays)", [], { profile: true }),

  // CR2 make ads
  S("make-asked", "CR2 Make ads", "Chat opens the maker: Start (4 tiles)", [you("Make ads for SOC 2 in a day"), cr("Making ads for SOC 2 in a day. I'll open the maker; pick how to start.", MakeStrip(0, "Step 1 of 4 · Start"))], { open: ["make"], x: true, dark: true }),
  S("make-start-panel", "CR2 Make ads", "Maker beside the chat (not expanded)", [cr(undefined, MakeStrip(0, "Step 1 of 4 · Start"))], { open: ["make"] }),
  S("make-library", "CR2 Make ads", "Start: like an ad from the library (layout and feel only)", [you("Make one like this"), cr(undefined, MakeStrip(0, "Step 1 of 4 · Start · from the ad library"))], { open: ["make:library"], x: true }),
  S("make-words", "CR2 Make ads", "Start: from my words", [cr(undefined, MakeStrip(0, "Step 1 of 4 · Start · from your words"))], { open: ["make:words"], x: true }),
  S("make-set", "CR2 Make ads", "Start: one message, every size", [cr(undefined, MakeStrip(0, "Step 1 of 4 · Start · every size"))], { open: ["make:set"], x: true }),
  S("make-research-spend", "CR2 Make ads", "Spend card: research fernway.io + 3 competitors · $0.03", [cr(undefined, <Spend title="Research fernway.io + 3 competitors" price="$0.03" line="Buyers' words from reviews and competitors' live ads (ironclad.com, linksquares.com, spotdraft.com)" primary="Read them" running="Reading fernway.io and 3 competitors' live ads · about 20 s" />)]),
  S("make-research", "CR2 Make ads", "Running: reading your site and competitors' ads", [cr(undefined, MakeStrip(0, "Reading fernway.io and 3 competitors' live ads · about 20 s…"), "thinking")], { open: ["make:research"], x: true }),
  S("make-research-failed", "CR2 Make ads", "Failed: research site didn't answer", [cr(undefined, <StopCard job="research for SOC 2 in a day" reason="fernway.io didn't answer. Start from your words instead, or try again." fix="Try again" fixPrice="$0.02" alt="Start from my words" />, "stopped")], { open: ["make:research-failed"], x: true }),
  S("make-ideas", "CR2 Make ads", "Waiting on you: approve ideas (review 1)", [cr("5 ideas from buyers' words and competitors' live ads. Approve the ones to make.", <Ask title="Approve ideas: 5 ideas, 3 approved" primary={{ label: "Approve 3 ideas" }} secondary={{ label: "Open", open: "make:ideas", expand: true }} />, "needs")], { open: ["make:ideas"], x: true }),
  S("make-ideas-noai", "CR2 Make ads", "AI not connected at Ideas (library and words still work)", [cr(undefined, <AiConnect title="Connect your AI to write 5 ad ideas" line="Pictures don't need it; ideas and words do." later="5 ad ideas waiting for your AI" />)], { open: ["make:ideas-noai"], x: true }),
  S("make-spend", "CR2 Make ads", "Spend card: Make 6 pictures · $0.06", [cr("3 ideas approved.", SpendPics(), "needs")], { open: ["make:ideas-done"], x: true }),
  S("make-running", "CR2 Make ads", "Running: making 6 pictures · 2 of 6", [cr(undefined, MakeStrip(2, "Making 6 pictures · 2 of 6 · about 30 s each…"), "thinking")], { open: ["make:running"], x: true }),
  S("make-pictures", "CR2 Make ads", "Pictures with checks (review 2)", [cr("6 pictures made and checked. One failed the spelling check.", ApproveCard(), "needs")], { open: ["make:pictures"], x: true, dark: true }),
  S("make-spelling", "CR2 Make ads", "Failed: spelling check on a picture", [cr("One picture failed the spelling check (“Complience”).", <Ask title="Make it again" primary={{ label: "Make it again", price: "$0.01" }} />, "needs")], { open: ["make:pictures"], x: true }),
  S("make-model-failed", "CR2 Make ads", "Failed: the picture maker didn't answer (backup named)", [cr(undefined, <StopCard job="2 of 6 pictures" reason="The picture maker (GPT Image) didn't answer. The backup (Seedream) costs $0.03." fix="Try again" fixPrice="$0.02" alt="Use the backup" altPrice="$0.03" />, "stopped")], { open: ["make:model-failed"], x: true }),
  S("make-rate-cap", "CR2 Make ads", "Rate cap: 40 pictures this hour", [cr("That's 40 pictures this hour. More in 12 minutes.", undefined, "waiting")], { open: ["make:rate-cap"], x: true }),
  S("make-edit-chat", "CR2 Make ads", "Chat drives the maker: “make the headline shorter on #3”", [you("Make the headline shorter on #3"), ...[cr("Done on #3: the headline is now “SOC 2 in a day.” Remade for $0.01.")]], { open: ["make:pictures"] }),
  S("make-waiting", "CR2 Make ads", "Waiting on Marcus to approve 3 pictures", [cr(undefined, ApproveCard({ state: "waiting" }), "waiting")], { open: ["make:waiting"], x: true }),
  S("make-approved", "CR2 Make ads", "Done: 3 approved · Upload paused to Meta (Ads) · landing page", [cr("3 approved. They're in Approved creatives.", <Ask title="3 approved · SOC 2 in a day" line="Audience and budget are set in Ads; nothing spends until you start it there." primary={{ label: "Upload paused to Meta", result: "Sent to Ads · it asks for the ad set" }} secondary={{ label: "Make a landing page" }} third={{ label: "Download all" }} />, "done")], { open: ["make:approved"], x: true }),
  S("variants", "CR2 Make ads", "Ad variants: sizes, versions, checks, recipe", [], { open: ["variants"] }),
  S("make-phone", "CR2 Make ads", "Phone: start + approve only (Edit on a bigger screen)", [cr(undefined, MakeStrip(3, "Step 4 of 4 · You approve"))], { open: ["make:pictures"] }),

  // CR4 recreate
  S("recreate-empty", "CR4 Recreate a video ad", "Empty: pick a video ad in the library", [you("Recreate a video ad"), cr("Pick a video ad in the Ad library to copy its shots.", <Ask title="Recreate a video ad" primary={{ label: "Open Ad library", open: "adlib", expand: true }} />)]),
  S("recreate-card", "CR4 Recreate a video ad", "Card: product · what it's about · button · website", [you("Recreate this ad"), ...creativesSpec.start("recreate")]),
  S("recreate-reading", "CR4 Recreate a video ad", "Loading: reading the reference ad's shots", [cr("Reading the reference ad's shots…", undefined, "thinking")], { open: ["recreate:reading"], x: true }),
  S("recreate-storyboard", "CR4 Recreate a video ad", "Storyboard beside the reference + spend", [cr("Your AI wrote the storyboard in the reference's rhythm.", <Spend title="Shoot 5 AI shots" price="$3.60" line="3 AI shots at 480p (Seedance, $0.12 a second), 2 graphics free, voice-over (ElevenLabs). Final upscaled to 1080×1920." primary="Shoot 5 AI shots" running="Shooting 5 AI shots · 2 of 5 · about 3 min each" />, "needs")], { open: ["recreate"], x: true, dark: true }),
  S("recreate-shooting", "CR4 Recreate a video ad", "Running: shooting 5 AI shots · 2 of 5", [cr(undefined, <FlowCard name="Recreate · 38 documents" steps={flow("recreate").steps} at={1} line="Shooting 5 AI shots · 2 of 5 · about 3 min each…" />, "thinking")], { open: ["recreate:shooting"], x: true }),
  S("recreate-takes", "CR4 Recreate a video ad", "Waiting on you: pick a take for shot 3", [cr(undefined, <PickOne title="Pick a take for shot 3 (2 takes)" options={[{ label: "Take 1", sub: "Calm push-in" }, { label: "Take 2", sub: "Faster, closer" }]} />, "needs")], { open: ["recreate:takes"], x: true }),
  S("recreate-check", "CR4 Recreate a video ad", "Check: side by side → Approve this ad", [cr(undefined, <Ask title="Approve this ad" line="18 s · 1080×1920 · side by side with the reference" primary={{ label: "Approve this ad" }} secondary={{ label: "Open", open: "recreate:check", expand: true }} />, "needs")], { open: ["recreate:check"], x: true }),
  S("recreate-shot-failed", "CR4 Recreate a video ad", "Failed: shot 4 refused", [cr(undefined, <StopCard job="shot 4" reason="Shot 4 didn't make (the video model refused the prompt)." fix="Redo shot 4" fixPrice="$0.72" />, "stopped")], { open: ["recreate:shot-failed"], x: true }),
  S("recreate-upload-failed", "CR4 Recreate a video ad", "Failed: clip over 125 s", [cr("Your clip is over 125 s. Trim it and upload again.", undefined, "stopped")], { open: ["recreate:upload-failed"], x: true }),
  S("recreate-done", "CR4 Recreate a video ad", "Done: approved · 18 s · 1080×1920", [cr("Approved · 18 s · 1080×1920.", undefined, "done")], { open: ["recreate:approved"], x: true }),

  // CR6 presenter
  S("presenter-empty", "CR6 Presenter video", "Empty: no presenters yet", [you("Presenter video for SOC 2")], { open: ["presenter:empty"] }),
  S("presenter-pick", "CR6 Presenter video", "Pick a presenter", [you("Make a presenter video for SOC 2"), ...creativesSpec.start("presenter")]),
  S("presenter-script", "CR6 Presenter video", "Script with live cost → Make the video · $3.10", [cr("Script ready. It costs $3.10; you pay what it costs.", <Spend title="Make the video · Maya" price="$3.10" line="58 words · about 23 s · Hailuo face, ElevenLabs voice · 5–10 min" primary="Make the video" running="Filming · voice done · 3 of 6 pieces · about 6 min left" />, "needs")], { open: ["presenter"] }),
  S("presenter-consent", "CR6 Presenter video", "Consent missing: Make disabled", [], { open: ["presenter:consent"] }),
  S("presenter-filming", "CR6 Presenter video", "Running: filming · 3 of 6 pieces", [cr(undefined, <Card title="Filming…"><Progress line="Filming · voice done · 3 of 6 pieces · about 6 min left" value={3} max={6} /></Card>, "thinking")], { open: ["presenter:filming"] }),
  S("presenter-ready", "CR6 Presenter video", "Waiting on you: Approve video · Download · Delete", [cr(undefined, <Ask title="Your video is ready" primary={{ label: "Approve video" }} secondary={{ label: "Download" }} third={{ label: "Delete", result: "Deleted · Undo" }} />, "needs")], { open: ["presenter:ready"] }),
  S("presenter-word-check", "CR6 Presenter video", "Failed: word check (one retake done)", [cr(undefined, <Ask title="Two words came out unclear (“indemnity”)" line="One retake done; still unclear." primary={{ label: "Make it again", price: "$3.10" }} secondary={{ label: "Approve anyway" }} />, "stopped")], { open: ["presenter:word-check"] }),
  S("presenter-done", "CR6 Presenter video", "Done: approved · in Approved creatives", [cr("Approved · in Approved creatives.", undefined, "done")], { open: ["presenter:approved"] }),

  // CR7 short video
  S("short-look", "CR7 Short video from my clip", "Pick one: how it should look", [you("Make a short video from my clip"), ...creativesSpec.start("short")], { open: ["editor:look"], x: true }),
  S("short-empty", "CR7 Short video from my clip", "Empty: upload a vertical clip", [], { open: ["editor:empty"], x: true }),
  S("short-reel", "CR7 Short video from my clip", "Like a reel I love: read the reel · $0.0015", [cr(undefined, <Ask title="Read this reel" meta="$0.0015" line="instagram.com/reel/C9x… · cuts, captions, pace" primary={{ label: "Read the reel", price: "$0.0015" }} />)]),
  S("short-uploading", "CR7 Short video from my clip", "Loading: uploading 48 MB of 120 MB", [], { open: ["editor:uploading"], x: true }),
  S("short-landscape", "CR7 Short video from my clip", "Failed: landscape clip (Use it anyway)", [cr(undefined, <Ask title="This clip is landscape" line="Vertical works best." primary={{ label: "Use it anyway" }} secondary={{ label: "Upload another" }} />, "stopped")], { open: ["editor:landscape"], x: true }),
  S("short-edited", "CR7 Short video from my clip", "Failed: clip already edited", [cr("This clip looks already edited (cuts and captions found).", undefined, "stopped")], { open: ["editor:edited"], x: true }),
  S("short-planning", "CR7 Short video from my clip", "Running: Claude is planning your video (~5 min)", [cr("Claude is planning your video · about 5 min · you can leave.", undefined, "thinking")], { open: ["editor:planning"], x: true }),
  S("short-noai", "CR7 Short video from my clip", "AI not connected: planning needs your Claude", [cr(undefined, <AiConnect title="Connect Claude to plan your video" line="Planning every moment runs on your Claude, on your plan." later="1 video waiting for your AI" />)]),
  S("short-hook", "CR7 Short video from my clip", "Waiting on you: pick a hook (3 options)", [cr(undefined, <Ask title="Pick a hook (3 options)" primary={{ label: "Open the storyboard", open: "editor:hook", expand: true }}>{vids}</Ask>, "needs")], { open: ["editor:hook"], x: true }),
  S("short-storyboard", "CR7 Short video from my clip", "Storyboard ready · Looks right · next", [cr(undefined, <Ask title="Storyboard ready" line="7 moments · 42 s" primary={{ label: "Looks right · next" }} />, "needs")], { open: ["editor:storyboard"], x: true, dark: true }),
  S("short-edit", "CR7 Short video from my clip", "Edit: moments, effect, captions, sound, script", [], { open: ["editor:edit"], x: true, dark: true }),
  S("short-making", "CR7 Short video from my clip", "Running: making your video · about 3 min", [cr(undefined, <Card title="Making your video…"><Progress line="About 3 min · $0.08" value={1} max={3} /></Card>, "thinking")], { open: ["editor:making"], x: true }),
  S("short-render-failed", "CR7 Short video from my clip", "Failed: the video didn't finish", [cr(undefined, <StopCard job="Renewals in 42 seconds" reason="The video didn't finish. Nothing was lost." fix="Make it again" fixPrice="$0.08" />, "stopped")], { open: ["editor:render-failed"], x: true }),
  S("short-done", "CR7 Short video from my clip", "Done: your video is ready (Video artifact)", [cr("Your video is ready · 42 s.", <Ask title="Renewals in 42 seconds" primary={{ label: "Download" }} secondary={{ label: "Send to my phone", result: "Sent to your phone" }} />, "done")], { open: ["video"] }),

  // CR8 webinar
  S("webinar-locked", "CR8 Webinar clips", "Locked: Request access", [you("Make clips from our webinar"), cr(undefined, <LockedCard name="Webinar clips" line="Upload a webinar and get 4–8 short clips with captions." />, "off")], { open: ["webinar:locked"] }),
  S("webinar-empty", "CR8 Webinar clips", "Empty: upload a recording", [], { open: ["webinar:empty"] }),
  S("webinar-running", "CR8 Webinar clips", "Running: finding the best moments", [cr("Finding the best moments · about 8 min for a 1-hour webinar.", undefined, "thinking")], { open: ["webinar:running"] }),
  S("webinar-candidates", "CR8 Webinar clips", "Waiting on you: 12 candidates, keep / drop / trim", [cr(undefined, <Ask title="12 candidate clips" line="Keep the ones you like." primary={{ label: "Open", open: "webinar" }} />, "needs")], { open: ["webinar"] }),
  S("webinar-done", "CR8 Webinar clips", "Done: 4 clips made", [cr("4 clips made · in Approved creatives.", undefined, "done")], { open: ["webinar:done"] }),
  S("webinar-failed", "CR8 Webinar clips", "Failed: no speech found", [cr("We couldn't find speech in this file. Is the sound on?", undefined, "stopped")], { open: ["webinar:failed"] }),

  // CR5 / CR9 / CR10
  S("approved", "CR5 Approved creatives", "Approved creatives: filter by kind and channel", [], { open: ["approved"], dark: true }),
  S("approved-x", "CR5 Approved creatives", "Approved creatives at full width", [], { open: ["approved"], x: true }),
  S("approved-empty", "CR5 Approved creatives", "Empty: nothing approved yet", [], { open: ["approved:empty"] }),
  S("approved-loading", "CR5 Approved creatives", "Loading: wall skeleton", [], { open: ["approved:loading"] }),
  S("approved-huge", "CR5 Approved creatives", "Huge: 40 then Show 40 more", [], { open: ["approved:huge"], x: true }),
  S("library", "CR9 Ad library", "Ad library: rail, filters, masonry (Picked by Understory)", [cr("1,067 LinkedIn ads from 92 B2B companies, by funnel stage.")], { open: ["adlib"], x: true, dark: true }),
  S("library-panel", "CR9 Ad library", "Ad library beside the chat", [], { open: ["adlib"] }),
  S("library-full", "CR9 Ad library", "Full view: tags, Make one like this, Save, ←/→", [], { open: ["adlib:full"], x: true }),
  S("library-loading", "CR9 Ad library", "Loading: wall skeleton", [], { open: ["adlib:loading"], x: true }),
  S("swipe", "CR10 Swipe files", "Swipe files: boards, filters, wall", [], { open: ["swipe"], x: true, dark: true }),
  S("swipe-full", "CR10 Swipe files", "Full view: tags, why it works, Use it", [], { open: ["swipe:full"], x: true }),
  S("swipe-empty", "CR10 Swipe files", "Empty: paste a screenshot · extension pending", [cr(undefined, <Ask title="Chrome extension" line="It's in the store's review." primary={{ label: "Tell me when it's ready", result: "We'll tell you" }} />)], { open: ["swipe:empty"] }),
  S("swipe-x-import", "CR10 Swipe files", "Waiting on you: Import 312 X bookmarks · $0.32", [cr(undefined, <Ask title="Import 312 bookmarks" meta="$0.32" line="$0.10 per 100 posts · daily sync stays off" primary={{ label: "Import", price: "$0.32", result: "Importing 312 X bookmarks" }} />, "needs")]),
  S("swipe-importing", "CR10 Swipe files", "Running: importing 120 of 312", [], { open: ["swipe:importing"], x: true }),
  S("swipe-saved", "CR10 Swipe files", "Done: saved to Board “Hooks”", [cr("Saved to Board “Hooks” · tagged: big number, social proof.", undefined, "done")], { open: ["swipe:saved"], x: true }),
  S("swipe-save-failed", "CR10 Swipe files", "Failed: picture over 5 MB", [], { open: ["swipe:save-failed"], x: true }),
  S("swipe-x-signed-out", "CR10 Swipe files", "Failed: X signed us out", [], { open: ["swipe:x-signed-out"], x: true }),

  // CR11 / CR12
  S("carousel-spend", "CR11 Infographic or carousel", "Spend card: 10-slide carousel · $0.28 · 10–15 min", [you("Make a carousel"), ...creativesSpec.start("carousel")]),
  S("carousel-running", "CR11 Infographic or carousel", "Running: making slide 4 of 10", [cr(undefined, <Card title="Making slide 4 of 10"><Progress line="About 8 min left · survives releases" value={4} max={10} /></Card>, "thinking")], { open: ["infographic:running"] }),
  S("carousel-ready", "CR11 Infographic or carousel", "Done: slides · Not on LinkedIn yet · Post on LinkedIn", [cr("10 slides, checked.", <Ask title="5 clauses to check before a contract renews" meta="10 slides" primary={{ label: "Post on LinkedIn", result: "Opened a LinkedIn post with these slides" }} secondary={{ label: "Open", open: "infographic" }}><SlideStrip size={84} max={5} /></Ask>, "needs")], { open: ["infographic"], dark: true }),
  S("carousel-x", "CR11 Infographic or carousel", "Carousel at full width", [], { open: ["infographic"], x: true }),
  S("carousel-drafted", "CR11 Infographic or carousel", "Post drafted, not posted", [], { open: ["infographic:drafted"] }),
  S("carousel-scheduled", "CR11 Infographic or carousel", "Done: posts Tue 8:30 AM · Open the post", [], { open: ["infographic:scheduled"] }),
  S("carousel-posted", "CR11 Infographic or carousel", "Done: posted on LinkedIn", [], { open: ["infographic:posted"] }),
  S("carousel-name", "CR11 Infographic or carousel", "Failed: a name on slide 3 (remade once)", [cr(undefined, <StopCard job="slide 3" reason="Slide 3 shows a name. It was made again once and still does." fix="Make slide 3 again" fixPrice="$0.03" />, "stopped")], { open: ["infographic:name"] }),
  S("carousel-stopped", "CR11 Infographic or carousel", "Failed: stopped at 6 of 10", [cr(undefined, <StopCard job="carousel: 5 clauses to check" reason="It stopped before it finished (6 of 10). Nothing was charged for the unfinished part." fix="Make it again" fixPrice="$0.28" />, "stopped")], { open: ["infographic:stopped"] }),
  S("carousel-unchecked", "CR11 Infographic or carousel", "Brand look not checked (never “Checked”)", [], { open: ["infographic:unchecked"] }),
  S("infographic-spend", "CR11 Infographic or carousel", "Infographic spend card · $0.04", [you("Make an infographic"), ...creativesSpec.start("infographic")]),
  S("styles", "CR12 Saved styles", "Our styles: main first, Make main · Use · Remove", [], { open: ["styles"] }),
  S("styles-empty", "CR12 Saved styles", "Empty: no saved style yet", [], { open: ["styles:empty"] }),
  S("styles-sample-failed", "CR12 Saved styles", "Failed: sample didn't draw", [], { open: ["styles:sample-failed"] }),
  S("library-make", "CR9 Ad library", "Make one like this → the maker opens on the library start", [cr("Copying its layout and feel, never their words.", <div className="w-40"><LibAt i={3} /></div>)], { open: ["make:library"], x: true }),
];

creativesSpec.scenes = SCENES;

// Shared patterns: Library items, tools and typed asks.
registerCreatives(FLOWS);
