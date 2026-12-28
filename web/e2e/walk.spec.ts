// The walk a new customer takes, on WebKit and Chromium, against the built server on an empty data folder:
// front door → first run (name, AI found via the fake CLI, website read stubbed, profile confirmed) → chat ask and
// answer → reload: chat still there → restart the server: chat still there → every route opens with no browser error.
import { test } from "@playwright/test";
import { Stack } from "./stack.mjs";
import { editReply, expect, known, openApp, pageProblems, routes, send, stubSiteRead, watch, type App } from "./helpers";

// words every agent chat used to answer itself (a canned card, a screen opening,
// "Here's pages.") or lose ("make it shorter" opened Creatives). Each must reach that agent's AI and stay in its chat.
const TYPED: [string, string][] = [
  ["/agent", "Give me three blog post ideas."], ["/agent", "make it shorter"],
  ["/agent", "Increase our Google Ads budget by $500."],
  ["/agent/search", "Which pages are close to page 1?"], ["/agent/search", "Track these keywords: gtm engineering, ai sdr."],
  ["/agent/outbound", "How is my outbound doing?"], ["/agent/outbound", "Find 25 heads of marketing at fintech companies."],
  ["/agent/abm", "Write an email to Acme's CFO."], ["/agent/abm", "Which target accounts are warming up?"],
  ["/agent/linkedin", "Plan this week's LinkedIn posts."], ["/agent/newsletter", "Plan the next issue for me please, about our launch"],
  ["/agent/creatives", "Make a carousel from my last blog post."], ["/agent/pr", "Find journalists who cover sales tools."],
];

let app: App;
test.beforeAll(async () => {
  app = await new Stack().start();
  // Recorded answers for this walk (anything else gets the default "Fake answer N").
  await fetch(`${app.aiBase}/__script`, { method: "POST", body: JSON.stringify({ answers: [
    { match: "establish my personal brand", text: "GOAL-ANSWER: what do you believe that most of your market gets wrong?" },
    { match: "capital of atlantis", text: "WALK-ANSWER-1: The capital of Atlantis is Poseidonia." },
    { match: "who bids on our name", tools: [{ name: "ads_brand_check", args: {} }], text: "I can check that." },
    { match: "a long answer to stop", text: "STOP-ANSWER: this one is stopped before it ends." },
    { match: "fintech CMOs in Boston", text: "FLOW-ASK-ANSWER: only fintech CMOs in Boston, noted." },
    ...TYPED.map(([, ask], i) => ({ match: ask.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), text: `TYPED-ANSWER-${i}` })),
  ], default: "Fake answer {n}." }) });
});
test.afterAll(async () => { await app?.stop(); });

test("front door, first run, chat, reload, restart", async ({ page }) => {
  const errors = watch(page);
  // The front door, signed out: never a broken or blank page.
  await page.goto(app.base + "/");
  expect(await pageProblems(page, { signedIn: false })).toEqual([]);

  await stubSiteRead(page);
  await openApp(page, app);
  // First run: the Chief asks for a name.
  await page.getByLabel("Your name").fill("Sam");
  await page.getByRole("button", { name: "Save my name" }).click();
  // The AI was found on "this Mac": the fake Claude Code answered --version and auth status.
  await expect(page.getByText(/I found Claude Code on this Mac/)).toBeVisible({ timeout: 30_000 });
  await page.getByLabel("Your website").fill("fernway.com");
  await page.getByRole("button", { name: "Read it" }).click();
  await expect(page.getByText(/Here's what I learned about/)).toBeVisible({ timeout: 30_000 });
  // The CRM may be left out; starting with the Mac is asked, never switched on by itself.
  await page.getByRole("button", { name: "Looks right" }).click();
  await page.getByRole("button", { name: "No thanks" }).click();
  await expect(page.getByText("What matters most this quarter?")).toBeVisible({ timeout: 30_000 });
  // Their goal in their own words goes to their AI as the chat's first message, and its answer is what they read.
  await page.getByLabel("Your goal this quarter").fill("I need to establish my personal brand");
  await page.getByRole("button", { name: "Send", exact: true }).first().click();
  await expect(page.getByText(/GOAL-ANSWER/)).toBeVisible({ timeout: 60_000 });
  const goal = (await app.aiCalls()).find((c: { ask: string }) => /personal brand/i.test(c.ask));
  expect(JSON.stringify(goal), "the AI is told it's the first conversation").toMatch(/first conversation/);
  await page.unroute("**/api/a/frame.readSite"); await page.unroute("**/api/v/frame.siteRead*");

  // Chat: one ask, its answer from the fake AI through the server.
  const box = page.locator("#agent-composer-input");
  await box.fill("What is the capital of Atlantis?");
  await box.press("Enter");
  await expect(page.getByText(/WALK-ANSWER-1/)).toBeVisible({ timeout: 60_000 });
  const calls = await app.aiCalls();
  expect(calls.some((c: { ask: string }) => /capital of Atlantis/i.test(c.ask))).toBe(true);

  await known("chat-survives-reload", async () => {
    await page.reload();
    await expect(page.getByText("What is the capital of Atlantis?")).toBeVisible({ timeout: 20_000 });
    await expect(page.getByText(/WALK-ANSWER-1/)).toBeVisible();
  });
  await known("chat-survives-restart", async () => {
    await app.restart();
    await page.reload();
    await expect(page.getByText(/WALK-ANSWER-1/)).toBeVisible({ timeout: 30_000 });
  });
  expect(errors, "browser errors during the walk").toEqual([]);
});

// An answer that still waits on the person keeps its card after a reload: the Approve card
// of an action that needs a yes, and Continue after Stop.
test("a reload keeps an answer's Approve card, and Continue after Stop", async ({ page }) => {
  const errors = watch(page);
  await openApp(page, app);
  // The Chief's chat (it has every agent's tools): an action that needs a yes.
  await send(page, "Check who bids on our name");
  const approve = page.getByRole("button", { name: "Approve and run" });
  await expect(approve).toBeVisible({ timeout: 60_000 });
  await page.reload();
  await expect(approve, "the Approve card after a reload").toBeVisible({ timeout: 30_000 });

  // The walk's AI is the HTTP fake, which leaves no Claude Code session to carry on; a Claude Code run does. The
  // server says the answer was stopped; here it is given the session a CLI run would leave, so Continue can show.
  const resumable = async (path: string) => page.route(path, async (r) => {
    await editReply(r, (body) => {
      for (const row of body.rows ?? []) if (row.stopped) row.canContinue = true;
    });
  });
  await resumable("**/api/v/chief.chat?*"); await resumable("**/api/v/chief.asks?*");
  await app.fault("slow", 1, 20_000, "A long answer to stop");
  await send(page, "A long answer to stop");
  await page.getByRole("button", { name: "Stop", exact: true }).click({ timeout: 30_000 });
  const cont = page.getByRole("button", { name: "Continue", exact: true });
  await expect(cont).toBeVisible({ timeout: 30_000 });
  await page.reload();
  await expect(cont, "Continue after a reload").toBeVisible({ timeout: 30_000 });
  await expect(approve, "and the Approve card above it").toBeVisible();
  expect(errors, "browser errors").toEqual([]);
});

// A real company's instruction that names a flow goes to its AI whole: the demo's
// "mentions a flow name, show the flow card" matching used to swallow it, so the AI never saw "only fintech CMOs in
// Boston" and nothing was kept in the chat.
test("an instruction that names a flow reaches the AI whole", async ({ page }) => {
  const errors = watch(page);
  await openApp(page, app);
  const words = "Use the Weekly review flow but only for fintech CMOs in Boston";
  await send(page, words);
  await expect(page.getByText(/FLOW-ASK-ANSWER/)).toBeVisible({ timeout: 60_000 });
  // The call is written down once the whole answer is out; the words show while it is still being written.
  await expect.poll(async () => (await app.aiCalls()).some((c: { ask: string }) => c.ask.includes(words)), { message: "the whole instruction reached the AI", timeout: 30_000 }).toBe(true);
  // Not the demo's flow card instead (its first step).
  await expect(page.getByText("Read every agent's week")).toHaveCount(0);
  // Kept by the server: still there after a reload.
  await page.reload();
  await expect(page.getByText(/FLOW-ASK-ANSWER/)).toBeVisible({ timeout: 30_000 });
  expect(errors, "browser errors").toEqual([]);
});

test("typed words reach each agent's AI and are never lost to a screen", async ({ page }) => {
  test.setTimeout(10 * 60_000);
  const errors = watch(page);
  await openApp(page, app);
  for (const [i, [path, ask]] of TYPED.entries()) {
    await page.goto(app.base + path);
    await page.locator("#agent-composer-input").waitFor({ timeout: 30_000 });
    await page.waitForTimeout(1500);
    await send(page, ask);
    await expect(page.getByText(`TYPED-ANSWER-${i}`, { exact: false }), `${path}: "${ask}" answered by the AI`).toBeVisible({ timeout: 60_000 });
    expect(new URL(page.url()).pathname, `${path}: "${ask}" stayed in the chat`).toBe(path);
    await expect(page.getByText(ask, { exact: true }).first(), `${path}: "${ask}" kept in the chat`).toBeVisible();
  }
  const calls = (await app.aiCalls()) as { ask: string }[];
  for (const [path, ask] of TYPED) expect(calls.some((c) => c.ask.includes(ask)), `${path}: "${ask}" reached the AI`).toBe(true);
  expect(errors, "browser errors").toEqual([]);
});

// Past chats lists the person's chats on a real company, searched by a word said in one.
test("Past chats lists the chats and finds one by a word said in it", async ({ page }) => {
  const errors = watch(page);
  await openApp(page, app);
  await page.goto(app.base + "/agent");
  await send(page, "What is the capital of Atlantis?");
  await expect(page.getByText(/WALK-ANSWER-1/).last()).toBeVisible({ timeout: 60_000 });
  await page.locator('button[aria-label="More"]').first().click();
  await page.getByRole("button", { name: "Past chats", exact: true }).or(page.getByRole("menuitem", { name: "Past chats", exact: true })).first().click();
  const search = page.getByLabel("Search chats");
  await expect(search, "a search box").toBeVisible({ timeout: 20_000 });
  await expect(page.getByRole("button", { name: /^Open( now)?$/ }).first(), "the chats are listed").toBeVisible({ timeout: 20_000 });
  await search.fill("Poseidonia");
  await expect(page.getByRole("button", { name: /^Open( now)?$/ }).first(), "found by a word in an answer").toBeVisible({ timeout: 20_000 });
  await search.fill("zebrafishmoon");
  await expect(page.getByText("No chat says that.")).toBeVisible({ timeout: 20_000 });
  expect(errors, "browser errors").toEqual([]);
});

test("every route opens without a browser error", async ({ page, context }) => {
  test.setTimeout(30 * 60_000);
  await openApp(page, app);
  const all = routes(), bad: string[] = [];
  let next = 0;
  // Four at once (same signed-in browser), each route in a new tab, so nothing left over from the last page counts.
  const tab = async () => {
    for (let i = next++; i < all.length; i = next++) {
      const path = all[i]!;
      const p = await context.newPage();
      const errors = watch(p);
      try {
        await p.goto(app.base + path, { waitUntil: "domcontentloaded", timeout: 30_000 });
        const found = [...(await pageProblems(p)), ...errors];
        if (found.length) bad.push(`${path}: ${found.join(" | ")}`);
      } catch (e) {
        bad.push(`${path}: ${(e as Error).message.split("\n")[0]}`);
      }
      p.removeAllListeners("console"); p.removeAllListeners("pageerror"); p.removeAllListeners("response");
      await p.close();
    }
  };
  await Promise.all([tab(), tab(), tab(), tab()]);
  console.log(`${all.length} routes, ${bad.length} with problems${bad.length ? ":\n  " + bad.sort().join("\n  ") : ""}`);
  expect(bad, "routes with problems").toEqual([]);
});
