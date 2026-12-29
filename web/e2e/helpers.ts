// Shared steps for the screen walks: the Mac app's window.gtmDesktop (answered by the fake CLI), signing in with the
// launch's pairing code, a browser-error gate, the app's route list, and known failures.
import { expect, type Page, test, type Route } from "@playwright/test";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
// @ts-expect-error plain JS module
import { Stack } from "./stack.mjs";

export type App = InstanceType<typeof Stack>;
const HERE = dirname(new URL(import.meta.url).pathname);

/** Errors a page showed: uncaught errors, console errors, and failed API calls (5xx). */
export function watch(page: Page) {
  const errors: string[] = [];
  page.on("pageerror", (e) => { if (/expectHitTarget/.test(e.stack ?? "")) return; /* the test tool's own press check, not the app */ const line = `uncaught: ${e.message.slice(0, 300)}`; errors.push(line); if (/Importing a module script failed/.test(e.message)) left.push({ line, at: Date.now() }); });
  // WebKit reports the files a page was still loading when the walk leaves it as failed imports: no person sees that
  // page any more. Only one followed at once by a new document is dropped; on a page that stays it is still an error.
  const left: { line: string; at: number }[] = [];
  page.on("domcontentloaded", () => {
    for (const l of left.splice(0)) if (Date.now() - l.at < 3_000) { const i = errors.indexOf(l.line); if (i >= 0) errors.splice(i, 1); }
  });
  // Requests that failed at the network level, named next to a "Load failed" error so its cause shows in the report.
  const failed: string[] = [];
  page.on("requestfailed", (r) => { failed.push(`${r.method()} ${new URL(r.url()).pathname} (${r.failure()?.errorText ?? "?"})`); if (failed.length > 10) failed.shift(); });
  page.on("console", (m) => {
    // A 404 for a sample id on a route walk is expected; the page must handle it without an error of its own.
    if (m.type() === "error" && !/Failed to load resource|favicon|net::ERR|the server responded with a status of 4\d\d/.test(m.text())) errors.push(`console: ${m.text().slice(0, 300)}${/Load failed|Failed to fetch/.test(m.text()) && failed.length ? ` [failed requests: ${failed.join(", ")}]` : ""}`);
  });
  page.on("response", (r) => { if (r.status() >= 500 && r.url().includes("/api/")) errors.push(`api ${r.status()}: ${r.request().method()} ${new URL(r.url()).pathname}`); });
  return errors;
}

/**
 * The Mac app's window.gtmDesktop (desktop/src-tauri/src/bridge.rs), as a test stand-in: the AI list comes from the
 * installed fake `claude` / `codex` (their --version and sign-in status, as ai.rs asks them); asks go through the
 * server (asksOnServer), which writes with the fake AI's API, as on the Mac.
 */
export async function asMacApp(page: Page, app: App) {
  await page.exposeFunction("__fakeAiList", async () => app.aiList());
  await page.addInitScript(() => {
    const w = window as unknown as Record<string, unknown>;
    if (w.gtmDesktop || location.pathname.startsWith("/api/")) return;
    const ok = async () => ({ ok: true });
    const list = () => (w.__fakeAiList as () => Promise<unknown[]>)();
    const ai = { list, login: ok, install: ok, setKey: async () => undefined, removeKey: ok, setChoice: ok,
      ask: async () => { throw new Error("asks go through the server in the Mac app"); } };
    w.gtmDesktop = Object.freeze({
      isDesktop: true, asksOnServer: true, ai,
      useServer: ok, useThisMac: ok, notify: ok, setLang: ok,
      startAtLogin: async (on?: boolean) => ({ on: !!on }),
      backup: { status: async () => ({ local: true, auto: false, count: 0, folder: null }), pickFolder: ok, setAuto: ok, now: ok, showCode: async () => "", restore: ok },
      quick: { report: ok, openMain: ok, hide: ok },
      tunnel: { status: async () => ({ on: false, local: true, port: null }), save: ok, turnOn: ok, turnOff: ok, install: ok },
      claude: { status: async () => ({ installed: true, signedIn: true }), login: ok, ask: ai.ask },
    });
  });
}

/** Opens the app the way the desktop window does: the pairing page with this launch's code, then /agent. */
export async function openApp(page: Page, app: App) {
  await asMacApp(page, app);
  await page.goto(`${app.base}/auth/pair#code=${app.pairCode}`);
  await page.waitForURL((u) => !u.pathname.startsWith("/auth/"), { timeout: 30_000 });
}

/** The site read (frame.readSite) answered here instead of reading a real website. */
export async function stubSiteRead(page: Page) {
  const facts = {
    name: "Fernway", sell: "Contract software for in-house legal teams", buyers: [{ name: "Heads of legal", titles: "General Counsel", size: "50-500", industry: "Software" }],
    proof: ["Cut contract review time by 40% at Acme"], competitors: [{ name: "Ironclad", site: "ironclad.com" }], tone: "Plain and direct",
    topics: ["contract review"], keywords: ["contract management software"], market: "US", sources: { proof: "fernway.com/customers", topics: "fernway.com/blog" },
  };
  await page.route("**/api/a/frame.readSite", (r) => r.fulfill({ json: { id: "walk-site-read" } }));
  await page.route("**/api/v/frame.siteRead*", (r) => r.fulfill({ json: { version: 1, summary: { state: "done", lines: ["Home page: contract software", "Customers: Acme"], facts }, rows: [], nextCursor: null, updatedAt: new Date().toISOString() } }));
}

/** The app's screens: every page.tsx under src/app, route parts filled with sample values (as scripts/sweep.mjs). */
export function routes(): string[] {
  const app = resolve(HERE, "../src/app");
  const SAMPLE: Record<string, string> = { agent: "chief", id: "walk-none", account: "walk-none", domain: "example.com", slug: "walk-none", tab: "plan", token: "walk-none" };
  const walk = (d: string): string[] => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.name === "api" ? [] : e.isDirectory() ? walk(resolve(d, e.name)) : e.name === "page.tsx" ? [resolve(d, e.name)] : []));
  return [...new Set(walk(app).map((p) => "/" + relative(app, dirname(p)).split("/").filter((s) => s && !s.startsWith("(")).map((s) => {
    const m = /^\[\[?(?:\.\.\.)?(\w+)\]?\]$/.exec(s); return m ? (SAMPLE[m[1]!] ?? "walk-none") : s;
  }).join("/")))].sort().filter((p) => !/^\/(auth|join|signin|oauth)(\/|$)|\/sign-?(in|out)$/.test(p));
}

/** Waits for a page to settle and says what's wrong with it: the "didn't open" card, a blank page, still loading. */
export async function pageProblems(page: Page, { signedIn = true } = {}): Promise<string[]> {
  const out: string[] = [];
  await page.waitForFunction(() => document.body && document.body.innerText.trim().length > 0 && !/^\s*Loading…\s*$/m.test(document.body.innerText), undefined, { timeout: 20_000 }).catch(() => out.push("blank or still loading after 20 s"));
  await page.waitForTimeout(800);
  const text = await page.evaluate(() => document.body?.innerText ?? "");
  if (/This page didn.t open|Couldn.t open this page|Minified React error/.test(text)) out.push(`"This page didn't open": ${text.slice(0, 160).replace(/\s+/g, " ")}`);
  if (signedIn && /Sign in to GTM Engineers/.test(text)) out.push("signed out: the sign-in page showed");
  if (text.trim().length < 3) out.push("blank page");
  return out;
}

const KNOWN: Record<string, string> = JSON.parse(readFileSync(resolve(HERE, "known-failing.json"), "utf8"));
/**
 * A check that fails today because another fix isn't merged yet. While it's listed in known-failing.json a failure is
 * reported (annotation + warning) but doesn't fail the walk; once it passes it counts as a pass, and the moment its
 * entry is removed (with the fix) it's a hard gate. Any check NOT listed fails the walk as usual.
 */
export async function known(id: string, fn: () => Promise<void>) {
  try {
    await fn();
    if (KNOWN[id]) {
      test.info().annotations.push({ type: "now-passing", description: `${id}: passes now; remove it from e2e/known-failing.json to make it a hard gate` });
      console.log(`NOW PASSING (remove from known-failing.json): ${id}`);
    }
  } catch (e) {
    if (!KNOWN[id]) throw e;
    test.info().annotations.push({ type: "known-failing", description: `${id}: ${KNOWN[id]} — ${(e as Error).message.split("\n")[0]}` });
    console.log(`KNOWN FAILING (TODO: ${KNOWN[id]}): ${id}: ${(e as Error).message.split("\n")[0]}`);
  }
}

export { expect };

/** First run done the quick way (the same actions the screens send): a name, set-up skipped. */
export async function skipFirstRun(app: App) {
  await app.action("frame.saveMe", { name: "Sam" });
  await app.action("frame.saveSetup", { agent: "chief", part: "welcome", value: { started: true, done: true, skipped: true, at: new Date().toISOString() } });
}

/** Types an ask in the chat box and sends it (Enter, or a double click on Send). */
export async function send(page: Page, text: string, how: "enter" | "double-click" = "enter") {
  const box = page.locator("#agent-composer-input");
  await box.fill(text);
  if (how === "enter") await box.press("Enter");
  else await page.getByRole("button", { name: "Send message" }).dblclick();
}

/** Changes a JSON answer on its way to the page. A page that moved on before the answer came no longer waits for it:
 *  Playwright then says the route is already handled, which is not a failure of what's tested. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export async function editReply(r: Route, edit: (body: any) => void) {
  try {
    const res = await r.fetch(); const body = await res.json();
    edit(body);
    await r.fulfill({ response: res, json: body });
  } catch (e) { if (!/already handled|has been closed|Request context disposed|Test ended/i.test(String(e))) throw e; }
}
