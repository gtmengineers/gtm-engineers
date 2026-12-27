// @demo-data
// Made-up demo data for ABM in the chat-first frame (Phase A, phase-a/abm/flows.md). Customer Fernway (fernway.io,
// contract software), marketer Sarah Kim (Owner, Marketing), reps Marcus Reed and Priya Nair, sales lead Jordan Lee. US companies, US dollars.
// Phase B replaces each list with the ABM store and APIs; the shapes stay. Read only by lib/data/demo/abm.ts.
import { STAGES, type AbmWork, type Account, type Change, type LibAd, type Person, type Points, type Role, type Signal, type Stage } from "./model";
export * from "./model";

export const ME = { name: "Sarah Kim", first: "Sarah", email: "sarah@fernway.io", role: "Owner · Marketing" };
export const REPS = { marcus: { name: "Marcus Reed", first: "Marcus", email: "marcus@fernway.io", owns: "Hospitals" }, priya: { name: "Priya Nair", first: "Priya", email: "priya@fernway.io", owns: "Banks" } };
export const LEAD = { name: "Jordan Lee", first: "Jordan", email: "jordan@fernway.io" };



const sp = (...v: number[]) => v;
export const ACCOUNTS: Account[] = [
  { id: "brightwell", name: "Brightwell Health", domain: "brightwellhealth.org", icp: "Hospital legal teams", tier: 1, owner: "Marcus", stage: "Sales ready", score: 74, week: 18, people: 5, engaged: 3, size: "2,300 people", city: "Boston, MA", signals: 3, why: "New CFO Nov 30; 3 of 5 buying group engaged in 14 days", spark: sp(12, 14, 15, 18, 20, 24, 27, 30, 36, 41, 48, 56, 74), lastTouch: "Elena opened the page · Dec 5", spend: 212 },
  { id: "ardent", name: "Ardent Bank", domain: "ardentbank.com", icp: "Bank procurement", tier: 1, owner: "Priya", stage: "Interested", score: 62, week: 14, people: 5, engaged: 2, size: "4,100 people", city: "Charlotte, NC", signals: 2, why: "New general counsel Dec 4; pricing visited twice", spark: sp(8, 9, 12, 14, 15, 20, 22, 26, 30, 38, 44, 48, 62), lastTouch: "Sam clicked an email · Dec 3", spend: 188 },
  { id: "orchard", name: "Orchard Lane Bank", domain: "orchardlanebank.com", icp: "Bank procurement", tier: 1, owner: "Priya", stage: "Interested", score: 46, week: -12, people: 3, engaged: 1, size: "1,800 people", city: "Columbus, OH", signals: 1, why: "Engagement down 40% in 3 weeks", spark: sp(10, 14, 20, 28, 36, 44, 52, 58, 61, 60, 55, 50, 46), lastTouch: "Ad click · Nov 22", spend: 164 },
  { id: "willow", name: "Willow Creek Hospital Group", domain: "willowcreekhealth.org", icp: "Hospital legal teams", tier: 1, owner: "Marcus", stage: "Aware", score: 22, week: 6, people: 84, engaged: 1, size: "18,000 people", city: "Denver, CO", signals: 2, why: "Hiring 3 contract managers", spark: sp(0, 2, 2, 4, 6, 8, 8, 10, 12, 14, 16, 16, 22), lastTouch: "Ad impressions · Dec 4", spend: 96 },
  { id: "meridian", name: "Meridian Health", domain: "meridianhealth.org", icp: "Hospital legal teams", tier: 1, owner: "Marcus", stage: "Interested", score: 44, week: 9, people: 4, engaged: 2, size: "3,200 people", city: "Nashville, TN", signals: 2, why: "Pricing visited twice; legal ops lead hired", spark: sp(4, 6, 8, 10, 14, 18, 20, 24, 28, 30, 34, 35, 44), lastTouch: "Pricing visit · Dec 4", spend: 141 },
  { id: "kestrel", name: "Kestrel Logistics", domain: "kestrellogistics.com", icp: "Bank procurement", tier: 2, owner: "Priya", stage: "Target", score: 4, week: 0, people: 2, engaged: 0, size: "6,500 people", city: "Memphis, TN", signals: 0, cluster: "National banks", spark: sp(0, 0, 0, 2, 2, 2, 2, 4, 4, 4, 4, 4, 4), lastTouch: "—", spend: 22 },
  { id: "pellam", name: "Pellam Insurance", domain: "pellam.com", icp: "Bank procurement", tier: 2, owner: "Priya", stage: "Won", score: 96, week: 0, people: 5, engaged: 4, size: "900 people", city: "Hartford, CT", signals: 1, flag: "Customer", cluster: "National banks", spark: sp(20, 30, 40, 50, 60, 70, 80, 90, 92, 94, 95, 96, 96), lastTouch: "Won Nov 18", spend: 310 },
  { id: "harbor", name: "Harbor Point Medical", domain: "harborpointmed.org", icp: "Hospital legal teams", tier: 2, owner: "Marcus", stage: "Opportunity", score: 88, week: 4, people: 5, engaged: 4, size: "2,700 people", city: "Baltimore, MD", signals: 2, flag: "Open deal", cluster: "Hospital groups", spark: sp(10, 18, 26, 34, 42, 50, 58, 66, 72, 78, 82, 84, 88), lastTouch: "Deal $96,000 · Nov 28", spend: 240 },
  { id: "cedar", name: "Cedar Ridge Health", domain: "cedarridgehealth.org", icp: "Hospital legal teams", tier: 2, owner: "Marcus", stage: "Opportunity", score: 81, week: 2, people: 4, engaged: 3, size: "1,600 people", city: "Raleigh, NC", signals: 1, flag: "Open deal", cluster: "Hospital groups", spark: sp(8, 12, 20, 30, 40, 52, 60, 66, 70, 74, 78, 79, 81), lastTouch: "Deal $72,000 · Dec 12", spend: 198 },
  { id: "summit", name: "Summit Valley Credit Union", domain: "summitvalleycu.org", icp: "Bank procurement", tier: 2, owner: "Priya", stage: "Aware", score: 18, week: 4, people: 3, engaged: 1, size: "700 people", city: "Salt Lake City, UT", signals: 1, cluster: "Regional banks", spark: sp(0, 2, 4, 4, 6, 8, 8, 10, 12, 12, 14, 14, 18), lastTouch: "Email click · Dec 2", spend: 44 },
  { id: "fairway", name: "First Fairway Bank", domain: "firstfairway.com", icp: "Bank procurement", tier: 2, owner: "Priya", stage: "Sales ready", score: 71, week: 22, people: 4, engaged: 3, size: "2,200 people", city: "Tampa, FL", signals: 2, cluster: "Regional banks", spark: sp(6, 8, 10, 14, 18, 22, 26, 30, 34, 40, 44, 49, 71), lastTouch: "Form: talk to sales · Dec 5", spend: 132 },
  { id: "northgate", name: "Northgate Health System", domain: "northgatehealth.org", icp: "Hospital legal teams", tier: 2, owner: "Marcus", stage: "Interested", score: 41, week: 7, people: 4, engaged: 2, size: "5,400 people", city: "Minneapolis, MN", signals: 1, cluster: "Hospital groups", spark: sp(4, 6, 8, 12, 14, 18, 22, 26, 28, 30, 32, 34, 41), lastTouch: "Page view · Dec 3", spend: 88 },
  { id: "riverbend", name: "Riverbend Savings", domain: "riverbendsavings.com", icp: "Bank procurement", tier: 2, owner: "Priya", stage: "Aware", score: 16, week: 2, people: 3, engaged: 1, size: "600 people", city: "Louisville, KY", signals: 0, cluster: "Regional banks", spark: sp(0, 0, 2, 4, 4, 6, 8, 10, 10, 12, 14, 14, 16), lastTouch: "Ad click · Nov 30", spend: 38 },
  { id: "bayview", name: "Bayview Children's Hospital", domain: "bayviewchildrens.org", icp: "Hospital legal teams", tier: 2, owner: "Marcus", stage: "Interested", score: 40, week: 5, people: 4, engaged: 2, size: "3,000 people", city: "San Diego, CA", signals: 1, flag: "Paused", why: "Score 40 and 2 engaged; rep said Not now Dec 2", cluster: "Hospital groups", spark: sp(2, 4, 6, 10, 14, 18, 22, 28, 32, 36, 38, 40, 40), lastTouch: "Not now · Dec 2", spend: 74 },
  { id: "granite", name: "Granite State Bank", domain: "granitestatebank.com", icp: "Bank procurement", tier: 3, owner: "Priya", stage: "Target", score: 6, week: 0, people: 1, engaged: 0, size: "1,100 people", city: "Manchester, NH", signals: 0, spark: sp(0, 0, 0, 0, 2, 2, 2, 4, 4, 4, 6, 6, 6), lastTouch: "—", spend: 12 },
  { id: "oakmont", name: "Oakmont Regional Medical", domain: "oakmontregional.org", icp: "Hospital legal teams", tier: 3, owner: "Marcus", stage: "Aware", score: 20, week: 3, people: 2, engaged: 1, size: "1,400 people", city: "Tulsa, OK", signals: 1, spark: sp(0, 2, 2, 4, 6, 8, 10, 12, 14, 16, 16, 17, 20), lastTouch: "Ad click · Dec 1", spend: 20 },
  { id: "pinecrest", name: "Pinecrest Bank & Trust", domain: "pinecresttrust.com", icp: "Bank procurement", tier: 3, owner: "Priya", stage: "Target", score: 8, week: 2, people: 1, engaged: 0, size: "900 people", city: "Spokane, WA", signals: 1, spark: sp(0, 0, 0, 2, 2, 2, 4, 4, 4, 6, 6, 6, 8), lastTouch: "—", spend: 10 },
  { id: "silverlake", name: "Silverlake Health Partners", domain: "silverlakehp.org", icp: "Hospital legal teams", tier: 3, owner: "Marcus", stage: "Aware", score: 17, week: 1, people: 2, engaged: 1, size: "1,200 people", city: "Portland, OR", signals: 0, spark: sp(0, 2, 4, 6, 8, 10, 12, 14, 14, 15, 16, 16, 17), lastTouch: "Ad click · Nov 28", spend: 16 },
  { id: "copper", name: "Copper Hill Bank", domain: "copperhillbank.com", icp: "Bank procurement", tier: 3, owner: "Priya", stage: "Target", score: 2, week: 0, people: 0, engaged: 0, size: "800 people", city: "Boise, ID", signals: 0, spark: sp(0, 0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 2, 2), lastTouch: "—", spend: 8 },
  { id: "mesa", name: "Mesa Verde Hospital", domain: "mesaverdehospital.org", icp: "Hospital legal teams", tier: 3, owner: "Marcus", stage: "Aware", score: 19, week: 4, people: 2, engaged: 1, size: "1,000 people", city: "Albuquerque, NM", signals: 1, spark: sp(0, 0, 2, 4, 6, 6, 8, 10, 12, 14, 15, 15, 19), lastTouch: "Email click · Dec 2", spend: 14 },
  { id: "lakeshore", name: "Lakeshore Federal", domain: "lakeshorefederal.com", icp: "Bank procurement", tier: 3, owner: "Priya", stage: "Target", score: 5, week: 1, people: 1, engaged: 0, size: "1,300 people", city: "Milwaukee, WI", signals: 0, spark: sp(0, 0, 0, 0, 2, 2, 2, 2, 4, 4, 4, 4, 5), lastTouch: "—", spend: 9 },
  { id: "evergreen", name: "Evergreen Medical Group", domain: "evergreenmedgroup.org", icp: "Hospital legal teams", tier: 3, owner: "Marcus", stage: "Aware", score: 15, week: 2, people: 2, engaged: 1, size: "1,500 people", city: "Seattle, WA", signals: 0, spark: sp(0, 0, 2, 2, 4, 6, 8, 8, 10, 12, 12, 13, 15), lastTouch: "Ad click · Nov 29", spend: 13 },
  { id: "hudson", name: "Hudson Valley Bank", domain: "hudsonvalleybank.com", icp: "Bank procurement", tier: 3, owner: "Priya", stage: "Target", score: 3, week: 0, people: 1, engaged: 0, size: "1,000 people", city: "Albany, NY", signals: 0, spark: sp(0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 3, 3, 3), lastTouch: "—", spend: 7 },
  { id: "sterling", name: "Sterling Point Hospital", domain: "sterlingpointhospital.org", icp: "Hospital legal teams", tier: 2, owner: "Marcus", stage: "Opportunity", score: 84, week: 3, people: 5, engaged: 3, size: "2,000 people", city: "Richmond, VA", signals: 1, flag: "Open deal", cluster: "Hospital groups", spark: sp(10, 16, 22, 30, 38, 46, 54, 62, 70, 76, 80, 81, 84), lastTouch: "Deal $64,000 · Nov 21", spend: 176 },
];
export const acct = (id: string) => ACCOUNTS.find((a) => a.id === id) ?? ACCOUNTS[0]!;
export const STAGE_COUNTS = STAGES.map((s) => [s, ACCOUNTS.filter((a) => a.stage === s).length] as const);

/** A big list for the huge-list states (HubSpot list of 1,240): made-up names from parts. */
const P1 = ["North", "South", "East", "West", "Lake", "River", "Pine", "Oak", "Maple", "Cedar", "Bay", "Hill", "Stone", "Glen", "Fair", "Green"];
const P2 = ["field", "brook", "view", "ridge", "point", "haven", "wood", "port", "dale", "mont"];
const P3 = ["Health", "Bank", "Medical Center", "Credit Union", "Hospital", "Savings", "Health System", "Trust"];
export function bigList(n: number, offset = 0) {
  return Array.from({ length: n }, (_, i) => {
    const k = i + offset;
    const name = `${P1[k % P1.length]}${P2[Math.floor(k / P1.length) % P2.length]} ${P3[k % P3.length]}`;
    const bank = /Bank|Credit|Savings|Trust/.test(name);
    return { id: `big${k}`, name, domain: `${name.toLowerCase().replace(/[^a-z]/g, "")}.com`, icp: bank ? "Bank procurement" : "Hospital legal teams", fit: 40 + ((k * 37) % 58), size: `${(3 + ((k * 13) % 40)) * 100} people` };
  });
}

/* ---------------------------------------------------------------- people */

export const PEOPLE: Person[] = [
  { id: "owen", name: "Owen Hart", title: "Director, Legal Operations", role: "Champion", account: "brightwell", engaged: "clicked an email Dec 3 · HubSpot", touch: "Email · Dec 3", source: "Apollo, Nov 4", email: "verified" },
  { id: "elena", name: "Elena Ortiz", title: "Chief Financial Officer", role: "Economic buyer", account: "brightwell", engaged: "opened the page Dec 5 · page link", touch: "Page · Dec 5", source: "Prospeo, Dec 6", email: "verified" },
  { id: "jo", name: "Jo Rivera", title: "Head of Legal Ops", role: "Technical evaluator", account: "brightwell", engaged: "replied to Marcus Nov 28 · HubSpot", touch: "Reply · Nov 28", source: "Apollo, Nov 4", email: "verified" },
  { id: "ken", name: "Ken Alvarez", title: "Contracts Manager", role: "User", account: "brightwell", touch: "Ad · Dec 1", source: "Apollo, Nov 4", email: "verified" },
  { id: "mia", name: "Mia Grant", title: "Procurement Director", role: "Procurement", account: "brightwell", touch: "—", source: "Apollo, Nov 4", email: "verified" },
  { id: "rae", name: "Rae Thompson", title: "Paralegal Lead", role: "User", account: "brightwell", touch: "—", source: "Apollo, Nov 4", email: "none" },
  { id: "sam", name: "Sam Lee", title: "VP Procurement", role: "Procurement", account: "ardent", engaged: "clicked an email Dec 3 · HubSpot", touch: "Email · Dec 3", source: "LeadMagic, Nov 6", email: "verified" },
  { id: "nina", name: "Nina Park", title: "General Counsel", role: "Economic buyer", account: "ardent", engaged: "joined Dec 4 · LinkedIn", touch: "—", source: "Apollo, Dec 4", email: "verified" },
  { id: "tom", name: "Tom Becker", title: "Chief Procurement Officer", role: "Champion", account: "orchard", touch: "Ad · Nov 22", source: "Prospeo, Oct 30", email: "verified" },
  { id: "ivy", name: "Ivy Chen", title: "Director of Legal", role: "Champion", account: "meridian", engaged: "visited pricing Dec 4 · HubSpot form", touch: "Form · Dec 4", source: "HubSpot contact", email: "verified" },
];
export const peopleAt = (id: string) => PEOPLE.filter((p) => p.account === id);

/** Willow Creek: 84 people in the roles you care about, 4 divisions, 10 picked senior people (F5). */
const FIRST = ["Alex", "Maria", "James", "Linda", "Robert", "Patricia", "Michael", "Jennifer", "David", "Susan", "Daniel", "Karen", "Chris", "Nancy", "Brian", "Lisa", "Kevin", "Amy", "Jason", "Laura", "Ryan"];
const LAST = ["Nguyen", "Patel", "Garcia", "Johnson", "Brown", "Davis", "Miller", "Wilson", "Moore", "Taylor", "Anderson", "Thomas", "Jackson", "White", "Harris", "Martin"];
const DIVS = ["Finance", "Legal", "Cardiology", "IT"];
const TITLES: Record<string, [string, string, Role][]> = {
  Finance: [["CFO", "C-level", "Economic buyer"], ["VP Finance", "VP", "Economic buyer"], ["Finance Director", "Director", "User"], ["Controller", "Director", "User"], ["Financial Analyst", "Staff", "User"]],
  Legal: [["General Counsel", "C-level", "Economic buyer"], ["VP Legal", "VP", "Champion"], ["Director, Legal Ops", "Director", "Champion"], ["Contracts Manager", "Manager", "User"], ["Paralegal", "Staff", "User"]],
  Cardiology: [["VP Clinical Operations", "VP", "User"], ["Director of Cardiology Admin", "Director", "User"], ["Practice Manager", "Manager", "User"]],
  IT: [["CIO", "C-level", "Technical evaluator"], ["VP IT", "VP", "Technical evaluator"], ["IT Security Lead", "Manager", "Technical evaluator"], ["Procurement Manager", "Manager", "Procurement"]],
};
export const WILLOW: Person[] = Array.from({ length: 84 }, (_, i) => {
  const div = DIVS[i % 4]!;
  const t = TITLES[div]![Math.floor(i / 4) % TITLES[div]!.length]!;
  const senior = t[1] === "C-level" || t[1] === "VP";
  const picked = senior && i < 60 && [0, 1, 4, 5, 3, 7, 11, 13, 20, 16].includes(i);
  return { id: `w${i}`, name: `${FIRST[i % FIRST.length]} ${LAST[(i * 7) % LAST.length]}`, title: t[0], role: t[2], account: "willow", division: div, seniority: t[1], touch: i % 9 === 0 ? "Ad · Dec 2" : "—", engaged: i % 17 === 0 ? "clicked an ad · LinkedIn (company level)" : undefined, source: "Apollo, Dec 6", email: "none", picked };
});
// Make sure exactly 10 are picked, all senior.
{ let n = WILLOW.filter((p) => p.picked).length; for (const p of WILLOW) { if (n >= 10) break; if (!p.picked && (p.seniority === "VP" || p.seniority === "C-level")) { p.picked = true; n++; } } }

/* ---------------------------------------------------------------- signals, changes */

export const SIGNALS: Signal[] = [
  { id: "s1", type: "Leadership change", account: "brightwell", text: "New CFO: Elena Ortiz", date: "Nov 30", source: "LinkedIn", strength: "Strong" },
  { id: "s2", type: "Leadership change", account: "ardent", text: "New general counsel: Nina Park", date: "Dec 4", source: "LinkedIn", strength: "Strong" },
  { id: "s3", type: "Website visit", account: "ardent", text: "Someone at Ardent visited pricing twice", date: "Dec 4", source: "HubSpot tracking", strength: "Medium" },
  { id: "s4", type: "Hiring", account: "willow", text: "Hiring 3 contract managers", date: "Dec 2", source: "Job posts (Apollo)", strength: "Medium" },
  { id: "s5", type: "Email", account: "brightwell", text: "Owen Hart clicked an email", date: "Dec 3", source: "HubSpot", strength: "Medium" },
  { id: "s6", type: "Ad", account: "meridian", text: "41 ad clicks this week (company level)", date: "Dec 5", source: "LinkedIn Ads", strength: "Light" },
  { id: "s7", type: "Funding", account: "orchard", text: "Raised $40M in growth funding", date: "Mar 2023", source: "News (Crunchbase)", strength: "Light" },
  { id: "s8", type: "Tech change", account: "northgate", text: "Stopped using DocuSign CLM", date: "Dec 1", source: "BuiltWith", strength: "Medium" },
  { id: "s9", type: "Intent topic", account: "fairway", text: "Researching “contract lifecycle management”", date: "Dec 5", source: "G2 (your key)", strength: "Medium" },
  { id: "s10", type: "Find", account: "willow", text: "Find: 2 new buying-group people (Head of Legal Ops, Contracts Manager)", date: "Dec 6", source: "Your find · Willow buying group", strength: "Medium", find: { label: "Open the buying group", open: "bg:willow" } },
  { id: "s11", type: "Find", account: "brightwell", text: "Find: Brightwell posted a contract manager job", date: "Dec 6", source: "Your find · hiring at target accounts", strength: "Light", find: { label: "Open the account", open: "account:brightwell" } },
];
export const CHANGES: Change[] = [
  { id: "c1", account: "ardent", from: "Aware", to: "Interested", when: "Dec 5", by: "Automatic", why: "2 of 5 engaged in 14 days + new GC" },
  { id: "c2", account: "brightwell", from: "Interested", to: "Sales ready", when: "Dec 5", by: "Automatic", why: "score 74; 3 engaged; new CFO" },
  { id: "c3", account: "cedar", from: "Sales ready", to: "Opportunity", when: "Dec 12", by: "From HubSpot", why: "deal opened $72,000" },
  { id: "c4", account: "orchard", from: "Sales ready", to: "Interested", when: "Dec 3", by: "Automatic", why: "under 70 for 21 days" },
  { id: "c5", account: "meridian", from: "Aware", to: "Interested", when: "Dec 2", by: "By a person", why: "Sarah: “they called us”" },
  { id: "c6", account: "fairway", from: "Interested", to: "Sales ready", when: "Dec 5", by: "Automatic", why: "form: talk to sales" },
];

/* ---------------------------------------------------------------- Work (ABM) */

export const ABM_WORK: AbmWork[] = [
  { id: "n1", group: "needs", title: "Send Brightwell's brief to Marcus", sub: "Sales ready since Dec 5 · 3 of 5 engaged", primary: "Send brief", state: "handoff-send" },
  { id: "n2", group: "needs", title: "Pause Bayview? Marcus said Not now", sub: "“Budget freeze till Q2” · keep marketing or pause", primary: "Keep or pause", state: "handoff-notnow" },
  { id: "n3", group: "needs", title: "Find 13 missing people across Tier 1", sub: "Economic buyers and procurement gaps", primary: "Find 13", price: "$5.20", state: "bg-needs" },
  { id: "n4", group: "needs", title: "Tier 1 ads ready to start", sub: "Draft on LinkedIn · 8 accounts + 2 clusters", primary: "Start", price: "$40/day", state: "ads-draft" },
  { id: "n5", group: "needs", title: "Meridian page ready to publish", sub: "try.fernway.io/meridian · 6 tailored facts", primary: "Publish", state: "lp-publish" },
  { id: "r1", group: "running", title: "Signals check", sub: "18 of 21 accounts · $0.36 so far" },
  { id: "r2", group: "running", title: "Your AI is writing Meridian's page", sub: "Writing on your Claude" },
  { id: "r3", group: "running", title: "Researching Orchard Lane", sub: "3 of 5 sources · $0.02 so far" },
  { id: "a1", group: "waiting", who: "Priya", title: "Agree 10 target accounts", sub: "Waiting for Priya since Tue · reminder Thu 9:00" },
  { id: "a2", group: "waiting", who: "Marcus", title: "Confirm Elena's address for the gift", sub: "Asked Wed · reminder Mon 9:00" },
  { id: "s1", group: "scheduled", title: "Signals check", sub: "Daily 6:00 · $0.42 a run" },
  { id: "s2", group: "scheduled", title: "Research", sub: "Mondays 6:30 · $0.84 a run" },
  { id: "s3", group: "scheduled", title: "Monday review", sub: "Mondays 9:00 New York" },
  { id: "d1", group: "done", title: "Cedar Ridge opened a deal", sub: "$72,000 · HubSpot · deal-support play started" },
  { id: "d2", group: "done", title: "Signals check", sub: "9 new signals · 2 moves · $0.42 · today 6:04" },
  { id: "d3", group: "done", title: "Tier 1 ads live on LinkedIn", sub: "$40/day until Mar 31 · Mon" },
];
export const WORK_NEEDS = ABM_WORK.filter((w) => w.group === "needs").length;
export const WORK_RUNNING = ABM_WORK.filter((w) => w.group === "running").length;

/* ---------------------------------------------------------------- flows (Run a flow, Flows panel, new chat) */


/* ---------------------------------------------------------------- ICPs */

export const ICPS = [
  { id: "hospital", tier: 1 as const, name: "Hospital legal teams", who: "Hospital groups · 1,000–5,000 people · US", titles: "General Counsel, Director of Legal Ops, CFO", tam: 1860, crm: 22, win: "34%", deal: "$68,000", cycle: "38 days", share: "41% of revenue", pains: "Contract backlog, renewal misses, audit prep", signals: "New CFO or GC, hiring contract managers, CLM change" },
  { id: "bank", tier: 2 as const, name: "Bank procurement", who: "Regional and national banks · 500–10,000 people · US", titles: "Chief Procurement Officer, VP Procurement, GC", tam: 940, crm: 14, win: "29%", deal: "$84,000", cycle: "52 days", share: "33% of revenue", pains: "Vendor contracts, regulator audits, slow approvals", signals: "New GC, vendor review, funding, CLM change" },
];

/* ---------------------------------------------------------------- ad library (a sample of the 1,067 real LinkedIn B2B ads) */

export const AD_LIBRARY: LibAd[] = [
  { id: "1480170026", company: "6sense", format: "Image", headline: "1 trillion signals a day. All pointing toward your next buyer.", copy: "Great marketing isn't about reaching everyone. It's about reaching the right people at the right moment.", stage: "Awareness", look: "Photo of people", days: 124, ratio: "wide" },
  { id: "1629985136", company: "Outreach", format: "Image", headline: "Outreach is a Leader in the 2026 Forrester Wave", copy: "Named a Leader in The Forrester Wave 2026: Revenue Orchestration Platforms for B2B.", stage: "Consideration", look: "Data / chart", days: 104, ratio: "wide" },
  { id: "1644816106", company: "Vanta", format: "Image", headline: "Show customers and regulators you take AI seriously", copy: "The EU AI Act is reshaping how companies build, deploy and document AI.", stage: "Consideration", look: "Text only", days: 96, ratio: "square" },
  { id: "1600333374", company: "Semrush", format: "Document", headline: "Your analytics show what happens on your site.", copy: "A 9-page guide to what your analytics miss.", stage: "Consideration", look: "Text only", days: 41, ratio: "tall" },
  { id: "928675586", company: "Mutiny", format: "Image", headline: "Less tool sprawl. More time shipping.", copy: "Research, page, 1:1 ads and sales signals in one place.", stage: "Awareness", look: "Logo / brand", days: 92, ratio: "wide" },
  { id: "1648714786", company: "Salesforce", format: "Image", headline: "Crocs is an Agentic Enterprise", copy: "Crocs answers 178K customer questions a month about fit, returns and tracking.", stage: "Consideration", look: "Collage", days: 33, ratio: "wide" },
  { id: "1600856094", company: "Vidyard", format: "Image", headline: "Here's how to get 5x more replies", copy: "BDRs using video at first touch get 5x more replies.", stage: "Consideration", look: "Text only", days: 120, ratio: "square" },
  { id: "1573334334", company: "Stripe", format: "Image", headline: "A practical guide to agentic commerce for retail leaders", copy: "AI shopping agents are already live. Here's what to do about it.", stage: "Consideration", look: "Illustration", days: 61, ratio: "square" },
  { id: "1486209244", company: "Hightouch", format: "Video", headline: "How Asana lifted ad match rates up to 57%", copy: "Asana was paying to show ads to people who were already customers.", stage: "Consideration", look: "Logo / brand", days: 90, ratio: "tall" },
  { id: "1398334966", company: "Workable", format: "Document", headline: "Struggling to get buy-in for an ATS?", copy: "The business case, slide by slide.", stage: "Consideration", look: "Text only", days: 190, ratio: "tall" },
  { id: "1621879686", company: "Navan", format: "Video", headline: "Give your travel and expense management an AI upgrade", copy: "Turn travel and expense into a business advantage.", stage: "Consideration", look: "Talking head", days: 53, ratio: "wide" },
  { id: "1548041873", company: "Deel", format: "Image", headline: "Mitigate risk in every new market", copy: "Deel's compliance engine keeps your global team audit-ready.", stage: "Consideration", look: "Photo of people", days: 77, ratio: "square" },
  { id: "1656660196", company: "Ahrefs", format: "Image", headline: "Track what AI says about your brand", copy: "Who gets mentioned most when buyers ask AI about your category?", stage: "Consideration", look: "Illustration", days: 40, ratio: "wide" },
  { id: "1644569516", company: "Cloudflare", format: "Document", headline: "Shadow AI and unsecured agents put data at risk.", copy: "A field guide for security teams.", stage: "Consideration", look: "Illustration", days: 80, ratio: "wide" },
  { id: "1558654343", company: "HubSpot", format: "Image", headline: "GROW 2026 · Register today", copy: "2,000 senior leaders. 18 sessions. One day.", stage: "Consideration", look: "Photo of people", days: 48, ratio: "square" },
  { id: "1559168523", company: "Pipedrive", format: "Video", headline: "Built-in meeting intelligence", copy: "You can't actually listen and type notes at the same time.", stage: "Conversion", look: "Logo / brand", days: 108, ratio: "square" },
];

/* ---------------------------------------------------------------- ads we made (Fernway) */

export const FERNWAY_ADS = [
  { id: "ad-h", who: "Hospitals cluster", headline: "Contract reviews in days, not weeks", intro: "Hospital legal teams at Pellam cut review time from 9 days to 3. See how.", pic: "Calm photo-style picture: a clean desk with a single folder, soft daylight", accounts: 13 },
  { id: "ad-r", who: "Regional banks", headline: "Every vendor contract, audit-ready", intro: "Regional banks keep vendor contracts in one place before the regulator asks.", pic: "Bold number “3 days” on navy", accounts: 6 },
  { id: "ad-n", who: "National banks", headline: "Procurement approvals without the email chase", intro: "Approvals, renewals and obligations in one list your team actually uses.", pic: "Checklist graphic, 3 items ticked", accounts: 2 },
  { id: "ad-b", who: "Brightwell Health", headline: "Brightwell: two new hospitals, one contract process", intro: "Opening sites in 2026? Fernway keeps every new vendor contract in one review flow.", pic: "Hospital exterior, morning light", accounts: 1 },
];
export const ADS_BY_ACCOUNT = [
  { id: "brightwell", imp: 3420, clicks: 61, spend: 41 }, { id: "ardent", imp: 2980, clicks: 44, spend: 38 }, { id: "orchard", imp: 1840, clicks: 12, spend: 33 },
  { id: "willow", imp: 4120, clicks: 38, spend: 52 }, { id: "meridian", imp: 2210, clicks: 41, spend: 36 }, { id: "fairway", imp: 1610, clicks: 29, spend: 24 },
  { id: "kestrel", imp: 0, clicks: 0, spend: 6, low: true }, { id: "granite", imp: 0, clicks: 0, spend: 4, low: true },
] as { id: string; imp: number; clicks: number; spend: number; low?: boolean }[];

/* ---------------------------------------------------------------- results (Sep 1 – Dec 6) */

export const WEEKS = ["Sep 1", "Sep 8", "Sep 15", "Sep 22", "Sep 29", "Oct 6", "Oct 13", "Oct 20", "Oct 27", "Nov 3", "Nov 10", "Nov 17", "Nov 24"];
export const ENGAGEMENT = WEEKS.map((label, i) => ({ label, target: Math.round(22 + i * 2.6 + (i % 3) * 1.5), others: Math.round(20 + i * 0.4 + (i % 2)) }));
export const WHAT_WORKED = [
  { id: "w1", play: "Tier 1 ads to the buying group", channel: "LinkedIn Ads", reached: 8, moved: 5, spend: 1240, per: 248 },
  { id: "w2", play: "1:1 landing pages", channel: "Pages", reached: 8, moved: 4, spend: 0, per: 0 },
  { id: "w3", play: "Rep emails by role", channel: "Rep email", reached: 14, moved: 6, spend: 0, per: 0 },
  { id: "w4", play: "Gift when Interested", channel: "Goody", reached: 5, moved: 3, spend: 410, per: 137 },
  { id: "w5", play: "Cluster ads", channel: "LinkedIn Ads", reached: 13, moved: 4, spend: 1680, per: 420 },
  { id: "w6", play: "Tier 3 awareness ads", channel: "LinkedIn Ads", reached: 9, moved: 1, spend: 510, per: 510 },
];
export const SPEND_ROWS = [
  { id: "s1", what: "LinkedIn ads · Tier 1", committed: 3320, spent: 1240, left: 2080 },
  { id: "s2", what: "LinkedIn ads · Tier 2 clusters", committed: 2400, spent: 1680, left: 720 },
  { id: "s3", what: "LinkedIn ads · Tier 3", committed: 600, spent: 510, left: 90 },
  { id: "s4", what: "Gifts (your Goody account)", committed: 600, spent: 410, left: 190 },
  { id: "s5", what: "Research, people, signals (wallet)", committed: 300, spent: 0, left: 300 },
];

/* ---------------------------------------------------------------- scoring (F10, decided: email counts; machine opens filtered) */

export const POINTS: Points[] = [
  { id: "p1", signal: "Pricing page visit", from: "HubSpot tracking", at: "Company", points: 10 },
  { id: "p2", signal: "Other page visit", from: "HubSpot tracking", at: "Company", points: 2 },
  { id: "p3", signal: "Landing page view", from: "Page link", at: "Company", points: 6 },
  { id: "p4", signal: "Ad click", from: "LinkedIn Ads", at: "Company", points: 3 },
  { id: "p5", signal: "Form filled", from: "HubSpot forms", at: "Person", points: 25 },
  { id: "p6", signal: "Meeting booked", from: "HubSpot meetings", at: "Person", points: 30 },
  { id: "p7", signal: "Leadership change", from: "LinkedIn", at: "Company", points: 12 },
  { id: "p8", signal: "Hiring for the problem", from: "Job posts (Apollo)", at: "Company", points: 8 },
  { id: "p9", signal: "Intent topic", from: "G2 (your key)", at: "Company", points: 6 },
  { id: "e1", signal: "Email open", from: "HubSpot · machine opens filtered", at: "Person", points: 2, email: true },
  { id: "e2", signal: "Email link click", from: "HubSpot · scanner clicks filtered", at: "Person", points: 5, email: true },
  { id: "e3", signal: "Email reply", from: "HubSpot · out-of-office is 0", at: "Person", points: 20, email: true },
  { id: "e4", signal: "Forward (a new person opens or clicks)", from: "HubSpot", at: "Person", points: 8, email: true },
  { id: "e5", signal: "Meeting booked from an email", from: "HubSpot meetings", at: "Person", points: 30, email: true },
];
export const STAGE_RULES: [Stage, string][] = [
  ["Aware", "15 points in 30 days (email opens alone can get here, no further)"],
  ["Interested", "40 points and 2 people engaged"],
  ["Sales ready", "70 points, 2+ of the buying group engaged in 14 days and a signal"],
  ["Opportunity", "From HubSpot, or marked by hand with an amount"],
  ["Won", "From HubSpot, or marked by hand"],
];
export const VERSIONS = [["v4", "Pricing visit 10 → 15", "Sarah · Dec 6"], ["v3", "Email weights added (open 2, click 5, reply 20)", "Sarah · Nov 20"], ["v2", "Sales ready needs a signal", "Sarah · Oct 14"], ["v1", "Defaults", "Set up · Sep 1"]] as const;

/* ---------------------------------------------------------------- landing pages */

export const TAILORED: [string, string][] = [
  ["Their name and logo", "brightwellhealth.org"],
  ["Proof: Pellam (hospital case study)", "Company › Proof"],
  ["Their rep: Marcus's calendar", "HubSpot meetings"],
  ["Fact: “Brightwell opened 2 new hospitals in 2026”", "brightwellhealth.org/news · Nov 12"],
  ["Pain: contract backlog after the new sites", "Account research · Dec 1"],
  ["Their CFO's priority: cost per contract", "Elena Ortiz on LinkedIn · Nov 30"],
];

/* ---------------------------------------------------------------- connections ABM uses */

export const ABM_CONNECTIONS = [
  { tool: "HubSpot", line: "Companies, owners, deals, tracking, forms, email engagement", state: "on" },
  { tool: "LinkedIn Ads", line: "Ad account 519401000 · reports by company", state: "on" },
  { tool: "Slack", line: "Hand-offs and tells to reps", state: "off" },
  { tool: "Goody", line: "Gifts on your own account, no markup", state: "on" },
  { tool: "Your AI (Claude)", line: "Writes pages, ads, briefs and emails on your plan", state: "on" },
  { tool: "try.fernway.io", line: "Landing pages · 1 DNS record", state: "on" },
  { tool: "G2 buyer intent", line: "Your G2 key", state: "off" },
] as const;


/* ---------------------------------------------------------------- needs-you rows the chat can show (besides Work's) */

export const NEEDS_EXTRA: [string, { title: string; sub: string; primary: string; price?: string; go?: string }][] = [
  ["lp8", { title: "8 landing pages to review", sub: "From the first run · 6 tailored facts each", primary: "Review", go: "lp-needs" }],
  ["m1", { title: "Send Brightwell's brief to Marcus", sub: "Monday move 1", primary: "Send the brief" }],
  ["m2", { title: "Move $200 from Tier 3 ads to Tier 1 gifts", sub: "Monday move 2 · no new spend", primary: "Move $200" }],
  ["m3", { title: "Find emails for 10 senior people at Orchard Lane", sub: "Monday move 3", primary: "Find 10 emails", price: "$4.00" }],
  ["cold", { title: "Orchard Lane is going cold", sub: "Engagement down 40% in 3 weeks", primary: "Pick a play", go: "watch-cold" }],
  ["unsure", { title: "Is this visitor Brightwell?", sub: "62% match · under your 70% minimum", primary: "It's them", go: "watch-unsure" }],
  ["install", { title: "Install the tag on fernway.io", sub: "Snippet, Google Tag Manager or WordPress", primary: "Open the snippet", go: "visits-install" }],
  ["cap", { title: "Visitor tag reached its cap", sub: "$50 · 200 companies this month", primary: "Raise to $75", price: "+$25" }],
  ["e4", { title: "4 emails from Marcus ready", sub: "Brightwell's buying group · one per role", primary: "Approve 4", go: "emails-1" }],
  ["gift", { title: "Gift for Elena Ortiz", sub: "A book · on your Goody account", primary: "Send", price: "$45", go: "gift-1" }],
];

/* ---------------------------------------------------------------- Work rows for the demo states (?state=work-<variant>) */

export const WORK_EXTRA: Record<string, AbmWork[]> = {
  setup: [{ id: "x", group: "needs", title: "Finish setting up ABM · step 3 of 5", sub: "Reps next", primary: "Continue" }],
  icp: [{ id: "x", group: "running", title: "Reading deals · 120 of 214", sub: "HubSpot · started 1 min ago" }],
  "icp-save": [{ id: "x", group: "needs", title: "2 ICPs ready to save", sub: "Hospital legal teams, Bank procurement", primary: "Save 2 ICPs" }],
  fit: [{ id: "x", group: "running", title: "Checking fit · 18 of 25", sub: "$0.54 so far" }],
  accounts: [{ id: "x", group: "needs", title: "21 accounts to keep or drop", sub: "25 found · 4 flagged", primary: "Keep 21" }, { id: "y", group: "needs", title: "Kestrel: Marcus dropped it", sub: "“Lost them in May”", primary: "Decide" }],
  firstrun: [{ id: "x", group: "running", title: "First run · Mapping buying groups · 61 of 74", sub: "$2.10 so far" }],
  plan: [{ id: "x", group: "needs", title: "Q1 plan waiting for your approval", sub: "$18/month research", primary: "Approve the plan", price: "$18/month" }],
  people: [{ id: "x", group: "running", title: "Finding people at 21 accounts · 61 of 74", sub: "$3.66 so far" }],
  ads: [{ id: "w", group: "needs", title: "Tier 1 ads ready to start", sub: "Draft on LinkedIn", primary: "Start", price: "$40/day" }, { id: "x", group: "needs", title: "11 ads ready to check", sub: "From the ad maker · step 3", primary: "Review" }],
  lp: [{ id: "x", group: "running", title: "Writing 19 versions · 5 samples first", sub: "Writing on your Claude" }],
  monday: [{ id: "x", group: "running", title: "Putting together Monday's review", sub: "under a minute" }],
  "monday-moves": [{ id: "x", group: "needs", title: "Monday review: 3 moves to decide", sub: "Brief to Marcus · move $200 · Orchard Lane emails", primary: "Open" }],
  emails: [{ id: "x", group: "needs", title: "4 emails from Marcus ready", sub: "Brightwell", primary: "Approve 4" }, { id: "y", group: "needs", title: "Gift for Elena", sub: "A book · Goody", primary: "Send", price: "$45" }],
  visits: [{ id: "x", group: "needs", title: "Install the tag on fernway.io", sub: "Snippet ready", primary: "Open" }, { id: "y", group: "needs", title: "Visitor tag reached its cap", sub: "$50", primary: "Raise to $75", price: "+$25" }, { id: "z", group: "needs", title: "Is this visitor Brightwell?", sub: "62% match", primary: "It's them" }],
};

/* ---------------------------------------------------------------- candidate accounts (Pick target accounts) */

export type Cand = { id: string; name: string; domain: string; icp: string; fit: number; why: string; signals: string; flag?: string; agree?: string };
export const CANDS: Cand[] = [
  ...ACCOUNTS.filter((a) => !a.flag || a.flag === "Paused").slice(0, 19).map((a, i) => ({ id: a.id, name: a.name, domain: a.domain, icp: a.icp, fit: 96 - i * 2, why: `${a.size} · ${a.city}`, signals: a.why ?? (a.signals ? `${a.signals} signal${a.signals > 1 ? "s" : ""}` : "—"), agree: i < 9 && a.owner === "Marcus" ? "Agreed · Marcus" : a.owner === "Priya" ? "Waiting · Priya" : undefined })),
  { id: "x1", name: "Harbor Point Medical", domain: "harborpointmed.org", icp: "Hospital legal teams", fit: 91, why: "2,700 people · Baltimore", signals: "Open deal $96,000", flag: "Open deal" },
  { id: "x2", name: "Cedar Ridge Health", domain: "cedarridgehealth.org", icp: "Hospital legal teams", fit: 88, why: "1,600 people · Raleigh", signals: "Open deal", flag: "Open deal" },
  { id: "x3", name: "Sterling Point Hospital", domain: "sterlingpointhospital.org", icp: "Hospital legal teams", fit: 86, why: "2,000 people · Richmond", signals: "Open deal", flag: "Open deal" },
  { id: "x4", name: "Pellam Insurance", domain: "pellam.com", icp: "Bank procurement", fit: 80, why: "900 people · Hartford", signals: "Customer since Nov", flag: "Customer" },
  { id: "x5", name: "Kestrel Logistics", domain: "kestrellogistics.com", icp: "Bank procurement", fit: 62, why: "6,500 people · Memphis", signals: "—", agree: "Dropped · Marcus: “lost them in May”" },
  { id: "x6", name: "Lumen Yard", domain: "lumenyard.com", icp: "Hospital legal teams", fit: 58, why: "800 people · Austin", signals: "—" },
];

/* ---------------------------------------------------------------- a play's steps by channel, and where its accounts start */

export const PLAY_STEPS_BY_CHANNEL: Record<string, string[]> = {
  "LinkedIn Ads": ["Match the buying group's titles at each account", "Run 3 ads per role (problem, proof, offer)", "Send clicks to the account's own page", "Stop at Sales ready; hand to the rep"],
  Pages: ["Write a page per account with your AI", "Their name, logo, proof and their rep's calendar", "Rep shares the link in emails", "Tell the rep when someone opens it"],
  "Rep email": ["Pick the buying group by role", "Your AI drafts one email per role", "Rep approves and sends from HubSpot", "Follow up after 4 days if no reply"],
  Goody: ["Wait for Interested", "Pick a gift for the champion", "You approve before it ships", "Rep follows up when it's opened"],
};
export const PLAY_SPOTS: Record<number, number> = { 0: 0, 1: 0, 2: 2, 3: 1, 4: 5, 5: 10 };
