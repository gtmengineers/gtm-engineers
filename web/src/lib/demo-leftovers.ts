// Demo leftovers in a live workspace. Takes one saved workspace doc (company_state key "search" | "gtm" | "swipe")
// and removes only rows that match the demo generators EXACTLY, on several fields at once (id + name, keyword +
// volume + KD, the full sentence…), so a real customer's own data is never touched. Pure: no database, no network;
// pipeline/ops/demo-cleanup.ts runs it on deploy and pipeline/ops/demo-cleanup.check.ts proves it.
import { demoCandidates, demoCompetitors, demoProofItems, demoPrompts, demoSitePages, demoTopics } from "./demo";
import { demoBrand, demoProducts, demoTeam, demoViral, pastIssues, pastPosts } from "./gtm-demo";

type Doc = Record<string, any>;
export type Cleaned = { doc: Doc; removed: string[] };

/** The demo seed context's own offerings (lib/demo.ts), besides its products. */
const DEMO_OFFERINGS = ["contract management software", "contract templates and clause library"];
const DEMO_MEMBER_EMAILS = new Set(["maya@fernway.io", "dan@fernway.io", "paige@fernway.io"]);
const isFernwaySite = (site: unknown) => typeof site === "string" && /(^|\.)fernway\.io$/i.test(site.replace(/^https?:\/\//, "").replace(/\/.*$/, ""));

/** Is this the demo workspace itself (Fernway's own site)? Those docs are never cleaned. */
export function isDemoDoc(key: string, doc: Doc): boolean {
  if (key === "search") return isFernwaySite(doc?.context?.site);
  if (key === "gtm") return isFernwaySite(doc?.creatives?.brand?.site);
  return false;
}

function drop<T>(list: unknown, match: (x: T) => boolean, label: (x: T) => string, where: string, removed: string[]): T[] | undefined {
  if (!Array.isArray(list)) return undefined;
  const keep: T[] = [];
  for (const x of list as T[]) { if (x && match(x)) removed.push(`${where}: ${label(x)}`); else keep.push(x); }
  return keep;
}

export function cleanDemoLeftovers(key: string, input: Doc): Cleaned {
  const removed: string[] = [];
  if (!input || typeof input !== "object" || isDemoDoc(key, input)) return { doc: input, removed };
  const doc: Doc = structuredClone(input);

  if (key === "search") {
    const cand = demoCandidates().map((c) => `${c.keyword}|${c.volume}|${c.kd}`);
    const c = drop<any>(doc.candidates, (x) => cand.includes(`${x.keyword}|${x.volume}|${x.kd}`), (x) => x.keyword, "keyword idea", removed); if (c) doc.candidates = c;
    // Search's "What you sell" list: the demo's products copied in from Company › Brand (a customer).
    // Offerings are bare names, so a real company selling "Contract repository" keeps it: only the copied set (3+ of the
    // demo's 4 product names together) is the leak's fingerprint.
    const names = new Set([...demoProducts().map((x) => x.name.toLowerCase()), ...DEMO_OFFERINGS]);
    const off: unknown[] = Array.isArray(doc.context?.offerings) ? doc.context.offerings : [];
    const hits = off.filter((x) => typeof x === "string" && names.has(x.toLowerCase())).length;
    if (hits >= 3) { const o = drop<string>(off, (x) => typeof x === "string" && names.has(x.toLowerCase()), (x) => x, "what you sell", removed); if (o) doc.context.offerings = o; }
    const tops = demoTopics().map((t) => `${t.id}|${t.name}`);
    const t = drop<any>(doc.topics, (x) => tops.includes(`${x.id}|${x.name}`), (x) => x.name, "topic", removed); if (t) doc.topics = t;
    const prompts = new Set(demoPrompts().map((p) => p.text));
    const p = drop<any>(doc.prompts, (x) => prompts.has(x.text), (x) => x.text, "AI prompt", removed); if (p) doc.prompts = p;
    const comps = demoCompetitors().map((x) => `${x.domain}|${x.why}`);
    const k = drop<any>(doc.competitors, (x) => comps.includes(`${x.domain}|${x.why}`), (x) => x.domain, "competitor", removed); if (k) doc.competitors = k;
    const facts = new Set(demoProofItems(["a", "b", "c"]).map((x) => x.fact));
    const pr = drop<any>(doc.proof, (x) => facts.has(x.fact), (x) => x.fact.slice(0, 60), "proof", removed); if (pr) doc.proof = pr;
    const pages = demoSitePages().map((x) => `${x.url}|${x.title}|${x.keyword}|${x.volume}`);
    if (doc.audit && typeof doc.audit === "object") { const a = drop<any>(doc.audit.pages, (x) => pages.includes(`${x.url}|${x.title}|${x.keyword}|${x.volume}`), (x) => x.url, "audited page", removed); if (a) doc.audit.pages = a; }
    const m = drop<any>(doc.members, (x) => DEMO_MEMBER_EMAILS.has(String(x.email)), (x) => x.email, "team member", removed); if (m) doc.members = m;
  }

  if (key === "gtm") {
    const cr = doc.creatives;
    if (cr && typeof cr === "object") {
      const prods = demoProducts().map((x) => `${x.id}|${x.name}|${x.line}`);
      const p = drop<any>(cr.products, (x) => prods.includes(`${x.id}|${x.name}|${x.line}`), (x) => `${x.id} ${x.name}`, "product", removed); if (p) cr.products = p;
      // The whole Fernway brand on someone else's site (the failed-read fallback): its exact name, colors and tone.
      const d = demoBrand("");
      const b = cr.brand;
      if (b && b.logoText === d.logoText && b.tone === d.tone && JSON.stringify(b.colors) === JSON.stringify(d.colors)) {
        removed.push(`brand: Fernway's name, colors and tone on ${b.site ?? "their site"}`);
        cr.brand = { site: b.site ?? "", logoText: "", logoUrl: b.logoUrl, logoFile: b.logoFile, colors: [], fonts: { head: "Inter", body: "Inter" }, tone: "", values: [], style: "", dos: [], donts: [], images: [], confirmed: false };
      }
    }
    const so = doc.social;
    if (so && typeof so === "object") {
      const viral = demoViral().map((x) => `${x.id}|${x.author}`);
      const v = drop<any>(so.viral, (x) => viral.includes(`${x.id}|${x.author}`), (x) => x.author, "viral post", removed); if (v) so.viral = v;
      const team = demoTeam().map((x) => `${x.id}|${x.name}`);
      const t = drop<any>(so.people, (x) => team.includes(`${x.id}|${x.name}`), (x) => x.name, "LinkedIn person", removed); if (t) so.people = t;
      const posts = pastPosts().map((x) => `${x.id}|${x.text}`);
      const ps = drop<any>(so.posts, (x) => posts.includes(`${x.id}|${x.text}`), (x) => x.title ?? x.id, "post", removed); if (ps) so.posts = ps;
      if (so.accounts?.profile?.name === "Ana Ruiz") { so.accounts.profile.name = "You"; removed.push("LinkedIn profile name: Ana Ruiz"); }
      if (so.accounts?.page?.name === "Fernway") { so.accounts.page.name = "Company page"; removed.push("LinkedIn page name: Fernway"); }
    }
    const nl = doc.newsletter;
    if (nl && typeof nl === "object") {
      const issues = pastIssues().map((x) => `${x.id}|${x.subject}`);
      const i = drop<any>(nl.issues, (x) => issues.includes(`${x.id}|${x.subject}`), (x) => x.subject, "newsletter issue", removed); if (i) nl.issues = i;
      if (nl.fromName === "Ana at Fernway") { nl.fromName = ""; removed.push("newsletter from name: Ana at Fernway"); }
      if (nl.fromEmail === "ana@fernway.io") { nl.fromEmail = ""; removed.push("newsletter from email: ana@fernway.io"); }
    }
  }
  return { doc: removed.length ? doc : input, removed };
}
