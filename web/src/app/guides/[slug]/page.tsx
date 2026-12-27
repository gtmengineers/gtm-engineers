// Step-by-step guides for connecting accounts. Public, so a customer's own Claude (or a teammate
// without a login) can read and follow them. Each guide: what you need, numbered steps, what to paste back, how to undo.
import { notFound } from "next/navigation";
import Link from "next/link";
import { Wordmark } from "@/components/tool-logo";
import { walletOn } from "@/lib/mode";

type Step = { title: string; body: string[] };
const MCP_URL = `${(process.env.APP_URL ?? process.env.NEXT_PUBLIC_APP_URL ?? "http://localhost:3300").replace(/\/$/, "")}/api/mcp`;
type Guide = { title: string; lede: string; need: string[]; steps: Step[]; safe: string[]; minutes: number };

const GUIDES: Record<string, Guide> = {
  "meta-ads-key": {
    title: "Get your Meta ads key",
    lede: "A key from your own Meta Business account lets GTM Engineers upload ads to your ad account, paused. You turn them on. It takes about 10 minutes, once.",
    minutes: 10,
    need: [
      "Admin access to your Meta Business account (business.facebook.com).",
      "Your ad account and Facebook Page inside that business.",
    ],
    steps: [
      { title: "Make an app (once)", body: [
        "Go to developers.facebook.com → My Apps → Create app.",
        "Pick “Other”, then “Business”. Name it “GTM Engineers ads” and connect it to your business.",
        "Meta ties every key to an app. Only your business uses this one, so it needs no review.",
      ] },
      { title: "Add a system user", body: [
        "Open business.facebook.com/settings → Users → System users → Add.",
        "Name it “GTM Engineers” and give it the Admin role.",
      ] },
      { title: "Give it your ad account, Page and app", body: [
        "On the system user, click Assign assets.",
        "Ad accounts: pick your ad account and switch on “Manage campaigns” (or full control).",
        "Pages: pick your Page and switch on “Create ads”.",
        "Apps: pick “GTM Engineers ads” and switch on “Develop app”.",
      ] },
      { title: "Generate the key", body: [
        "On the system user, click Generate new token and pick “GTM Engineers ads”.",
        "Expiration: Never.",
        "Tick ads_management, ads_read, business_management, pages_show_list and pages_read_engagement.",
        "Click Generate and copy the key. It starts with EAA, and Meta shows it only once.",
      ] },
      { title: "Paste it into GTM Engineers", body: [
        "In GTM Engineers: Connections → Publish ads → Meta Ads → paste the key → Check and save key.",
        "Pick your ad account, Page and Pixel, and set a daily cap. Our agents never set a daily budget above it.",
      ] },
    ],
    safe: [
      "The key is kept encrypted; only its last four characters are ever shown.",
      "Ads go up paused. Turning one on always waits for you or another approver.",
      "Your numbers (spend, leads) come from the reporting sync, not this key, so it never runs into Meta's limits.",
      "To stop it: Disconnect in Connections, or in Meta Business Settings → System users → Revoke tokens.",
    ],
  },
  // The customer's own AI: how to connect it and what it can and can't do. Public so the AI can read it too.
  "use-with-your-ai": {
    title: "Use GTM Engineers from your AI",
    lede: "Claude Code, Cursor or ChatGPT can do your go-to-market work in GTM Engineers: research, plans, drafts, lists and accounts. Everything it makes waits for your review.",
    minutes: 2,
    need: [
      "A GTM Engineers account (an owner or admin connects first).",
      `This address: ${MCP_URL}`,
    ],
    steps: [
      { title: "Claude Code", body: [`Run: claude mcp add --transport http gtm-engineers ${MCP_URL}`, "Then run /mcp, pick gtm-engineers and sign in once.", "Optional: install the GTM Engineers plugin for the step-by-step skills (Settings › Your AI)."] },
      { title: "Cursor", body: ["Settings → MCP → Add, paste:", `{ "mcpServers": { "gtm-engineers": { "url": "${MCP_URL}" } } }`, "Then click Sign in."] },
      { title: "ChatGPT", body: ["Settings → Connectors → Create, paste the address above, then sign in."] },
      { title: "Start", body: ["Ask: “What's my GTM Engineers status?” It checks your AI writer, connected tools and wallet.", "Then ask for the work: “Set up my company from our website”, “Plan 5 blog posts and write the first”, “Draft this week's LinkedIn posts”, “Build a list of 50 accounts that fit our ICP”, “What's waiting for me?”"] },
      { title: "What it can do", body: [
        "Company: details, ideal customer, competitors, which agents are on.",
        "Search: keyword research, the content plan, briefs from the top results, drafts scored and checked.",
        "Social and Newsletter: LinkedIn posts and issues in your voice.",
        "Outbound: tables, company and people search, enrichment, plays tested on a few records.",
        "ABM: target accounts, their buying signals and committees, page versions written for an account or industry.",
        "Creatives: ad research, ideas and pictures (from ideas you approved). Meta ads uploaded paused.",
        "PR: finding journalists, story ideas, pitches with an opening for each journalist. Your results warehouse (read-only).",
      ] },
    ],
    safe: [
      "It never publishes, posts, sends, approves or turns anything on. Drafts and plans wait in your review; anything that needs your yes shows on your Home.",
      walletOn() ? "Paid data is charged at cost from your wallet, and each tool says its cost. Tell it a budget, or it asks first." : "Paid data is billed at cost to your own account, and each tool says its cost. Tell it a budget, or it asks first.",
      "It signs in as you and can do only what your role allows. Disconnect it any time in Settings › Your AI; every action it takes is listed there.",
    ],
  },
};

export function generateStaticParams() { return Object.keys(GUIDES).map((slug) => ({ slug })); }
export async function generateMetadata({ params }: { params: Promise<{ slug: string }> }) {
  const g = GUIDES[(await params).slug]; return { title: g ? `${g.title} · GTM Engineers` : "Guide · GTM Engineers" };
}

export default async function GuidePage({ params }: { params: Promise<{ slug: string }> }) {
  const g = GUIDES[(await params).slug]; if (!g) notFound();
  return (
    <main className="obd authpage" style={{ maxWidth: 720 }}>
      <div className="obdtop"><Link href="/"><Wordmark size={24} /></Link></div>
      <h1>{g.title}</h1>
      <p className="dim">{g.lede}</p>
      <p className="small dim">About {g.minutes} minutes · Working with Claude? Paste this page&apos;s address into it and say “walk me through this”.</p>
      <h2 className="small" style={{ marginTop: 20 }}>You need</h2>
      <ul className="small">{g.need.map((x) => <li key={x}>{x}</li>)}</ul>
      <ol style={{ display: "flex", flexDirection: "column", gap: 14, paddingLeft: 20 }}>
        {g.steps.map((s) => (
          <li key={s.title}><b>{s.title}</b>
            <ul className="small" style={{ marginTop: 4 }}>{s.body.map((b) => <li key={b}>{b}</li>)}</ul>
          </li>
        ))}
      </ol>
      <h2 className="small" style={{ marginTop: 20 }}>Is it safe?</h2>
      <ul className="small">{g.safe.map((x) => <li key={x}>{x}</li>)}</ul>
    </main>
  );
}
