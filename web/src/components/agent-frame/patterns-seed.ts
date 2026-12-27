// What the frame registers with the shared patterns on demo data: Library items,
// data tools and typed phrases. Each agent's builder moves its own entries into its folder when it adopts the
// patterns; until then these keep the Library, Flows › Tools and "Did you mean" full. Phase A demo data for Fernway.
import { addIntents, addLibraryItems, addTools } from "@/components/agent-ui/kit";
// Outbound, ABM and Search register their own Library items, tools and typed asks (moved out of this file, 7 Dec).
import "@/components/agent-outbound/patterns";
import "@/components/agent-abm/patterns";
import "@/components/agent-search/patterns";
import "./chief-views";
import { AGENTS, flowById } from "./registry";
import { runFlowAnywhere } from "./flows-library";
import { setFlowHelp } from "@/components/agent-ui/kit";
import { walletOn } from "@/lib/mode";

/** The agent whose page this is ("/agent/abm" → abm; "/agent" → chief). */
const currentAgent = () => window.location.pathname.split("/")[2] || "chief";
// "Do it for me" starts a flow exactly like the Flows library's Run: on its own agent's page it sends
// "agent:run-flow"; from anywhere else it opens /agent/<agent>?run=<flow>. Every flow intent, whoever registered it
// (flow:<agent>.<flow>, ob:<flow>, abm:<flow>, search:flow:<flow>), gets it, plus steps naming the real buttons.
setFlowHelp((i) => {
  const m = i.id.match(/^flow:(\w+)\.(.+)$/) ?? i.id.match(/^(ob|abm):(?!tool:|lib-)(.+)$/) ?? i.id.match(/^(search):flow:(.+)$/);
  if (!m) return undefined;
  const agent = m[1] === "ob" ? "outbound" : m[1]!;
  const f = flowById(`${agent}.${m[2]}`);
  if (!f) return undefined;
  const a = AGENTS.find((x) => x.key === agent);
  return {
    doIt: () => runFlowAnywhere(f, currentAgent()),
    steps: [`Open ${a?.name ?? agent} in the sidebar.`, `Press Flows (the store button), find ${a?.short ?? a?.name ?? agent} and pick “${f.name}”, or type “${f.ask}” in its chat.`, f.price ? `It shows ${f.price} before anything is spent, and waits for your yes.` : "Anything that goes out waits for your yes."],
  };
});

const go = (artifact: string) => () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: artifact }));

addLibraryItems([
  { id: "cr-launch", kind: "Creatives", name: "Launch creatives", by: "Creatives", rows: 6, updated: "Fri", list: "frame.launchCreatives", display: "cards" },
]);

addTools([
  { id: "pr.news", agent: "pr", name: "News search", line: "Articles from the last 30 days, with the journalist", price: "$0.02 a search",
    inputs: [{ id: "q", label: "Topic", initial: "contract software" }], action: "frame.tool.news" },
]);

// Typed asks (pattern 8): every flow, tool and saved thing, with the phrases people use.
// Typed asks and the Help chat (pattern 8): every flow, tool and place, with the phrases people use and the steps.
const toAgent = (href: string) => () => { window.location.assign(href); };
const settings = (tab: string) => () => window.dispatchEvent(new CustomEvent("agent-frame:settings", { detail: tab }));
addIntents([
  ...AGENTS.filter((a) => a.key !== "outbound" && a.key !== "abm" && a.key !== "search").flatMap((a) => a.flows.map((f) => ({
    id: `flow:${f.id}`, label: f.name, agent: a.key, sub: a.name, phrases: [f.name, f.ask], go: toAgent(`${a.href}?run=${f.id.split(".")[1]}`),
    howTo: [`Open ${a.name} in the sidebar.`, `Press Flows (the store button) and pick “${f.name}”, or type “${f.ask}”.`, f.price ? `It shows ${f.price} before anything is spent; you approve it.` : "You approve each step that goes out."],
  }))),
  { id: "tool:pr.news", label: "News search", agent: "pr", sub: "Tool", phrases: ["news", "articles", "press coverage"], go: go("flows:tool:pr.news"),
    howTo: ["Open Flows › Tools.", "Pick News search and type a topic.", "Press Run; articles and journalists land in a table."] },
  // Landing pages, from any agent.
  { id: "landing:new", label: "Make a landing page", sub: "Describe it, or start from a real B2B page", phrases: ["landing page", "make a landing page", "create a landing page", "new landing page", "new page", "build a page", "page for my ad", "page for a campaign", "1:1 page"], go: go("landing:new"),
    howTo: ["Ask any agent “make a landing page”, or open Library › Pages › Landing pages.", "Describe it, paste a page you like, or pick a real B2B page and press Use this.", "Edit it, add a version per audience or a page per company, then Publish."] },
  { id: "ad-pages", label: "Pages for ad groups", agent: "ads", sub: "One structure, a landing page per ad group", phrases: ["landing page for each ad group", "pages for ad groups", "page per ad group", "landing pages for my ads", "landing pages for google ads", "pages for my campaign", "multiple landing pages"], go: go("ad-pages"),
    howTo: ["Ask Ads “make a landing page for each ad group”.", "Agree the layout, sections, button and headline once; each ad group gets its own words.", "Approve the pages, change all of them with one line, then publish: the ads link to them."] },
  { id: "ai:ask", label: "Ask the AIs", agent: "search", sub: "One question on ChatGPT, Gemini, AI Overview, Claude and Perplexity", phrases: ["ask the ais", "ask chatgpt", "ask claude", "ask perplexity", "what does chatgpt say", "what does claude say about", "does chatgpt mention us", "check one question on every ai"], go: go("ai:ask"),
    howTo: ["Open Search › AI answers › Ask the AIs.", "Type a buyer's question, pick the AIs, press Ask.", "See who each one names, whether it cites you, its sources and what it searched. Asked again within 7 days: free."] },
  { id: "landing", label: "Landing pages", sub: "Every page, live and draft", phrases: ["landing pages", "my landing pages", "my pages", "where are my pages"], go: go("landing"),
    howTo: ["Open Library › Pages › Landing pages.", "Each page opens with Edit, Companies, Preview as, Compare, Ads and Results."] },
  { id: "proof", label: "Proof library", sub: "Case studies, ebooks, white papers", phrases: ["proof", "case studies", "ebook", "ebooks", "white paper", "customer stories", "testimonials"], go: go("proof"),
    howTo: ["Open Company › Proof and press Open proof library, or ask for “proof library”.", "Import from your site, paste a customer story link, or add one.", "An ebook opens in its editor: chapters and an edition per audience."] },
  { id: "library", label: "Library", sub: "Everything saved", phrases: ["library", "saved things", "where are my", "saved lists"], go: go("library"),
    howTo: ["Press Library in the sidebar, under Work.", "Pick a tab: Lists, Accounts, People, Keywords, Competitors and more.", "Open anything to see it as a table."] },
  // The Help chat's suggested questions, and the other places people ask for.
  { id: "help:competitors", label: "Track competitors", agent: "search", sub: "Library › Competitors", phrases: ["track competitors", "check competitors", "competitors", "competitor rankings", "how do my competitors compare"],
    go: go("library:Competitors"), doIt: () => { const f = flowById("search.competitors"); if (f) runFlowAnywhere(f, currentAgent()); },
    howTo: ["Open Library › Competitors.", "Pick a competitor to see its keywords, pages, ads and AI answers.", "To add or re-read competitors, run Search › Check competitors."] },
  { id: "help:schedules", label: "Your schedules and triggers", sub: "Library › Schedules & triggers", phrases: ["schedules", "my schedules", "scheduled jobs", "my triggers", "new trigger", "where are my schedules", "change a schedule", "pause a schedule"],
    go: go("library:Schedules & triggers"), howTo: ["Open Work and press Schedules, or Library › Schedules & triggers.", "Click a schedule to change how often and when, run it now, skip the next one or pause it.", "Triggers are listed there too: click one to change what starts it, or press New trigger."] },
  { id: "help:prompts", label: "Add many AI prompts", agent: "search", sub: "Library › AI prompts", phrases: ["add many ai prompts", "add ai prompts", "add prompts", "track prompts", "bulk prompts"],
    go: go("library:ai-prompts"), howTo: ["Open Library › AI prompts › Prompts we track.", "Press Add › Add prompts: paste one per line, upload a CSV or pick suggestions.", "Check new vs already tracked, then Add."] },
  { id: "help:invite", label: "Invite a teammate", sub: "Settings › Team", phrases: ["invite a teammate", "invite someone", "add a teammate", "add a user", "team access"],
    go: settings("team"), howTo: ["Open Settings › Team.", "Press Invite, add their email and role.", "Pick what they can approve for each agent."] },
  { id: "help:products", label: "Your products", sub: "Settings › Products", phrases: ["products", "what we sell", "add a product"], go: settings("products"),
    howTo: ["Open Settings › Products.", "Add or edit what you sell; every agent reads it."] },
  { id: "help:keys", label: "Your keys", sub: "Settings › Keys", phrases: ["api key", "keys", "replace a key", "my instantly key"], go: settings("keys"),
    howTo: ["Open Settings › Keys.", "Replace or remove a key; the old one stops working when you save."] },
  { id: "help:connections", label: "Connections", sub: "Plays › Connections", phrases: ["connections", "connect hubspot", "connect linkedin", "reconnect", "what's connected"], go: go("flows:connections"),
    howTo: ["Open Flows (the store button) › More › Connections.", "Connect or reconnect a tool; nothing posts without your yes."] },
  { id: "help:work", label: "Work", sub: "Sidebar", phrases: ["work", "what needs me", "what's running", "my to do"], go: go("work"),
    howTo: ["Press Work in the sidebar.", "Needs you comes first; Schedules shows only scheduled jobs."] },
  { id: "help:team-chat", label: "Start a team chat", sub: "+ menu", phrases: ["team chat", "group chat", "chat with my team", "new team chat"], go: go("team-chat"),
    howTo: ["Press the blue + at the top of the sidebar.", "Pick New team chat, choose people and agents, then Start chat.", "@ someone to bring them in."] },
  { id: "help:add-agent", label: "Add an agent", sub: "+ menu", phrases: ["add an agent", "new agent", "add a skill", "skill"], go: go("add-agent"),
    howTo: ["Press the blue + › Add an agent.", "Paste a skills.sh or GitHub link, or describe it.", "Check its tools on the review screen, then Add agent."] },
  { id: "help:export", label: "Export a table to CSV", sub: "Any table", phrases: ["export", "export csv", "download a list", "download csv"], go: go("library"),
    howTo: ["Open the table (Library, or any list).", "Press ⋯ at the top right › Export CSV.", "It downloads what's shown, with your filters."] },
  { id: "help:wallet", label: "Your data keys", sub: "Settings › Where data comes from", phrases: ["wallet", "budget", "add money", "spend", "how much did we spend", "data key", "api key"], go: settings("providers"),
    howTo: walletOn() ? ["Open Settings › Wallet & budgets.", "Add money or change each budget; agents stop and ask at the limit."] : ["Open Settings › Spend & budgets.", "Change each budget; agents stop and ask at the limit."] },
]);
// Every schedule the workspace knows (pattern 5) comes from the frame.schedules view (lib/data/demo/frame.ts).

// Typed asks the click-path audit found with no home: the Company pages, workspaces,
// notifications and schedules open where they live.
addIntents([
  { id: "frame:company-brain", label: "Company brain", sub: "Settings › Company profile", phrases: ["company brain", "company", "what you know about us", "company facts"], go: go("company:brain"), howTo: ["Open Settings › Company profile › Company brain.", "Check what every agent knows; change any fact."] },
  { id: "frame:brand", label: "Brand", sub: "Settings › Company profile", phrases: ["brand", "brand voice", "our brand", "logo and colours", "logo and colors"], go: go("company:brand"), howTo: ["Open Settings › Company profile › Brand."] },
  { id: "frame:icps", label: "ICPs", sub: "Settings › Company profile", phrases: ["icps", "icp", "ideal customer profile", "who we sell to"], go: go("company:icps"), howTo: ["Open Settings › Company profile › ICPs."] },
  { id: "frame:knowledge", label: "Knowledge", sub: "Settings › Company profile", phrases: ["knowledge", "company knowledge", "upload documents", "case studies"], go: go("company:knowledge"), howTo: ["Open Settings › Company profile › Knowledge, then add files or links."] },
  { id: "frame:style", label: "Style", sub: "Settings › Company profile", phrases: ["style", "writing style", "style guide"], go: go("company:style"), howTo: ["Open Settings › Company profile › Style."] },
  { id: "frame:workspaces", label: "Switch workspace", sub: "Settings › Workspaces", phrases: ["switch workspace", "workspaces", "change workspace", "other workspace"], go: settings("workspaces"), howTo: ["Press your account at the bottom of the sidebar and pick a workspace, or Settings › Workspaces."] },
  { id: "frame:notifications", label: "Notifications", sub: "Settings › Notifications", phrases: ["notifications", "weekly email", "email me", "notification settings"], go: settings("notifications"), howTo: ["Open Settings › Notifications: what reaches you, when, and the weekly email."] },
  { id: "frame:schedules", label: "Schedules & triggers", sub: "Library › Schedules & triggers", phrases: ["schedules", "what runs by itself", "scheduled jobs", "triggers", "my triggers", "when something happens"], go: go("library:Schedules & triggers"), howTo: ["Open Library › Schedules & triggers: every job that runs by itself and every trigger; click one to change it."] },
]);

// Asks that landed in the wrong agent or a "Did you mean": each goes where that job is.
const runIn = (agent: string, local: string) => () => {
  if (window.location.pathname.startsWith(`/agent/${agent}`)) window.dispatchEvent(new CustomEvent("agent:run-flow", { detail: { agent, local, id: `${agent}.${local}` } }));
  else window.location.assign(`/agent/${agent}?run=${encodeURIComponent(local)}`);
};
const openIn = (agent: string, artifact: string) => () => {
  if (window.location.pathname.startsWith(`/agent/${agent}`)) window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: artifact }));
  else window.location.assign(`/agent/${agent}?open=${encodeURIComponent(artifact)}`);
};
addIntents([
  { id: "outbound:second-offer", label: "Test a second offer", agent: "outbound", sub: "Outbound › campaign editor", phrases: ["test a second offer", "second offer", "offer a/b", "a/b test the offer"], go: openIn("outbound", "campaign"), howTo: ["Open Outbound › Plays, then ⋯ › Edit campaign on a card.", "Add a second offer (A/B) or spintax in the step, test on 5 rows, save."] },
  { id: "outbound:operators", label: "Operators (our team)", agent: "outbound", sub: "Outbound flow", phrases: ["operators", "operators our team", "our team builds"], go: runIn("outbound", "operators"), howTo: ["Open Outbound › Flows › Operators (our team)."] },
  { id: "creatives:plain-words", label: "Change in plain words", agent: "creatives", sub: "Creatives › an ad's ⋯", phrases: ["change it in plain words", "change in plain words", "edit a part", "polish the picture"], go: openIn("creatives", "make"), howTo: ["On a picture, press ⋯ › Change in plain words.", "Draw a box over the part and say the change."] },
  { id: "ads:forecast", label: "Forecast", agent: "ads", sub: "Ads › Keyword plan", phrases: ["forecast", "keyword forecast", "how many clicks will we get"], go: openIn("ads", "planner"), howTo: ["Open Ads › Keyword plan › Open the planner: clicks and cost a month for the plan."] },
  { id: "abm:ads-by-account", label: "Make ads by account", agent: "abm", sub: "ABM flow", phrases: ["ads by account", "make ads for tier 1", "account ads"], go: runIn("abm", "ads"), howTo: ["Open ABM › Flows › Make ads: pick the accounts, the format and the ads per cluster."] },
]);

// "Share this table": the table on screen copies its read-only link (⋯ › Share); with none open, the Library.
addIntents([{ id: "frame:share-table", label: "Share this table", sub: "The table on screen › Share", phrases: ["share this table", "share the table", "share a read-only link", "share this list"],
  go: () => { const detail: { done?: boolean } = {}; window.dispatchEvent(new CustomEvent("table:share", { detail })); if (!detail.done) window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "library" })); },
  howTo: ["Open the table, then ⋯ › Share: a read-only link is copied.", "Or type “share this table” while it's open."] }]);
