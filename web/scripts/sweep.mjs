// Sweep: open every screen of a running copy as a signed-in person and fail on any page that breaks.
// Every page.tsx under src/app (route parts filled with sample values), then every sidebar item and every Settings
// page clicked as a person would. A break = the "This page didn't open" card, an uncaught error, or a console error.
//   SWEEP_URL=http://127.0.0.1:3540 SWEEP_EMAIL=owner@example.com PUPPETEER=<path to puppeteer-core> node scripts/sweep.mjs
// The copy needs local sign-in (AUTH_MODE=local, SIGNIN_LINK_ON_SCREEN=1). Writes sweep-report.json next to it.
import { readdirSync, writeFileSync } from 'node:fs';
import { resolve, relative, dirname } from 'node:path';

// SWEEP_AXE=<path to axe-core's axe.min.js>: also run axe (WCAG 2.2 AA) on every page and panel; results in
// sweep-axe.json. SWEEP_DARK=1: the same in the dark look.
const AXE = process.env.SWEEP_AXE ? (await import('node:fs')).readFileSync(process.env.SWEEP_AXE, 'utf8') : null;
const axeOut = [];
const SHOTS = process.env.SWEEP_SHOTS; if (SHOTS) (await import('node:fs')).mkdirSync(SHOTS, { recursive: true });
const BASE = process.env.SWEEP_URL ?? 'http://127.0.0.1:3540';
const EMAIL = process.env.SWEEP_EMAIL ?? 'owner@example.com';
const puppeteer = (await import(process.env.PUPPETEER ?? 'puppeteer-core')).default;
const CHROME = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const SAMPLE = { agent: 'chief', id: 'sweep-none', account: 'sweep-none', domain: 'example.com', slug: 'sweep-none', tab: 'plan', token: 'sweep-none' };

const app = resolve(import.meta.dirname, '../src/app');
const walk = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => e.name === 'api' ? [] : e.isDirectory() ? walk(resolve(d, e.name)) : e.name === 'page.tsx' ? [resolve(d, e.name)] : []);
const paths = [...new Set(walk(app).map((p) => '/' + relative(app, dirname(p)).split('/').filter((s) => s && !s.startsWith('(')).map((s) => {
  const m = /^\[\[?(?:\.\.\.)?(\w+)\]?\]$/.exec(s); return m ? (SAMPLE[m[1]] ?? 'sweep-none') : s;
}).join('/')))].sort()
  // Pages that sign you in or out would end the sweep's own session.
  .filter((p) => !/^\/(auth|join|signin|oauth)(\/|$)|\/sign-?(in|out)$/.test(p));

const browser = await puppeteer.launch({ executablePath: CHROME, headless: true, args: ['--window-size=1456,900'], userDataDir: process.env.SWEEP_PROFILE });
async function newTab() {
  const errs = [];
  const p = await browser.newPage();
  await p.setViewport({ width: 1456, height: 900 });
  p.on('pageerror', (e) => errs.push(`uncaught: ${e.message.slice(0, 200)}`));
  p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource|favicon|net::ERR/.test(m.text())) errs.push(`console: ${m.text().slice(0, 200)}`); });
  return p;
}
let page = await newTab();

// Sign in (skipped when SWEEP_PROFILE already holds a session): the link comes back on screen (never printed).
await page.goto(`${BASE}/auth/local`, { waitUntil: 'networkidle2' });
let me = await page.evaluate(async () => (await fetch('/api/auth/companies', { cache: 'no-store' })).status);
if (me !== 200) {
await page.goto(`${BASE}/auth/local`, { waitUntil: 'networkidle2' });
const link = await page.evaluate(async (email) => (await (await fetch('/api/auth/email', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ email, next: '/agent' }) })).json()).link, EMAIL);
if (!link) throw new Error('No sign-in link: is AUTH_MODE=local with SIGNIN_LINK_ON_SCREEN=1?');
await page.goto(link, { waitUntil: 'networkidle2' });
const signIn = await page.waitForSelector('xpath/.//button[normalize-space()="Sign in"]', { timeout: 15000 });
await Promise.all([page.waitForNavigation({ waitUntil: 'networkidle2', timeout: 30000 }).catch(() => {}), signIn.click()]);
me = await page.evaluate(async () => (await fetch('/api/auth/companies', { cache: 'no-store' })).status);
}
if (me !== 200) throw new Error(`Not signed in after the link (companies: ${me}); nothing was checked`);

const settle = (ms = 1800) => new Promise((r) => setTimeout(r, ms));
// SWEEP_SETUP=1: finish first-run set-up as a new customer would (both apps end in the same state for side by side).
async function clickText(tab, label, starts = false) {
  const ok = await tab.evaluate((l, st) => { const b = [...document.querySelectorAll('button,[role=checkbox]')].find((x) => { const t = x.textContent?.trim() ?? ''; return st ? t.startsWith(l) : t === l; }); if (!b || b.disabled) return false; b.click(); return true; }, label, starts);
  if (!ok) throw new Error(`set-up: no "${label}" button`);
  await new Promise((r) => setTimeout(r, 2500));
}
async function typeInto(tab, sel, text, enter = false) { const el = await tab.waitForSelector(sel, { timeout: 15000 }); await el.click(); await el.type(text); if (enter) await tab.keyboard.press('Enter'); await new Promise((r) => setTimeout(r, 1200)); }
const setUp = async () => { await page.goto(`${BASE}/outbound`, { waitUntil: 'networkidle2' }); await settle(1500); return !page.url().includes('/agent/start'); };
if (process.env.SWEEP_SETUP && await setUp()) console.log('set-up already done');
else if (process.env.SWEEP_SETUP && await page.evaluate(() => [...document.querySelectorAll('button')].some((b) => b.textContent?.trim() === 'Open my workspace'))) { await Promise.all([page.waitForNavigation({ timeout: 30000 }).catch(() => {}), clickText(page, 'Open my workspace')]); if (!await setUp()) throw new Error('set-up did not finish'); console.log('set-up finished'); }
else if (process.env.SWEEP_SETUP) {
  await page.goto(`${BASE}/agent/start`, { waitUntil: 'networkidle2' });
  await typeInto(page, 'input[aria-label="Your website"], input[placeholder="yourcompany.com"]', 'example.com', true);
  await new Promise((r) => setTimeout(r, 4000));
  await typeInto(page, 'textarea[aria-label="What you do"]', 'Contract software for legal teams');
  await typeInto(page, 'input[placeholder="Add a product or service"]', 'Contract manager', true);
  await clickText(page, 'Looks right');
  await typeInto(page, 'textarea', 'Heads of legal at mid-size US software companies');
  await clickText(page, 'Continue'); await new Promise((r) => setTimeout(r, 3000));
  await clickText(page, 'Looks right');
  await clickText(page, 'Skip for now');
  for (const a of ['Outbound', 'ABM', 'Search & AI answers', 'LinkedIn', 'Newsletter', 'Creatives']) await page.evaluate((a) => [...document.querySelectorAll('button,[role=checkbox]')].find((x) => x.textContent?.trim().startsWith(a))?.click(), a);
  await clickText(page, 'Start', true);
  await Promise.all([page.waitForNavigation({ timeout: 30000 }).catch(() => {}), clickText(page, 'Open my workspace')]);
  for (let i = 0; ; i++) {
    await page.goto(`${BASE}/outbound`, { waitUntil: 'networkidle2' }); await settle(1500);
    if (!page.url().includes('/agent/start')) break;
    if (i === 0) { await page.goto(`${BASE}/agent/start`, { waitUntil: 'networkidle2' }); await settle(2000); await clickText(page, 'Open my workspace').catch(() => {}); await settle(4000); continue; }
    throw new Error('set-up did not finish: /outbound still goes to set-up');
  }
  console.log('set-up walked and finished');
}
const limit = (p, ms, what) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error(`${what}: no answer in ${ms / 1000}s`)), ms))]);
const results = [];
const say = (r) => { results.push(r); const bad = r.broken || r.errors.length; console.log(`${results.length}`.padStart(4), bad ? (r.broken ? 'BROKEN' : 'errors') : 'ok    ', r.what, bad ? `(${r.url}) ${r.errors.slice(0, 2).join(' | ')}` : `→ ${r.url}`); };

// One check in its own tab (same signed-in browser): open, wait, read the screen.
async function check(what, url, then) {
  const tab = await browser.newPage(); const errors = []; let ms = 0;
  await tab.setViewport({ width: 1456, height: 900 });
  if (process.env.SWEEP_DARK) await tab.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'dark' }]);
  // The app reads its own setting, not the system's.
  if (process.env.SWEEP_DARK) await tab.evaluateOnNewDocument(() => { try { localStorage.setItem('gtm-theme', 'dark'); } catch {} });
  tab.on('pageerror', (e) => errors.push(`uncaught: ${e.message.slice(0, 200)}`));
  tab.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource|favicon|net::ERR/.test(m.text())) errors.push(`console: ${m.text().slice(0, 200)}`); });
  tab.on('response', (r) => { const u = r.url(); if (r.status() >= 400 && u.startsWith(BASE + '/api/')) errors.push(`api ${r.status()}: ${r.request().method()} ${u.slice(BASE.length).slice(0, 120)}`); });
  try {
    await limit((async () => {
      const t0 = Date.now();
      await tab.goto(BASE + url, { waitUntil: 'domcontentloaded', timeout: 30000 });
      await tab.waitForFunction(() => !/^\s*Loading…\s*$/m.test(document.body.innerText) && document.body.innerText.trim().length > 0, { timeout: 20000, polling: 200 }).catch(() => errors.push('still loading after 20s'));
      ms = Date.now() - t0;
      await settle(1200);
      if (then) { await then(tab); await settle(); }
    })(), 40000, 'load');
    if (AXE) {
      await tab.evaluate(AXE);
      const v = await limit(tab.evaluate(async () => (await window.axe.run(document, { runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'] } })).violations.map((x) => ({ id: x.id, impact: x.impact, help: x.help, n: x.nodes.length, nodes: x.nodes.slice(0, 3).map((n) => ({ target: n.target.join(' '), html: n.html.slice(0, 160), why: n.failureSummary?.slice(0, 200) })) }))), 20000, 'axe').catch((e) => [{ id: 'axe-failed', impact: 'n/a', help: e.message, n: 0, nodes: [] }]);
      axeOut.push({ what, url: tab.url().replace(BASE, ''), violations: v });
    }
    const text = await limit(tab.evaluate(() => document.body.innerText), 10000, 'read');
    const olds = await tab.evaluate(() => [...document.querySelectorAll('[data-old-screen]')].map((e) => e.getAttribute('data-old-screen')));
    if (olds.length) errors.push(`old screen inside: ${olds.join(', ')}`);
    if (SHOTS) { const f = what.replace(/[^\w.-]+/g, '_').slice(0, 120); await tab.screenshot({ path: `${SHOTS}/${f}.png` }).catch(() => {}); writeFileSync(`${SHOTS}/${f}.txt`, `${tab.url().replace(BASE, '')}\n${text}`); writeFileSync(`${SHOTS}/${f}.ms`, String(ms)); }
    if (/Sign in to GTM Engineers/.test(text)) errors.push('signed out: the sign-in page showed');
    const broken = /This page didn.t open|Couldn.t open this page|Minified React error|Sign in to GTM Engineers/.test(text);
    if (/Couldn.t load (this|the) (page|panel)/i.test(text)) errors.push('says it couldn\'t load');
    say({ what, url: tab.url().replace(BASE, ''), broken, errors, ms, old: olds });
  } catch (e) { say({ what, url, broken: true, errors: [...errors, e.message.slice(0, 200)] }); }
  finally { await tab.close().catch(() => {}); }
}
async function pool(jobs, n = 4) { let i = 0; await Promise.all(Array.from({ length: n }, async () => { while (i < jobs.length) await jobs[i++](); })); }

// 1. Every page.
await pool(paths.map((p) => () => check(`open ${p}`, p)));

// 2. Every side panel each agent can open (/agent/<agent>?open=<id>), from the agents' own lists of panels.
const PANELS = {
  chief: ['components/agent-frame/app.tsx'], search: ['components/agent-search/scenes/resolve.tsx', 'components/agent-search/artifacts.tsx'],
  abm: ['components/agent-abm/live-resolve.tsx'], outbound: ['components/agent-outbound/live-resolve.tsx'], linkedin: ['app/agent/linkedin/_ui/spec.tsx'],
  newsletter: ['app/agent/newsletter/_ui/live-resolve.tsx'], pr: ['app/agent/pr/_ui/live-resolve.tsx'], creatives: ['app/agent/creatives/_ui/live-resolve.tsx'], ads: ['app/agent/ads/_ui/live-resolve.tsx'],
};
const { readFileSync, existsSync } = await import('node:fs');
const panelJobs = [];
for (const [agent, files] of Object.entries(PANELS)) {
  const ids = [...new Set(files.filter((f) => existsSync(resolve(import.meta.dirname, '../src', f))).flatMap((f) => [...readFileSync(resolve(import.meta.dirname, '../src', f), 'utf8').matchAll(/case "([a-z][\w-]*)"/g)].map((m) => m[1])))];
  for (const id of ids) panelJobs.push(() => check(`panel ${agent} ${id}`, `/agent/${agent}?open=${id}`));
}
await pool(panelJobs);

// 3. The sidebar and Settings, clicked as a person would.
const home = await browser.newPage(); await home.goto(`${BASE}/agent`, { waitUntil: 'domcontentloaded' }); await settle(2500);
const side = await home.evaluate(() => [...document.querySelectorAll('nav a[href], aside a[href]')].map((a) => [a.textContent?.trim(), a.getAttribute('href')]).filter(([t, h]) => t && h?.startsWith('/')));
await home.goto(`${BASE}/agent?settings=account`, { waitUntil: 'domcontentloaded' }); await settle(2500);
const tabs = await home.evaluate(() => [...document.querySelectorAll('[role="dialog"] button')].map((b) => b.textContent?.trim()).filter(Boolean));
await home.close();
const clickJobs = [
  ...side.map(([label, href]) => () => check(`click sidebar "${label}"`, '/agent', async (t) => { const ok = await t.evaluate((h) => { const a = [...document.querySelectorAll('a[href]')].find((x) => x.getAttribute('href') === h); a?.click(); return !!a; }, href); if (!ok) throw new Error('link not found'); })),
  ...tabs.map((label) => () => check(`settings "${label}"`, '/agent?settings=account', async (t) => { await t.evaluate((l) => [...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent?.trim() === l)?.click(), label); })),
];
await pool(clickJobs);
await browser.close();

const bad = results.filter((r) => r.broken || r.errors.length);
if (AXE) writeFileSync(resolve(import.meta.dirname, process.env.SWEEP_DARK ? 'sweep-axe-dark.json' : 'sweep-axe.json'), JSON.stringify(axeOut, null, 1));
writeFileSync(resolve(import.meta.dirname, 'sweep-report.json'), JSON.stringify({ base: BASE, checked: results.length, bad }, null, 1));
console.log(`sweep: ${results.length} checked, ${bad.filter((b) => b.broken).length} broken, ${bad.filter((b) => !b.broken).length} with console errors`);
process.exit(bad.some((b) => b.broken) ? 1 : 0);
