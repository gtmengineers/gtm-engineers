// Regression walks for problems whose fix isn't merged yet (open or partly): each test is
// the real check of the fixed behaviour, marked test.fixme until the fix lands (fix/codex3); then
// switch it on. Same stack as walk.spec.ts (the built server on an empty data folder, the fake AI).
import { type Page, test } from "@playwright/test";
import { Stack } from "./stack.mjs";
import { expect, openApp, send, skipFirstRun, stubSiteRead, type App } from "./helpers";

let app: App;
test.beforeAll(async () => {
  app = await new Stack().start();
  await fetch(`${app.aiBase}/__script`, { method: "POST", body: JSON.stringify({ answers: [
    { match: "quartz-one", text: "ABM-RELOAD-ANSWER: kept." },
    { match: "quartz-two", text: "OUTBOUND-RELOAD-ANSWER: kept." },
    { match: "quartz-three", text: "LINKEDIN-RELOAD-ANSWER: kept." },
    { match: "only for abm accounts", text: "REVIEW-ABM-ANSWER: from the AI." },
  ], default: "Fake answer {n}." }) });
});
test.afterAll(async () => { await app?.stop(); });

/** The Mac app's window.gtmDesktop with a public address that's on (Settings › Public address shows only on a Mac). */
async function asMacWithTunnelOn(page: Page) {
  await page.addInitScript(() => {
    const ok = async () => ({ ok: true });
    const on = { hostname: "app.example.com", hasToken: true, on: true, address: "https://app.example.com", installed: true, version: "2025.1.0", state: "running", connected: true, error: "", port: 3000, local: true };
    const tunnel = { status: async () => on, save: async () => on, turnOn: async () => on, turnOff: async () => ({ ...on, on: false }), install: async () => on };
    const ai = { list: async () => [{ id: "claude", name: "Claude Code", installed: true, signedIn: true, models: [] }], login: ok, install: ok, setKey: async () => undefined, removeKey: ok, setChoice: ok,
      ask: async () => { throw new Error("asks go through the server in the Mac app"); } };
    (window as unknown as Record<string, unknown>).gtmDesktop = Object.freeze({
      isDesktop: true, asksOnServer: true, ai, useServer: ok, useThisMac: ok, notify: ok, setLang: ok,
      startAtLogin: async (v?: boolean) => ({ on: !!v }),
      backup: { status: async () => ({ local: true, auto: false, count: 0, folder: null }), pickFolder: ok, setAuto: ok, now: ok, showCode: async () => "", restore: ok },
      quick: { report: ok, openMain: ok, hide: ok }, tunnel,
      claude: { status: async () => ({ installed: true, signedIn: true }), login: ok, ask: ai.ask },
    });
  });
}

// first run offers Salesforce, Zoho and Pipedrive, but connecting them fails ("No tool with that id"). Every CRM
// the first run offers must have a sign-in (or a plain set-up step), never an error; picking one and pressing Connect
// opens its sign-in or says what to add, never "I can't connect … from here yet". Runs first: it needs a fresh first run.
test("every CRM the first run offers can be connected", async ({ page }) => {
  test.fixme(true, "open: Salesforce, Zoho and Pipedrive are offered (read-back.tsx:119) but aren't in connections.json");
  await stubSiteRead(page);
  await openApp(page, app);
  await page.getByLabel("Your name").fill("Sam");
  await page.getByRole("button", { name: "Save my name" }).click();
  await page.getByLabel("Your website").fill("fernway.com");
  await page.getByRole("button", { name: "Read it" }).click();
  await expect(page.getByText(/Here's what I learned about/)).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("radio", { name: "None yet" })).toBeVisible({ timeout: 30_000 });
  const offered = (await page.getByRole("radio").allInnerTexts()).map((s) => s.trim()).filter((s) => s && !/^(Other|None yet)$/.test(s));
  expect(offered.length, "CRMs offered").toBeGreaterThan(0);
  const ids: Record<string, string> = { HubSpot: "hubspot", Salesforce: "salesforce", Zoho: "zoho", Pipedrive: "pipedrive" };
  const broken: string[] = [];
  for (const name of offered) {
    const r = await app.action("frame.connectTool", { id: ids[name] ?? name.toLowerCase() });
    if (r.status !== 200 || !["link", "missing", "on"].includes(r.body?.state)) broken.push(`${name}: ${r.status} ${JSON.stringify(r.body).slice(0, 80)}`);
  }
  expect(broken, "offered CRMs that can't be connected").toEqual([]);
  // And through the screen, for one that isn't HubSpot.
  const other = offered.find((n) => n !== "HubSpot");
  if (other) {
    await page.getByRole("radio", { name: other }).click();
    await page.getByRole("button", { name: "Looks right" }).click();
    await page.getByRole("button", { name: /More demos/ }).click();
    await page.getByRole("button", { name: `Connect ${other}` }).click();
    await expect(page.getByText(new RegExp(`Sign in to ${other}|Add your .* key`))).toBeVisible({ timeout: 20_000 });
    await expect(page.getByText(/can't connect .* from here yet/)).toHaveCount(0);
  }
});

// the sign-in page calls the server before sign-in, so the log fills with 401s.
test("signed-out front door makes no data call that answers 401", async ({ page }) => {
  test.fixme(true, "open: the signed-out page still reads data views before sign-in");
  const unauth: string[] = [];
  page.on("response", (r) => { if (r.status() === 401 && r.url().includes("/api/")) unauth.push(`${r.request().method()} ${new URL(r.url()).pathname}`); });
  await page.goto(app.base + "/");
  await page.waitForLoadState("networkidle");
  await page.waitForTimeout(2_000);
  expect(unauth, "data calls that came back 401 before sign-in").toEqual([]);
});

// ABM, Outbound, Search and the media agents' chats didn't come back after a reload; typed drafts vanished.
test("agent chats and a typed draft come back after a reload and a restart", async ({ page }) => {
  test.fixme(true, "partly: only the Chief's chat reopens; ABM, Outbound, LinkedIn and Search start a new chat each time");
  test.setTimeout(8 * 60_000);
  await skipFirstRun(app);
  await openApp(page, app);
  // Questions no screen name matches, so each goes to the AI (not "Opening …").
  const chats = [["/agent/abm", "What do you make of quartz-one?", /ABM-RELOAD-ANSWER/], ["/agent/outbound", "What do you make of quartz-two?", /OUTBOUND-RELOAD-ANSWER/],
    ["/agent/linkedin", "What do you make of quartz-three?", /LINKEDIN-RELOAD-ANSWER/], ["/agent/search", "What do you make of quartz-four?", null]] as const;
  for (const [path, ask, answer] of chats) {
    await page.goto(app.base + path);
    await send(page, ask);
    await expect(page.getByText(ask).first(), `${path}: the question`).toBeVisible({ timeout: 30_000 });
    // Search answers its questions in an Ask card of its own; the others through the shared chat.
    if (answer) await expect(page.getByText(answer).first(), `${path}: the answer`).toBeVisible({ timeout: 90_000 });
    else await page.waitForTimeout(5_000);
  }
  for (const restart of [false, true]) {
    if (restart) await app.restart();
    for (const [path, ask, answer] of chats) {
      await page.goto(app.base + path);
      await expect(page.getByText(ask).first(), `${path}: the question after a ${restart ? "restart" : "reload"}`).toBeVisible({ timeout: 30_000 });
      if (answer) await expect(page.getByText(answer).first(), `${path}: the answer after a ${restart ? "restart" : "reload"}`).toBeVisible();
    }
  }
  // A typed draft (not sent) survives a reload.
  await page.goto(app.base + "/agent/abm");
  await page.locator("#agent-composer-input").fill("A draft I haven't sent yet");
  await page.waitForTimeout(1_000);
  await page.reload();
  await expect(page.locator("#agent-composer-input")).toHaveValue("A draft I haven't sent yet", { timeout: 20_000 });
});

// the chat accepted attached files and said it read them, but the AI never saw them. The "+" is gone from the
// main chats; the team chat, a custom agent's chat and the playbook builder still offer it.
test("no Attach button where the file wouldn't reach the AI", async ({ page }) => {
  test.fixme(true, "partly: '+' still shown in team chat, custom-agent chat and the playbook builder");
  await skipFirstRun(app);
  const chat = await app.action("frame.createTeamChat", { name: "team", goal: "", people: [], agents: ["chief"] });
  const custom = await app.action("frame.addCustomAgent", { name: "helper", does: ["Helps with notes"], tools: [], skill: "notes" });
  await openApp(page, app);
  const where = { "team chat": `/agent/chat/${chat.body.id}`, "custom agent": `/agent/${custom.body.id}`, "playbook builder": "/agent/playbooks/new" };
  const shown: string[] = [];
  for (const [name, path] of Object.entries(where)) {
    await page.goto(app.base + path);
    // Its chat must open (a live custom agent's /agent/ca-… page also said "No agent called that" on 25 Dec).
    const box = await page.getByRole("textbox", { name: "Message" }).first().waitFor({ timeout: 30_000 }).then(() => true, () => false);
    if (!box) shown.push(`${name}: its chat didn't open (${(await page.evaluate(() => document.body.innerText)).trim().slice(0, 60)})`);
    else if (await page.getByRole("button", { name: "Attach" }).count()) shown.push(`${name}: Attach shown`);
  }
  expect(shown, "chats that offer Attach but never pass the file to the AI").toEqual([]);
});

// a real instruction that names a demo flow (here the Chief's "Weekly review") was answered by the demo script,
// not the AI: the flow's canned steps showed and nothing reached the AI.
test("an instruction naming a demo flow reaches the AI and is kept in the chat", async ({ page }) => {
  test.setTimeout(4 * 60_000);
  await skipFirstRun(app);
  await openApp(page, app);
  const ask = "Do the Weekly review but only for ABM accounts";
  await send(page, ask);
  await expect(page.getByText(/REVIEW-ABM-ANSWER/)).toBeVisible({ timeout: 90_000 });
  expect((await app.aiCalls()).some((c: { ask?: string }) => /only for ABM accounts/i.test(c.ask ?? "")), "the ask reached the AI").toBe(true);
  await page.reload();
  await expect(page.getByText(ask).first(), "kept in the chat after a reload").toBeVisible({ timeout: 30_000 });
});

// pages, forms and webhooks on the public address stop when the computer sleeps; leads are lost with no warning.
test("Public address that's on warns that pages and forms stop while this computer sleeps", async ({ page }) => {
  test.fixme(true, "partly: public-address.tsx has no sleep warning");
  await skipFirstRun(app);
  await asMacWithTunnelOn(page);
  // The tunnel panel itself (public-address.tsx), as a server that isn't the desktop's own shows it.
  await page.route("**/api/desktop/asleep", (r) => r.fulfill({ json: { desktop: false } }));
  await page.goto(`${app.base}/auth/pair#code=${app.pairCode}`);
  await page.waitForURL((u) => !u.pathname.startsWith("/auth/"), { timeout: 30_000 });
  await page.goto(`${app.base}/agent?settings=public`);
  await expect(page.getByText("app.example.com").first(), "the public address panel").toBeVisible({ timeout: 30_000 });
  await expect(page.getByText(/(sleep|asleep|closed|shut)[^.]*\b(stop|pause|offline|can.t reach)|(stop|pause|offline)[^.]*(sleep|asleep|lid is closed)/i).first()).toBeVisible({ timeout: 10_000 });
});

// landing-page previews still load Google fonts (and icons) when opened: a request to Google for every visitor.
test("a landing page preview makes no request to Google Fonts", async ({ page }) => {
  test.fixme(true, "open: lp_render css links fonts.googleapis.com (render/page.rs:456, css.rs:147)");
  await skipFirstRun(app);
  const made = await app.api("POST", "/api/abm/lp/pages", { from: "template", template: "one" });
  expect(made.status, JSON.stringify(made.body).slice(0, 200)).toBe(200);
  await openApp(page, app);
  const google: string[] = [];
  page.on("request", (r) => { if (/fonts\.googleapis\.com|fonts\.gstatic\.com/.test(r.url())) google.push(r.url().slice(0, 100)); });
  await page.goto(`${app.base}/api/abm/lp/pages/${made.body.page.id}/preview`);
  await expect(page.getByText(/Preview/).first()).toBeVisible({ timeout: 30_000 });
  await page.waitForLoadState("networkidle");
  expect(google, "requests to Google Fonts from the preview").toEqual([]);
});

// the PR & Media agent's buttons share one busy flag, so while one runs every other button is greyed out.
test("one PR & Media button running leaves the others usable", async ({ page }) => {
  test.fixme(true, "open: one busy flag for every button in the PR & Media panels (pr/_ui/live.tsx useBusy)");
  await skipFirstRun(app);
  await openApp(page, app);
  // "Check now" never comes back while this runs (held here, nothing reaches the server), so it stays busy.
  await page.route("**/api/pr/coverage", async (r) => {
    if (r.request().method() === "POST" && /"scan"/.test(r.request().postData() ?? "")) { await new Promise((res) => setTimeout(res, 30_000)); await r.fulfill({ json: {} }).catch(() => {}); }
    else await r.fallback();
  });
  await page.goto(`${app.base}/agent/pr?open=coverage`);
  const check = page.getByRole("button", { name: /Check now/ });
  await expect(check).toBeVisible({ timeout: 30_000 });
  await check.click();
  await page.getByLabel("Link").fill("https://news.example.com/story");
  await expect(page.getByRole("button", { name: "Add mention" }), "Add mention while Check now runs").toBeEnabled({ timeout: 3_000 });
});
