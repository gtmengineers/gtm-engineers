// Regression walks: one test per issue that was fixed once and must not come back.
// WebKit (the Mac app's web view) and Chromium, against the built server on an empty
// data folder (e2e/stack.mjs), writing with the fake AI. Visual rows check computed styles and box geometry, never
// screenshots. Rows whose fix isn't merged yet are test.fixme: switch them on when the fix lands.
import { test, type Page } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, renameSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { build } from "esbuild";
import { FAKE_AI, Stack, serverBin } from "./stack.mjs";
import { editReply, expect, openApp, pageProblems, routes, send, skipFirstRun, stubSiteRead, watch, type App } from "./helpers";

const HERE = dirname(new URL(import.meta.url).pathname);
const ROOT = resolve(HERE, "../..");

let app: App;
test.beforeAll(async () => {
  app = await new Stack().start();
  await skipFirstRun(app);
  await fetch(`${app.aiBase}/__script`, { method: "POST", body: JSON.stringify({ answers: [
    // A Continue's run: first, so the stopped question inside its prompt doesn't match below.
    { match: "Carry on from where you stopped", text: "AC3-CONTINUED: the rest of it." },
    { match: "AC3 essay", text: Array.from({ length: 80 }, (_, i) => `Line ${i + 1} of the AC3 essay.`).join(" ") },
    { match: "markdown please", text: "Here is the plan.\n\n| Keyword | SV |\n|---|---|\n| contract software | 1200 |\n| clause library | 300 |\n\n**Most important:** start with the first.\n\n- Week one\n  - Write the brief\n  - Approve it\n- Week two" },
    // It stops for a moment after its first words, so they are on screen before the whole answer is there.
    { match: "FLOWWALK plan", pause: { after: 12, ms: 1500 }, tools: [
      { name: "search_data", args: {}, say: "I'm checking what you track first.", sayMs: 900, writeMs: 1200, runMs: 600 }, { name: "blog_posts", args: {}, runMs: 1200 }],
      text: `**FLOW-ANSWER** starts here.\n\n${Array.from({ length: 24 }, (_, i) => `- **Point ${i + 1}:** a useful line about how a small team picks what to write next.`).join("\n")}\n\nFLOW-END` },
    { match: "1\\. Who writes the social post", text: "THREE-ANSWERED: here is the plan I'd make." },
    { match: "THREEWALK playbook", tools: [{ name: "ask_choices", args: { questions: [{ question: "Who writes the social post?", choices: ["You draft it, I review", "I write it"] }, { question: "Where do your form fills go today?", choices: ["Email", "HubSpot"] }, { question: "What could you spend on ads each month?" }] } }], text: "THREE-ASKED: I'd judge all of it on calls booked." },
    { match: "HANDEDWALK", text: "HANDED-ANSWER: got it." },
    { match: "CONNECTWALK", text: "I can't see your deals yet. HubSpot would count your booked demos.\n\n[Connect HubSpot](/agent?connect=hubspot)\n\nEverything else is in [Settings › Connections](/agent?settings=connections)." },
    { match: "LOOPWALK searches", text: "LOOP-ADS: these three cost you $40." },
    { match: "LOOPWALK weekly", text: "LOOP-CHIEF: here is the weekly plan." },
    { match: "LOOPWALK handed", text: "LOOP-HANDED: got it." },
    { match: "list check", tools: [{ name: "connections", args: {} }], text: "LISTCHECK-ANSWER: none yet." },
    { match: "usage notice please", text: "USAGE-ANSWER: here is today." },
    { match: "board view", text: "CHIP-ANSWER: the board shows ideas, plans and work in progress." },
    { match: "tracked keywords please", tools: [{ name: "search_data", args: {}, writeMs: 4000, runMs: 1000 }], text: "STEP-ANSWER: you track no keywords yet." },
    { match: "keyword ideas C8R", tools: [{ name: "search_keyword_research", args: { seed: "contract software" } }], text: "C8R-APPROVE: I can research that." },
    { match: "SKIPWALK weekly post", tools: [{ name: "plan_goal", args: { goal: "Weekly post", title: "Weekly post SKIPWALK", steps: [{ agent: "linkedin", what: "Write this week's post" }], repeat: { frequency: "weekly", weekday: 4, time: "10:00" } } }], text: "SKIPWALK: the plan is below." },
    { match: "TOONWALK cartoon series", tools: [{ name: "plan_goal", args: { goal: "A cartoon about a sales rep, Monday, Wednesday and Friday at 8", title: "Pipeline Pals TOONWALK", steps: [{ agent: "creatives", what: "Draw this episode's cartoon", play: "creatives.ads", count: 1 }, { agent: "linkedin", what: "Write its post" }], repeat: { frequency: "weekly", weekdays: [1, 3, 5], times: ["08:00"] } } }], text: "TOONWALK: the plan is below." },
    { match: "PLANREAD daily system", tools: [{ name: "plan_goal", args: { goal: "A daily content system", title: "Daily content PLANREAD", steps: [
      { agent: "search", title: "Plan 30 article topics", what: "Plan the keywords and topic clusters that B2B marketing leaders search for, pillars first. Order at least 30 article topics by fit. Check the site's existing pages so no article competes with a page that already covers the topic.", play: "search.keywords", once: true },
      { agent: "chief", title: "Write the channel guide", what: "Write a one-page channel guide and save it to Drafts: the voice, the format, length and call to action for each channel.", once: true },
      { agent: "linkedin", title: "Find today's trending posts", what: "Find what is trending today on X and LinkedIn for 3 topics. Skip anything without a link." },
      { agent: "pr", title: "Find today's news", what: "Find today's news that fits our topics, with the source link and date." },
      { agent: "search", title: "Write today's article", what: "Write today's blog article from the research brief's lead story, matched to the closest unwritten topic in the keyword plan." },
      { agent: "linkedin", title: "Write 1 LinkedIn post", what: "Write 1 LinkedIn post from today's article: one useful point in the company's voice." },
      { agent: "newsletter", what: "Write 1 Substack post from today's article. Save it to Drafts, ready to paste." },
      { agent: "creatives", title: "Make 2 Instagram pictures", what: "Make 2 square Instagram pictures from today's article, each with one short headline.", play: "creatives.ads", count: 2 },
    ], repeat: { frequency: "daily", time: "09:00" } } }], text: "PLANREAD: every morning you get an article, a post and 2 pictures, waiting for your review." },
    { match: "keyword ideas C97", tools: [{ name: "search_keyword_research", args: { seed: "contract software" } }], text: "C97-APPROVE: I can research that." },
    // a plan, and its step's paid card (the step's hand-off says "Do this step now …" or names SW73).
    { match: "Book more demos GOALWALK", tools: [{ name: "plan_goal", args: { goal: "Book more demos", title: "Demo push GOALWALK", result: { kind: "demos" },
      steps: [{ agent: "chief", title: "Write the offer", what: "Write the offer" }, { agent: "chief", title: "Write two follow-ups", what: "Write two follow-ups" }] } }], text: "GOALWALK: the plan is below." },
    { match: "CARDROOM weekly plan", tools: [{ name: "plan_goal", args: { goal: "Book more demos from LinkedIn", title: "Book demos CARDROOM", limit_usd: 1, result: { kind: "demos" }, repeat: { frequency: "weekly", weekday: "Monday", time: "09:00" },
      steps: [{ agent: "chief", title: "Write the offer", what: "Write the offer", once: true }, { agent: "search", title: "Find topics buyers search for", what: "Research keywords", play: "search.keywords" },
        ...["Write three posts", "Make a picture for each", "Reply to comments", "Review what worked"].map((x) => ({ agent: "linkedin", title: x, what: `${x} for this week.` }))] } }], text: "CARDROOM: here is the plan." },
    { match: "spend switch plan N073", tools: [{ name: "plan_goal", args: { goal: "Research SW73", title: "SW73 research", limit_usd: 1, steps: [{ agent: "search", what: "Research keywords for SW73" }] } }], text: "N073-PLAN: the plan is below." },
    { match: "SW73|Do this step now", tools: [{ name: "search_keyword_research", args: { seed: "contract software sw73" } }], text: "N073-STEP: researching keywords." },
  ], default: "Fake answer {n}." }) });
});
test.afterAll(async () => { await app?.stop(); });

/** A Stack of its own, for walks that need a company that hasn't finished first run. */
async function freshApp(): Promise<App> { return new Stack().start(); }

/** First run the way a person does it (walk.spec's steps): name, AI found, site read (stubbed), CRM "None yet", goal. */
async function firstRun(page: Page, a: App) {
  await stubSiteRead(page);
  await openApp(page, a);
  await page.getByLabel("Your name").fill("Sam");
  await page.getByRole("button", { name: "Save my name" }).click();
  await expect(page.getByText(/I found Claude Code on this Mac/)).toBeVisible({ timeout: 30_000 });
  await page.getByLabel("Your website").fill("fernway.com");
  await page.getByRole("button", { name: "Read it" }).click();
  await expect(page.getByText(/Here's what I learned about/)).toBeVisible({ timeout: 30_000 });
  // The CRM may be left out; starting with the Mac is asked, never switched on by itself.
  await page.getByRole("button", { name: "Looks right" }).click();
  await page.getByRole("button", { name: "No thanks" }).click();
  await expect(page.getByText("What matters most this quarter?")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: /More demos/ }).click();
  // Their AI's own answer to the goal, never a script.
  await expect(page.getByText(/Fake answer \d+|GOAL-ANSWER/).first()).toBeVisible({ timeout: 60_000 });
  await page.unroute("**/api/a/frame.readSite"); await page.unroute("**/api/v/frame.siteRead*");
}

// ------------------------------------------------------------------------------------------------ the chat box

// a blue focus box inside the chat box when typing ("Fix this and fix this too"). Fixed: kit.css:115 and
// globals.css:748 leave #agent-composer-input out of the focus ring (its caret shows focus).
test("the chat box shows no focus outline inside the box while typing", async ({ page }) => {
  await openApp(page, app);
  const box = page.locator("#agent-composer-input");
  await box.click();
  await box.pressSequentially("typing in the box");
  const s = await box.evaluate((e) => { const c = getComputedStyle(e); return { focused: document.activeElement === e, style: c.outlineStyle, width: parseFloat(c.outlineWidth) || 0, shadow: c.boxShadow }; });
  expect(s.focused, "the chat box has focus").toBe(true);
  expect(s.style === "none" || s.width === 0, `outline ${s.style} ${s.width}px`).toBe(true);
  expect(s.shadow === "none" || !/rgb/.test(s.shadow), `no focus shadow ring: ${s.shadow}`).toBe(true);
});

// a grey bar under the composer (the Mac web view drew the hidden scrollbar's handle). Fixed: kit.css:127, the
// WebKit ::-webkit-scrollbar rule for every [scrollbar-width:none] row.
test("the composer's sideways rows draw no scrollbar (WebKit rule, no scroll handle)", async ({ page }) => {
  await openApp(page, app);
  await page.locator("#agent-composer-input").waitFor();
  await page.setViewportSize({ width: 1100, height: 700 });   // the Mac app's smallest window
  const rows = await page.evaluate(() => [...document.querySelectorAll('[data-composer] [class*="[scrollbar-width:none]"], [data-composer] [class*="overflow-x-auto"]')].map((el) => {
    // The row made too narrow for what it holds, so a scrollbar would have to show.
    const e = el as HTMLElement; const was = e.style.width; e.style.width = "60px";
    const bar = e.offsetHeight - e.clientHeight - (parseFloat(getComputedStyle(e).borderTopWidth) || 0) - (parseFloat(getComputedStyle(e).borderBottomWidth) || 0);
    const pseudo = getComputedStyle(e, "::-webkit-scrollbar").display;
    e.style.width = was;
    return { cls: String(e.className).slice(0, 80), bar, pseudo, overflows: e.scrollWidth > 60 };
  }));
  expect(rows.length, "the composer has sideways rows").toBeGreaterThan(0);
  for (const r of rows) {
    expect(r.bar, `scrollbar height under ${r.cls}`).toBeLessThanOrEqual(0);
    expect(r.pseudo, `::-webkit-scrollbar display under ${r.cls}`).toBe("none");
  }
});

// chat answers showed raw `**`, table pipes and dashes. Fixed: kit/markdown.tsx renders them.
test("an answer with a table, bold and a nested list renders as table, strong and lists", async ({ page }) => {
  await openApp(page, app);
  await send(page, "Markdown please, with a table");
  const answer = page.getByText("Most important:", { exact: false }).last();
  await expect(answer).toBeVisible({ timeout: 60_000 });
  const thread = page.getByRole("log", { name: "Conversation" });
  await expect(thread.locator("table th", { hasText: "Keyword" })).toBeVisible();
  await expect(thread.locator("table td", { hasText: "contract software" })).toBeVisible();
  await expect(thread.locator("strong", { hasText: "Most important:" })).toBeVisible();
  await expect(thread.locator("ul ul li", { hasText: "Write the brief" })).toBeVisible();
  const text = await thread.innerText();
  expect(text, "no literal ** in the answer").not.toContain("**");
  expect(text, "no table pipes").not.toMatch(/\|\s*Keyword\s*\||\|---/);
});

// the "Open Search tools" chip showed under "Thinking" before the answer. Fixed: chat.tsx holds it back until
// the answer is there. a real company's typed question goes to the AI with no screen chip at all (only
// the demo offers one), so the test failed waiting for a chip that is no longer made; it now checks that nothing
// "Open …" shows under Thinking and the answer comes, with no chip after it either.
test("the routed 'Open …' chip waits for the answer, never under Thinking", async ({ page }) => {
  await openApp(page, app);
  await app.fault("slow", 1, 8_000, "What can I do with the board view?");
  await send(page, "What can I do with the board view?");
  const chip = page.getByRole("log", { name: "Conversation" }).getByRole("button", { name: /^Open\b/ });
  const thinking = page.getByText(/^(Thinking|Thinking this through|Working: .*)$/);
  await expect(thinking.first()).toBeVisible({ timeout: 30_000 });
  // While the answer is still coming: no chip.
  for (let i = 0; i < 10 && (await thinking.count()); i++) {
    expect(await chip.count(), "an Open … chip under Thinking").toBe(0);
    await page.waitForTimeout(500);
  }
  await expect(page.getByText(/CHIP-ANSWER/)).toBeVisible({ timeout: 60_000 });
  await page.waitForTimeout(1000);
  expect(await chip.count(), "a typed question gets the answer, no screen chip").toBe(0);
});

// item 6: Claude Code said "Third-party apps now draw from your extra usage" and the app said
// nothing. The answer still comes, with a plain card under it: their own Claude account, what it means, their Claude
// usage page and how to carry on. It stays after a reload. A plan limit shows the same card in its limit words.
test("064 Claude's extra-usage message shows a plain card under the answer", async ({ page }) => {
  await openApp(page, app);
  await app.fault("extra_usage", 1);
  await send(page, "usage notice please");
  const log = page.getByRole("log", { name: "Conversation" });
  await expect(log.getByText(/USAGE-ANSWER/)).toBeVisible({ timeout: 60_000 });
  const card = log.getByRole("group", { name: "Your Claude account" });
  await expect(card).toBeVisible({ timeout: 10_000 });
  await expect(card.getByText("Claude is using your extra usage")).toBeVisible();
  await expect(card.getByText(/your own Claude account/)).toBeVisible();
  await expect(card.getByRole("link", { name: "See your Claude usage" })).toHaveAttribute("href", "https://claude.ai/settings/usage");
  await expect(card.getByRole("button", { name: "Switch to another AI" })).toBeVisible();
  await page.reload();
  await expect(page.getByRole("log", { name: "Conversation" }).getByRole("group", { name: "Your Claude account" }), "the card stays after a reload").toBeVisible({ timeout: 30_000 });
  // The plan's limit: the same card, in its limit words.
  await app.fault("limit", 1);
  await send(page, "What needs me today after the limit?");
  await expect(page.getByRole("log", { name: "Conversation" }).getByText("Your Claude plan's limit is reached")).toBeVisible({ timeout: 60_000 });
  // Another AI answered instead: the card says so and never tells the person to wait.
  await expect(page.getByRole("log", { name: "Conversation" }).getByText("Codex answered instead, so you can keep going.", { exact: false })).toBeVisible();
  await expect(page.getByRole("log", { name: "Conversation" }).getByText(/To carry on: wait for it to reset/)).toHaveCount(0);
  await app.fault("none");
});

// A message sent before the app knew who was signed in was remembered without an owner: a reload opened a new chat.
test("a message sent before the session loads still reopens after a reload", async ({ page }) => {
  let slow = true, late = 0;
  await page.route("**/api/v/frame.session*", async (r) => {
    if (slow) { await new Promise((ok) => setTimeout(ok, 4_000)); late++; }
    await r.continue().catch(() => {});
  });
  await openApp(page, app);
  await send(page, "usage notice please, sent early");
  expect(late, "sent before the session was in").toBe(0);
  const log = page.getByRole("log", { name: "Conversation" });
  await expect.poll(() => late, { timeout: 20_000 }).toBeGreaterThan(0);
  await expect(log.getByText("usage notice please, sent early")).toBeVisible({ timeout: 30_000 });
  await expect(log.getByText(/USAGE-ANSWER/)).toBeVisible({ timeout: 60_000 });
  slow = false;
  await page.reload();
  await expect(log.getByText("usage notice please, sent early"), "the same chat after a reload").toBeVisible({ timeout: 20_000 });
});

// an answer that starts with a tool showed nothing (or "Working: search_data", the
// tool's own name) until the model had written the whole call. The step shows in plain words within 2 s of sending, as
// a line above the answer, and stays there when the answer comes.
test("Steps an answer that starts with a tool shows its step in plain words at once, above the answer", async ({ page }) => {
  await openApp(page, app);
  const log = page.getByRole("log", { name: "Conversation" });
  const t0 = Date.now();
  await send(page, "My tracked keywords please");
  const step = log.getByText("Searching your tracked keywords", { exact: true });
  await expect(step, "the step within about 2 s").toBeVisible({ timeout: 2_500 });
  expect(Date.now() - t0).toBeLessThan(3_000);
  await expect(log.getByText(/search_data|search data/i), "never the tool's own name").toHaveCount(0);
  const answer = log.getByText(/STEP-ANSWER/);
  await expect(answer).toBeVisible({ timeout: 30_000 });
  const fold = log.getByRole("button", { name: "Done in 1 step" });
  await expect(fold, "one folded line stays above the answer").toBeVisible();
  const [f, a] = [await fold.boundingBox(), await answer.boundingBox()];
  expect(f && a && f.y < a.y, "steps above the answer").toBe(true);
  await fold.click();
  await expect(step, "opened, it lists the step").toBeVisible();
});

// An answer used to show half ("I'm checking…"), drop that, then land all at once and lay itself out again. Watched frame
// by frame: words only ever get added, none pop in as a block, Stop stays in view, and thumbs wait for the end.
for (const path of ["/agent", "/agent/search", "/agent/linkedin"]) test(`Flow an answer comes in smoothly, start to end (${path})`, async ({ page }) => {
  await openApp(page, app);
  await page.goto(app.base + path);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  await page.evaluate(() => {
    type Seen = { t: number; len: number; stop: boolean | null; thumbs: number; note: boolean; steps: number };
    const w = window as unknown as { seen: Seen[] }; w.seen = [];
    const t0 = performance.now();
    const look = () => {
      const bubble = [...document.querySelectorAll<HTMLElement>("div")].filter((e) => /rounded-\[20px\]/.test(e.className) && e.textContent?.includes("FLOW-ANSWER") && !e.querySelector("[data-you]")).at(-1);
      const working = document.querySelector<HTMLElement>("[data-working]");
      const stop = working?.querySelector("button"); const box = stop?.getBoundingClientRect(); const top = document.querySelector("[data-composer]")?.getBoundingClientRect().top ?? innerHeight;
      w.seen.push({ t: performance.now() - t0, len: bubble?.textContent?.length ?? 0, stop: box ? box.bottom <= top + 1 && box.top >= 0 : null, thumbs: bubble?.parentElement?.querySelectorAll('[aria-label="Good answer"]').length ?? 0, note: !!working?.textContent?.includes("I'm checking what you track first."), steps: working?.querySelectorAll("li").length ?? 0 });
      requestAnimationFrame(look);
    };
    look();
  });
  await send(page, "FLOWWALK plan please");
  await expect(page.getByText("FLOW-END")).toBeVisible({ timeout: 60_000 });
  await page.waitForTimeout(800);
  const seen = await page.evaluate(() => (window as unknown as { seen: { t: number; len: number; stop: boolean | null; thumbs: number; note: boolean; steps: number }[] }).seen);
  const whole = seen.at(-1)!.len;
  if (process.env.FLOW) console.log(path, JSON.stringify(seen.filter((x, i) => i === 0 || x.len !== seen[i - 1]!.len || (x.stop === null) !== (seen[i - 1]!.stop === null)).map((x) => [Math.round(x.t), x.len, x.stop, x.steps])));
  expect(whole).toBeGreaterThan(1500);
  let shrank = 0, jump = 0;
  for (let i = 1; i < seen.length; i++) { shrank = Math.max(shrank, seen[i - 1]!.len - seen[i]!.len); jump = Math.max(jump, seen[i]!.len - seen[i - 1]!.len); }
  expect(shrank, "words already shown never go away").toBeLessThanOrEqual(2);
  expect(jump, "the most that appears in one frame").toBeLessThan(whole * 0.2);
  const from = seen.find((x) => x.len > 0)!, to = seen.find((x) => x.len >= whole - 2)!;
  expect(to.t - from.t, "it flows in, not pops in").toBeGreaterThan(700);
  expect(to.t - from.t, "and doesn't keep them waiting").toBeLessThan(8_000);
  expect(seen.some((x) => x.note), "what it said it's doing shows beside the steps").toBe(true);
  expect(seen.some((x) => x.steps > 0), "finished steps are ticked").toBe(true);
  const stops = seen.filter((x) => x.stop !== null);
  expect(stops.filter((x) => !x.stop).length / stops.length, "Stop in view").toBeLessThan(0.05);
  expect(seen.filter((x) => x.len > 0 && x.len < whole * 0.9 && x.thumbs > 0).length, "no thumbs before the end").toBe(0);
  await expect(page.getByRole("log", { name: "Conversation" }).or(page.locator("main")).first().getByText("I'm checking what you track first."), "the note isn't part of the answer").toHaveCount(0);
});

// A run in Activity said what was asked and led nowhere. It opens the chat it was asked in, at that message.
test("Activity a run opens its chat at that message", async ({ page }) => {
  await openApp(page, app);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  const ask = "ACTIVITYWALK what should we do first, if we only had one afternoon a week and nobody to help us write any of it down";
  await send(page, ask);
  await expect(page.getByText(/Fake answer/).last()).toBeVisible({ timeout: 60_000 });
  for (let i = 0; i < 4; i++) { await send(page, `ACTIVITYWALK later ${i}: markdown please`); await expect(page.getByText("Most important:")).toHaveCount(i + 1, { timeout: 60_000 }); }
  // Another chat is open now.
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  await expect(page.getByText(ask)).toHaveCount(0);
  await page.goto(`${app.base}/agent?view=${encodeURIComponent("activity")}`);
  const run = page.getByRole("button", { name: /ACTIVITYWALK what should we do first/ });
  await expect(run).toContainText("write any of it down", { timeout: 30_000 });
  await expect(run, "nothing was charged, so no amount").not.toContainText("$0.00");
  await run.click();
  const said = page.locator("[data-you]", { hasText: ask });
  await expect(said).toBeInViewport({ timeout: 20_000 });
  await page.waitForTimeout(1500);
  await expect(said, "it stays there").toBeInViewport();
});

// "Connect it in Settings › Connections" was only words. A tool to connect is a button; Settings opens over the chat.
test("Connect a tool named in an answer is a button, and Settings is a link that opens again", async ({ page }) => {
  await openApp(page, app);
  await send(page, "CONNECTWALK where are my deals");
  const log = page.getByRole("log", { name: "Conversation" });
  const settings = log.getByRole("link", { name: "Settings › Connections" }).last();
  const dlg = page.getByRole("dialog", { name: "Settings" });
  for (let i = 0; i < 2; i++) {
    await settings.click({ timeout: 60_000 });
    await expect(dlg.getByText("HubSpot").first()).toBeVisible({ timeout: 20_000 });
    await page.keyboard.press("Escape");
    await expect(dlg).toHaveCount(0);
  }
  const asked = page.waitForRequest((r) => r.url().includes("/api/a/frame.connectTool") && (r.postData() ?? "").includes("hubspot"));
  await log.getByRole("link", { name: "Connect HubSpot" }).last().click();
  await asked;
});

// An iPhone photo (over 5 MB, or HEIC) was turned away, and nothing could be dropped on the chat.
test("Pictures of any size are attached by dropping them on the chat, and reach the server small enough", async ({ page }) => {
  await openApp(page, app);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.route("**/api/chat/attach", async (r) => { sent.push({ name: decodeURIComponent(r.request().headers()["x-file-name"] ?? ""), size: r.request().postDataBuffer()?.length ?? 0 }); await r.fulfill({ json: { id: `att-${sent.length}`, name: "photo.jpg" } }); });
  const sent: { name: string; size: number }[] = [];
  const drop = () => page.evaluate(async () => {
    const c = document.createElement("canvas"); c.width = 2600; c.height = 1900; const g = c.getContext("2d")!;
    const px = g.createImageData(c.width, c.height); for (let i = 0; i < px.data.length; i++) px.data[i] = i % 4 === 3 ? 255 : Math.random() * 255; g.putImageData(px, 0, 0);
    const b = await new Promise<Blob>((ok) => c.toBlob((x) => ok(x!), "image/png"));
    const d = new DataTransfer(); d.items.add(new File([b], "tempImage.png", { type: "image/png" })); d.items.add(new File(["a,b\n1,2"], "list.csv", { type: "text/csv" }));
    const at = document.querySelector("main") ?? document.body;
    at.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: d }));
    const shown = await new Promise<boolean>((ok) => setTimeout(() => ok(!!document.querySelector("[data-drop]")), 60));
    at.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: d }));
    return { size: b.size, shown };
  });
  const was = await drop();
  expect(was.size, "a photo well over the old 5 MB").toBeGreaterThan(8_000_000);
  expect(was.shown, "it says the picture can be dropped").toBe(true);
  // In a browser (no Mac app) a chat may not see pictures; the spreadsheet always goes.
  const box = page.locator("[data-composer]");
  await expect(box.getByText("list.csv")).toBeVisible();
  await expect(box.getByText(/can be up to|too big/)).toHaveCount(0);
  const pic = await box.getByText("tempImage.png").count();
  if (!pic) await expect(box.getByText(/can't see pictures yet/)).toBeVisible();
  await page.locator("#agent-composer-input").fill("What is in these?");
  await page.keyboard.press("Enter");
  await expect.poll(() => sent.length, { timeout: 30_000 }).toBe(pic ? 2 : 1);
  for (const x of sent) expect(x.size).toBeLessThanOrEqual(3_500_000);
});

// It said it had three questions and showed one; the first tap sent it off to work and the other two were never asked.
test("Questions come one after another, can be gone back to, and are sent together", async ({ page }) => {
  await openApp(page, app);
  await send(page, "THREEWALK playbook for social");
  const card = page.locator("[data-questions]");
  await expect(card.getByText("Who writes the social post?")).toBeVisible({ timeout: 60_000 });
  await expect(card.getByText("Where do your form fills go today?")).toHaveCount(0);
  await card.getByRole("button", { name: "I write it" }).click();
  await expect(card.getByText("Where do your form fills go today?"), "the next one comes by itself").toBeVisible();
  await card.getByRole("button", { name: /^Question 1:/ }).click();
  await expect(card.getByRole("button", { name: "I write it" })).toHaveAttribute("aria-pressed", "true");
  await card.getByRole("button", { name: "You draft it, I review" }).click();
  await card.getByLabel(/Your answer to: Where do your form fills/).fill("A Google Sheet");
  // Looking elsewhere draws the card again: what was typed is still there.
  await page.getByText("Newsletter", { exact: true }).first().click();
  await expect(card).toHaveCount(0);
  await page.getByText("Chief of staff", { exact: true }).first().click();
  await expect(card.getByLabel(/Your answer to: Where do your form fills/)).toHaveValue("A Google Sheet");
  await card.getByRole("button", { name: "Next" }).click();
  await card.getByLabel(/Your answer to: What could you spend/).fill("$500");
  await card.getByRole("button", { name: "Send", exact: true }).click();
  const you = page.locator("[data-you]").last();
  for (const x of ["You draft it, I review", "A Google Sheet", "$500"]) await expect(you).toContainText(x);
  await expect(page.getByText(/THREE-ANSWERED/)).toBeVisible({ timeout: 60_000 });
  await expect(card).toHaveCount(0);
});

// A picture that was sent showed as "Attached: IMG_5355.jpg · att-aabfcc7a9c32".
test("Sent a picture shows in the message, and its code never shows", async ({ page }) => {
  await openApp(page, app);
  await page.route("**/api/chat/attach/att-*", (r) => r.fulfill({ contentType: "image/png", body: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64") }));
  await send(page, "SENTPIC plan this\n\nAttached: IMG_5355.jpg · att-aabfcc7a9c32\nAttached: list.csv · att-aabfcc7a9c33");
  const log = page.getByRole("log", { name: "Conversation" });
  await expect(log.getByRole("img", { name: "IMG_5355.jpg" }).last()).toBeVisible({ timeout: 30_000 });
  await expect(log.getByText("list.csv").last()).toBeVisible();
  await expect(log.getByText(/Fake answer/).last()).toBeVisible({ timeout: 60_000 });
  await expect(page.getByText(/att-aabf/)).toHaveCount(0);
  await log.getByRole("button", { name: "Open IMG_5355.jpg" }).last().click();
  await expect(page.getByRole("dialog", { name: "IMG_5355.jpg" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "IMG_5355.jpg" })).toHaveCount(0);
  await page.reload();
  await expect(log.getByRole("img", { name: "IMG_5355.jpg" }).last(), "after a restart too").toBeVisible({ timeout: 30_000 });
  await page.goto(`${app.base}/agent?view=activity`);
  await expect(page.getByRole("button", { name: /SENTPIC plan this/ })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(/att-aabf/)).toHaveCount(0);
});

// Reading further up while an answer finished threw the person back to the bottom.
test("Scroll reading further up stays put while the answer comes in and is saved", async ({ page }) => {
  await openApp(page, app);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  for (let i = 0; i < 2; i++) { await send(page, `FLOWWALK plan ${i}`); await expect(page.getByText("FLOW-END")).toHaveCount(i + 1, { timeout: 60_000 }); }
  await send(page, "FLOWWALK plan again");
  await page.waitForTimeout(1200);
  const top = () => page.evaluate(() => { const l = document.querySelector('[role=log]')!.parentElement!; return l.scrollTop; });
  await page.evaluate(() => { const l = document.querySelector('[role=log]')!.parentElement!; l.scrollTop = 40; });
  await expect(page.getByText("FLOW-END")).toHaveCount(3, { timeout: 60_000 });
  await page.waitForTimeout(3000);
  expect(await top(), "still where they were reading").toBeLessThan(60);
  // Their next message brings them to the end.
  await send(page, "usage notice please");
  await expect(page.getByText(/USAGE-ANSWER/).last()).toBeInViewport({ timeout: 30_000 });
});

// "2 things need you" said nothing about what they were.
test("Greeting an agent never opens with only a count", async ({ page }) => {
  await openApp(page, app);
  for (const p of ["/agent", "/agent/search", "/agent/outbound", "/agent/abm", "/agent/linkedin"]) {
    await page.goto(app.base + p);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 }); await page.waitForTimeout(1200);
    await expect(page.getByText(/\d+ things? needs? you/), p).toHaveCount(0);
  }
});

// On another agent the sidebar's Work opened that agent's own list, often empty, under everybody's number.
test("Work opens the whole team's board from every agent", async ({ page }) => {
  await openApp(page, app);
  for (const a of ["search", "outbound", "abm", "linkedin", "creatives"]) {
    await page.goto(`${app.base}/agent/${a}`);
    await page.getByRole("button", { name: /^Work( ·|$)/ }).first().click();
    await expect(page, a).toHaveURL(/\/agent\/chief\?view=work/, { timeout: 30_000 });
    await expect(page.locator("[data-work-board]").or(page.getByText("No work yet")).first(), a).toBeVisible({ timeout: 30_000 });
  }
});

// The Ad library drew made-up pictures, held 64 of its 1,067 ads, and its search and filters did nothing.
test("Ad library shows the real ads with their own pictures, and search and filters work", async ({ page }) => {
  await openApp(page, app);
  const asked: string[] = [];
  await page.route("**/api/ads/file?k=adlib*", (r) => { asked.push(r.request().url()); return r.fulfill({ contentType: "image/png", body: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64") }); });
  await page.goto(`${app.base}/agent/creatives?view=ad-library`);
  const lib = page.locator("[data-ad-library]").last();
  await expect(lib.getByLabel("Company", { exact: true }).locator("option")).toHaveCount(93, { timeout: 30_000 });
  await expect(lib.locator("img").first()).toBeVisible();
  await expect.poll(() => asked.length).toBeGreaterThan(5);
  await lib.getByRole("searchbox").fill("ahrefs");
  await expect(lib.getByRole("status")).toContainText(/^\d+ of 1,067 ads/);
  await lib.getByLabel("Company", { exact: true }).selectOption("Asana");
  await expect(lib.getByText("No ads match.")).toBeVisible();
  await lib.getByRole("button", { name: "Clear" }).click();
  await lib.getByLabel("Look", { exact: true }).selectOption("Data / chart");
  await expect(lib.getByRole("status")).toContainText(/^\d+ of 1,067 ads/);
  await lib.locator("img").first().click();
  await expect(page.getByRole("button", { name: "Make one like this" }).last()).toBeVisible();
});

// Search opened on an empty screen with a $0.20 button and no word on what it buys.
test("Search opens by offering to talk it through, with the paid plan explained beside it", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent/search`);
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  const card = page.locator("[data-first-search]");
  await expect(card.getByText(/what your buyers type into Google/)).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(/1 thing needs you/)).toHaveCount(0);
  await card.getByRole("button", { name: "Talk it through" }).click();
  await expect(page.getByText(/Where should we start with search\?/)).toBeVisible();
  await expect(page.getByText(/Fake answer/).last()).toBeVisible({ timeout: 60_000 });
});

// ------------------------------------------------------------------------------------------------ settings

// opening Settings from a link (?settings=) made the whole page unclickable after closing it.
test("Settings opened from ?settings= closes and leaves the page clickable", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent?settings=notifications`);
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg).toBeVisible({ timeout: 20_000 });
  // The dialog itself takes clicks: another section opens.
  await dlg.getByRole("button", { name: "Account" }).click({ timeout: 5_000 });
  await expect(dlg.locator('[aria-current="page"]')).toHaveText(/Account/);
  await page.keyboard.press("Escape");
  await expect(dlg).toBeHidden();
  // Nothing invisible left over the page: the chat box takes a click and typing.
  const box = page.locator("#agent-composer-input");
  const hit = await box.evaluate((e) => { const r = e.getBoundingClientRect(); const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return top === e || e.contains(top); });
  expect(hit, "the chat box is the element under the pointer").toBe(true);
  await box.click({ timeout: 5_000 });
  await box.pressSequentially("still clickable");
  await expect(box).toHaveValue(/still clickable/);
  // And it opens again from the link.
  await page.goto(`${app.base}/agent?settings=notifications`);
  await expect(dlg).toBeVisible({ timeout: 20_000 });
});

// The license (ADDITIONAL-TERMS.md) makes every copy keep the notice in Settings, so ours has to be there.
test("Settings shows the copyright, the license and the source code", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent?settings=account`);
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByText("© 2026 GTM Engineers")).toBeVisible({ timeout: 20_000 });
  await expect(dlg.getByRole("link", { name: "License", exact: true })).toHaveAttribute("href", /gtmengineers\/gtm-engineers/);
  await expect(dlg.getByRole("link", { name: "Source code" })).toHaveAttribute("href", "https://github.com/gtmengineers/gtm-engineers");
});

// Settings › Connections was messy: a raw key form open, an empty box, the first row cut off under the header.
test("Settings › Connections with no keys: no open key form, no empty box, first row below the header", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent?settings=connections`);
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByText("HubSpot", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  // No key field open until its own button is clicked.
  await dlg.getByRole("button", { name: "Show more" }).click();
  await expect(dlg.getByText("Bing Webmaster Tools")).toBeVisible({ timeout: 20_000 });
  await expect(dlg.getByText("Meta Ads", { exact: true })).toBeVisible();
  expect(await dlg.locator('input[type="password"], input[placeholder*="key" i], textarea[placeholder*="key" i]').count(), "an open key form").toBe(0);
  // The first tool row sits fully below the search box and inside the visible panel.
  const head = await dlg.getByLabel("Find a tool").boundingBox();
  const first = await dlg.getByText("HubSpot", { exact: true }).first().boundingBox();
  const panel = await dlg.boundingBox();
  expect(head, "the header line").not.toBeNull();
  expect(first, "the first row").not.toBeNull();
  expect(first!.y, `first row top ${first!.y} under the header bottom ${head!.y + head!.height}`).toBeGreaterThanOrEqual(head!.y + head!.height);
  expect(first!.y + first!.height, "the first row is inside the panel").toBeLessThanOrEqual(panel!.y + panel!.height);
  // No empty box: every bordered card in the panel has some text.
  const empty = await dlg.evaluate((d) => [...d.querySelectorAll("div")].filter((e) => { const c = getComputedStyle(e); const r = e.getBoundingClientRect(); return r.height > 24 && r.width > 120 && parseFloat(c.borderTopWidth) > 0 && !(e.textContent ?? "").trim() && !e.querySelector("img,svg,input,button"); }).length);
  expect(empty, "empty bordered boxes").toBe(0);
});

// two connection lists: what Chief reads (its connections tool) and what Settings › Connections
// shows. One list: every tool the Chief's connections read names is in Settings › Connections.
test("Settings › Connections lists every tool the Chief's connections read names", async ({ page }) => {
  const chat = crypto.randomUUID();
  await app.action("chief.ask", { agent: "chief", ask: "Which tools are connected, list check", via: "server", chatId: chat, history: [], clientKey: crypto.randomUUID() });
  let result = "";
  for (let i = 0; i < 120 && !result; i++) {
    const c = (await app.aiCalls()).find((x: { ask?: string; tools?: { name: string; result: string }[] }) => /list check/.test(x.ask ?? "") && x.tools?.length);
    result = c?.tools?.find((t: { name: string }) => /(^|__)connections$/.test(t.name))?.result ?? "";
    if (!result) await page.waitForTimeout(500);
  }
  expect(result, "the Chief's connections tool answered").not.toBe("");
  // Tool names the Chief can name: what it says is on, off, or needs a new sign-in.
  const list = JSON.parse(result.slice(result.indexOf("{"))) as { connected: string[]; notConnected: string[]; needsReconnecting: { tool: string }[] };
  const names = [...list.connected, ...list.notConnected, ...list.needsReconnecting.map((x) => x.tool)].map((n) => n.replace(/^Google (Search Console)$/, "$1"));
  expect(names.length, "tools in the Chief's list").toBeGreaterThan(0);
  await openApp(page, app);
  await page.goto(`${app.base}/agent?settings=connections`);
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByText("HubSpot", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  await dlg.getByRole("button", { name: "Show more" }).click();
  const shown = await dlg.innerText();
  const missing = names.filter((n) => !shown.toLowerCase().includes(n.toLowerCase()));
  expect(missing, "tools the Chief names that Settings › Connections doesn't list").toEqual([]);
});

// "Why aren't we showing all the tools?": with sign-ins on, every tool can be found and connected, more on a click.
test("Settings › Connections finds any tool and connects it", async ({ page }) => {
  await openApp(page, app);
  const row = (slug: string, name: string, x = {}) => ({ slug, name, about: `${name} for teams`, how: "sign-in", ...x });
  await page.route("**/api/v/frame.keys*", async (r) => { const res = await r.fetch(); const j = await res.json(); await r.fulfill({ response: res, json: { ...j, rows: [{ tool: "Composio", key: "••••1234", used: "" }] } }); });
  await page.route("**/api/a/tools.directory", (r) => { const b = r.request().postDataJSON() ?? {}; const q = String(b.q ?? "");
    void r.fulfill({ json: { ready: true, total: 1512, next: q || b.cursor ? null : "2", rows: q ? [row("notion", "Notion")] : b.cursor ? [row("zoom", "Zoom")] : [row("gmail", "Gmail", { on: true }), row("acme", "Acme", { how: "own-app" })] } }); });
  let asked = "";
  await page.route("**/api/a/tools.connectApp", (r) => { asked = r.request().postDataJSON()?.slug; void r.fulfill({ json: { state: "on" } }); });
  await page.goto(`${app.base}/agent?settings=connections`);
  const all = page.locator("[data-all-tools]");
  await expect(all.getByPlaceholder("Search 1,512 tools")).toBeVisible({ timeout: 30_000 });
  // Cards, not a list of "Not connected": the first few, then the rest with Show more; one that's on comes first, in green.
  await expect(all.getByText("Not connected")).toHaveCount(0);
  await expect(page.getByText("Don't see your tool?")).toHaveCount(0);
  const first = await all.locator("[data-tile]:visible").count(); expect(first).toBeLessThan(11);
  await all.getByRole("button", { name: "Show more" }).click();
  await expect(all.locator('[data-tile="Webflow"]')).toBeVisible();
  await expect(all.locator('[data-tile="Gmail"][data-on]')).toContainText("Connected");
  await expect(all.getByText("Gmail", { exact: true })).toBeVisible();
  await expect(all.getByText("Needs your own developer app")).toBeVisible();
  await all.getByRole("button", { name: "Show more" }).click();
  await expect(all.getByText("Zoom", { exact: true })).toBeVisible();
  await all.getByLabel("Find a tool").fill("notion");
  await expect(all.getByText("Zoom", { exact: true })).toHaveCount(0);
  await all.getByRole("button", { name: "Connect" }).click();
  await expect.poll(() => asked).toBe("notion");
  await expect(page.getByText("Notion is connected")).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/all-tools.png` });
});

// "How can I change the duration of the sync, per tool?": on the connected tool's own card too, and it comes first.
test("Settings › Connections: a connected tool comes first and its updates are changed right there", async ({ page }) => {
  await openApp(page, app);
  const fresh = (r: { request: () => { url: () => string } }) => ({ url: r.request().url().replace(/[?&]since=[^&]*/, "") });
  await page.route(/\/api\/v\/frame\.connections(\?|$)/, async (r) => { const res = await r.fetch(fresh(r)); const j = await res.json(); await r.fulfill({ response: res, json: { ...j, rows: j.rows.map((x: { id: string }) => (x.id === "hubspot" ? { ...x, state: "on" } : x)) } }); });
  await page.route(/\/api\/v\/frame\.data(\?|$)/, async (r) => { const res = await r.fetch(fresh(r)); const j = await res.json(); await r.fulfill({ response: res, json: { ...j, rows: [{ id: "hubspot", name: "HubSpot", state: "ok", updatedAt: new Date().toISOString(), records: 5, canUpdate: true, every: 1440 }] } }); });
  let sent: unknown; await page.route("**/api/a/frame.dataEvery", (r) => { sent = r.request().postDataJSON(); void r.fulfill({ json: { ok: true } }); });
  await page.goto(`${app.base}/agent?settings=connections`);
  const all = page.locator("[data-all-tools]"), hub = all.locator('[data-tile="HubSpot"]');
  await expect(hub).toContainText("Connected", { timeout: 30_000 });
  const at = async (n: string) => (await all.locator(`[data-tile="${n}"]`).boundingBox())!;
  const h = await at("HubSpot"), c = await at("Microsoft Clarity");
  expect(h.y < c.y || (h.y === c.y && h.x < c.x), "the connected one is first").toBe(true);
  await hub.getByLabel("How often HubSpot is updated").selectOption("360");
  await expect.poll(() => sent).toEqual({ id: "hubspot", minutes: 360 });
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/tile-on.png` });
  await hub.getByRole("button", { name: "Manage" }).click();
  await expect(hub.getByRole("button", { name: "Disconnect" })).toBeVisible();
});

// Microsoft Clarity: Connect waits for the sign-in in the browser, asks which project is this company's, then says it's on.
test("Settings › Connections connects Microsoft Clarity", async ({ page }) => {
  await openApp(page, app);
  let state: Record<string, unknown> = { can: true, state: "off" }; let picked = "";
  await page.route("**/api/a/tools.clarity", (r) => {
    const b = r.request().postDataJSON() ?? {};
    if (b.start) state = { can: true, state: "waiting", url: "https://clarity.microsoft.com/oauth/authorize" };
    if (b.project) { picked = b.project; state = { can: true, state: "on" }; }
    void r.fulfill({ json: state });
  });
  await page.addInitScript(() => { const w = window as unknown as { opened: string[] }; w.opened = []; window.open = ((u: string) => { w.opened.push(String(u)); return null; }) as typeof window.open; });
  await page.goto(`${app.base}/agent?settings=connections`);
  const row = page.locator("[data-clarity]");
  await expect(row.getByText("Visitor recordings: where people get stuck on your pages")).toBeVisible({ timeout: 30_000 });
  const shot = async (n: string) => { if (process.env.SHOTS) { await row.scrollIntoViewIfNeeded(); await page.screenshot({ path: `${process.env.SHOTS}/clarity-${n}.png` }); } };
  await shot("off");
  await row.getByRole("button", { name: "Connect" }).click();
  await expect(row.getByText("Sign in with Microsoft Clarity in the page that opened")).toBeVisible();
  await expect(row.getByRole("button", { name: "Open the page again" })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { opened: string[] }).opened), "opened once").toEqual(["https://clarity.microsoft.com/oauth/authorize"]);
  state = { can: true, state: "failed", error: "You said no on Microsoft Clarity's page. Connect again to change that." };
  await expect(row.getByText(/You said no/)).toBeVisible({ timeout: 10_000 });
  await shot("failed");
  await row.getByRole("button", { name: "Connect" }).click();
  await expect(row.getByText(/in the page that opened/)).toBeVisible();
  state = { can: true, state: "pick", projects: [{ id: "p1", name: "Shop · shop.example" }, { id: "p2", name: "Site · site.example" }] };
  await expect(row.getByText("Which project is this company's?")).toBeVisible({ timeout: 10_000 });
  await shot("pick");
  await row.getByRole("button", { name: "Site · site.example" }).click();
  await expect(row.getByText(/Connected · agents can look at recordings/)).toBeVisible();
  expect(picked).toBe("p2");
  await shot("on");
  // "When I'm trying to change the project, nothing shows up": an account with one project says so, and offers another.
  let other = false;
  await page.unroute("**/api/a/tools.clarity");
  await page.route("**/api/a/tools.clarity", (r) => {
    const b = r.request().postDataJSON() ?? {};
    if (b.start) { other = !!b.other; state = other ? { can: true, state: "waiting", url: "https://clarity.microsoft.com/oauth/authorize" } : { can: true, state: "pick", current: "P2", projects: [{ id: "p2", name: "Site · site.example" }] }; }
    if (b.stop) state = { can: true, state: "on", project: "Site · site.example" };
    void r.fulfill({ json: state });
  });
  await row.getByRole("button", { name: "Change project" }).click();
  await expect(row.getByText("This is the only project in the account you signed in with")).toBeVisible();
  await expect(row.getByRole("button", { name: "Site · site.example · in use" })).toBeVisible();
  await shot("one");
  await row.getByRole("button", { name: "Cancel" }).click();
  await expect(row.getByText("Connected · Site · site.example")).toBeVisible();
  await row.getByRole("button", { name: "Change project" }).click();
  await row.getByRole("button", { name: "Use another account" }).click();
  await expect(row.getByText(/in the page that opened/)).toBeVisible();
  expect(other).toBe(true);
});

// "No search bar. Where do I connect Clarity from?": found by typing, or first in the list, before any sign-ins key.
test("Settings › Connections can be searched before tool sign-ins are on", async ({ page }) => {
  await openApp(page, app);
  await page.route("**/api/a/tools.clarity", (r) => void r.fulfill({ json: { can: true, state: "off" } }));
  await page.goto(`${app.base}/agent?settings=connections`);
  const find = page.getByLabel("Find a tool");
  await expect(find).toBeVisible({ timeout: 30_000 });
  await expect(page.locator("[data-clarity] [data-tile]")).toBeInViewport();
  await expect(page.getByText("HubSpot", { exact: true })).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/find-0.png` });
  await find.fill("clar");
  await expect(page.locator("[data-clarity]")).toHaveCount(1);
  await expect(page.getByText("HubSpot", { exact: true })).toHaveCount(0);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/find-1.png` });
  // "When I typed in Salesforce, Salesforce is not on the list": every tool is, and Connect carries on after the key.
  const all = page.locator("[data-all-tools]");
  await find.fill("salesforce");
  await expect(all.getByText("Salesforce", { exact: true })).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/find-2.png` });
  let on = false, asked = "";
  await page.route("**/api/v/frame.keys*", async (r) => { const res = await r.fetch({ url: r.request().url().replace(/[?&]since=[^&]*/, "") }); const j = await res.json(); await r.fulfill({ response: res, json: on ? { ...j, rows: [{ tool: "Composio", key: "••••1234", used: "" }] } : j }); });
  await page.route("**/api/a/frame.saveKey", (r) => { on = true; void r.fulfill({ json: { ok: true, masked: "••••1234" } }); });
  // Salesforce is one of our own rows now, so it signs in through that row.
  await page.route("**/api/a/frame.connectTool", (r) => { asked = r.request().postDataJSON()?.id; void r.fulfill({ json: { state: "on" } }); });
  await all.getByRole("button", { name: "Connect", exact: true }).first().click();
  await page.getByPlaceholder("Paste your key").fill("ak_made_up_for_a_test");
  await page.getByRole("button", { name: "Save key" }).click();
  await expect.poll(() => asked).toBe("salesforce");
  await page.unrouteAll({ behavior: "ignoreErrors" });
  await page.route("**/api/a/tools.clarity", (r) => void r.fulfill({ json: { can: true, state: "off" } }));
});

// "Just say connect": Google Ads has one button, no set-up choices; pressed before Composio, Google's page follows the key.
test("Google Ads just says Connect, and opens Google once Composio is connected", async ({ page }) => {
  await openApp(page, app);
  let on = false, asked = "";
  await page.route("**/api/v/frame.keys*", async (r) => { const res = await r.fetch({ url: r.request().url().replace(/[?&]since=[^&]*/, "") }); const j = await res.json(); await r.fulfill({ response: res, json: on ? { ...j, rows: [{ tool: "Composio", key: "••••1234", used: "" }] } : j }); });
  await page.route("**/api/a/frame.saveKey", (r) => { on = true; void r.fulfill({ json: { ok: true, masked: "••••1234" } }); });
  await page.route("**/api/a/frame.connectTool", (r) => { asked = r.request().postDataJSON()?.id; void r.fulfill({ json: { state: "link", url: "https://accounts.google.com/made-up" } }); });
  await page.addInitScript(() => { const w = window as unknown as { opened: string[] }; w.opened = []; window.open = ((u: string) => { w.opened.push(String(u)); return null; }) as typeof window.open; });
  await page.goto(`${app.base}/agent?settings=connections`);
  await page.getByLabel("Find a tool").fill("google ads");
  const all = page.locator("[data-all-tools]");
  const ads = all.locator('[data-tile="Google Ads"]');
  await expect(ads.getByRole("button")).toHaveCount(1, { timeout: 30_000 });
  await expect(ads.getByText(/your own|app/i)).toHaveCount(0);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/google.png` });
  await ads.getByRole("button", { name: "Connect", exact: true }).click();
  await page.getByPlaceholder("Paste your key").fill("ak_made_up_for_a_test");
  await page.getByRole("button", { name: "Save key" }).click();
  await expect.poll(() => asked).toBe("gads");
  await expect.poll(() => page.evaluate(() => (window as unknown as { opened: string[] }).opened.join())).toContain("accounts.google.com");
});

// "When I click on Connect on Google Ads, nothing happens": Settings opened on Connections, then Get set up › Ad accounts.
// Connect asks for Composio right there and goes on by itself; Meta's is the same one button.
for (const [tool, id] of [["Google Ads", "gads"], ["Meta Ads", "meta-ads"]] as const) test(`Get set up › Ad accounts: ${tool} Connect asks for Composio there, then goes on`, async ({ page }) => {
  await openApp(page, app);
  let on = false; const asked: string[] = [];
  await page.route("**/api/v/frame.keys*", async (r) => { const res = await r.fetch({ url: r.request().url().replace(/[?&]since=[^&]*/, "") }); const j = await res.json(); await r.fulfill({ response: res, json: on ? { ...j, rows: [{ tool: "Composio", key: "••••1234", used: "" }] } : j }); });
  await page.route("**/api/a/frame.saveKey", (r) => { on = true; void r.fulfill({ json: { ok: true, masked: "••••1234" } }); });
  await page.route("**/api/a/frame.connectTool", (r) => { if (on) asked.push(r.request().postDataJSON()?.id); void r.fulfill({ json: on ? { state: "link", url: "https://sign-in.example/made-up" } : { state: "setup", say: "not yet" } }); });
  await page.addInitScript(() => { const w = window as unknown as { opened: string[] }; w.opened = []; window.open = ((u: string) => { w.opened.push(String(u)); return null; }) as typeof window.open; });
  await page.goto(`${app.base}/agent`);
  await page.locator("aside").getByRole("button", { name: "Connections" }).click();
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByLabel("Find a tool")).toBeVisible({ timeout: 30_000 });
  await dlg.getByRole("button", { name: "Get set up" }).click();
  await dlg.getByRole("button", { name: "Show the steps" }).click();
  await expect(dlg.getByText(/Use your own/)).toHaveCount(0);
  const connect = dlg.getByRole("button", { name: "Connect", exact: true });
  await expect(connect).toHaveCount(3);
  await connect.nth(tool === "Google Ads" ? 0 : 2).click();
  await expect(dlg.getByPlaceholder("Paste your key")).toBeInViewport();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/setup-${id}.png` });
  await dlg.getByPlaceholder("Paste your key").fill("ak_made_up_for_a_test");
  await dlg.getByRole("button", { name: "Save key" }).click();
  await expect.poll(() => asked.join()).toBe(id);
  await expect.poll(() => page.evaluate(() => (window as unknown as { opened: string[] }).opened.join())).toBe("https://sign-in.example/made-up");
});

// Asked for the page Settings was first opened on, after moving to another one, it stayed where it was.
test("a link to a Settings page works when Settings was first opened on it", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent?settings=providers`);
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByRole("heading", { name: "Data providers" })).toBeVisible({ timeout: 30_000 });
  await dlg.getByRole("button", { name: "Media", exact: true }).click();
  // treg's own button: it comes once the keys are read, and until then the first on the page is fal's.
  await expect(dlg.getByRole("button", { name: "Add key" })).toHaveCount(5, { timeout: 30_000 });
  await dlg.getByRole("button", { name: "Add key" }).first().click();
  await expect(dlg.getByRole("heading", { name: "Data providers" })).toBeVisible();
});

// "Even when I click on Board": Work from the sidebar always stacked its columns top to bottom.
test("Work from the sidebar shows its columns side by side", async ({ page }) => {
  await openApp(page, app);
  await page.route("**/api/v/frame.work*", (r) => void r.fulfill({ json: { version: "t1", summary: { needs: 1, running: 1, waiting: 0, scheduled: 2, done: 1, total: 5, label: "Work" }, next: null,
    rows: [["needs", "chief"], ["running", "search"], ["scheduled", "outbound"], ["scheduled", "linkedin"], ["done", "abm"]].map(([group, agent], i) => ({ id: `w${i}`, agent, group, title: `A made-up piece of work ${i + 1}`, sub: "Every Monday" })) } }));
  await page.goto(`${app.base}/agent`);
  await page.locator("aside").getByRole("button", { name: /^Work/ }).click();
  const cols = page.locator("[data-work-board] > section");
  await expect(cols).toHaveCount(4, { timeout: 30_000 });
  const at = await cols.evaluateAll((x) => x.map((e) => { const r = e.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top), Math.round(r.right)]; }));
  expect(new Set(at.map((x) => x[1])).size, `one row of columns: ${JSON.stringify(at)}`).toBe(1);
  expect(Math.max(...at.map((x) => x[2]!)), "all four fit").toBeLessThanOrEqual(page.viewportSize()!.width);
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/work.png` });
});

// Connections was only inside Settings, where nobody found it: it's in the main sidebar.
test("the main sidebar opens Connections", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent`);
  await page.locator("aside").getByRole("button", { name: "Connections" }).click();
  await expect(page.getByRole("dialog", { name: "Settings" }).getByLabel("Find a tool")).toBeVisible({ timeout: 30_000 });
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/sidebar.png` });
});

// Settings › Media (was Pictures): treg first, on the data key, then the others, each with its logo.
test("Settings › Media says treg makes pictures and videos", async ({ page }) => {
  await openApp(page, app);
  const st = (dataKey: boolean) => page.route("**/api/ads/keys", (r) => void r.fulfill({ json: { keys: {}, pay: "credits", dataKey } }));
  await st(false);
  await page.goto(`${app.base}/agent?settings=pictures`);
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByRole("heading", { name: "Media" })).toBeVisible({ timeout: 30_000 });
  for (const n of ["treg", "fal", "Higgsfield", "ElevenLabs", "OpenAI"]) await expect(dlg.getByText(n, { exact: true })).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/media-off.png` });
  // treg's own button: it comes once the keys are read, and until then the first on the page is fal's.
  await expect(dlg.getByRole("button", { name: "Add key" })).toHaveCount(5, { timeout: 30_000 });
  await dlg.getByRole("button", { name: "Add key" }).first().click();
  await expect(dlg.getByRole("heading", { name: "Data providers" })).toBeVisible();
  await page.unrouteAll({ behavior: "ignoreErrors" });
  await st(true);
  await page.goto(`${app.base}/agent?settings=pictures`);
  await expect(dlg.getByText("There's nothing else to connect", { exact: false })).toBeVisible({ timeout: 30_000 });
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/media-on.png` });
});

// An answer froze half-way (its Continue never came): more words arriving in the very frame the shown part caught up
// left nothing moving it on. Frames are run by hand here, so it happens every time.
test("an answer's words keep coming when more arrive just as it catches up", async ({ page }) => {
  const built = await build({ stdin: { resolveDir: join(process.cwd(), "src/components/agent-frame"), loader: "tsx", contents: `
    import { useState } from "react"; import { createRoot } from "react-dom/client"; import { useReveal } from "./reveal";
    const frames = []; window.requestAnimationFrame = (f) => frames.push(f); window.cancelAnimationFrame = (n) => { frames[n - 1] = null; };
    let at = performance.now(), i = 0, say;
    // One frame; "with" is what arrives in it.
    window.frame = (extra) => { at += 50; const end = frames.length; while (i < end) frames[i++]?.(at); if (extra) say((x) => x + extra); };
    function A() { const [w, set] = useState("one two three"); say = set; const r = useReveal("a", w, false); return <p data-n={w.length}>{r.text}</p>; }
    createRoot(document.body.appendChild(document.createElement("div"))).render(<A />);` },
    bundle: true, write: false, format: "iife", jsx: "automatic", define: { "process.env.NODE_ENV": '"production"' } });
  await page.goto("about:blank");
  await page.addScriptTag({ content: built.outputFiles[0]!.text });
  await page.locator("p").waitFor({ state: "attached" });
  const run = (extra?: string) => page.evaluate(async (x) => { (window as unknown as { frame: (x?: string) => void }).frame(x); await new Promise((r) => setTimeout(r, 5)); }, extra);
  // Every frame brings a word, so some land exactly as it catches up.
  for (let k = 0; k < 12; k++) await run(" four");
  for (let k = 0; k < 40; k++) await run();
  await expect(page.locator("p")).toHaveText(`one two three${" four".repeat(12)}`);
});

// Right after an answer, the chat reads itself back from the server: its card was built again, and a click or typed words
// at that moment were lost.
test("a card stays as it is when the chat catches up", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent`);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  let caughtUp = false;
  await page.route("**/api/v/chief.chat?*", async (r) => {
    const res = await r.fetch(); const has = (await res.text()).includes("GOALWALK");
    if (has) await new Promise((x) => setTimeout(x, 3000));
    await r.fulfill({ response: res }); caughtUp ||= has;
  });
  await send(page, "Book more demos GOALWALK again");
  const goal = page.getByRole("region", { name: "Goal", exact: true });
  await expect(goal).toBeVisible({ timeout: 60_000 });
  await goal.evaluate((n) => { (n as HTMLElement).dataset.same = "yes"; });
  expect(caughtUp, "seen before it caught up").toBe(false);
  await expect.poll(() => caughtUp, { timeout: 20_000 }).toBe(true);
  await page.waitForTimeout(1500);
  await expect(goal).toHaveAttribute("data-same", "yes");
});

// The menu bar panel hands an agent a message: every chat says it, once. Only the Chief's did; the others opened and lost it.
test("a message handed to any agent's chat is sent there, once", async ({ page }) => {
  test.setTimeout(240_000);
  await openApp(page, app);
  for (const a of ["search", "linkedin", "ads", "outbound", "abm"]) {
    await page.goto(`${app.base}/agent/${a}?ask=${encodeURIComponent(`HANDEDWALK for ${a}`)}`);
    await expect(page.getByText("HANDED-ANSWER").first(), a).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText(`HANDEDWALK for ${a}`, { exact: true })).toHaveCount(1);
    expect(page.url()).not.toContain("ask=");
  }
});

// The small window said "nothing" three times and listed its own housekeeping. Nothing waiting: what to start instead.
test("The small window offers something to start when nothing waits", async ({ page }) => {
  await openApp(page, app);
  await page.waitForURL("**/agent"); // signing in goes on to the home screen: opening another page before that is cut off
  await page.route("**/api/v/chief.suggestions*", async (r) => { const res = await r.fetch(); const j = await res.json(); await r.fulfill({ response: res, json: { ...j, rows: [], items: [], open_count: 0, brief: { id: "b1", day: "2026-12-29", made_at: new Date().toISOString(), title: "Your morning brief", happened: ["Quiet since the last brief: nothing new came in."], needs: [], open: 0, today: [], quiet: true } } }); });
  await page.goto(`${app.base}/agent/quick`);
  await expect(page.getByText("Nothing is waiting for you. What should we work on?")).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(/morning brief|Nothing new|Nothing needs you/)).toHaveCount(0);
  await expect(page.getByLabel("Ask Chief of staff")).toBeFocused();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/quick-quiet.png` });
});

// No Help in the sidebar of any agent, and "Run agents 24/7" in all of them, in view, one click from the calendar. Where a server really is needed
// (Settings › Always on) the row still opens the calendar, and that window has the app's own look: a dimmed page
// behind it and a solid header (it was see-through with plain browser buttons).
test("no Help in the sidebar, Run agents 24/7 in view on every agent; the booking window from Settings has the app's look", async ({ page }) => {
  await page.route("**/api/desktop/asleep", (r) => r.fulfill({ json: { desktop: true } }));
  await openApp(page, app);
  for (const path of ["/agent", "/agent/abm", "/agent/outbound", "/agent/linkedin", "/agent/search"]) {
    await page.goto(`${app.base}${path}`);
    await expect(page.getByRole("button", { name: /^Settings/ }).or(page.getByRole("link", { name: /^Settings/ })).first(), path).toBeVisible({ timeout: 30_000 });
    await expect(page.getByRole("button", { name: "Help", exact: true }), `${path}: no Help`).toHaveCount(0);
    await expect(page.locator("aside").getByRole("button", { name: /^Run agents 24\/7/ }), `${path}: the 24/7 button`).toBeInViewport({ ratio: 1 });
  }
  await page.locator("aside").getByRole("button", { name: /^Run agents 24\/7/ }).click();
  const booking = page.getByRole("dialog", { name: "Book a call" });
  await expect(booking).toBeInViewport({ ratio: 1 });
  if (process.env.SHOTS) await page.waitForTimeout(6000).then(() => page.screenshot({ path: `${process.env.SHOTS}/book.png` }));
  await booking.getByRole("button", { name: "Close" }).click();
  await expect(booking).toHaveCount(0);
  // A small window: the agents scroll, the button doesn't.
  await page.setViewportSize({ width: 1024, height: 620 });
  await expect(page.locator("aside").getByRole("button", { name: /^Run agents 24\/7/ })).toBeInViewport({ ratio: 1 });
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/side.png` });
  await page.setViewportSize({ width: 1456, height: 900 });
  await page.goto(`${app.base}/agent?settings=team`);
  await page.getByRole("dialog", { name: "Settings" }).getByRole("button", { name: "Book a call" }).first().click({ timeout: 30_000 });
  const dlg = page.getByRole("dialog", { name: "Book a call" });
  await expect(dlg).toBeVisible();
  const look = await dlg.evaluate((d) => ({ bg: getComputedStyle(d).backgroundColor, close: getComputedStyle(d.querySelector("button")!).borderTopWidth, inRoot: !!d.closest(".agent-root") }));
  expect(look.inRoot).toBe(true); expect(look.close).toBe("0px"); expect(look.bg).not.toBe("rgba(0, 0, 0, 0)");
});

// the "Set up email finding" card pointed to ABM › Data providers; it opens Settings › Data providers.
// The server's card (crates/areas/src/b/suggest.rs) is checked by areas/tests/suggest.rs; this is the click.
test("the 'Set up email finding' card opens Settings › Data providers", async ({ page }) => {
  const card = { id: "00000000-0000-4000-8000-000000000183", agent: "abm", kind: "abm.emailSetup", subject: "account:brightline.com", status: "open",
    title: "Set up email finding to reach 2 people at Brightline Health.", why: "2 people at Brightline Health have no email. Email finding isn't set up yet.",
    source: "from your buying groups", action: { label: "Set up email finding", open: { agent: "chief", params: { settings: "providers" } }, done: "Opened Settings" },
    paid: null, urgent: false, evidence: [], created_at: new Date().toISOString() };
  await page.route("**/api/v/chief.suggestions*", (r) => r.fulfill({ json: { version: 1, summary: { items: [card], open_count: 1, checked_at: new Date().toISOString() }, rows: [card], nextCursor: null, updatedAt: new Date().toISOString() } }));
  await page.route("**/api/a/chief.suggestionDone", (r) => r.fulfill({ json: { ok: true, said: "Opened Settings" } }));
  // "For today" lives on the Chief's Dashboard, never in a chat.
  await openApp(page, app);
  await page.goto(`${app.base}/agent/chief?view=dashboard`);
  await page.getByRole("button", { name: "Set up email finding" }).first().click({ timeout: 30_000 });
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg).toBeVisible({ timeout: 20_000 });
  await expect(dlg.locator('[aria-current="page"]')).toHaveText(/Data providers/);
});

// The loop is offered as a card once a tool is connected: its button opens the right agent's chat with the ask already
// said, once, and the answer comes there.
test("LOOP a card starts the chat it's about, once", async ({ page }) => {
  test.setTimeout(240_000);
  const card = (n: number, agent: string, label: string, ask: string) => ({ id: `00000000-0000-4000-8000-0000000004${n}`, agent, kind: n === 10 ? "ads.wastedSearches" : "chief.startLoop", subject: `s${n}`, status: "open",
    title: `Card ${n}`, why: "Why", source: "from Google Ads", action: { label, open: { agent, params: { ask } } }, paid: null, urgent: false, evidence: [], created_at: new Date().toISOString() });
  const cards = [card(10, "ads", "See which to block", "LOOPWALK searches"), card(11, "chief", "Set it up", "LOOPWALK weekly"),
    ...["search", "linkedin", "outbound", "abm"].map((a, i) => card(12 + i, a, `Ask ${a}`, `LOOPWALK handed to ${a}`))];
  await page.route("**/api/v/chief.suggestions*", (r) => r.fulfill({ json: { version: 1, summary: { items: cards, open_count: cards.length, checked_at: new Date().toISOString() }, rows: cards, nextCursor: null, updatedAt: new Date().toISOString() } }));
  await page.route("**/api/a/chief.suggestionDone", (r) => r.fulfill({ json: { ok: true, said: "Opened" } }));
  await openApp(page, app);
  for (const [label, ask, answer, path] of [["See which to block", "LOOPWALK searches", "LOOP-ADS", "/agent/ads"], ["Set it up", "LOOPWALK weekly", "LOOP-CHIEF", "/agent"],
    // Every agent has its own chat: only the Chief's used to take the words, the others opened and lost them.
    ...["search", "linkedin", "outbound", "abm"].map((a) => [`Ask ${a}`, `LOOPWALK handed to ${a}`, "LOOP-HANDED", `/agent/${a}`])]) {
    await page.goto(`${app.base}/agent/chief?view=dashboard`);
    await page.getByRole("button", { name: label }).first().click({ timeout: 30_000 });
    await expect(page.getByText(answer).first()).toBeVisible({ timeout: 30_000 });
    expect(new URL(page.url()).pathname).toBe(path);
    await expect(page.getByRole("main").getByText(ask, { exact: true })).toHaveCount(1);
  }
});

// "Morning, Alex. Nothing needs you today" and the For today / morning brief card
// were added into the middle of a conversation, even at 7 PM. A chat never shows the brief or For today; a reopened
// chat shows no opening at all below its messages; a new chat's one line follows the clock.
test("Brief out of the chat: no For today or brief in a chat, no opening mid-conversation, the greeting follows the clock", async ({ page }) => {
  const card = { id: "00000000-0000-4000-8000-000000000525", agent: "search", kind: "search.x", subject: "x", status: "open", title: "BRIEF-CARD title", why: "w",
    source: "s", action: { label: "BRIEF-CARD go", open: { agent: "chief" }, done: "ok" }, paid: null, urgent: false, evidence: [], created_at: new Date().toISOString() };
  await page.route("**/api/v/chief.suggestions*", (r) => r.fulfill({ json: { version: 1, summary: { items: [card], open_count: 1, checked_at: new Date().toISOString(), brief: { id: "b1", day: "2026-12-25", made_at: new Date().toISOString(), title: "BRIEF-TEXT your morning brief", happened: ["BRIEF-TEXT happened"], needs: [], open: 1, today: [] }, brief_at: new Date().toISOString() }, rows: [card], nextCursor: null, updatedAt: new Date().toISOString() } }));
  await page.route("**/api/v/chief.brief*", (r) => r.fulfill({ json: { version: 1, summary: { text: "Morning, Sam. BRIEF-TEXT nothing needs you today." }, rows: [], nextCursor: null, updatedAt: new Date().toISOString() } }));
  await page.route("**/api/v/frame.work*", (r) => editReply(r, (b) => { if (b?.summary && typeof b.summary === "object") b.summary.done = Math.max(1, Number(b.summary.done) || 0); }));
  // 7 PM in the browser.
  await page.clock.setFixedTime(new Date(2026, 11, 25, 19, 0, 0));
  await openApp(page, app);
  await page.goto(`${app.base}/agent`);
  const log = page.getByRole("log", { name: "Conversation" });
  await expect(log).toBeVisible({ timeout: 30_000 });
  await page.waitForTimeout(2000);
  for (const x of ["BRIEF-TEXT", "BRIEF-CARD", "For today", "Nothing needs you", "Morning,"]) await expect(log.getByText(x), `no "${x}" in the chat`).toHaveCount(0);
  await expect(log.getByText(/^Evening/).first(), "7 PM says Evening").toBeVisible();
  await send(page, "Brief check question one");
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  await page.reload();
  await expect(log.getByText("Brief check question one")).toBeVisible({ timeout: 30_000 });
  await page.waitForTimeout(2000);
  // The new chat's line stays where it was, at the top; nothing is added below the conversation.
  const after = (await log.innerText()).split("Brief check question one")[1] ?? "";
  expect(after, "no opening added below the conversation").not.toMatch(/Evening|Morning|Afternoon|needs? you/);
  expect(await log.getByText(/^(Evening|Morning|Afternoon)/).count(), "the opening once").toBeLessThanOrEqual(1);
  for (const x of ["BRIEF-TEXT", "BRIEF-CARD", "For today"]) await expect(log.getByText(x)).toHaveCount(0);
  // The brief and For today are on the Dashboard.
  await page.goto(`${app.base}/agent/chief?view=dashboard`);
  await expect(page.getByText("BRIEF-CARD title").first(), "For today on the Dashboard").toBeVisible({ timeout: 30_000 });
  // No suggestion chips above any chat box.
  for (const path of ["/agent", "/agent/search", "/agent/abm", "/agent/outbound", "/agent/linkedin", "/agent/pr", "/agent/creatives"]) {
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input, [data-composer]").first().waitFor({ timeout: 30_000 });
    await page.waitForTimeout(800);
    await expect(page.locator("[data-suggestions]"), `${path}: no suggestion chips`).toHaveCount(0);
    await expect(page.getByLabel("Suggested next steps"), `${path}: no suggestion chips`).toHaveCount(0);
  }
});

// a custom agent promised "I'll do that" and nothing ran. Live: what you ask goes to the Chief's chat, which
// answers on your own AI (custom-app.tsx:30).
// (found while writing this test): the server names custom agents "ca-…" (setup.rs frame.addCustomAgent) but
// /agent/<id> opened only "x-…" ids, so a live custom agent said "No agent called that"; any id now opens the agent.
test("a custom agent's ask lands in the Chief's chat and reaches the AI", async ({ page }) => {
  const made = await app.action("frame.addCustomAgent", { name: "Post Helper", face: { shape: "linkedin", tone: "linkedin" }, does: ["Writes LinkedIn posts"], tools: [] });
  expect(made.status, JSON.stringify(made.body)).toBe(200);
  const id = (made.body.id ?? made.body.result?.id) as string;
  await openApp(page, app);
  await page.goto(`${app.base}/agent/${id}`);
  const box = page.getByRole("textbox", { name: "Message" });
  await box.fill("Draft a post about contract review clauses");
  await box.press("Enter");
  await expect(page, "the ask moved to the Chief's chat").toHaveURL(/\/agent(\/chief)?(\?|$)/, { timeout: 20_000 });
  await expect(page.getByText(/I'll do that with/)).toHaveCount(0);
  let reached = false;
  for (let i = 0; i < 120 && !reached; i++) { reached = (await app.aiCalls()).some((c: { ask?: string }) => /contract review clauses/.test(c.ask ?? "")); if (!reached) await page.waitForTimeout(500); }
  expect(reached, "the ask reached the AI").toBe(true);
  await expect(page.getByRole("log", { name: "Conversation" }).getByText(/contract review clauses/).first()).toBeVisible({ timeout: 30_000 });
});

// ------------------------------------------------------------------------------------------------ the desktop start page

// the error page was squashed under the window buttons (the Mac window's traffic lights sit in the top 28 px of
// the first 80 px). The recover screen (desktop/dist start page + start.js, recover.rs's screens) clears them.
test("the desktop recover screen's title and buttons sit below the window buttons", async ({ page }) => {
  await page.setViewportSize({ width: 1100, height: 700 });   // the Mac app's smallest window (main.rs min_inner_size)
  await page.goto("file://" + join(ROOT, "desktop/dist/index.html"));
  await page.evaluate(() => (window as unknown as { gtmShow: (s: unknown) => void }).gtmShow({
    kind: "keys-missing", title: "Your saved sign-ins need reconnecting",
    text: "GTM Engineers couldn't find the keys that open your data on this computer. This happens after moving to a new computer or resetting the keychain. Your data is still here and nothing was changed.\n\nRestore a backup to get everything back (you'll need its backup code). Or keep your data and reconnect: your companies, chats and work stay; connected accounts and pasted API keys need connecting again.",
    actions: [{ action: "restore", label: "Restore a backup…" }, { action: "reconnect", label: "Keep my data and reconnect" }, { action: "restart", label: "Try again" }],
    detail: Array.from({ length: 30 }, (_, i) => `line ${i + 1}: keychain said no`).join("\n"),
  }));
  const h1 = await page.locator("h1").boundingBox();
  expect(h1, "the title").not.toBeNull();
  expect(h1!.y, "the title's top is below the window buttons").toBeGreaterThanOrEqual(28);
  // Nothing readable or clickable inside the traffic-light corner.
  const inCorner = await page.evaluate(() => [...document.querySelectorAll("h1, p, button, input, summary")].filter((e) => { const r = e.getBoundingClientRect(); return r.width && r.height && r.top < 28 && r.left < 80; }).map((e) => e.textContent?.slice(0, 40)));
  expect(inCorner, "elements under the window buttons").toEqual([]);
  // And all of it fits in the window: the last button isn't pushed off the bottom.
  const last = await page.locator(".problem .buttons button").last().boundingBox();
  expect(last!.y + last!.height).toBeLessThanOrEqual(700);
});

// ------------------------------------------------------------------------------------------------ the walks' own server

// (partly) walks silently ran a stale release server. stack.mjs must not pick a server binary older than the
// source tree, and the app must say which build it is (a build id that matches HEAD).
test("the walk refuses a server binary older than the source tree, and the app shows its build id", async () => {
  test.fixme(true, "partly: web/e2e/stack.mjs still prefers release over debug unless GTM_SERVER_BIN");
  const t = mkdtempSync(join(tmpdir(), "gtm-r7-"));
  for (const p of ["release", "debug"]) { mkdirSync(join(t, p)); writeFileSync(join(t, p, "gtm-server"), "#!/bin/sh\n"); }
  const old = new Date("2020-01-01T00:00:00Z");
  utimesSync(join(t, "release", "gtm-server"), old, old);   // a release build from long before today's sources
  const saved = { bin: process.env.GTM_SERVER_BIN, target: process.env.CARGO_TARGET_DIR };
  delete process.env.GTM_SERVER_BIN; process.env.CARGO_TARGET_DIR = t;
  let picked = ""; let refused = false;
  try { picked = serverBin(); } catch { refused = true; } finally {
    if (saved.bin === undefined) delete process.env.GTM_SERVER_BIN; else process.env.GTM_SERVER_BIN = saved.bin;
    if (saved.target === undefined) delete process.env.CARGO_TARGET_DIR; else process.env.CARGO_TARGET_DIR = saved.target;
  }
  expect(refused || picked === join(t, "debug", "gtm-server"), `picked the stale ${picked}`).toBe(true);
  const head = execFileSync("git", ["rev-parse", "--short", "HEAD"], { cwd: ROOT, encoding: "utf8" }).trim();
  const health = await (await fetch(`${app.base}/api/health`)).text();
  expect(health, "the app's build id").toContain(head);
});

// ------------------------------------------------------------------------------------------------ demo pages

// demo pages (Fernway, "Sarah", a made-up shared report) were reachable on a real company. Every route on a real
// company ("My company") must be free of the demo's names.
test("no route shows the demo company's names on a real company", async ({ page, context }) => {
  test.setTimeout(30 * 60_000);
  await openApp(page, app);
  const all = routes(), bad: string[] = [];
  const DEMO = /\b(Fernway|Brightwell|Sarah)\b/;
  let next = 0;
  const tab = async () => {
    for (let i = next++; i < all.length; i = next++) {
      const path = all[i]!;
      const p = await context.newPage();
      try {
        await p.goto(app.base + path, { waitUntil: "domcontentloaded", timeout: 30_000 });
        await pageProblems(p);
        const text = await p.evaluate(() => document.body?.innerText ?? "");
        const m = DEMO.exec(text);
        if (m) bad.push(`${path}: "${text.slice(Math.max(0, m.index - 40), m.index + 40).replace(/\s+/g, " ")}"`);
      } catch (e) { /* a page that doesn't open is the route walk's to report */ void e; }
      await p.close();
    }
  };
  await Promise.all([tab(), tab(), tab(), tab()]);
  expect(bad, "routes showing demo names on a real company").toEqual([]);
});

// ------------------------------------------------------------------------------------------------ first run

test.describe("first run on a fresh company", () => {
  test.describe.configure({ mode: "serial" });
  let fresh: App;
  test.beforeAll(async () => { fresh = await freshApp(); });
  test.afterAll(async () => { await fresh?.stop(); });

  // no AI on the Mac: lead them to download and sign in to Claude / ChatGPT, never a key field; once installed,
  // "I found Claude Code" without a reload.
  test("no AI on the Mac: Download Claude / ChatGPT, no key field; installed → found without a reload", async ({ page }) => {
    const shims = ["claude", "codex"].map((n) => join(fresh.fakeBin, n));
    for (const f of shims) renameSync(f, `${f}.off`);   // the fake Claude Code and Codex aren't installed
    try {
      await openApp(page, fresh);
      await page.getByLabel("Your name").fill("Sam");
      await page.getByRole("button", { name: "Save my name" }).click();
      await expect(page.getByRole("button", { name: "Download Claude" })).toBeVisible({ timeout: 30_000 });
      await expect(page.getByRole("button", { name: "Download ChatGPT" })).toBeVisible();
      expect(await page.locator('input[type="password"], input[placeholder*="key" i], input[aria-label*="key" i]').count(), "a key field").toBe(0);
      await expect(page.getByText(/API key|paste/i)).toHaveCount(0);
    } finally {
      for (const f of shims) renameSync(`${f}.off`, f);
    }
    await page.getByRole("button", { name: "Check again" }).click();
    await expect(page.getByText(/I found Claude Code on this Mac/)).toBeVisible({ timeout: 30_000 });
    await expect(page.getByLabel("Your website")).toBeVisible();
  });
});

test.describe("first run, Settings › Your AI already set", () => {
  test.describe.configure({ mode: "serial" });
  let fresh: App;
  test.beforeAll(async () => { fresh = await freshApp(); });
  test.afterAll(async () => { await fresh?.stop(); });

  // first run asked for the AI again after it was added in Settings › Your AI (it looked in the wrong place).
  // In a browser (no Mac app) the AI is what /api/ai says: here a saved API key.
  test("a key saved in Settings › Your AI: first run doesn't ask for an AI", async ({ page }) => {
    await page.route("**/api/ai", async (r) => {
      if (r.request().method() !== "GET") return r.continue();
      const row = (p: string) => ({ provider: p, status: "disconnected", account: null, plan: null, login_url: null, login_code: null, last_error: null, connected_at: null, last_ok_at: null });
      await r.fulfill({ json: { ready: true, claude: row("claude"), chatgpt: row("chatgpt"), prefer: "claude", writer: "key", waiting: false, key: { provider: "anthropic", last4: "AbCd", last_error: null, added_at: new Date().toISOString() } } });
    });
    await page.goto(`${fresh.base}/auth/pair#code=${fresh.pairCode}`);
    await page.waitForURL((u) => !u.pathname.startsWith("/auth/"), { timeout: 30_000 });
    await page.getByLabel("Your name").fill("Sam");
    await page.getByRole("button", { name: "Save my name" }).click();
    await expect(page.getByLabel("Your website"), "first run goes straight to the website").toBeVisible({ timeout: 30_000 });
    await expect(page.getByRole("button", { name: "Set up your AI" })).toHaveCount(0);
    await expect(page.getByText(/can't find one here yet/)).toHaveCount(0);
  });
});

test.describe("after first run", () => {
  test.describe.configure({ mode: "serial" });
  let fresh: App;
  test.beforeAll(async () => { fresh = await freshApp(); });
  test.afterAll(async () => { await fresh?.stop(); });

  // (partly) the "You're set" screen greeted with "A few quick questions"; "Write an article" showed twice.
  // The first message used to be a script pretending to be the Chief (a post on a topic already on the site, for any
  // goal). What they say matters most is now a normal chat message, answered by their own AI, once, and it stays.
  test("the end of first run: their goal is said in the chat and their own AI answers it, no script, no cards", async ({ page }) => {
    await firstRun(page, fresh);
    const log = page.getByRole("log", { name: "Conversation" });
    // The whole answer, not one still being typed out.
    await expect(page.getByRole("button", { name: "Good answer" }).first()).toBeVisible({ timeout: 30_000 });
    const text = await page.locator("main").innerText();
    expect(text).not.toMatch(/A few quick questions|Start something|where I'd start|connect these first|data comes from/i);
    expect(await log.getByRole("button", { name: /^(Start|Run)\b/ }).count(), "first-job cards").toBe(0);
    // The fake AI quotes the ask in its answer: that isn't the goal said again.
    expect((text.replace(/I heard "[^"]*"/g, "").match(/More demos/g) ?? []).length, "their goal is said once").toBe(1);
    const goals = (await fresh.aiCalls()).filter((c: { ask: string }) => /^More demos/.test(c.ask));
    expect(goals.length, "one run for one goal").toBe(1);
    await page.reload();
    await expect(page.getByText(/More demos/).first()).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText(/Fake answer \d+|GOAL-ANSWER/).first()).toBeVisible();
  });

  // Open item 5b: "Add a company" in the company menu makes a second company, switches to it, and the Chief's first
  // run sets it up (the person's name is known, so it goes straight to the AI and the website).
  test("064 Add a company: a second company opens with its own first run", async ({ page }) => {
    await openApp(page, fresh);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.getByRole("button", { name: /Fernway/ }).last().click();
    await page.getByRole("dialog", { name: "Company" }).getByRole("button", { name: "Add a company" }).click();
    await page.waitForURL(/\/agent(\?|$)/, { timeout: 30_000 });
    await expect(page.getByLabel("Your website")).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText(/I found Claude Code on this Mac/)).toBeVisible();
    // Both companies are in the menu now; switching back works.
    await page.getByRole("button", { name: /New company/ }).last().click();
    await expect(page.getByRole("dialog", { name: "Company" }).getByRole("button", { name: /Fernway/ })).toBeVisible();
  });

  // Search couldn't be opened after set-up: the last save was lost and Search bounced home.
  test("after first run, Search opens and stays open", async ({ page }) => {
    await openApp(page, fresh);
    await page.getByRole("link", { name: "Search & AI answers" }).click();
    await expect(page).toHaveURL(/\/agent\/search(\?|$)/, { timeout: 20_000 });
    await page.waitForTimeout(4_000);
    expect(new URL(page.url()).pathname, "still on Search after 4 s").toBe("/agent/search");
    await expect(page.getByRole("heading", { level: 1, name: /Search/ })).toBeVisible();
    await page.reload();
    await page.waitForTimeout(3_000);
    expect(new URL(page.url()).pathname, "still on Search after a reload").toBe("/agent/search");
  });
});

// ------------------------------------------------------------------------------------------------ chat identity

/** Every chief.ask the page sends: its chat id and words. */
function asksSent(page: Page): { chatId: string; ask: string }[] {
  const seen: { chatId: string; ask: string }[] = [];
  page.on("request", (r) => { if (r.method() === "POST" && r.url().includes("/api/a/chief.ask")) { try { const b = JSON.parse(r.postData() ?? "{}"); seen.push({ chatId: b.chatId, ask: b.ask }); } catch { /* not JSON */ } } });
  return seen;
}

// ABM, Outbound and the media agents made a new chat on every visit and kept their messages only
// on screen, so leaving and coming back showed an empty chat (the answer's Stop gone, follow-ups without context).
// Now each keeps its chat per company and person and loads its messages from the server.
test("C5-6 ask, leave, come back: the same chat shows, with its answer's Stop, and follow-ups stay in it", async ({ page }) => {
  test.setTimeout(6 * 60_000);
  const errors = watch(page);
  const sent = asksSent(page);
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent/outbound", "/agent/linkedin"]) {
    const tag = path.split("/").pop()!;
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    const first = `Which accounts matter most C5 ${tag}`;
    await send(page, first);
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: answered`).toBeVisible({ timeout: 60_000 });
    // A slow answer still going when we leave.
    await app.fault("slow", 1, 25_000, `A long answer C5 ${tag}`);
    const slow = `A long answer C5 ${tag}`;
    await send(page, slow);
    await expect(page.getByRole("button", { name: "Stop", exact: true }), `${path}: Stop while it runs`).toBeVisible({ timeout: 30_000 });
    await page.goto(app.base + "/agent");
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.goto(app.base + path);
    await expect(page.getByText(first, { exact: true }).first(), `${path}: the first question after coming back`).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText(slow, { exact: true }).first(), `${path}: the running one after coming back`).toBeVisible();
    const stop = page.getByRole("button", { name: "Stop", exact: true });
    await expect(stop, `${path}: its Stop after coming back`).toBeVisible({ timeout: 30_000 });
    await stop.click();
    // A follow-up goes to the same chat on the server.
    await send(page, `And the next step C5 ${tag}`);
    await expect.poll(() => sent.filter((s) => s.ask.endsWith(`C5 ${tag}`)).length, { timeout: 30_000 }).toBe(3);
    const ids = new Set(sent.filter((s) => s.ask.endsWith(`C5 ${tag}`)).map((s) => s.chatId));
    expect(ids.size, `${path}: one chat (${[...ids].join(", ")})`).toBe(1);
  }
  expect(errors, "browser errors").toEqual([]);
});

// ABM, Outbound and the media agents had no Past chats menu (the Chief and Search did), so
// an older chat couldn't be picked there. Each now has it, with search; opening one brings its messages back and a
// follow-up goes to that chat.
test("Past chats in ABM, Outbound and LinkedIn: find an older chat by its words, open it, carry on in it", async ({ page }) => {
  test.setTimeout(6 * 60_000);
  const errors = watch(page);
  const sent = asksSent(page);
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent/outbound", "/agent/linkedin"]) {
    const tag = path.split("/").pop()!;
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    const old = `Older question PC ${tag} zebrafish`;
    await send(page, old);
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: answered`).toBeVisible({ timeout: 60_000 });
    await expect.poll(() => sent.filter((x) => x.ask === old).length, { timeout: 30_000 }).toBe(1);
    const oldId = sent.find((x) => x.ask === old)!.chatId;
    // New chat, then Past chats from the same ⋯ menu.
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
    await expect(page.getByText(old, { exact: true }), `${path}: New chat is empty`).toHaveCount(0, { timeout: 10_000 });
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "Past chats", exact: true }).or(page.getByRole("button", { name: "Past chats", exact: true })).first().click();
    const panel = page.getByRole("region", { name: "Past chats" }).or(page.locator("section[aria-label='Past chats']")).first();
    await expect(panel, `${path}: Past chats opens`).toBeVisible({ timeout: 15_000 });
    await panel.getByLabel("Search chats").fill("zebrafish");
    await panel.getByRole("button", { name: "Open", exact: true }).first().click({ timeout: 20_000 });
    await expect(page.getByText(old, { exact: true }).first(), `${path}: the older chat's question is back`).toBeVisible({ timeout: 30_000 });
    const next = `Follow-up PC ${tag}`;
    await send(page, next);
    await expect.poll(() => sent.find((x) => x.ask === next)?.chatId, { timeout: 30_000 }).toBe(oldId);
  }
  expect(errors, "browser errors").toEqual([]);
});

// Switching chats could show another chat's messages: a slow load of chat A arriving after B
// opened replaced B, and a failed load of B left A on screen (with A's Continue under B). The saved messages are now
// kept per company, person and chat; a late answer for another chat is dropped and a failed load shows nothing old.
async function twoChats(page: Page, path: string, sent: { chatId: string; ask: string }[]) {
  const tag = path.split("/").pop() || "chief";
  await page.goto(app.base + path);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  const a = `Alpha switch ${tag} heron`, b = `Bravo switch ${tag} otter`;
  for (const q of [a, b]) {
    if (q === b) {
      await page.locator('button[aria-label="More"]').first().click();
      await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
      await expect(page.getByText(a, { exact: true })).toHaveCount(0, { timeout: 10_000 });
    }
    await send(page, q);
    await expect.poll(() => sent.find((x) => x.ask === q)?.chatId, { timeout: 30_000 }).toBeTruthy();
    await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  }
  return { a, b, aId: sent.find((x) => x.ask === a)!.chatId, bId: sent.find((x) => x.ask === b)!.chatId };
}
async function openPast(page: Page, word: string) {
  const panel = page.locator("section[aria-label='Past chats']").or(page.getByRole("region", { name: "Past chats" })).first();
  if (!(await panel.isVisible().catch(() => false))) {
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "Past chats", exact: true }).or(page.getByRole("button", { name: "Past chats", exact: true })).first().click();
  }
  await expect(panel).toBeVisible({ timeout: 15_000 });
  await panel.getByLabel("Search chats").fill(word);
  // The search matches on any of the words, so other chats may show too: open the one asked for.
  const open = panel.locator("div", { hasText: word }).filter({ has: page.getByRole("button", { name: "Open", exact: true }) }).last().getByRole("button", { name: "Open", exact: true });
  await open.click({ timeout: 20_000 });
}
test("switching chats: A's slow load never replaces B; B failing to load never leaves A on screen", async ({ page }) => {
  test.setTimeout(8 * 60_000);
  const sent = asksSent(page);
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent", "/agent/linkedin"]) {
    const { a, b, aId, bId } = await twoChats(page, path, sent);
    // A's messages come back slowly; B opens while A's are still on their way.
    await page.route("**/api/v/chief.chat*", async (r) => { if (r.request().url().includes(encodeURIComponent(aId)) || r.request().url().includes(aId)) await new Promise((res) => setTimeout(res, 4000)); await r.continue(); });
    await openPast(page, "heron");
    await openPast(page, "otter");
    await expect(page.getByText(b, { exact: true }).first(), `${path}: B shows`).toBeVisible({ timeout: 30_000 });
    await page.waitForTimeout(5500);
    await expect(page.getByText(a, { exact: true }), `${path}: A's late answer never replaces B`).toHaveCount(0);
    await expect(page.getByText(b, { exact: true }).first()).toBeVisible();
    await page.unroute("**/api/v/chief.chat*");
    // B's messages fail to load: A, open before, must not stay.
    await openPast(page, "heron");
    await expect(page.getByText(a, { exact: true }).first(), `${path}: A shows`).toBeVisible({ timeout: 30_000 });
    await page.route("**/api/v/chief.chat*", (r) => (r.request().url().includes(bId) || r.request().url().includes(encodeURIComponent(bId)) ? r.fulfill({ status: 500, json: { error: "down" } }) : r.continue()));
    await openPast(page, "otter");
    await page.waitForTimeout(3000);
    await expect(page.getByText(a, { exact: true }), `${path}: A gone when B fails to load`).toHaveCount(0);
    await page.unroute("**/api/v/chief.chat*");
  }
});

// New chat picked from the "…" menu left the cursor on that menu's button as it closed, so the next words typed went
// nowhere (and Enter opened the menu again). A person's keys go to whatever has the cursor: nothing is clicked here.
test("New chat from the menu: you can type straight away, in every agent", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  await openApp(page, app);
  for (const path of ["/agent", "/agent/abm", "/agent/outbound", "/agent/linkedin", "/agent/pr", "/agent/search", "/agent/newsletter", "/agent/creatives"]) {
    await page.goto(app.base + path);
    const box = page.locator("#agent-composer-input");
    await box.waitFor({ timeout: 30_000 });
    await page.waitForTimeout(800);
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).last().click();
    // The menu closes first (longer on a slow machine), then the cursor is in the box: nobody clicked it there.
    await expect(box, `${path}: the cursor is in the box`).toBeFocused({ timeout: 5000 });
    await page.keyboard.type("typed at once");
    await expect(box, `${path}: the words are in the box`).toHaveValue("typed at once", { timeout: 5000 });
    await box.fill("");
  }
});

// every agent's chat takes a file. A real company's file goes to the app,
// which reads its text; the question names it ("Attached: <name> · <id>") and the agent reads it with its attachment
// tool. Before, a real company's chat had no "+" at all.
test("Attach a file in every agent's chat: the question names it and the agent can read it", async ({ page }) => {
  test.setTimeout(6 * 60_000);
  const sent = asksSent(page);
  await openApp(page, app);
  for (const path of ["/agent", "/agent/abm", "/agent/outbound", "/agent/linkedin", "/agent/pr"]) {
    const tag = path.split("/").pop() || "chief";
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1000);
    await page.getByRole("button", { name: "Attach" }).first().click();
    await expect(page.getByText("Add a picture"), `${path}: a picture too (the Mac app's own Claude Code sees it)`).toBeVisible();
    const [fc] = await Promise.all([page.waitForEvent("filechooser"), page.getByText("Upload a file", { exact: true }).first().click()]);
    await fc.setFiles({ name: `notes-${tag}.txt`, mimeType: "text/plain", buffer: Buffer.from(`Our Q1 theme is ATTACH-${tag} renewals.`) });
    const q = `What does the file say ${tag}?`;
    await page.locator("#agent-composer-input").fill(q);
    await page.locator("#agent-composer-input").press("Enter");
    await expect.poll(() => sent.find((x) => x.ask.startsWith(q))?.ask ?? "", { timeout: 30_000 }).toMatch(new RegExp(`Attached: notes-${tag}\\.txt · att-[0-9a-f]+`));
    const id = /att-[0-9a-f]+/.exec(sent.find((x) => x.ask.startsWith(q))!.ask)![0];
    // The agent's tool reads it back (the same call the AI makes).
    const r = await page.request.post(`${app.base}/api/chat/attach`, { headers: { "x-file-name": "x.png" }, data: Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0]) });
    expect(r.status(), "a broken picture is refused with a reason").toBe(422);
    const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
    const pic = await page.request.post(`${app.base}/api/chat/attach`, { headers: { "x-file-name": "logo.png" }, data: png });
    expect(pic.status(), await pic.text()).toBe(200);
    expect(id).toMatch(/^att-/);
  }
});

// A test run (Search): one chat id for the whole browser, never changed by New chat, so every "new" chat
// resumed the old conversation. New chat now starts a new server chat; opening one from History brings its own back.
test("C5-6 Search: New chat starts a new server chat; Past chats opens the old one with its own id", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  const errors = watch(page);
  const sent = asksSent(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent/search");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  await send(page, "First Search question C5S");
  await expect.poll(() => sent.filter((s) => s.ask === "First Search question C5S").length, { timeout: 30_000 }).toBeGreaterThan(0);
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  const a = sent.find((s) => s.ask === "First Search question C5S")!.chatId;
  // Leave and come back: the same chat.
  await page.goto(app.base + "/agent");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.goto(app.base + "/agent/search");
  await expect(page.getByText("First Search question C5S", { exact: true }).first(), "kept after coming back").toBeVisible({ timeout: 30_000 });
  // New chat: a new id on the server.
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  await page.waitForTimeout(800);
  await send(page, "Second Search question C5S");
  await expect.poll(() => sent.filter((s) => s.ask === "Second Search question C5S").length, { timeout: 30_000 }).toBeGreaterThan(0);
  const b = sent.find((s) => s.ask === "Second Search question C5S")!.chatId;
  expect(b, "New chat made a new server chat").not.toBe(a);
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  // Past chats (the same panel as every agent's): the first chat, with its own id again.
  await openPast(page, "First Search question");
  await expect(page.getByText("First Search question C5S", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  await send(page, "Third Search question C5S");
  await expect.poll(() => sent.filter((s) => s.ask === "Third Search question C5S").length, { timeout: 30_000 }).toBeGreaterThan(0);
  expect(sent.find((s) => s.ask === "Third Search question C5S")!.chatId, "History restored the chat's own id").toBe(a);
  expect(errors, "browser errors").toEqual([]);
});

// Opening a Search chat from the server (Past chats on another browser) kept only its words: a
// pending approval lost Approve, a stopped answer lost Continue, and a running answer was never followed to its end.
test("C8-3 Search: a chat opened on a fresh browser keeps its Approve, Continue and running answer", async ({ page, browser }) => {
  test.setTimeout(5 * 60_000);
  const errors = watch(page);
  // The walk's AI is the HTTP fake, which leaves no session to carry on; a Claude Code run does (as walk.spec).
  const resumable = async (p: Page) => { for (const path of ["**/api/v/chief.chat?*", "**/api/v/chief.asks?*"]) await p.route(path, async (r) => {
    await editReply(r, (body) => {
      for (const row of body.rows ?? []) if (row.stopped) row.canContinue = true;
    });
  }); };
  await resumable(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent/search");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  await page.waitForTimeout(800);
  const approve = (p: Page) => p.getByRole("button", { name: "Approve and run" });
  const cont = (p: Page) => p.getByRole("button", { name: "Continue", exact: true });
  const stop = (p: Page) => p.getByRole("button", { name: "Stop", exact: true });
  await send(page, "Find keyword ideas C8R");
  await expect(approve(page)).toBeVisible({ timeout: 60_000 });
  await app.fault("slow", 1, 20_000, "A long answer to stop C8R");
  await send(page, "A long answer to stop C8R");
  await stop(page).click({ timeout: 30_000 });
  await expect(cont(page)).toBeVisible({ timeout: 30_000 });
  await app.fault("slow", 1, 30_000, "A running answer C8R");
  await send(page, "A running answer C8R");
  await expect(stop(page)).toBeVisible({ timeout: 30_000 });

  // Another browser: nothing of this chat kept locally; Past chats opens it from the server.
  const ctx = await browser.newContext();
  const fresh = await ctx.newPage();
  const errors2 = watch(fresh);
  await resumable(fresh);
  await openApp(fresh, app);
  await fresh.goto(app.base + "/agent/search");
  await fresh.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await fresh.waitForTimeout(1500);
  await openPast(fresh, "C8R");
  await expect(fresh.getByText("Find keyword ideas C8R", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  await expect(approve(fresh), "the pending approval keeps Approve").toBeVisible({ timeout: 30_000 });
  await expect(cont(fresh), "the stopped answer keeps Continue").toBeVisible({ timeout: 30_000 });
  await expect(stop(fresh), "the running answer is followed (Stop)").toBeVisible({ timeout: 30_000 });
  await expect(fresh.getByText(/Fake answer \d+/).last(), "and to its end").toBeVisible({ timeout: 60_000 });
  // What this browser saved of it keeps the cards too.
  await fresh.reload();
  await expect(approve(fresh), "Approve after a reload").toBeVisible({ timeout: 30_000 });
  await expect(cont(fresh), "Continue after a reload").toBeVisible({ timeout: 30_000 });
  await ctx.close();
  expect(errors, "browser errors").toEqual([]);
  expect(errors2, "browser errors (fresh browser)").toEqual([]);
});

// A test run (the class): a reopened chat showed only its newest page (50 messages). ABM, Outbound and the
// media agents had no way to the earlier ones; Search's chat opened from the server kept only that page. The server's
// pages are given here (an earlier page behind the newest), so a long chat needn't be typed out.
test("C8-3 every agent's reopened chat reaches its earlier pages", async ({ page, browser }) => {
  test.setTimeout(6 * 60_000);
  const errors = watch(page);
  const paged = async (p: Page, tag: string) => p.route("**/api/v/chief.chat?*", async (r) => {
    const u = new URL(r.request().url());
    if (u.searchParams.get("before") === "1") { await r.fulfill({ json: { version: 1, summary: { chatId: u.searchParams.get("chatId"), more: false }, rows: [{ seq: 0, role: "user", text: `Earliest message C8P ${tag}`, at: new Date(0).toISOString() }], nextCursor: null, updatedAt: new Date().toISOString() } }); return; }
    await editReply(r, (body) => {
      if ((body.rows ?? []).length) { body.nextCursor = 1; body.summary = { ...body.summary, more: true }; }
    });
  });
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent/outbound", "/agent/linkedin"]) {
    const tag = path.split("/").pop()!;
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    await send(page, `Latest question C8P ${tag}`);
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: answered`).toBeVisible({ timeout: 60_000 });
    await paged(page, tag);
    await page.goto(app.base + "/agent");
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.goto(app.base + path);
    await expect(page.getByText(`Latest question C8P ${tag}`, { exact: true }).first(), `${path}: reopened`).toBeVisible({ timeout: 30_000 });
    const earlier = page.getByRole("button", { name: "Load earlier" });
    await expect(earlier, `${path}: Load earlier`).toBeVisible({ timeout: 20_000 });
    await earlier.click();
    await expect(page.getByText(`Earliest message C8P ${tag}`, { exact: true }), `${path}: the earlier page`).toBeVisible({ timeout: 20_000 });
    await page.unroute("**/api/v/chief.chat?*");
  }
  // Search, opened from the server on another browser: its newest page, then Load earlier.
  await page.goto(app.base + "/agent/search");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  await send(page, "Latest question C8Pzq search");
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  const ctx = await browser.newContext();
  const fresh = await ctx.newPage();
  const errors2 = watch(fresh);
  await paged(fresh, "search");
  await openApp(fresh, app);
  await fresh.goto(app.base + "/agent/search");
  await fresh.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await fresh.waitForTimeout(1500);
  await openPast(fresh, "C8Pzq");
  await fresh.getByRole("button", { name: "Load earlier" }).click({ timeout: 20_000 });
  await expect(fresh.getByText("Earliest message C8P search", { exact: true }), "Search: the earlier page").toBeVisible({ timeout: 20_000 });
  await expect(fresh.getByText("Latest question C8Pzq search", { exact: true }).first()).toBeVisible();
  await ctx.close();
  expect(errors, "browser errors").toEqual([]);
  expect(errors2, "browser errors (fresh browser)").toEqual([]);
});

// A reopened chat stayed as this window first saw it. Search read its thread only from this
// browser's copy (a reload, Past chats, even picking the chat already open, which was a disabled "Open now"), and the
// shared chat reader (the Chief, ABM, Outbound, the media agents) read the saved messages once, so a question asked in
// the same chat from another window never showed. Now every chat catches up with the server on open, reload, focus and
// a live change, keeping what only this window has.
/** Past chats' row for the chat already open ("Open now"): picking it again catches the chat up. */
async function openCurrent(page: Page, word: string) {
  const panel = page.locator("section[aria-label='Past chats']").or(page.getByRole("region", { name: "Past chats" })).first();
  if (!(await panel.isVisible().catch(() => false))) {
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "Past chats", exact: true }).or(page.getByRole("button", { name: "Past chats", exact: true })).first().click();
  }
  await expect(panel).toBeVisible({ timeout: 15_000 });
  await panel.getByLabel("Search chats").fill(word);
  await panel.getByRole("button", { name: "Open now", exact: true }).click({ timeout: 20_000 });
}
/** Errors other than the live channel this walk shuts on purpose. */
const notLive = (errors: string[]) => errors.filter((e) => !/\/api\/live|EventSource/i.test(e));
test("C9-7 Search: a chat changed in another window shows the change after a reload and when picked again in Past chats", async ({ page, browser }) => {
  test.setTimeout(6 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent/search");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  await page.waitForTimeout(800);
  await send(page, "First question C97x search");
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  // This window hears nothing live from here on: only a reload or Past chats can catch it up.
  await page.route("**/api/live", (r) => r.abort());
  await page.reload();
  await expect(page.getByText("First question C97x search", { exact: true }).first()).toBeVisible({ timeout: 30_000 });

  // Another window opens the same chat and adds a message and a new approval.
  const ctx = await browser.newContext();
  const b = await ctx.newPage();
  const errorsB = watch(b);
  await openApp(b, app);
  await b.goto(app.base + "/agent/search");
  await b.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await b.waitForTimeout(1500);
  await openPast(b, "C97x");
  await expect(b.getByText("First question C97x search", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  await send(b, "Second question C97 search");
  await expect(b.getByText("Second question C97 search", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  await send(b, "Find keyword ideas C97");
  await expect(b.getByRole("button", { name: "Approve and run" })).toBeVisible({ timeout: 60_000 });

  // The first window, reloaded: the other window's message and its approval are there, its own once.
  await page.reload();
  await expect(page.getByText("Second question C97 search", { exact: true }).first(), "reload: the other window's message").toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("button", { name: "Approve and run" }), "reload: the new approval").toBeVisible({ timeout: 30_000 });
  await expect(page.getByText("First question C97x search", { exact: true }), "its own question once").toHaveCount(1);

  // More from the other window; this one (no live channel, no reload) picks the chat already open in Past chats.
  await send(b, "Third question C97 search");
  await expect(b.getByText("Third question C97 search", { exact: true }).first()).toBeVisible({ timeout: 20_000 });
  await b.waitForTimeout(2000);
  await expect(page.getByText("Third question C97 search", { exact: true })).toHaveCount(0);
  await openCurrent(page, "C97x");
  await expect(page.getByText("Third question C97 search", { exact: true }).first(), "Past chats › Open now: the other window's message").toBeVisible({ timeout: 30_000 });
  await expect(page.getByText("Second question C97 search", { exact: true }), "nothing twice").toHaveCount(1);
  await ctx.close();
  expect(notLive(errors), "browser errors").toEqual([]);
  expect(errorsB, "browser errors (other window)").toEqual([]);
});

test("C9-7 every agent's open chat shows a question asked in it from another window, live or on focus", async ({ page, browser }) => {
  test.setTimeout(8 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  const ctx = await browser.newContext();
  const b = await ctx.newPage();
  const errorsB = watch(b);
  await openApp(b, app);
  for (const [path, how] of [["/agent", "live"], ["/agent/linkedin", "live"], ["/agent/abm", "focus"]] as const) {
    const tag = path.split("/").pop() || "chief";
    await page.unroute("**/api/live");
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    const mine = `Question from here C97h${tag}`, theirs = `Question from there C97 ${tag}`;
    await send(page, mine);
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: answered`).toBeVisible({ timeout: 60_000 });
    if (how === "focus") {
      // No live channel in this window: it catches up when the window gets focus again.
      await page.route("**/api/live", (r) => r.abort());
      await page.reload();
      await expect(page.getByText(mine, { exact: true }).first()).toBeVisible({ timeout: 30_000 });
    }
    await b.goto(app.base + path);
    await b.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await b.waitForTimeout(1500);
    await openPast(b, `C97h${tag}`);
    await expect(b.getByText(mine, { exact: true }).first(), `${path}: the other window opened the chat`).toBeVisible({ timeout: 20_000 });
    await send(b, theirs);
    await expect(b.getByText(theirs, { exact: true }).first()).toBeVisible({ timeout: 20_000 });
    if (how === "focus") {
      await page.waitForTimeout(3000);
      await expect(page.getByText(theirs, { exact: true }), `${path}: nothing new before focus (no live channel)`).toHaveCount(0);
      await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    }
    await expect(page.getByText(theirs, { exact: true }).first(), `${path}: the other window's question shows (${how}, no reload)`).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText(mine, { exact: true }), `${path}: this window's question once`).toHaveCount(1);
  }
  await ctx.close();
  expect(notLive(errors), "browser errors").toEqual([]);
  expect(errorsB, "browser errors (other window)").toEqual([]);
});

// A failed send put the old question back in the box over a newer one being typed. Now the failed
// send stays as a "Not sent" message with Retry, and the box keeps what was typed since.
test("C5-5 a failed send never replaces a newer question in the box; it stays as Not sent with Retry", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  // (No error watch: the refused sends are this test's own 500s.)
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent/outbound", "/agent/linkedin"]) {
    const tag = path.split("/").pop()!;
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    let release!: () => void; const held = new Promise<void>((r) => { release = r; });
    await page.route("**/api/a/chief.ask", async (r) => { await held; await r.fulfill({ status: 500, json: { error: "Couldn't reach the server" } }); });
    const a = `Question A C5F ${tag}`, b = `Question B being typed ${tag}`;
    await send(page, a);
    const box = page.locator("#agent-composer-input");
    await box.fill(b);
    release();
    await expect(page.getByText("Not sent", { exact: true }).last(), `${path}: Not sent shows`).toBeVisible({ timeout: 20_000 });
    await expect(box, `${path}: the newer question stays in the box`).toHaveValue(b);
    await page.unroute("**/api/a/chief.ask");
    await page.getByRole("button", { name: "Retry", exact: true }).last().click();
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: Retry sent A`).toBeVisible({ timeout: 60_000 });
    await expect(box, `${path}: still B after Retry`).toHaveValue(b);
    const calls = (await app.aiCalls()) as { ask: string }[];
    expect(calls.some((c) => c.ask.includes(a)), `${path}: A reached the AI`).toBe(true);
    await box.fill("");
  }
});


// ------------------------------------------------------------------------------------------------ Chats

// A test run. Each walk fails on 7697605 (recorded in the note).

// #1: Search kept its thread under the company's NAME and the person, one slot for every chat: a same-named company (a
// test and a production workspace) or a second window showed another chat's cards. The copy is now kept per company
// id, person and chat, and a copy that isn't this chat's never comes in. Here another workspace's copy sits in the slot.
test("AC1 Search never shows another workspace's or chat's local copy", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent/search");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  await page.waitForTimeout(800);
  await send(page, "Alpha question AC1 kiwi");
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  // Another workspace with the same name (or another window's chat) wrote its thread where this one is kept.
  const slots = await page.evaluate(() => {
    const leak = [{ id: "leak1", role: "you", at: Date.now(), text: "Leaked question AC1 from another workspace" },
      { id: "leak2", role: "agent", at: Date.now(), card: { kind: "ask", q: "x", chat: "c-other-workspace", msg: "00000000-0000-0000-0000-000000000000", pending: false } }];
    const keys = Object.keys(localStorage).filter((k) => k.startsWith("agent-search-thread:"));
    for (const k of keys) localStorage.setItem(k, JSON.stringify(leak));
    return keys.length;
  });
  expect(slots, "Search keeps a local copy").toBeGreaterThan(0);
  await page.reload();
  await expect(page.getByText("Alpha question AC1 kiwi", { exact: true }).first(), "its own chat, from the server").toBeVisible({ timeout: 30_000 });
  await page.waitForTimeout(2000);
  await expect(page.getByText("Leaked question AC1 from another workspace"), "another workspace's copy never shows").toHaveCount(0);
  expect(errors, "browser errors").toEqual([]);
});

// #2: Search read at most 200 messages of a chat and had no Load earlier; Past chats listed 100 chats and no more.
// The server's pages are given here (a 260-message chat, 105 chats), so they needn't be typed out.
test("AC2 a long Search chat reaches its first message, and Past chats reaches its 105th chat", async ({ page }) => {
  test.setTimeout(5 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent/search");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  const chat = "c-ac2-long-chat";
  const at = (seq: number) => new Date(Date.UTC(2026, 11, 1) + seq * 60_000).toISOString();
  const rowsBefore = (before: number | null) => {
    const top = before === null ? 261 : before;
    const seqs = Array.from({ length: 50 }, (_, i) => top - 50 + i).filter((x) => x >= 1);
    return { rows: seqs.map((seq) => ({ seq, role: seq % 2 ? "user" : "assistant", text: `AC2 message ${String(seq).padStart(3, "0")}`, at: at(seq) })), next: seqs[0]! > 1 ? seqs[0]! : null };
  };
  await page.route("**/api/v/chief.chat?*", async (r) => {
    const u = new URL(r.request().url());
    if (u.searchParams.get("chatId") !== chat) return r.continue();
    const b = u.searchParams.get("before");
    const p = rowsBefore(b === null ? null : Number(b));
    await r.fulfill({ json: { version: 1, summary: { chatId: chat, more: p.next !== null }, rows: p.rows, nextCursor: p.next, updatedAt: new Date().toISOString() } });
  });
  const chats = Array.from({ length: 105 }, (_, i) => ({ id: i === 104 ? chat : `c-ac2-${i}`, title: i === 104 ? "The oldest chat AC2" : `Chat AC2 number ${i}`, agent: "search", count: 2, line: "…", archived: false, updatedAt: at(1000 - i), createdAt: at(1000 - i) }));
  await page.route("**/api/v/chief.chats?*", async (r) => {
    const u = new URL(r.request().url());
    if (u.searchParams.get("agent") !== "search" || u.searchParams.get("q")) return r.continue();
    const second = u.searchParams.get("before") === "ac2-page-2";
    await r.fulfill({ json: { version: second ? 2 : 1, summary: { total: second ? 5 : 100, agent: "search" }, rows: second ? chats.slice(100) : chats.slice(0, 100), nextCursor: second ? null : "ac2-page-2", updatedAt: new Date().toISOString() } });
  });
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "Past chats", exact: true }).or(page.getByRole("button", { name: "Past chats", exact: true })).first().click();
  const panel = page.locator("section[aria-label='Past chats']").or(page.getByRole("region", { name: "Past chats" })).first();
  await expect(panel.getByText("Chat AC2 number 0", { exact: true })).toBeVisible({ timeout: 20_000 });
  await expect(panel.getByText("The oldest chat AC2", { exact: true }), "the 105th chat isn't in the first page").toHaveCount(0);
  await panel.getByRole("button", { name: "Show more chats" }).click({ timeout: 10_000 });
  await expect(panel.getByText("The oldest chat AC2", { exact: true }), "Past chats: the 105th chat").toBeVisible({ timeout: 20_000 });
  await panel.getByRole("button", { name: "Open", exact: true }).last().click();
  await expect(page.getByText("AC2 message 260", { exact: true }), "the newest message").toBeVisible({ timeout: 30_000 });
  const first = page.getByText("AC2 message 001", { exact: true });
  for (let i = 0; i < 8 && !(await first.count()); i++) {
    await page.getByRole("button", { name: "Load earlier" }).click({ timeout: 10_000 });
    await page.waitForTimeout(700);
  }
  await expect(first, "Search: the chat's first message").toBeVisible({ timeout: 10_000 });
  await expect(page.getByText("AC2 message 130", { exact: true }), "nothing skipped in between").toHaveCount(1);
  expect(errors, "browser errors").toEqual([]);
});

// #3: Continue on a stopped answer drew its continuation inside that answer AND, once the chat caught up, as its own
// saved turn: twice. Search, ABM and the media agents (every chat that draws AskReply).
test("AC3 Continue on a reopened stopped answer shows its continuation once", async ({ page }) => {
  test.setTimeout(8 * 60_000);
  const errors = watch(page);
  // The walk's answer leaves no CLI session; the server is told it has one, so Continue shows (as walk.spec).
  for (const path of ["**/api/v/chief.chat?*", "**/api/v/chief.asks?*"]) await page.route(path, async (r) => {
    await editReply(r, (body) => {
      for (const row of body.rows ?? []) if (row.stopped) row.canContinue = true;
    });
  });
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent/linkedin", "/agent/search"]) {
    const tag = path.split("/").pop()!;
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
    await page.waitForTimeout(800);
    await app.fault("slow", 1, 20_000, `Write the AC3 essay for ${tag}`);
    await send(page, `Write the AC3 essay for ${tag}`);
    const stop = page.getByRole("button", { name: "Stop", exact: true });
    await expect(stop, `${path}: Stop while it streams`).toBeVisible({ timeout: 30_000 });
    await page.waitForTimeout(3000);
    await stop.click();
    const cont = page.getByRole("button", { name: "Continue", exact: true });
    await expect(cont, `${path}: Continue after Stop`).toBeVisible({ timeout: 30_000 });
    // Reopened: the stopped answer now comes from the saved chat.
    await page.reload();
    await expect(cont, `${path}: Continue after a reload`).toBeVisible({ timeout: 30_000 });
    await cont.click();
    const done = page.getByText("AC3-CONTINUED: the rest of it.");
    await expect(done.first(), `${path}: the continuation`).toBeVisible({ timeout: 90_000 });
    // The chat catches up (focus) and has the continuation as its own turn: still once.
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await page.waitForTimeout(4000);
    await expect(done, `${path}: the continuation shows once`).toHaveCount(1);
  }
  expect(errors, "browser errors").toEqual([]);
});

// #4: a file's question was sent with whatever chat was on screen when the upload finished: open another chat while
// it uploads, and the question (and the file) went to that chat. It now goes to the chat it was attached in.
test("AC4 a file attached in one chat is sent to that chat, even if another opens while it uploads", async ({ page }) => {
  test.setTimeout(8 * 60_000);
  const errors = watch(page);
  const sent = asksSent(page);
  await openApp(page, app);
  for (const path of ["/agent/abm", "/agent/linkedin"]) {
    const tag = path.split("/").pop()!;
    // Two chats, A and B (their own words: other walks' chats share this company).
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    const a = `AC4 alpha ${tag} pelican`, b = `AC4 bravo ${tag} walrus`;
    for (const q of [a, b]) {
      await page.locator('button[aria-label="More"]').first().click();
      await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
      await page.waitForTimeout(800);
      await send(page, q);
      await expect.poll(() => sent.find((x) => x.ask === q)?.chatId, { timeout: 30_000 }).toBeTruthy();
      await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
    }
    const aId = sent.find((x) => x.ask === a)!.chatId, bId = sent.find((x) => x.ask === b)!.chatId;
    // Back in A, attach a file that takes a while to upload.
    await openPast(page, "pelican");
    await expect(page.getByText(a, { exact: true }).first()).toBeVisible({ timeout: 30_000 });
    await page.keyboard.press("Escape");
    await page.route("**/api/chat/attach", async (r) => { await new Promise((ok) => setTimeout(ok, 6000)); await r.continue(); });
    await page.getByRole("button", { name: "Attach" }).first().click();
    const [fc] = await Promise.all([page.waitForEvent("filechooser"), page.getByText("Upload a file", { exact: true }).first().click()]);
    await fc.setFiles({ name: `ac4-${tag}.txt`, mimeType: "text/plain", buffer: Buffer.from(`AC4 notes for ${tag}.`) });
    const q = `Read the AC4 file ${tag}`;
    await page.locator("#agent-composer-input").fill(q);
    await page.locator("#agent-composer-input").press("Enter");
    // While it uploads, B (walrus) is opened.
    await openPast(page, "walrus");
    await expect(page.getByText(b, { exact: true }).first()).toBeVisible({ timeout: 30_000 });
    await expect.poll(() => sent.find((x) => x.ask.startsWith(q))?.chatId ?? "", { timeout: 60_000 }).not.toBe("");
    expect(sent.find((x) => x.ask.startsWith(q))!.chatId, `${path}: the file's question went to the chat it was attached in`).toBe(aId);
    expect(bId).not.toBe(aId);
    await page.waitForTimeout(1500);
    await expect(page.getByText(q), `${path}: nothing of it in the other chat`).toHaveCount(0);
    await page.unroute("**/api/chat/attach");
    await page.keyboard.press("Escape");
  }
  // Reloaded under the upload: the words are still there, as Not sent (the file has to be attached again).
  await page.route("**/api/chat/attach", async (r) => { await new Promise((ok) => setTimeout(ok, 6000)); await r.abort().catch(() => {}); });
  await page.getByRole("button", { name: "Attach" }).first().click();
  const [again] = await Promise.all([page.waitForEvent("filechooser"), page.getByText("Upload a file", { exact: true }).first().click()]);
  await again.setFiles({ name: "ac4-reload.txt", mimeType: "text/plain", buffer: Buffer.from("AC4 notes.") });
  await page.locator("#agent-composer-input").fill("AC4 words under a reload");
  await page.locator("#agent-composer-input").press("Enter");
  await expect(page.getByText(/^Uploading ac4-reload\.txt/)).toBeVisible({ timeout: 10_000 });
  await page.reload();
  await expect(page.getByText(/AC4 words under a reload/).first(), "the words survive a reload under the upload").toBeVisible({ timeout: 30_000 });
  expect(errors, "browser errors").toEqual([]);
});

// #5: an unsent draft lived only in the tab's memory, and a follow-up sent while the answer before it was going waited
// in a browser timer: a reload or restart (or switching company, which reloads) lost both. A team chat's post that
// failed cleared the box. Now drafts and waiting sends are kept on this computer, and a failed post stays.
test("AC5 a draft and a waiting follow-up survive a reload; a failed team post keeps its words", async ({ page }) => {
  test.setTimeout(6 * 60_000);
  const errors = watch(page);
  const sent = asksSent(page);
  await openApp(page, app);
  // The draft.
  for (const path of ["/agent", "/agent/abm"]) {
    await page.goto(app.base + path);
    const box = page.locator("#agent-composer-input");
    await box.waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1200);
    await box.fill(`Unsent draft AC5 ${path}`);
    await page.waitForTimeout(300);
    await page.reload();
    await expect(page.locator("#agent-composer-input"), `${path}: the draft after a reload`).toHaveValue(`Unsent draft AC5 ${path}`, { timeout: 30_000 });
    await page.locator("#agent-composer-input").fill("");
  }
  // The waiting follow-up: the Chief is still answering when it's sent, then the page reloads.
  await page.goto(app.base + "/agent");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1200);
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
  await page.waitForTimeout(800);
  await app.fault("slow", 1, 20_000, "A long first answer AC5");
  await send(page, "A long first answer AC5");
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible({ timeout: 30_000 });
  const follow = "The follow-up AC5 that waits its turn";
  await send(page, follow);
  await expect.poll(() => sent.filter((x) => x.ask === follow).length, { timeout: 20_000 }).toBeGreaterThan(0);
  const chat = sent.find((x) => x.ask === follow)!.chatId;
  await page.reload();
  await expect(page.getByText(follow, { exact: true }).first(), "the follow-up still shows after the reload").toBeVisible({ timeout: 30_000 });
  await expect.poll(async () => ((await app.view("chief.chat", { chatId: chat })).body.rows ?? []).some((r: { text: string }) => r.text === follow), { timeout: 120_000 }).toBe(true);
  await expect(page.getByText(follow, { exact: true }), "and once").toHaveCount(1, { timeout: 60_000 });
  // A team chat's post the server refused keeps its words with Send again.
  const team = await app.action("frame.createTeamChat", { name: "AC5 team", goal: "", people: [], agents: ["chief"] });
  await page.goto(`${app.base}/agent/chat/${team.body.id}`);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.route("**/api/a/frame.postInChat", (r) => r.fulfill({ status: 500, json: { error: "The server refused it" } }));
  const words = "Team post AC5 that fails";
  await send(page, words);
  await page.waitForTimeout(2500);
  await expect(page.locator("#agent-composer-input"), "team chat: the words stay in the box").toHaveValue(words);
  await page.unroute("**/api/a/frame.postInChat");
  await page.getByRole("button", { name: "Send again" }).click({ timeout: 10_000 });
  await expect(page.getByText(words, { exact: true }).first(), "team chat: sent again").toBeVisible({ timeout: 30_000 });
  await expect(page.locator("#agent-composer-input")).toHaveValue("");
  expect(errors.filter((e) => !/frame\.postInChat|status of 500/.test(e)), "browser errors").toEqual([]);
});

// #6: a thread on a team-chat message older than the newest 50 said "That message isn't here any more" (the panel
// looked only in the newest page). The messages are posted here through the API, as the chat posts them.
test("AC6 a thread on an older team-chat message opens with its replies", async ({ page }) => {
  test.setTimeout(5 * 60_000);
  const errors = watch(page);
  const team = await app.action("frame.createTeamChat", { name: "AC6 team", goal: "", people: [], agents: ["chief"] });
  const id = team.body.id as string;
  const me = (await app.view("frame.session")).body.summary.me.id as string;
  for (let i = 0; i < 60; i++) await app.action("frame.postInChat", { chatId: id, msgs: [{ id: `ac6-${i}`, from: me, text: `AC6 message ${String(i).padStart(2, "0")}` }] });
  await app.action("frame.postInChat", { chatId: id, thread: "ac6-0", msgs: [{ id: "ac6-reply", from: me, text: "AC6 the reply to the oldest" }] });
  await openApp(page, app);
  await page.goto(`${app.base}/agent/chat/${id}`);
  await expect(page.getByText("AC6 message 59", { exact: true })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Show earlier messages" }).click({ timeout: 20_000 });
  const oldest = page.getByText("AC6 message 00", { exact: true });
  await expect(oldest).toBeVisible({ timeout: 20_000 });
  await page.getByRole("button", { name: /1 reply/ }).first().click();
  await expect(page.getByText("That message isn't here any more."), "the thread opens").toHaveCount(0, { timeout: 10_000 });
  await expect(page.getByText("AC6 the reply to the oldest", { exact: true }).first(), "with its reply").toBeVisible({ timeout: 20_000 });
  expect(errors, "browser errors").toEqual([]);
});

// #7: posting "@agent …" saved the message and a Thinking line, then the screen asked for the answer in a second
// request; lost (or the page reloaded first), the Thinking line stayed for good. The post now queues the answer.
test("AC7 an @agent's answer comes even when the screen never asks for it after the post", async ({ page }) => {
  test.setTimeout(5 * 60_000);
  const errors = watch(page);
  const team = await app.action("frame.createTeamChat", { name: "AC7 team", goal: "", people: [], agents: ["abm"] });
  await openApp(page, app);
  // The screen's own follow-up request never arrives (lost, or the page reloads first).
  await page.route("**/api/a/frame.askInChat", (r) => r.abort());
  await page.goto(`${app.base}/agent/chat/${team.body.id}`);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1000);
  const saved = page.waitForResponse((r) => r.url().includes("/api/a/frame.postInChat") && r.ok());
  await send(page, "@ABM which accounts AC7 matter");
  await saved;
  await expect(page.getByText("@ABM which accounts AC7 matter").first()).toBeVisible({ timeout: 20_000 });
  await page.reload();
  await expect(page.getByText(/is thinking/), "the Thinking line resolves").toHaveCount(0, { timeout: 120_000 });
  await expect(page.getByText(/Fake answer \d+/).last(), "ABM answered").toBeVisible({ timeout: 30_000 });
  expect(errors.filter((e) => !/askInChat/.test(e)), "browser errors").toEqual([]);
});


// ------------------------------------------------------------------------------------------------ A test run

// A test run: a schedule row in Work › Schedules opened
// "Panel not found" (rows were keyed by name, the panel looked them up by the server's id) and the panel's editor had
// no handlers, so even a found schedule was read-only; and the editor sent "7:00" where the server takes "07:00", so no
// time change ever saved. Now it opens with How often, Run now and Skip next, shows its time, and a change saves.
test("UX2 a schedule in Work › Schedules opens with its controls and saves on the server", async ({ page }) => {
  test.setTimeout(3 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent?view=work");
  await page.getByRole("button", { name: "Schedules", exact: true }).first().click({ timeout: 30_000 });
  const rows = await (await page.request.get(`${app.base}/api/v/frame.schedules`)).json() as { rows: { id: string; name: string; value: { time: string } }[] };
  const first = rows.rows[0]!;
  await page.getByText(first.name, { exact: true }).first().click();
  await expect(page.getByText("Panel not found")).toHaveCount(0);
  const panel = page.locator("[data-schedule]").last();
  await expect(panel.getByLabel("How often"), "the editor's controls").toBeVisible({ timeout: 15_000 });
  await expect(panel.getByRole("button", { name: /Run now/ })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Skip next" })).toBeVisible();
  // The time box shows the saved time (a saved "09:00" showed as 6:00), and a change saves ("7:00" was refused).
  await expect(panel.getByLabel("Time")).toHaveValue(first.value.time);
  const to = first.value.time === "07:00" ? "08:00" : "07:00";
  await panel.getByLabel("Time").selectOption(to);
  await expect.poll(async () => {
    const v = await (await page.request.get(`${app.base}/api/v/frame.schedules`)).json() as { rows: { id: string; value: { time: string } }[] };
    return v.rows.find((r) => r.id === first.id)?.value.time;
  }, { timeout: 20_000 }).toBe(to);
  expect(errors, "browser errors").toEqual([]);
});

// A test run: Outbound's and ABM's new chats opened with three suggestion chips
// ("Find people who fit our ICP", "Who's ready for sales?") above the first answer on a real company.
test("UX2 no suggestion chips in Outbound's or ABM's new chat", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  await openApp(page, app);
  for (const [path, chips] of [["/agent/outbound", ["Find people who fit our ICP", "Write a campaign", "How is outbound doing?"]], ["/agent/abm", ["Who's ready for sales?", "Show me ABM results", "What needs me?"]]] as const) {
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1200);
    await page.locator('button[aria-label="More"]').first().click();
    await page.getByRole("menuitem", { name: "New chat", exact: true }).or(page.getByRole("button", { name: "New chat", exact: true })).first().click();
    await page.waitForTimeout(800);
    await send(page, `Chips check UX2 ${path}`);
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: answered`).toBeVisible({ timeout: 60_000 });
    for (const c of chips) await expect(page.getByRole("button", { name: c, exact: true }), `${path}: no "${c}" chip`).toHaveCount(0);
  }
});

// Past chats showed an answer's Markdown ("**Bold**", "[draft](/agent?open=…)").
test("UX2 Past chats shows each chat's last words as plain text", async ({ page }) => {
  test.setTimeout(3 * 60_000);
  await openApp(page, app);
  await page.goto(app.base + "/agent/linkedin");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1200);
  // A chat not summed up yet shows its first ask: Markdown in it must come out plain too.
  await send(page, "**Plain preview** check [the draft](/agent?open=draft:d-ux2) UX2");
  await expect(page.getByText(/Fake answer \d+/).last()).toBeVisible({ timeout: 60_000 });
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "Past chats", exact: true }).or(page.getByRole("button", { name: "Past chats", exact: true })).first().click();
  const panel = page.getByRole("region", { name: "Past chats" }).first();
  await panel.getByLabel("Search chats").fill("Plain preview");
  await expect(panel.getByText(/Plain preview check the draft UX2/).first(), "the preview, plain").toBeVisible({ timeout: 20_000 });
  const text = await panel.innerText();
  expect(text, "no Markdown marks").not.toMatch(/\*\*Plain|\]\(\/agent|open=draft:d-ux2/);
});

// :
// the plan card's "Spend up to $X a month without asking" switch is off by default with $X = the monthly limit; on, a
// paid card inside the plan's work is approved at once and says "Approved automatically (within your $1/month)".
test("N073 a plan's spend-without-asking switch: off by default, on from the card, and the paid step says it was approved automatically", async ({ page }) => {
  test.setTimeout(5 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await send(page, "Spend switch plan N073 please");
  const card = page.getByRole("group", { name: "Plan: SW73 research" }).last();
  await expect(card, "the plan card").toBeVisible({ timeout: 60_000 });
  const sw = card.getByRole("switch", { name: "Spend without asking" });
  await expect(sw, "off by default").not.toBeChecked();
  await expect(card.getByLabel("Dollars a month"), "one amount on the card: the limit").toHaveCount(1);
  await expect(card.getByText("Off: every paid step asks first.")).toBeVisible();
  // The switch people see: its input is hidden, and a forced click on that lands beside it.
  const flip = (c: typeof card) => c.getByRole("switch", { name: "Spend without asking" }).locator("xpath=ancestor::label[1]").click();
  await flip(card);
  await expect(card.getByText(/^Paid steps run on their own, up to \$1 a month/)).toBeVisible({ timeout: 20_000 });
  await expect(card.getByRole("switch", { name: "Spend without asking" })).toBeChecked();
  const plans = async () => ((await (await page.request.get(`${app.base}/api/v/chief.plans`)).json()) as { rows: { title: string; autoSpend?: boolean; autoUsd?: number; limitUsd?: number }[] }).rows;
  await expect.poll(async () => (await plans()).find((p) => p.title === "SW73 research")?.autoSpend, { timeout: 20_000 }).toBe(true);
  // $5 typed as the amount was cut back to the $1 limit without a word. The one amount is what counts.
  await card.getByLabel("Dollars a month").fill("5");
  await expect(card.getByText(/^Paid steps run on their own, up to \$5 a month/)).toBeVisible();
  // Approve the plan: step 1's paid card (keyword research) is approved automatically and says so on the plan card.
  await card.getByRole("button", { name: "Approve the plan" }).click();
  await expect.poll(async () => { const p = (await plans()).find((p) => p.title === "SW73 research"); return [p?.limitUsd, p?.autoUsd]; }, { timeout: 20_000 }).toEqual([5, 5]);
  await expect(card.getByText("Approved automatically (within your $5/month)"), "the card text").toBeVisible({ timeout: 120_000 });
  await expect(card.getByRole("button", { name: "Approve and run" }), "no Approve button for it").toHaveCount(0);
  // Turned off from the card: saved on the server at once.
  await flip(card);
  await expect(card.getByText("Off: every paid step asks first."), "the card says off").toBeVisible();
  await expect.poll(async () => (await plans()).find((p) => p.title === "SW73 research")?.autoSpend, { timeout: 20_000 }).toBe(false);
  expect(errors, "browser errors").toEqual([]);
});

// In the Mac app the switch's hidden input sat at the end of the page, so flipping it
// scrolled the app's frame out of sight, which nothing can scroll back. And the card's lower half was squeezed.
test("Flipping the switch on a plan card never moves the app, and the card has room", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  await page.setViewportSize({ width: 1280, height: 720 });
  await openApp(page, app);
  await page.goto(app.base + "/agent");
  const box = page.locator("#agent-composer-input");
  await box.waitFor({ timeout: 30_000 });
  await send(page, "CARDROOM weekly plan");
  const card = page.getByRole("group", { name: "Plan: Book demos CARDROOM" }).last();
  await expect(card).toBeVisible({ timeout: 60_000 });
  const approve = card.getByRole("button", { name: "Approve the plan" });
  await expect.poll(async () => (await approve.boundingBox())!.y + (await approve.boundingBox())!.height < (await box.boundingBox())!.y, { message: "Approve shows above the message box" }).toBe(true);
  const at = (await box.boundingBox())!.y;
  const sw = card.getByRole("switch", { name: "Spend without asking" });
  for (const on of [true, false]) {
    await sw.locator("xpath=ancestor::label[1]").click();
    await expect(sw).toBeChecked({ checked: on });
    await page.waitForTimeout(300);
    expect((await box.boundingBox())!.y, "the message box stays where it was").toBe(at);
  }
  await sw.focus();
  expect((await box.boundingBox())!.y, "from the keyboard too").toBe(at);
  if (process.env.PLAN_SHOT) await page.screenshot({ path: process.env.PLAN_SHOT });
  // Another rhythm in one tap: said to the Chief as words.
  await card.getByRole("button", { name: "Change how often it runs" }).click();
  await card.getByRole("button", { name: "Every weekday" }).click();
  await expect(page.getByText("Run this plan every weekday instead, and fit the steps to that.")).toBeVisible();
});

// Coming back days later. The Chief's question closed as soon as anything followed it, the app's own lines
// too; and an expired Approve card was a dead end. The saved chat is given here, five weeks old.
test("AC8 a question asked days ago can still be answered, and an expired card prepared again", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  const errors = watch(page);
  const sent = asksSent(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent");
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(1500);
  const chat = "c-ac8-days", at = (d: number) => new Date(Date.now() - d * 86_400_000).toISOString();
  const rows = [
    { seq: 1, role: "user", text: "AC8 plan my week", at: at(35) },
    { seq: 2, role: "assistant", text: "AC8 I can research that.", at: at(35), job: "00000000-0000-4000-8000-0000000000c1", approve: { callId: "00000000-0000-4000-8000-0000000000c1", title: "Research AC8 keywords", line: "Paid data: up to $0.05", state: "expired", kind: "action" } },
    { seq: 3, role: "user", text: "AC8 and the posts", at: at(6) },
    { seq: 4, role: "assistant", text: "AC8 which goal matters most?", at: at(6), job: "00000000-0000-4000-8000-0000000000c2", question: { q: "Which goal?", choices: ["AC8 more demos", "AC8 more traffic"], n: 1, of: 1 } },
    { seq: 5, role: "assistant", text: "AC8 step 2 is done.", at: at(2) },
  ];
  await page.route("**/api/v/chief.chat?*", async (r) => {
    if (new URL(r.request().url()).searchParams.get("chatId") !== chat) return r.continue();
    await r.fulfill({ json: { version: 1, summary: { chatId: chat, more: false }, rows, nextCursor: null, updatedAt: at(0) } });
  });
  await page.route("**/api/v/chief.chats?*", (r) => r.fulfill({ json: { version: 1, summary: { total: 1, agent: "chief" }, rows: [{ id: chat, title: "Weeks ago AC8", agent: "chief", count: 5, line: "…", archived: false, updatedAt: at(2), createdAt: at(35) }], nextCursor: null, updatedAt: at(0) } }));
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("menuitem", { name: "Past chats", exact: true }).or(page.getByRole("button", { name: "Past chats", exact: true })).first().click();
  await page.getByRole("button", { name: "Open", exact: true }).last().click();
  await expect(page.getByText("AC8 step 2 is done.")).toBeVisible({ timeout: 30_000 });
  await page.waitForTimeout(1500); // the reopened chat scrolls to its end
  const again = page.waitForRequest((r) => r.url().includes("/api/a/chief.prepareAgain"));
  await page.route("**/api/a/chief.prepareAgain", (r) => r.fulfill({ json: { ok: true } }));
  await expect(page.getByText("Nobody answered in 30 days")).toBeVisible({ timeout: 10_000 });
  await page.getByRole("button", { name: "Prepare again" }).click();
  expect((await again).postDataJSON().callId).toBe("00000000-0000-4000-8000-0000000000c1");
  await page.getByRole("button", { name: "AC8 more demos" }).click({ timeout: 10_000 });
  await expect.poll(() => sent.find((x) => x.ask === "AC8 more demos")?.chatId, { timeout: 30_000 }).toBe(chat);
  expect(errors, "browser errors").toEqual([]);
});

// after the first message in an agent's chat, its greeting showed twice (the opening, and the same line as saved).
test("064 an agent's greeting shows once after the first message", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  await openApp(page, app);
  for (const path of ["/agent/creatives", "/agent/linkedin", "/agent/abm", "/agent/outbound", "/agent/search"]) {
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await send(page, `Greeting check 064 ${path}`);
    await expect(page.getByText(/Fake answer \d+/).last(), `${path}: answered`).toBeVisible({ timeout: 60_000 });
    await page.waitForTimeout(1500);
    const seen = (await page.locator("main").innerText()).match(/\b(Morning|Afternoon|Evening), Sam/g) ?? [];
    expect(seen.length, `${path}: greeted at most once`).toBeLessThanOrEqual(1);
  }
});

// : a run skipped because the last one stopped shows
// a card in the Chief's chat and on the plan card with three choices; nothing runs until one is picked.
test("064 a skipped repeating run asks what to do in the Chief's chat and on the plan card", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  const errors = watch(page);
  const fault = (name: string, times?: number) => execFileSync(process.execPath, [FAKE_AI, "fault", name, ...(times ? ["--times", String(times)] : []), "--home", app.fakeHome]);
  type Plans = { rows: { id: string; title: string; round: number; steps: { state: string }[]; skip?: { open: boolean } }[] };
  const mine = async () => ((await (await page.request.get(`${app.base}/api/v/chief.plans`)).json()) as Plans).rows.find((p) => p.title === "Weekly post SKIPWALK");
  await openApp(page, app);
  await send(page, "SKIPWALK weekly post");
  const approve = page.getByRole("button", { name: "Approve the plan" });
  await approve.waitFor({ timeout: 60_000 });
  // The card drawn again in the middle of a press (as when its answer is saved): the press still counts, once.
  await page.waitForTimeout(1500);
  const box = (await approve.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.evaluate(() => {
    const was = document.querySelector("[data-press]")!, now = was.cloneNode(true);
    const w = window as unknown as { pressed: number; back: () => void };
    w.pressed = 0;
    now.addEventListener("click", () => { w.pressed++; });
    w.back = () => now.parentNode!.replaceChild(was, now);
    was.parentNode!.replaceChild(now, was);
  });
  await page.mouse.up();
  expect(await page.evaluate(() => { const w = window as unknown as { pressed: number; back: () => void }; w.back(); return w.pressed; }), "a press on a card drawn again").toBe(1);
  // Step 1's answer fails (the person's AI is signed out), so run 1 stops at step 1.
  fault("signedout", 5);
  await approve.click();
  await expect.poll(async () => (await mine())?.steps[0]?.state, { timeout: 90_000 }).toBe("failed");
  fault("none");
  const plan = (await mine())!;
  // The next run comes due (Run now on the plan's schedule): skipped, and the person is asked.
  const r = await page.request.post(`${app.base}/api/a/frame.runSchedule`, { data: { id: `plan:${plan.id}` }, headers: { origin: app.base } });
  expect(r.ok(), await r.text()).toBe(true);
  await expect.poll(async () => (await mine())?.skip?.open, { timeout: 60_000 }).toBe(true);
  await page.reload();
  const card = page.getByRole("group", { name: "Skipped run: Weekly post SKIPWALK" });
  await expect(card.first(), "the skip card in the chat and on the plan card").toBeVisible({ timeout: 30_000 });
  await expect(card.first().getByText(/Run 1 isn't finished \(step 1 stopped\)/)).toBeVisible();
  for (const b of ["Finish the last run first", "Run the new one now anyway", "Skip this one"]) await expect(card.first().getByRole("button", { name: b })).toBeVisible();
  expect((await mine())?.round, "nothing ran on its own").toBe(1);
  await card.first().getByRole("button", { name: "Skip this one" }).click();
  await expect(page.getByText(/Skipped: nothing runs now/)).toBeVisible({ timeout: 15_000 });
  // The chat's card and the plan card both say it, without a reload.
  await expect(page.getByRole("button", { name: "Skip this one" })).toHaveCount(0, { timeout: 10_000 });
  await expect.poll(async () => (await mine())?.skip, { timeout: 15_000 }).toBeUndefined();
  expect((await mine())?.round).toBe(1);
  await page.reload();
  await expect(page.getByText("You chose: skip this one").first()).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("button", { name: "Run the new one now anyway" })).toHaveCount(0);
  // Due again: "Finish the last run first" tries the stopped step again at once (it hung 30 seconds, then failed: the
  // server had two database connections for everything).
  const again = await page.request.post(`${app.base}/api/a/frame.runSchedule`, { data: { id: `plan:${plan.id}` }, headers: { origin: app.base } });
  expect(again.ok(), await again.text()).toBe(true);
  await expect.poll(async () => (await mine())?.skip?.open, { timeout: 60_000 }).toBe(true);
  await page.reload();
  await page.getByRole("button", { name: "Finish the last run first" }).first().click();
  await expect(page.getByText(/Step 1 is with LinkedIn again/)).toBeVisible({ timeout: 10_000 });
  await expect.poll(async () => (await mine())?.steps[0]?.state, { timeout: 60_000 }).toBe("done");
  expect((await mine())?.round, "still run 1").toBe(1);
  expect(errors, "browser errors").toEqual([]);
});

// :
// a cartoon series thought up in the chat is planned as asked, on its own days, and those days can be changed in Work.
test("064 a cartoon series invented in the chat: planned Monday, Wednesday and Friday, and its days change in Work", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await send(page, "TOONWALK cartoon series");
  const card = page.getByRole("region", { name: /Pipeline Pals TOONWALK/ }).or(page.getByLabel("Plan: Pipeline Pals TOONWALK")).first();
  await expect(card).toBeVisible({ timeout: 60_000 });
  await expect(card.getByText("Mon, Wed and Fri 8:00 AM")).toBeVisible();
  await expect(card.getByText("Draw this episode's cartoon")).toBeVisible();
  type Rows = { rows: { id: string; name: string; when: string; nextAt?: string }[] };
  const mine = async () => ((await (await page.request.get(`${app.base}/api/v/frame.schedules`)).json()) as Rows).rows.find((r) => r.name.includes("TOONWALK"));
  await card.getByRole("button", { name: "Approve the plan" }).click();
  await expect.poll(async () => (await mine())?.when, { timeout: 60_000 }).toBe("Mon, Wed and Fri 08:00");
  const id = (await mine())!.id;
  await page.goto(`${app.base}/agent?open=${encodeURIComponent(`schedule:${id}`)}`);
  const days = page.getByRole("group", { name: "Days" });
  await expect(days).toBeVisible({ timeout: 30_000 });
  await expect(days.getByRole("button", { name: "Wednesday" })).toHaveAttribute("aria-pressed", "true");
  await days.getByRole("button", { name: "Wednesday" }).click();
  await expect.poll(async () => (await mine())?.when, { timeout: 20_000 }).toBe("Mon and Fri 08:00");
  expect(errors, "browser errors").toEqual([]);
});

// A ten-step plan was a wall of text, with the agents' names repeated and what each step makes buried in it.
// Each step is one line that says what it makes; the one-time steps come first on their own; the rest opens on a click.
test("A long plan reads as a short list: what each step makes, one-time steps apart, the details on a click", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  await send(page, "PLANREAD daily system");
  const card = page.getByRole("group", { name: "Plan: Daily content PLANREAD" }).last();
  await expect(card).toBeVisible({ timeout: 60_000 });
  // Typed at once, while the answer is still being saved: the card is drawn anew then, and must keep it.
  await card.getByLabel("Dollars a month").fill("7");
  await expect(card.getByRole("heading", { name: "First, once" })).toBeVisible();
  await expect(card.getByRole("heading", { name: /^Then each time: .*9:00 AM/ })).toBeVisible();
  await expect(card.getByRole("list")).toHaveCount(2);
  await expect(card.getByRole("list").first().getByRole("listitem")).toHaveCount(2);
  const step = card.getByRole("button", { name: /Plan 30 article topics/ });
  await expect(step).toHaveAttribute("aria-expanded", "false");
  await expect(card.getByText("pillars first")).toHaveCount(0);
  await expect(card.getByText("Write 1 Substack post from today's article", { exact: true }), "no title: its first sentence").toBeVisible();
  const tall = await card.getByRole("listitem").evaluateAll((els) => Math.max(...els.map((e) => e.getBoundingClientRect().height)));
  expect(tall, "every step on one line").toBeLessThan(64);
  if (process.env.PLAN_SHOT) await card.screenshot({ path: process.env.PLAN_SHOT });
  await step.click();
  await expect(card.getByText("pillars first")).toBeVisible();
  await step.click();
  await expect(card.getByText("pillars first")).toHaveCount(0);
  await page.waitForTimeout(1500);
  await expect(card.getByLabel("Dollars a month"), "the typed amount stays").toHaveValue("7");
  expect(errors, "browser errors").toEqual([]);
});

// Found 28 Dec before the release: on a real company "Describe an agent" showed the demo's "Webinar follow-up" whatever
// was typed, and "From a skill" opened nothing. A skill written here is saved as written, its agent is on the team, the
// chat can read its steps, and removing the agent puts the skill away (Undo brings both back).
// Stop pressed, the server done at once, and the chat stayed on "Thinking" for good: the one "changed" signal that says
// an answer ended was missed. Here none arrives at all.
test("An answer that ends shows as ended even when the change signal is missed", async ({ page }) => {
  await page.route("**/api/live", (r) => r.abort());
  await openApp(page, app);
  await page.goto(`${app.base}/agent/linkedin`);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  for (const ask of ["First question SIG1", "Second question SIG2"]) {
    const had = await page.getByText(/^Fake answer \d+/).count();
    await send(page, ask);
    await expect(page.getByText(/^Fake answer \d+/), `${ask}: its answer shows`).toHaveCount(had + 1, { timeout: 15_000 });
    await expect(page.getByText(/^Thinking/), `${ask}: nothing says it's still thinking`).toHaveCount(0, { timeout: 5_000 });
  }
});

// A page opened (or reloaded) with a dialog already in its address showed the dialog, and nothing on it could be clicked
// (Chromium): it was drawn on the page body first, which locked the rest of the page, then moved into the locked part.
test("A dialog in the page's address can be used once the page loads", async ({ page }) => {
  await openApp(page, app);
  for (const open of ["add-agent", "flows"]) for (let i = 0; i < 3; i++) {
    await page.goto(`${app.base}/agent?open=${open}`);
    const dialog = page.getByRole("dialog").first();
    await expect(dialog).toBeVisible();
    await page.waitForTimeout(600);
    expect(await dialog.evaluate((d) => !!d.closest("[inert]")), `${open}: the dialog takes clicks`).toBe(false);
  }
  await page.goto(`${app.base}/agent?open=add-agent`);
  await page.getByRole("dialog").getByRole("button", { name: /Write your own/ }).click();
  await expect(page.getByRole("dialog").getByLabel("The steps")).toBeVisible();
});

test("A person's own skill is saved as written, becomes an agent, and the chat can follow it", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent?open=add-agent`);
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /Write your own/ }).click();
  await dialog.getByRole("button", { name: "Review it" }).click();
  await expect(dialog.getByRole("alert")).toHaveText("Give it a name.");
  await dialog.getByLabel("Name", { exact: true }).fill("Renewal Watcher");
  await dialog.getByLabel("When to use it").fill("Every month, to see which customers renew soon.");
  await dialog.getByLabel("The steps").fill("1. List customers whose contract ends in 90 days.\n2. Write one short note for each account owner.");
  await dialog.getByRole("button", { name: "Review it" }).click();
  await expect(dialog.getByText("List customers whose contract ends in 90 days.")).toBeVisible();
  await expect(page.getByText(/Webinar follow-up|Sarah Kim/)).toHaveCount(0);
  await dialog.getByRole("button", { name: "Add agent" }).click();
  await expect(dialog.getByText("Renewal Watcher is on your team.")).toBeVisible();
  expect(JSON.stringify((await app.api("GET", "/api/skills?slug=renewal-watcher")).body)).toContain("List customers whose contract ends in 90 days.");
  await dialog.getByRole("button", { name: "Open Renewal Watcher" }).click();
  await expect(page.getByText("Renewal Watcher. What should we work on?")).toBeVisible();
  const box = page.getByRole("textbox", { name: "Message" });
  await box.fill("Who renews in March SK1"); await box.press("Enter");
  await expect(async () => { expect((await app.aiCalls()).some((c: { ask?: string }) => /follow our “renewal-watcher” skill: Who renews in March SK1/.test(c.ask ?? ""))).toBe(true); }).toPass({ timeout: 60_000 });
  // A link to nowhere says so, in words.
  const bad = await app.api("POST", "/api/skills", { action: "read", url: "http://127.0.0.1/a/b/SKILL.md" });
  expect(bad.status).toBe(400); expect(bad.body.error).toMatch(/GitHub or skills\.sh/);
  // Removed with its agent, back with it.
  const team = async () => (await app.api("GET", "/api/skills")).body.skills.filter((s: { slug: string }) => s.slug === "renewal-watcher").length;
  const agents = (await app.view("frame.customAgents")).body.rows;
  const it = agents.find((a: { name: string }) => a.name === "Renewal Watcher")!;
  await app.action("frame.removeCustomAgent", { id: it.id }); expect(await team()).toBe(0);
  const { id: _id, ...keep } = it; await app.action("frame.addCustomAgent", keep); expect(await team()).toBe(1);
});

// approved plans and written playbooks are in the sidebar, in the person's order; up/down and dragging save it.
test("Playbooks in the sidebar move up and down and by dragging", async ({ page }) => {
  const names = ["Daily content", "Weekly ads", "Launch week"];
  const rows = names.map((name, i) => ({ id: `plan:p${i}`, name, state: "running", href: `/agent/playbooks/plan-p${i}`, steps: 5, done: i, waits: i === 1 }));
  const sent: string[][] = [];
  await page.route("**/api/v/chief.playbookList*", (r) => r.fulfill({ json: { version: 1, summary: { total: 3 }, rows, nextCursor: null, updatedAt: new Date().toISOString() } }));
  await page.route("**/api/a/chief.playbookOrder", async (r) => { sent.push(r.request().postDataJSON().ids); await r.fulfill({ json: { ok: true } }); });
  await openApp(page, app);
  await page.goto(`${app.base}/agent`);
  const list = page.getByRole("region", { name: "Playbooks" });
  const order = () => list.locator("[data-playbook] a").allTextContents();
  await expect(list.getByText("Waits for your yes")).toBeVisible({ timeout: 30_000 });
  expect(await order()).toEqual(names);
  await list.locator("[data-playbook]").nth(2).hover();
  await list.getByRole("button", { name: "Move Launch week up" }).click();
  await expect.poll(order).toEqual(["Daily content", "Launch week", "Weekly ads"]);
  await list.locator('[data-playbook="plan:p1"]').dragTo(list.locator('[data-playbook="plan:p0"]'));
  await expect.poll(order).toEqual(["Weekly ads", "Daily content", "Launch week"]);
  expect(sent.at(-1)).toEqual(["plan:p1", "plan:p0", "plan:p2"]);
});

// numbers given for their posts show against the usual, and adding an account says its price first.
test("Your posts: given numbers show, what's read and its price are on the page", async ({ page }) => {
  const posts = Array.from({ length: 6 }, (_, i) => ({ text: `Substack issue ${i + 1}`, posted: `2026-12-${10 + i}`, likes: i === 5 ? 90 : 10 }));
  const r = await app.action("chief.postResults", { platform: "substack", posts });
  expect(r.status, JSON.stringify(r.body)).toBe(200);
  await openApp(page, app);
  await page.goto(`${app.base}/agent`);
  // Its own item beside Work and Library, in line with them (it sat under Playbooks, a few pixels off).
  const link = page.getByRole("link", { name: "Data warehouse", exact: true }).first(), work = page.getByRole("button", { name: /^Work/ }).first();
  await expect(link).toBeVisible({ timeout: 30_000 });
  const left = async (l: typeof link) => (await l.locator("span").last().boundingBox())!.x;
  expect(Math.abs((await left(link)) - (await left(work)))).toBeLessThanOrEqual(1);
  await link.click();
  await expect(page.getByRole("heading", { name: "Data warehouse", exact: true })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("tab", { name: "Your posts" }).click();
  await expect(page.getByText("Substack issue 6")).toBeVisible();
  await expect(page.getByText("9.0× usual")).toBeVisible();
  // Every place is a row of its own with one button; Add opens the field for the name there.
  for (const place of ["linkedin", "x", "threads", "substack", "instagram"]) await expect(page.locator(`[data-place=${place}]`).getByText(/once a day · .* a month on your data key/)).toBeVisible();
  await page.locator("[data-place=x]").getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.locator("[data-place=x]").getByPlaceholder("@yourname")).toBeFocused();
  await page.getByRole("button", { name: "Look for what works now" }).click();
  await page.goto(`${app.base}/agent?open=posts`);
  await expect(page.getByText("Substack issue 6").first()).toBeVisible({ timeout: 30_000 });
});

// a playbook has its own goal. Where it's counted is asked only when it can't be found; answered with one tap,
// their number is kept, and the sidebar and the card show it. Another goal is one tap too.
test("A playbook's goal is asked once and then counted", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent`);
  await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
  await send(page, "Book more demos GOALWALK");
  const goal = page.getByRole("region", { name: "Goal", exact: true });
  await expect(goal.getByText(/I can't find where that's counted\. Where do you see that number today\?/)).toBeVisible({ timeout: 60_000 });
  await expect(goal.getByRole("button", { name: "Connect Calendly" })).toBeVisible();
  await expect(goal.getByRole("button", { name: "Connect Cal.com" })).toBeVisible();
  await expect(goal.getByText(/count each one once/)).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/goal-ask.png` });
  await goal.getByRole("button", { name: "I'll tell you the number" }).click();
  await expect(goal.getByText("you give the number")).toBeVisible();
  await expect(goal.getByText(/can't find/)).toHaveCount(0);
  await page.getByRole("button", { name: "Approve the plan" }).click();
  await goal.getByLabel("Total so far").fill("6");
  await goal.getByRole("button", { name: "Save", exact: true }).click();
  await expect(goal.locator("[data-goal-now]")).toContainText("6");
  await expect(page.getByRole("region", { name: "Playbooks" }).getByText("Demos booked: 6")).toBeVisible({ timeout: 30_000 });
  // Once every step is done nothing else refreshes the card: the number alone has to (0.1.2 kept showing the old one).
  await expect(page.getByRole("button", { name: "Run it again" }).first()).toBeVisible({ timeout: 60_000 });
  await page.waitForTimeout(1_500);
  await goal.getByLabel("Total so far").fill("7");
  await goal.getByRole("button", { name: "Save", exact: true }).click();
  await expect(goal.locator("[data-goal-now]")).toContainText("7");
  await page.getByRole("region", { name: "Playbooks" }).getByRole("link", { name: "Demo push GOALWALK" }).click();
  await goal.getByRole("button", { name: "Change" }).click();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/goal-change.png` });
  await goal.getByLabel("Target").fill("20");
  await goal.getByRole("button", { name: "Set the target" }).click();
  await expect(goal.locator("[data-goal-now]")).toContainText("target 20");
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/goal-page.png` });
  await goal.getByRole("button", { name: "Change" }).click();
  await goal.getByRole("button", { name: "Website visits" }).click();
  await goal.getByRole("button", { name: "Close" }).click();
  await expect(goal.getByRole("button", { name: "Connect Google Analytics" })).toBeVisible();
});

// The starting points read "Competitor engagers → sales", "Launch influencers + prices": shorthand nobody could guess.
test("New playbook: every starting point says what it does, and fills the box", async ({ page }) => {
  await skipFirstRun(app);
  await openApp(page, app);
  await page.goto(app.base + "/agent/playbooks/new");
  for (const [name, text] of [["Reach a competitor's audience", /see who engages/], ["Get booked on 20 podcasts", /20 podcasts by June/], ["Find influencers for a launch", /quoted and reposted/]] as const) {
    await page.getByRole("button", { name, exact: true }).click();
    await expect(page.getByRole("textbox", { name: "Message" })).toHaveValue(text);
  }
  const names = await page.locator("p:text-is('Start from') ~ button").allInnerTexts();
  expect(names.length).toBe(8);
  for (const n of names) expect(n.trim(), n).toMatch(/^(Reach|Grow|Get|Find|Follow|Book) [^→+]+$/);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
});

// "Is there a way for me to check what is there in the warehouse?": every tool with when it was last updated, and the rows.
test("Data shows where the numbers come from, what is inside, and the rows", async ({ page }) => {
  await openApp(page, app);
  await page.goto(`${app.base}/agent/data`);
  await expect(page.getByRole("heading", { name: "Data warehouse", exact: true })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText("No tools connected yet")).toBeVisible();
  await page.getByRole("button", { name: "Connect your tools" }).click();
  const dlg = page.getByRole("dialog", { name: "Settings" });
  await expect(dlg.getByRole("heading", { name: "Connections" })).toBeVisible();
  await page.keyboard.press("Escape");
  const at = new Date().toISOString();
  await page.route(/\/api\/v\/frame\.data(\?|$)/, (r) => void r.fulfill({ json: { version: 7, nextCursor: null, updatedAt: at, summary: { tools: 3, failing: 1, live: ["Notion"], inside: [
    { table: "fct_ad_daily", name: "Ads", what: "one campaign on one day", rows: 51, from: "2026-11-01", to: "2026-12-29" }] },
    rows: [{ id: "google_ads", name: "Google Ads", state: "ok", updatedAt: at, records: 5120, canUpdate: true }, { id: "clarity", name: "Microsoft Clarity", state: "loading", updatedAt: null, records: 40, canUpdate: false },
      { id: "hubspot", name: "HubSpot", state: "failing", updatedAt: "2026-12-20T10:00:00Z", records: 12, canUpdate: true, error: "HubSpot signed out" }] } }));
  await page.route("**/api/v/frame.dataRows*", (r) => { const o = Number(new URL(r.request().url()).searchParams.get("offset")); void r.fulfill({ json: { version: 8 + o, nextCursor: null, updatedAt: at, summary: { table: "fct_ad_daily", name: "Ads", what: "one campaign on one day", columns: ["date_day", "campaign_name", "spend"], more: !o, offset: o },
    rows: o ? [{ date_day: "2026-11-01", campaign_name: "The oldest", spend: 3 }] : Array.from({ length: 50 }, (_, i) => ({ date_day: "2026-12-29", campaign_name: `Campaign ${i + 1}`, spend: 1234.5 })) } }); });
  await page.route("**/api/a/frame.dataUpdate*", (r) => void r.fulfill({ json: { ok: true, upToDate: true } }));
  await page.reload();
  const google = page.locator("[data-tool=google_ads]");
  await expect(google).toContainText("Updated today", { timeout: 30_000 });
  await expect(google, "one count, under What's inside").not.toContainText("records");
  await expect(page.locator("[data-tool=clarity]")).toContainText("Its history is coming in · 40 records");
  await expect(page.locator("[data-tool=hubspot]")).toContainText("HubSpot signed out");
  await expect(page.getByText("Asked directly each time, not kept here: Notion")).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/data.png` });
  await google.getByRole("button", { name: "Update now" }).click();
  await expect(page.getByText("Google Ads is up to date")).toBeVisible();
  await page.getByRole("button", { name: /^Ads/ }).last().click();
  await expect(page.getByRole("cell", { name: "Campaign 1", exact: true })).toBeVisible();
  await expect(page.getByText("1 to 50 of 51")).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/rows.png` });
  await page.getByRole("button", { name: "Older" }).click();
  await expect(page.getByRole("cell", { name: "The oldest" })).toBeVisible();
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expect(google).toBeVisible();
});

// 0.1.6: every tool kept, how often is the person's choice, and the free Composio calls never run out unseen.
test("Data: how often each tool is updated, the calls it uses, and tools read only when asked", async ({ page }) => {
  await openApp(page, app);
  let every = 1440; const sent: unknown[] = [];
  await page.route(/\/api\/v\/frame\.data(\?|$)/, (r) => r.fulfill({ json: { version: every, updatedAt: new Date().toISOString(), nextCursor: null,
    summary: { tools: 1, failing: 0, live: [], asked: ["Ahrefs"], inside: [], calls: { sent: 312, month: every === 60 ? 14_400 : 600, free: 10_000 } },
    rows: [{ id: "app:pipedrive", name: "Pipedrive", state: "ok", updatedAt: new Date().toISOString(), records: 249, canUpdate: true, every }] } }));
  await page.route("**/api/a/frame.dataEvery", async (r) => { const b = r.request().postDataJSON(); sent.push(b); every = b.minutes ?? b.body?.minutes ?? 60; await r.fulfill({ json: { ok: true } }); });
  await page.goto(app.base + "/agent/data");
  const pick = page.getByLabel("How often Pipedrive is updated");
  await expect(pick).toHaveValue("1440", { timeout: 20_000 });
  await expect(pick.locator("option")).toHaveText(["Updates every hour", "Updates every 6 hours", "Updates every 12 hours", "Updates every 24 hours"]);
  await expect(page.locator("[data-calls]")).toContainText("312 this month");
  await expect(page.locator("[data-asked]")).toContainText("Ahrefs");
  await pick.selectOption("60");
  await expect.poll(() => JSON.stringify(sent)).toContain('"minutes":60');
  expect(JSON.stringify(sent)).toContain("app:pipedrive");
  await page.reload();
  await expect(page.locator("[data-calls]")).toContainText("14,400", { timeout: 20_000 });
  await expect(page.locator("[data-calls]")).toContainText("free plan stops at 10,000");
});

test("Data: a large CRM says what is in, what the rest takes, and lets the person choose", async ({ page }) => {
  await openApp(page, app);
  const sent: string[] = []; let state = "ask";
  await page.route(/\/api\/v\/frame\.data(\?|$)/, (r) => r.fulfill({ json: { version: state, updatedAt: new Date().toISOString(), nextCursor: null,
    summary: { tools: 1, failing: 0, live: [], asked: [], inside: [], calls: { sent: 704, month: 300, free: 10_000 } },
    rows: [{ id: "hubspot", name: "HubSpot", state: "ok", updatedAt: new Date().toISOString(), records: 122_000, canUpdate: true, every: 1440, coming: [{ what: "contacts", have: 120_000, total: 1_000_000, state, calls: 10_000 }] }] } }));
  await page.route("**/api/a/frame.dataAll", async (r) => { sent.push(r.request().postData() ?? ""); await r.fulfill({ json: { ok: true } }); });
  await page.goto(app.base + "/agent/data");
  await expect(page.locator("[data-coming]")).toHaveText("120,000 of 1,000,000 contacts are in, the latest first", { timeout: 20_000 });
  await expect(page.locator("[data-older=ask]")).toContainText("about 10,000 Composio calls and 11 hours with the app open");
  await page.getByRole("button", { name: "Keep the last 3 months" }).click();
  await expect.poll(() => sent.join()).toContain('"keep":true');
  await page.getByRole("button", { name: "Copy through Composio" }).click();
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).not.toContain("keep");
  state = "paused"; await page.reload();
  await expect(page.locator("[data-older=paused]")).toContainText("your other tools keep working", { timeout: 20_000 });
  // Its own key: free, and none of the Composio calls. A key that can't read says what to change.
  let keys = 0;
  await page.route("**/api/a/frame.saveKey", async (r) => { keys++; expect(r.request().postDataJSON()).toMatchObject({ tool: "HubSpot" });
    await (keys === 1 ? r.fulfill({ status: 400, json: { error: "This key can't read deals yet. In HubSpot, edit the key and add crm.objects.deals.read, then save it here again" } }) : r.fulfill({ json: { ok: true, masked: "••••0000" } })); });
  await page.getByRole("button", { name: "Copy with a HubSpot key" }).click();
  await expect(page.locator("[data-hubspot-key]")).toContainText("crm.objects.contacts.read");
  await page.getByLabel("HubSpot key", { exact: true }).fill("not-a-real-key-0000");
  await page.getByRole("button", { name: "Save key" }).click();
  await expect(page.getByText("This key can't read deals yet", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "Save key" }).click();
  await expect(page.locator("[data-hubspot-key]")).toHaveCount(0);
});
