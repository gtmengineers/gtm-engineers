// The Fernway sample page as real data: Base + Manufacturing + Banking versions, and company pages for six sample
// companies, so the editor, gallery, company pages, preview and results screens have rich data in demo mode.
// Made with createPage(…, { from: "sample" }) or used directly in checks.
import type { LpAccount, LpPage, LpVersion, PartRule, Section } from "./lp";
import type { PageVersion } from "./lp-versions";
import { logoOf } from "./abm-lp-tags";

/** The sample's words revision: a demo workspace's sample page written before it is rewritten in place
 * (pipeline/abm-lp/pages.ts). */
export const SAMPLE_REV = 3;
export const DEMO_BRAND = { name: "Fernway", colors: ["#3b45e0", "#f7f7fb"], fonts: { head: "Inter", body: "Inter" } };
const S = (id: string, kind: Section["kind"], f: Record<string, string>): Section => ({ id, kind, f });

export function demoSections(): Section[] {
  return [
    S("s_nav", "nav", { links: "Overview | #s_hero\nHow it works | #s_case\nCustomer story | #s_case\nPlaybook | #s_asset", button: "Book a demo", link: "#s_asset" }),
    S("s_hero", "hero", {
      eyebrow: "Contract risk, handled", headline: "Contract risk, caught before it", accent: "costs you",
      sub: "Fernway reads every contract, flags the clauses that cost money and keeps renewals on time.",
      button: "Get the playbook", link: "#s_asset", button2: "See a 2-minute tour", link2: "#s_case", note: "", image: "", illo: "",
      shot_title: "All contracts", kpis: "1,284 | Contracts read\n37 | Renewals in 30 days\n$2.1M | At risk",
      rows: "MSA · Brightdesk | Auto-renews in 12 days | Renewal | warn\nNDA · Cartwell | Unlimited liability clause | Risk | risk\nSOW · Harbor Federal | Approved by Legal | Clean | ok",
    }),
    S("s_logos", "logos", { title: "Trusted by 210 legal and procurement teams", names: "Brightdesk\nCartwell\nHarbor Federal\nNorthline Motion\nKeystone Axle" }),
    S("s_case", "case", {
      label: "Customer story", title: "Brightdesk cut NDA review time by 68%", body: "", metric: "",
      quote: "We stopped reading NDAs line by line. Fernway flags the three clauses that matter.", who: "Emily Carter · Head of Legal Ops, Brightdesk",
      stats: "4 days → 9 hrs | per NDA review\n1,900 | NDAs a year\n0 | missed renewals\n68% | faster review",
    }),
    S("s_asset", "asset", {
      asset: "eb_playbook", edition: "", title: "The Contract Risk Playbook", items: "The 12 clauses that cost money\nA renewal calendar you can copy\nHow 210 teams cut review time",
      meta: "2026 · 38 pages", form_title: "Get the playbook", fields: "Work email\nCompany", button: "Send me the playbook", note: "",
    }),
    S("s_cta", "cta", { title: "See it on your own contracts", button: "Book a 20-minute demo", link: "#s_asset" }),
  ];
}

const AT = "2026-11-13T00:00:00.000Z";
export function demoVersions(): PageVersion[] {
  return [
    { id: "v_mfg", name: "Manufacturing", letter: "M", color: "#d97706", accent: "#d97706", edition: "Manufacturing edition", priority: 1, status: "ready", createdAt: AT, updatedAt: AT,
      audience: { match: "any", rules: [{ field: "industry", values: ["Manufacturing", "Automotive"] }, { field: "utm_campaign", values: ["mfg-playbook"] }] },
      overrides: {
        s_hero: { fields: { eyebrow: "For manufacturers", headline: "Supplier contracts that protect margins,", accent: "plant by plant", sub: "Catch missed rebates, auto-renewals and penalty clauses across every plant’s supplier agreements.", button: "Get the Manufacturing playbook",
          shot_title: "Supplier agreements · all plants", kpis: "4,610 | Supplier contracts\n$3.4M | Rebates unclaimed\n14 | Plants covered",
          rows: "Steel supply · Toledo, OH plant | Volume rebate unclaimed · $48K | Rebate | warn\nLogistics · Greenville, SC plant | Penalty clause on late delivery | Risk | risk\nCastings · Peoria, IL plant | Renewed on better terms | Saved | ok" }, image: { illo: "factory" } },
        s_logos: { fields: { title: "Trusted by manufacturers in 22 states", names: "Northline Motion\nKeystone Axle\nRidgeway Tools\nSummit Precision\nGreat Lakes Forge" } },
        s_case: { fields: { label: "Manufacturing customer story", title: "Northline Motion cut contract cycle time 41% across 14 plants", quote: "Every plant used to keep its own spreadsheet. Now rebates stop slipping through.", who: "Mark Delaney · Head of Procurement, Northline Motion",
          stats: "14 plants | one contract view\n$1.2M | rebates recovered\n6,200 | supplier contracts\n41% | faster cycle time" }, proof: ["proof_northline"] },
        s_asset: { fields: { title: "The Contract Risk Playbook: for manufacturers", items: "Supplier rebates most plants miss\nPenalty clauses that hit margins\nNorthline’s 14-plant rollout, step by step", button: "Send me the manufacturing edition" } },
      } },
    { id: "v_bank", name: "Banking", letter: "A", color: "#0e7490", accent: "#0e7490", edition: "Banking edition", priority: 2, status: "ready", createdAt: AT, updatedAt: AT,
      audience: { match: "all", rules: [{ field: "industry", values: ["Banking", "Financial services", "Credit unions"] }] },
      overrides: {
        s_hero: { fields: { eyebrow: "For banks and financial services", headline: "Vendor contracts,", accent: "audit-ready every quarter", sub: "Third-party risk clauses, data terms and renewals checked across every vendor, with an audit trail regulators accept.", button: "Get the Banking playbook",
          shot_title: "Vendor contracts · Q3 audit", kpis: "3,200 | Vendor contracts\n100% | Audit-ready\n0 | Lapsed renewals",
          rows: "Core banking · Corelink | Data residency clause verified | Audit | ok\nCards · Paylane | Renewal in 21 days | Renewal | warn\nKYC · Veriform | Sub-processor list missing | Risk | risk" }, image: { illo: "bank" } },
        s_logos: { fields: { title: "Trusted by banks and credit unions", names: "Harbor Federal\nGranite Trust Bank\nLakeshore Credit Union\nPrairie State Bank\nBayline Financial" } },
        s_case: { fields: { label: "Banking customer story", title: "Harbor Federal reviewed 3,200 vendor contracts in one quarter", quote: "Our regulatory exam used to take a month of chasing. It now takes a week.", who: "Rachel Kim · VP Vendor Risk, Harbor Federal Bank",
          stats: "3,200 | vendor contracts\n1 quarter | full review\n100% | audit-ready\n0 | lapsed renewals" }, proof: ["proof_harbor"] },
        s_asset: { fields: { title: "The Contract Risk Playbook: for banks", items: "Third-party risk guidance, clause by clause\nVendor terms examiners check first\nHarbor Federal’s quarterly review, step by step", button: "Send me the banking edition" } },
      } },
  ];
}

/** Parts the customer's Claude writes per company (the rest are the version's words, tags filled). */
export function demoParts(): Record<string, PartRule> {
  const c = (instruction: string, max = 90): PartRule => ({ how: "claude", instruction, max });
  return {
    "s_hero.eyebrow": c("For <company>", 40), "s_hero.headline": c("Start of the headline, naming the company or its plants", 70), "s_hero.accent": c("Colored end of the headline: their scale or goal", 50),
    "s_hero.note": c("Prepared for <person> · <title> · why now, from research", 120), "s_hero.shot_title": c("<Company> · their contract kind", 50), "s_cta.title": c("See it on <company>’s contracts", 60),
  };
}

export function demoLpPage(now = new Date()): Omit<LpPage, "id" | "slug"> {
  const iso = now.toISOString();
  return { name: "Contract Risk Playbook", template: "sample", status: "draft", sections: demoSections(), parts: demoParts(), seo: { title: "The Contract Risk Playbook · Fernway", description: "The 12 clauses that cost money, and how 210 teams cut review time." },
    source: { kind: "template" }, versions: demoVersions(), holdout: 20, model: 2, sample: true, sampleRev: SAMPLE_REV, createdAt: iso, updatedAt: iso };
}

type Co = { id: string; name: string; domain: string; industry: string; employees: number; person: string; title: string; values: Record<string, string>; status: LpVersion["status"]; flags?: string[] };
const CO: Co[] = [
  { id: "co_parker", name: "Parker Hannifin", domain: "parker.com", industry: "Manufacturing", employees: 61000, person: "Jennifer", title: "VP Procurement", status: "approved",
    values: { "s_hero.eyebrow": "For Parker Hannifin", "s_hero.headline": "Supplier contracts that protect margins across", "s_hero.accent": "Parker Hannifin’s 300 plants", "s_hero.note": "Prepared for Jennifer Walsh · VP Procurement · from your call with Ryan on Nov 6", "s_hero.shot_title": "Parker Hannifin · supplier agreements", "s_cta.title": "See it on Parker Hannifin’s contracts" } },
  { id: "co_fifth_third", name: "Fifth Third Bank", domain: "53.com", industry: "Banking", employees: 19000, person: "Michael", title: "Head of Vendor Risk", status: "approved",
    values: { "s_hero.eyebrow": "For Fifth Third Bank", "s_hero.headline": "Fifth Third Bank’s vendor contracts,", "s_hero.accent": "audit-ready every quarter", "s_hero.note": "Prepared for Michael Grant · Head of Vendor Risk", "s_hero.shot_title": "Fifth Third Bank · vendor contracts", "s_cta.title": "See it on Fifth Third Bank’s contracts" } },
  { id: "co_notion", name: "Notion", domain: "notion.so", industry: "Software", employees: 800, person: "Maya", title: "Head of Procurement", status: "approved",
    values: { "s_hero.eyebrow": "For Notion", "s_hero.headline": "Hey Notion, here’s how your", "s_hero.accent": "1,400 vendor contracts renew on time", "s_hero.note": "Prepared for Maya Chen · Head of Procurement · Notion is hiring 3 procurement roles", "s_hero.shot_title": "Notion · all contracts", "s_cta.title": "See it on Notion’s contracts" } },
  { id: "co_cummins", name: "Cummins", domain: "cummins.com", industry: "Automotive manufacturing", employees: 70000, person: "David", title: "CPO", status: "approved",
    values: { "s_hero.eyebrow": "For Cummins", "s_hero.headline": "Supplier contracts that protect margins across", "s_hero.accent": "every Cummins plant", "s_hero.note": "Prepared for David Morales · CPO", "s_hero.shot_title": "Cummins · supplier agreements", "s_cta.title": "See it on Cummins’ contracts" } },
  { id: "co_capital_one", name: "Capital One", domain: "capitalone.com", industry: "Banking", employees: 52000, person: "Lauren", title: "Third-party Risk", status: "draft",
    values: { "s_hero.eyebrow": "For Capital One", "s_hero.headline": "Capital One’s vendor contracts,", "s_hero.accent": "audit-ready every quarter", "s_hero.note": "Prepared for Lauren Price · Third-party Risk", "s_hero.shot_title": "Capital One · vendor contracts", "s_cta.title": "See it on Capital One’s contracts" } },
  { id: "co_acme_castings", name: "Acme Castings", domain: "acmecastings.com", industry: "Manufacturing", employees: 300, person: "", title: "", status: "draft", values: {}, flags: ["No research found · Manufacturing words used"] },
];
/** The sample companies as accounts (tags filled like real ones). */
export const DEMO_LP_ACCOUNTS: LpAccount[] = CO.map((c, i) => ({
  id: c.id, name: c.name, domain: c.domain, industry: c.industry, employees: c.employees, stage: (["sales", "interested", "aware", "sales", "interested", "target"] as const)[i],
  tags: Object.fromEntries(Object.entries({ "company.name": c.name, "company.website": c.domain, "company.industry": c.industry, "company.country": "United States", "company.logo": logoOf(c.domain), "person.first_name": c.person, "person.title": c.title, "you.name": "Fernway" }).filter(([, v]) => v)),
}));
export function demoCompanyPages(page: { id: string }): LpVersion[] {
  return CO.map((c) => ({ pageId: page.id, accountId: c.id, status: c.status, values: c.values, why: Object.fromEntries(Object.keys(c.values).map((k) => [k, "Written by your Claude"])), flags: c.flags ?? [], edited: [], at: AT }));
}
