// @demo-data
import type { MediaWorkRow } from "@/contracts/linkedin";
// Newsletter demo data (Fernway, made up). "The Clause": 4,212 subscribers in Mailchimp, every other Tuesday 9:00 AM New
// York, from "Sarah at Fernway". Issue #7 went out Tue Dec 1; issue #8 is planned for Tue Dec 15. Today is Sun Dec 6.

export const NL = { name: "The Clause", list: "The Clause", size: 4212, from: "Sarah at Fernway", fromEmail: "sarah@fernway.io", tool: "Mailchimp", next: "Tue Dec 15, 9:00 AM", cadence: "Every other Tuesday, 9:00 AM ET" } as const;

export type PlanItem = { id: string; t: string; src: string; on: boolean; lead?: boolean };
export const PLAN_ITEMS: PlanItem[] = [
  { id: "i1", t: "Your clause library is lying to you", src: "Your article · Dec 4", on: true, lead: true },
  { id: "i2", t: "Brightwell Legal: 0 missed renewals in 3 months", src: "Customer story on fernway.io · Dec 2", on: true },
  { id: "i3", t: "Fernway in TechCrunch", src: "PR coverage · Dec 4", on: true },
  { id: "i4", t: "5 clauses to check before a contract renews", src: "Your LinkedIn carousel · Nov 18", on: true },
  { id: "i5", t: "Clause search and renewal emails are live", src: "Shipped notes · Dec 3", on: true },
  { id: "i6", t: "We're hiring a legal ops lead", src: "Your plan", on: false },
];

export const SUBJECTS = [
  { s: "Your clause library is lying to you", n: 35 },
  { s: "3 clauses that renew without asking", n: 35 },
  { s: "What 40 sales calls taught us about clauses", n: 43 },
];
export const PREVIEW_TEXT = "Plus: the Brightwell story and clause search.";

export const SENT = [
  { n: 7, t: "Renewal season is coming", d: "Dec 1", to: 4212, clicks: 172, rate: "4.1%" },
  { n: 6, t: "The DPA inventory we wish we'd had", d: "Nov 17", to: 4150, clicks: 158, rate: "3.8%" },
  { n: 5, t: "SOC 2 without the evidence hunt", d: "Nov 3", to: 4090, clicks: 201, rate: "4.9%" },
  { n: 4, t: "What auditors read first", d: "Oct 20", to: 3985, clicks: 139, rate: "3.5%" },
  { n: 3, t: "Clause libraries that stay clean", d: "Oct 6", to: 3870, clicks: 151, rate: "3.9%" },
];

export const LINKS = [
  { t: "The Q4 renewal benchmark", url: "fernway.io/benchmark", clicks: 64 },
  { t: "Read: Renewal season is coming", url: "fernway.io/blog/renewal-season", clicks: 41 },
  { t: "Book a demo", url: "fernway.io/demo", clicks: 28 },
  { t: "Brightwell Legal story", url: "fernway.io/customers/brightwell", clicks: 22 },
  { t: "Clause search (product news)", url: "fernway.io/changelog", clicks: 17 },
];

export const MONTHS: [string, number][] = [["Jul", 3610], ["Aug", 3720], ["Sep", 3850], ["Oct", 3980], ["Nov", 4105], ["Dec", 4212]];
export const SEGMENTS: [string, number, string][] = [["Customers", 812, "Tag: customer"], ["On a trial", 340, "Tag: trial"], ["Newsletter only", 3060, "Everyone else"]];

/** This agent's Work rows (needs you, running, waiting, scheduled, done): the one source of its "needs you" count. */
export const WORK: MediaWorkRow[] = [
  { id: "n1", group: "needs", title: "Approve issue #8 plan · 5 items", sub: "The Clause · Tue Dec 15 · writing is free (your AI)", primary: { label: "Approve the plan", open: "plan" } },
  { id: "s1", group: "scheduled", title: "Issue #8 goes out", sub: "Tue Dec 15, 9:00 AM · Mailchimp · 4,212 people" },
  { id: "s2", group: "scheduled", title: "Issue #7 results at 7 days", sub: "Tue Dec 8" },
  { id: "s3", group: "scheduled", title: "Plan issue #9", sub: "Wed Dec 23 · $0.015", primary: { label: "Run now", price: "$0.015" } },
  { id: "d1", group: "done", title: "Mailchimp sent issue #7", sub: "Tue Dec 1 · 4,212 people · 4.1% clicked (172)" },
  { id: "d2", group: "done", title: "Issue #7 report at 24 hours", sub: "Wed Dec 2 · top link: the Q4 benchmark" },
];
