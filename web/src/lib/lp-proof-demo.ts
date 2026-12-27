// Fernway's proof library and the Contract Risk Playbook (demo data).
// Demo workspaces only: never shown in live mode.
import type { ProofItem } from "./lp-proof";
import type { Ebook } from "./lp-ebook";

const AT = "2026-11-13T00:00:00.000Z";
const SITE = "https://fernway.com/customers";
const P = (x: Partial<ProofItem> & Pick<ProofItem, "id" | "kind">): ProofItem => ({
  customer: "", title: "", stats: [], tags: { industries: [], personas: [], sizes: [], stages: [] }, approved: true, from: "sample", createdAt: AT, updatedAt: AT, ...x,
});

/** Ids of retired sample items: a demo workspace that still has one gets the current library. */
export const RETIRED_SAMPLE_PROOF = ["proof_bosch", "proof_kotak", "proof_tata_quote", "proof_freshworks", "proof_zepto_quote", "proof_logo_brightdesk"];

export function demoProof(): ProofItem[] {
  return [
    P({ id: "proof_northline", kind: "case", customer: "Northline Motion", domain: "northlinemotion.com", title: "Northline Motion cut contract cycle time 41% across 14 plants",
      story: "Every plant kept its own spreadsheet of supplier agreements, so volume rebates and penalty clauses slipped through. Fernway now reads all 6,200 supplier contracts and flags what each plant can claim.",
      quote: "Every plant used to keep its own spreadsheet. Now rebates stop slipping through.", person: "Mark Delaney", role: "Head of Procurement",
      stats: [{ value: "14 plants", label: "one contract view" }, { value: "$1.2M", label: "rebates recovered" }, { value: "6,200", label: "supplier contracts" }, { value: "41%", label: "faster cycle time" }],
      tags: { industries: ["Manufacturing", "Automotive"], personas: ["Procurement", "Operations"], sizes: ["5000+"], stages: ["interested", "sales"] }, source: `${SITE}/northline-motion` }),
    P({ id: "proof_keystone_quote", kind: "quote", customer: "Keystone Axle", domain: "keystoneaxle.com", title: "Renewals across 50 plants",
      quote: "Renewal dates used to sit in 50 plant inboxes. Now there is one list and one owner.", person: "Lisa Moreno", role: "VP Supply Chain",
      tags: { industries: ["Automotive", "Manufacturing"], personas: ["Supply chain", "Procurement"], sizes: ["5000+"], stages: ["aware", "interested"] }, source: `${SITE}/keystone-axle` }),
    P({ id: "proof_harbor", kind: "case", customer: "Harbor Federal", domain: "harborfederal.com", title: "Harbor Federal reviewed 3,200 vendor contracts in one quarter",
      story: "Vendor contracts lived across business units, and every regulatory exam meant a month of chasing. Fernway checked every third-party risk clause and kept an audit trail.",
      quote: "Our regulatory exam used to take a month of chasing. It now takes a week.", person: "Rachel Kim", role: "VP Vendor Risk",
      stats: [{ value: "3,200", label: "vendor contracts" }, { value: "1 quarter", label: "full review" }, { value: "100%", label: "audit-ready" }, { value: "0", label: "lapsed renewals" }],
      tags: { industries: ["Banking", "Financial services"], personas: ["Vendor risk", "Legal"], sizes: ["5000+"], stages: ["interested", "sales"] }, source: `${SITE}/harbor-federal` }),
    P({ id: "proof_brightdesk", kind: "case", customer: "Brightdesk", domain: "brightdeskhq.com", title: "Brightdesk cut NDA review time by 68%",
      story: "Legal ops read every NDA line by line. Fernway flags the three clauses that matter, so reviews take hours instead of days.",
      quote: "We stopped reading NDAs line by line. Fernway flags the three clauses that matter.", person: "Emily Carter", role: "Head of Legal Ops",
      stats: [{ value: "4 days → 9 hrs", label: "per NDA review" }, { value: "1,900", label: "NDAs a year" }, { value: "0", label: "missed renewals" }, { value: "68%", label: "faster review" }],
      tags: { industries: ["Software", "SaaS"], personas: ["Legal", "Legal ops"], sizes: ["1001-5000", "5000+"], stages: ["aware", "interested", "sales"] }, source: `${SITE}/brightdesk` }),
    ...[["Northline Motion", "northlinemotion.com", "Manufacturing"], ["Keystone Axle", "keystoneaxle.com", "Automotive"], ["Ridgeway Tools", "ridgewaytools.com", "Manufacturing"], ["Summit Precision", "summitprecision.com", "Manufacturing"],
      ["Harbor Federal", "harborfederal.com", "Banking"], ["Lakeshore Credit Union", "lakeshorecu.org", "Financial services"], ["Granite Trust Bank", "granitetrust.com", "Banking"], ["Brightdesk", "brightdeskhq.com", "Software"], ["Cartwell", "cartwell.com", "Retail"]]
      .map(([name, domain, ind]) => P({ id: `proof_logo_${domain!.split(".")[0]!.replace(/[^a-z]/g, "")}`, kind: "logo", customer: name!, title: name!, domain, tags: { industries: [ind!], personas: [], sizes: [], stages: [] }, source: `${SITE}` })),
    P({ id: "proof_stat_teams", kind: "stat", customer: "Fernway customers", title: "Teams using Fernway", stats: [{ value: "210", label: "legal and procurement teams" }], tags: { industries: [], personas: [], sizes: [], stages: [] }, source: `${SITE}` }),
    P({ id: "proof_stat_rebates", kind: "stat", customer: "Northline Motion", title: "Rebates recovered", stats: [{ value: "$1.2M", label: "rebates recovered in a year" }], tags: { industries: ["Manufacturing"], personas: ["Procurement"], sizes: [], stages: [] }, source: `${SITE}/northline-motion` }),
    P({ id: "proof_stat_audit", kind: "stat", customer: "Harbor Federal", title: "Audit-ready", stats: [{ value: "100%", label: "vendor contracts audit-ready" }], tags: { industries: ["Banking"], personas: ["Vendor risk"], sizes: [], stages: [] }, source: `${SITE}/harbor-federal` }),
    // Not approved: no source yet, so it's never used on a page.
    P({ id: "proof_cartwell_quote", kind: "quote", customer: "Cartwell", domain: "cartwell.com", title: "Unlimited liability clauses", quote: "We caught two unlimited liability clauses in the first week.", person: "Jordan Ellis", role: "Legal Counsel",
      tags: { industries: ["Retail"], personas: ["Legal"], sizes: ["1001-5000"], stages: [] }, approved: false, source: undefined }),
    P({ id: "proof_playbook", kind: "asset", customer: "", title: "The Contract Risk Playbook", assetId: "eb_playbook", tags: { industries: [], personas: ["Legal", "Procurement"], sizes: [], stages: ["aware", "interested"] }, source: "https://fernway.com/playbook" }),
  ];
}

export function demoEbook(): Ebook {
  return {
    id: "eb_playbook", title: "The Contract Risk Playbook", subtitle: "The 12 clauses that cost money, and how 210 teams cut review time", meta: "2026 · 38 pages", createdAt: AT, updatedAt: AT,
    blocks: [
      { id: "b_cover", kind: "cover", title: "The Contract Risk Playbook", text: "The 12 clauses that cost money, and how 210 teams cut review time" },
      { id: "b_intro", kind: "intro", title: "Why this playbook", text: "Most contract risk hides in a few clauses that nobody rereads after signing: auto-renewals, liability caps and notice periods.\nThis playbook shows the 12 clauses that cost money, a renewal calendar you can copy, and how 210 legal and procurement teams cut review time." },
      { id: "b_ch1", kind: "chapter", title: "The 12 clauses that cost money", text: "Start with the clauses that move money or risk. Each one comes with what to look for and what good looks like.", items: ["Auto-renewal and notice periods", "Unlimited liability", "Price escalation", "Termination for convenience", "Data processing terms", "Service credits"] },
      { id: "b_ch2", kind: "chapter", title: "A renewal calendar you can copy", text: "One list, one owner per contract, and a reminder well before each notice date.", items: ["List every contract with its notice date", "Give each one an owner", "Set reminders 60 and 30 days out"] },
      { id: "b_case", kind: "case", proofId: "proof_brightdesk" },
      { id: "b_stats", kind: "stats", title: "What teams see", proofIds: ["proof_stat_teams"] },
      { id: "b_check", kind: "checklist", title: "Your first week", items: ["Upload your top 50 contracts", "Flag the 12 clauses", "Book renewals into one calendar"] },
    ],
    editions: [
      { id: "ed_mfg", name: "Manufacturing edition", industries: ["Manufacturing", "Automotive"], versionIds: ["v_mfg"], color: "#d97706",
        blocks: {
          b_cover: { title: "The Contract Risk Playbook for manufacturers", text: "Supplier rebates, penalty clauses and renewals across every plant" },
          b_intro: { title: "Why this edition", text: "Plants sign supplier agreements locally, so volume rebates go unclaimed and penalty clauses surprise finance.\nThis edition walks through the supplier terms that hit margins and how Northline Motion brought 14 plants into one contract view." },
          b_ch2: { title: "Supplier rebates most plants miss", text: "Volume rebates and price escalation terms sit in agreements each plant signed on its own.", items: ["List every supplier agreement by plant", "Flag volume rebate thresholds", "Check penalty clauses on late delivery"] },
          b_case: { proofId: "proof_northline" },
          b_stats: { title: "What manufacturers see", proofIds: ["proof_stat_rebates", "proof_stat_teams"] },
        } },
      { id: "ed_bank", name: "Banking edition", industries: ["Banking", "Financial services", "Credit unions"], versionIds: ["v_bank"], color: "#0e7490",
        blocks: {
          b_cover: { title: "The Contract Risk Playbook for banks", text: "Vendor contracts, third-party risk terms and an audit trail regulators accept" },
          b_intro: { title: "Why this edition", text: "Interagency third-party risk guidance puts vendor contracts under review every quarter.\nThis edition covers the third-party risk terms to check and how Harbor Federal reviewed 3,200 vendor contracts in one quarter." },
          b_ch2: { title: "Third-party risk guidance, clause by clause", text: "The terms an examiner asks about first.", items: ["Data residency and sub-processors", "Right to audit", "Exit and transition support"] },
          b_case: { proofId: "proof_harbor" },
          b_stats: { title: "What banks see", proofIds: ["proof_stat_audit", "proof_stat_teams"] },
        } },
    ],
  };
}
