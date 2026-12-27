// The play library. Each template is the questions the AI asks
// and how the answers become steps. The AI starts from one of these and fits it to the client; nothing here is shown
// with costs or supplier names.

export type TriggerType = "manual" | "schedule" | "webhook" | "csv" | "segment";
export interface Trigger { type: TriggerType; every?: "daily" | "weekly" | "monthly"; segment_id?: string; only_new?: boolean }
import { DEFAULT_SOURCES } from "../../lib/report";
export interface Step { key: string; name: string; kind: string; config: any; run_condition?: string }
export interface Destination { type: "sequencer" | "slack" | "crm" | "webhook"; when?: string; label: string; config?: any }
export interface PlaySpec {
  entity: "company" | "person";
  source: { type: "search"; search: any; limit?: number } | { type: "input" } | import("./engagers").EngagerSource;
  columns: Step[];
  writeback: boolean;
  destinations: Destination[];
}
export interface Question { field: string; question: string; options: string[]; multi?: boolean; why: string; free?: boolean }
export interface Template {
  key: string; name: string; job: string; description: string;
  trigger: Trigger; entity: "company" | "person"; needs?: string; hidden?: boolean;
  questions: Question[];
  build: (a: Record<string, any>) => PlaySpec;
  summary: (a: Record<string, any>) => string;
}

// ---- social engagers ---------------------------------------------------------------------------------
const accountsList = (v: any): string[] => (Array.isArray(v) ? v : String(v ?? "").split(/[\n,]+/)).map((x: string) => x.trim()).filter(Boolean);
function engagersTemplate(platform: "linkedin" | "x"): Template {
  const li = platform === "linkedin";
  return {
    key: li ? "linkedin_engagers" : "x_engagers", name: li ? "LinkedIn engagers" : "X engagers", job: "Signals", entity: "person",
    description: li ? "Every day, the people who commented on or reacted to posts by the LinkedIn accounts you watch: net new, fit-checked, with a work email."
      : "Every day, the people who replied to posts by the X accounts you watch: net new, fit-checked, with a work email when their profile names a company site.",
    trigger: { type: "schedule", every: "daily" },
    questions: [
      { field: "accounts", question: li ? "Which LinkedIn accounts should we watch? Paste profile or company page links, one per line." : "Which X accounts should we watch? Paste handles or links, one per line.", options: [], free: true, why: "People who engage with your competitors and the voices in your space are often about to buy." },
      ...(li ? [{ field: "engaged", question: "Who counts?", options: ["Comments and reactions", "Comments only"], why: "Comments show more intent; reactions bring more people." } as Question] : []),
      Q.personas, Q.slack, Q.send,
    ],
    build: (a) => {
      const offer = a.offer ? ` (${a.offer})` : "";
      const who = (a.personas ?? ["decision-maker"]).join(" or ");
      return {
        entity: "person",
        source: { type: "engagers", platform, accounts: accountsList(a.accounts), kinds: li ? (a.engaged === "Comments only" ? ["comment"] : ["comment", "reaction"]) : ["reply"], min_hours: 24, max_hours: 72, posts_per_account: 3 },
        writeback: true, destinations: [...toSequencer(a), ...toSlack(a, "{{fit.verdict}} === 'keep'")],
        columns: [
          { key: "fit", name: "Buyer fit", kind: "judge", config: { question: `Is {{full_name}} ({{headline}}) likely to buy what we sell${offer} for their company: a ${who} or close to it, at a real company, and not a student, job seeker, recruiter, consultant selling to the same buyers, or someone who works at {{watched}}?`, context: { headline: "{{headline}}", title: "{{title}}", company: "{{company}}", engaged: "{{engaged}}" }, accept_above: 0.6, reject_below: 0.35 } },
          { key: "work_email", name: "Work email", kind: "waterfall", config: { steps: [{ op: "email.find", input: { full_name: "{{full_name}}", domain: "{{domain}}", ...(li ? { linkedin_url: "{{linkedin}}" } : {}) } }], verify: { op: "email.verify", input: { email: "{{__value.email}}" }, accept: ["valid"] }, max_cost_usd: 0.06 }, run_condition: li ? "{{fit.verdict}} === 'keep'" : "{{fit.verdict}} === 'keep' && !!{{domain}}" },
          line("Write a first line for {{full_name}} ({{title}}). They recently engaged with a post on this topic: {{engaged}}. Lead with the topic and why it matters to someone in their role. Never mention that they commented or reacted, or whose post it was.", { full_name: "{{full_name}}", title: "{{title}}", company: "{{company}}", engaged: "{{engaged}}" }, "!!{{work_email.email}}"),
        ],
      };
    },
    summary: (a) => `Every day: read new posts from ${accountsList(a.accounts).length} ${li ? "LinkedIn" : "X"} accounts, take the people who ${li ? (a.engaged === "Comments only" ? "commented" : "commented or reacted") : "replied"} (net new only), keep the ${(a.personas ?? ["buyers"]).join(" and ")}, find their work email and write a first line. Capped each day by your plan.`,
  };
}

// ---- shared questions and steps ---------------------------------------------------------------------------------
const Q = {
  industry: { field: "industry", question: "What kind of companies?", options: ["B2B SaaS", "Fintech", "Professional services", "Healthcare tech"], why: "It's what the search and the fit check look for.", free: true },
  employees: { field: "employees", question: "What size companies?", options: ["11 to 50", "51 to 200", "11 to 200", "201 to 1,000", "Not sure, suggest one"], why: "Keeps the list to companies the right size for you." },
  countries: { field: "countries", question: "Which countries?", options: ["United States", "US and Canada", "UK and EU", "Anywhere"], why: "Data and good send times differ by region." },
  personas: { field: "personas", question: "Who should we reach at each company?", options: ["Founder or CEO", "Head of Growth", "CMO", "VP Sales"], multi: true, why: "We only look up these roles." },
  send: { field: "send", question: "Where should the people go once you've reviewed them?", options: ["Smartlead", "Instantly", "Just keep them in Audiences"], why: "You read every message before anything is sent." },
  slack: { field: "slack", question: "Post the hot ones to a Slack channel?", options: ["#sales", "#outbound-review", "No Slack"], why: "So someone sees them the day they come in." },
  roles: { field: "roles", question: "Which job posts show they need you?", options: ["Growth or performance marketing", "Paid social", "Sales or SDR", "Engineering"], multi: true, why: "A company hiring for this has the problem you solve." },
  segment: { field: "segment", question: "Which accounts should we watch?", options: ["Target accounts", "All companies in Audiences"], why: "The play runs over this list on its schedule." },
} satisfies Record<string, Question>;

const range = (a: any) => `${a.employees_min ?? 11} to ${(a.employees_max ?? 200) >= 100000 ? "any size" : a.employees_max ?? 200}`;
const search = (a: any, limit = 25) => ({ type: "search" as const, search: { keywords: [a.industry ?? "companies"], countries: a.countries, employees_min: a.employees_min, employees_max: Math.min(a.employees_max ?? 100000, 100000) }, limit });
const fit = (a: any): Step => ({ key: "fit", name: "ICP fit", kind: "judge", config: { question: `Is {{company}} a ${a.industry ?? "good-fit"} company with ${range(a)} employees${a.exclusions?.length ? `, and not one of: ${a.exclusions.join(", ")}` : ""}?`, context: { company: "{{company}}", domain: "{{domain}}", employees: "{{employees}}" }, accept_above: 0.6, reject_below: 0.3 } });
const contact = (a: any, when = "{{fit.verdict}} === 'keep'"): Step => ({ key: "contact", name: "Decision maker", kind: "enrichment", config: { op: "decision_maker", input: { domain: "{{domain}}", titles: a.personas ?? ["Founder or CEO"] } }, run_condition: when });
const email = (name = "{{contact.name}}", domain = "{{domain}}", when = "!!{{contact.name}}", key = "email"): Step => ({ key, name: "Work email", kind: "waterfall", config: { steps: [{ op: "email.find", input: { full_name: name, domain, ...(name.endsWith(".name}}") ? { linkedin_url: name.replace(/\.name\}\}$/, ".linkedin}}") } : {}) } }, { op: "email.pattern", input: { full_name: name, domain } }], verify: { op: "email.verify", input: { email: "{{__value.email}}" }, accept: ["valid"] }, max_cost_usd: 0.06 }, run_condition: when });
const line = (prompt: string, context: any, when = "!!{{email.email}}"): Step => ({ key: "first_line", name: "First line", kind: "ai", config: { prompt, context, copy_check: true }, run_condition: when });
/** The research report: web research → the four sections with sources, then the angle on the customer's Claude. */
export function reportSteps(o: { offer?: string; length?: "short" | "full"; checks?: string[]; when?: string } = {}): Step[] {
  return [
    { key: "report", name: "Research report", kind: "research", config: { question: "Research report on {{company}} ({{domain}}): the business, how they sell, signals and gaps, each with its source.", report: { company: "{{company}}", domain: "{{domain}}", length: o.length ?? "full", sources: [...DEFAULT_SOURCES], checks: o.checks ?? [] } }, ...(o.when ? { run_condition: o.when } : {}) },
    { key: "report_angle", name: "Angle", kind: "ai", config: { prompt: `Write the angle for {{company}}: where our offer meets their situation, from the research report. Two short sentences: what to lead with, and why it fits.${o.offer ? ` Our offer: ${o.offer}` : ""}`, context: { company: "{{company}}", report: "{{report}}", offer: o.offer ?? "" }, copy_check: true }, run_condition: "!!{{report.summary}}" },
  ];
}
const toSequencer = (a: any): Destination[] => (a.send && a.send !== "Just keep them in Audiences" ? [{ type: "sequencer", label: `Review, then ${a.send}`, when: "!!{{first_line}}", config: { app: String(a.send).toLowerCase() } }] : []);
const toSlack = (a: any, when: string): Destination[] => (a.slack && a.slack !== "No Slack" ? [{ type: "slack", label: `Post to ${a.slack}`, when, config: { channel: a.slack } }] : []);

export const TEMPLATES: Template[] = [
  {
    key: "tam", name: "Find ICP accounts and contacts", job: "Find accounts", entity: "company",
    description: "Search for companies that fit, check each one, research what they sell, find the right person and their email, write a first line.",
    trigger: { type: "manual" }, questions: [Q.industry, Q.employees, Q.countries, Q.personas, Q.send],
    build: (a) => ({ entity: "company", source: search(a), writeback: true, destinations: toSequencer(a), columns: [
      fit(a),
      { key: "about", name: "What they sell", kind: "research", config: { question: "What does {{domain}} sell, and to whom? One sentence." }, run_condition: "{{fit.verdict}} !== 'drop'" },
      contact(a), email(),
      line("Write a first line for {{contact.first_name}} at {{company}} based on what they sell.", { first_name: "{{contact.first_name}}", company: "{{company}}", about: "{{about}}" }),
    ] }),
    summary: (a) => `Find ${a.industry} companies with ${range(a)} employees in ${(a.countries ?? []).join(", ")}, check fit, research each, find ${(a.personas ?? []).join(" or ")}, find emails and write a first line.`,
  },
  {
    key: "researched", name: "Researched list", job: "Find accounts", entity: "company",
    description: "Find companies that fit, write a research report on each one that passes, find the right person and their email, then a first line from the report.",
    trigger: { type: "manual" }, questions: [Q.industry, Q.employees, Q.countries, Q.personas, Q.send],
    build: (a) => ({ entity: "company", source: search(a), writeback: true, destinations: toSequencer(a), columns: [
      fit(a), ...reportSteps({ offer: a.offer, when: "{{fit.verdict}} === 'keep'" }), contact(a), email(),
      line("Write a first line for {{contact.first_name}} at {{company}} from the research report.", { first_name: "{{contact.first_name}}", company: "{{company}}", about: "{{report.business.text}}", lead_with: "{{report_angle.text}}" }),
    ] }),
    summary: (a) => `Find ${a.industry} companies with ${range(a)} employees in ${(a.countries ?? []).join(", ")}, check fit, write a research report on each that fits, find ${(a.personas ?? []).join(" or ")}, find emails and write a first line from the report.`,
  },
  {
    key: "websites", name: "Decision makers from a list of websites", job: "Find contacts", entity: "company",
    description: "Upload websites; we find the right person at each and their verified email.",
    trigger: { type: "csv" }, questions: [Q.personas, Q.send],
    build: (a) => ({ entity: "company", source: { type: "input" }, writeback: true, destinations: toSequencer(a), columns: [
      contact(a, ""), email(),
      line("Write a first line for {{contact.first_name}} at {{company}}.", { first_name: "{{contact.first_name}}", company: "{{company}}" }),
    ].map((s) => (s.run_condition === "" ? { ...s, run_condition: undefined } : s)) }),
    summary: (a) => `For each website you upload, find ${(a.personas ?? []).join(" or ")} and their verified email.`,
  },
  {
    key: "lookalikes", name: "Lookalikes of your best customers", job: "Find accounts", entity: "company",
    description: "Name a few of your best customers; we find companies like them, check fit and find contacts.",
    trigger: { type: "manual" }, questions: [{ field: "seeds", question: "Name 2 or 3 of your best customers (websites).", options: ["Use my customers in Audiences"], why: "We look for companies like these.", free: true }, Q.employees, Q.countries, Q.personas, Q.send],
    build: (a) => ({ entity: "company", source: { type: "search", search: { keywords: [`companies like ${a.seeds}`, a.industry].filter(Boolean), countries: a.countries, employees_min: a.employees_min, employees_max: Math.min(a.employees_max ?? 100000, 100000) }, limit: 25 }, writeback: true, destinations: toSequencer(a), columns: [
      fit({ ...a, industry: a.industry ?? `similar to ${a.seeds}` }), contact(a), email(),
      line("Write a first line for {{contact.first_name}} at {{company}}.", { first_name: "{{contact.first_name}}", company: "{{company}}" }),
    ] }),
    summary: (a) => `Find companies like ${a.seeds}, check fit, find ${(a.personas ?? []).join(" or ")} and their emails.`,
  },
  {
    key: "hiring", name: "Hiring-signal outbound", job: "Signals", entity: "company",
    description: "Every week, find companies hiring for roles that mean they need you, and reach the right person with a line about the role.",
    trigger: { type: "schedule", every: "weekly" }, questions: [Q.industry, Q.employees, Q.countries, Q.roles, Q.personas, Q.slack, Q.send],
    build: (a) => ({ entity: "company", source: search(a), writeback: true, destinations: [...toSequencer(a), ...toSlack(a, "{{route.label}} === 'Hiring now'")], columns: [
      fit(a),
      { key: "hiring", name: "Hiring signal", kind: "enrichment", config: { op: "hiring.signals", input: { domain: "{{domain}}", roles: a.roles ?? ["growth"] } }, run_condition: "{{fit.verdict}} !== 'drop'" },
      { key: "route", name: "Route", kind: "branch", config: { rules: [{ label: "Hiring now", when: "{{fit.verdict}} === 'keep' && !!{{hiring.title}}" }], else: "Not now" } },
      contact(a, "{{route.label}} === 'Hiring now'"), email(),
      line("Write a first line for {{contact.first_name}} at {{company}} about their open {{hiring.title}} role.", { first_name: "{{contact.first_name}}", company: "{{company}}", hiring: "{{hiring}}" }),
    ] }),
    summary: (a) => `Every week: ${a.industry} companies (${range(a)} employees) hiring for ${(a.roles ?? []).join(", ")}; reach ${(a.personas ?? []).join(" or ")} with a line about the role.`,
  },
  {
    key: "funding_news", name: "Funding and news outbound", job: "Signals", entity: "company",
    description: "Watch your accounts for new funding or news, reach out while it's fresh.",
    trigger: { type: "segment", every: "weekly" }, questions: [Q.segment, Q.personas, Q.slack, Q.send],
    build: (a) => ({ entity: "company", source: { type: "input" }, writeback: true, destinations: [...toSequencer(a), ...toSlack(a, "{{route.label}} !== 'Nothing new'")], columns: [
      { key: "funding", name: "Funding", kind: "enrichment", config: { op: "signal.funding", input: { domain: "{{domain}}" } } },
      { key: "news", name: "News", kind: "enrichment", config: { op: "signal.news", input: { domain: "{{domain}}" } } },
      { key: "route", name: "Route", kind: "branch", config: { rules: [{ label: "Just raised", when: "!!{{funding.round}}" }, { label: "In the news", when: "!!{{news.title}}" }], else: "Nothing new" } },
      contact(a, "{{route.label}} !== 'Nothing new'"), email(),
      line("Write a first line for {{contact.first_name}} at {{company}} about their news.", { first_name: "{{contact.first_name}}", company: "{{company}}", funding: "{{funding}}", news: "{{news}}" }),
    ] }),
    summary: (a) => `Every week over ${a.segment ?? "your accounts"}: check for funding and news; when there's something, reach ${(a.personas ?? []).join(" or ")} about it.`,
  },
  {
    key: "champions", name: "Champion job changes", job: "Signals", entity: "person",
    description: "When a customer contact moves to a new company, find their new email and reach them there.",
    trigger: { type: "segment", every: "monthly" }, questions: [{ field: "segment", question: "Whose moves should we watch?", options: ["Customer contacts", "All people in Audiences"], why: "People who liked you before are your warmest leads." }, Q.slack, Q.send],
    build: (a) => ({ entity: "person", source: { type: "input" }, writeback: true, destinations: [...toSequencer(a), ...toSlack(a, "{{route.label}} === 'Moved'")], columns: [
      { key: "job", name: "Job change", kind: "enrichment", config: { op: "signal.job_change", input: { full_name: "{{full_name}}", company: "{{company}}", linkedin: "{{linkedin}}" } } },
      { key: "route", name: "Route", kind: "branch", config: { rules: [{ label: "Moved", when: "!!{{job.changed}}" }], else: "Same job" } },
      { key: "new_domain", name: "New company", kind: "formula", config: { expr: "{{job.new_domain}} || ''" }, run_condition: "{{route.label}} === 'Moved'" },
      email("{{full_name}}", "{{new_domain}}", "{{route.label}} === 'Moved' && !!{{new_domain}}", "new_email"),
      line("Write a first line congratulating {{full_name}} on the new role at {{job.new_company}}.", { full_name: "{{full_name}}", new_company: "{{job.new_company}}", title: "{{job.title}}" }, "!!{{new_email.email}}"),
    ] }),
    summary: (a) => `Every month over ${a.segment ?? "your contacts"}: check who changed jobs; for each, find the new work email and write a line about the move.`,
  },
  // Social engagers: people who comment on or react to posts by accounts you name (competitors, voices in
  // your space) are often about to buy. Daily, net new only, inside the admin's caps.
  engagersTemplate("linkedin"),
  engagersTemplate("x"),
  {
    key: "inbound", name: "Inbound lead: enrich, score, route", job: "Inbound", entity: "person",
    description: "When a form comes in, check it's a work email, score the company and send hot leads to Slack and everyone to your CRM.",
    trigger: { type: "webhook" }, questions: [Q.industry, Q.employees, { ...Q.slack, question: "Where should hot leads go?" }, { field: "crm", question: "Add every lead to your CRM?", options: ["HubSpot", "Salesforce", "No CRM"], why: "Nothing gets lost, and reps see the score." }],
    build: (a) => ({ entity: "person", source: { type: "input" }, writeback: true, destinations: [...toSlack(a, "{{route.label}} === 'Hot'"), ...(a.crm && a.crm !== "No CRM" ? [{ type: "crm" as const, label: `Add to ${a.crm}`, config: { app: String(a.crm).toLowerCase() } }] : [])], columns: [
      { key: "work_email", name: "Work email?", kind: "formula", config: { expr: "!isFreeMail({{email}})" } },
      { key: "fit", name: "ICP fit", kind: "judge", config: { question: `Is {{company}} a ${a.industry ?? "good-fit"} company with ${range(a)} employees, and is {{title}} someone who buys?`, context: { company: "{{company}}", domain: "{{domain}}", title: "{{title}}" }, accept_above: 0.6, reject_below: 0.3 }, run_condition: "{{work_email}}" },
      { key: "route", name: "Route", kind: "branch", config: { rules: [{ label: "Hot", when: "{{fit.verdict}} === 'keep'" }, { label: "Nurture", when: "{{fit.verdict}} === 'unsure'" }], else: "Not a fit" } },
    ] }),
    summary: (a) => `When a form comes in: check the email, score fit (${a.industry}, ${range(a)} employees), hot leads to ${a.slack}, everyone to ${a.crm}.`,
  },
  {
    key: "precall", name: "Pre-call research", job: "Meeting prep", entity: "person",
    description: "When a meeting is booked, research the company and its latest news, and post a brief to Slack.",
    trigger: { type: "webhook" }, questions: [{ ...Q.slack, question: "Where should the brief go?", options: ["#sales", "#meetings", "DM the rep"] }],
    build: (a) => ({ entity: "person", source: { type: "input" }, writeback: true, destinations: toSlack(a, "true"), columns: [
      { key: "about", name: "Company brief", kind: "research", config: { question: "In two sentences: what does {{domain}} sell, to whom, and what changed there recently?" } },
      { key: "news", name: "News", kind: "enrichment", config: { op: "signal.news", input: { domain: "{{domain}}" } } },
    ] }),
    summary: (a) => `When a meeting is booked: research the company and recent news, post a brief to ${a.slack}.`,
  },
  {
    key: "personalised", name: "Personalized outbound to an account list", job: "Outbound", entity: "company",
    description: "For each account in a segment, research it, find the right person and write a first line from the research.",
    trigger: { type: "segment" }, questions: [Q.segment, Q.personas, Q.send],
    build: (a) => ({ entity: "company", source: { type: "input" }, writeback: true, destinations: toSequencer(a), columns: [
      { key: "angle", name: "Angle", kind: "research", config: { question: "What is one specific, recent thing about {{domain}} a seller could mention? One sentence." } },
      contact(a, ""), email(),
      line("Write a first line for {{contact.first_name}} at {{company}} using this: {{angle}}", { first_name: "{{contact.first_name}}", company: "{{company}}", angle: "{{angle}}" }),
    ].map((s) => (s.run_condition === "" ? { ...s, run_condition: undefined } : s)) }),
    summary: (a) => `Over ${a.segment ?? "your accounts"}: research each, find ${(a.personas ?? []).join(" or ")} and write a first line from the research.`,
  },
  {
    key: "crm_jobs", name: "Keep CRM contacts current", job: "CRM hygiene", entity: "person",
    description: "Every month, check your contacts for job changes and update their records.",
    trigger: { type: "segment", every: "monthly" }, questions: [{ field: "segment", question: "Which contacts?", options: ["All people in Audiences", "Customer contacts"], why: "We check each one every month." }, { field: "crm", question: "Update which CRM?", options: ["HubSpot", "Salesforce", "Just Audiences"], why: "Changed jobs get written back." }],
    build: (a) => ({ entity: "person", source: { type: "input" }, writeback: true, destinations: a.crm && a.crm !== "Just Audiences" ? [{ type: "crm", label: `Update ${a.crm}`, when: "!!{{job.changed}}", config: { app: String(a.crm).toLowerCase() } }] : [], columns: [
      { key: "job", name: "Job change", kind: "enrichment", config: { op: "signal.job_change", input: { full_name: "{{full_name}}", company: "{{company}}", linkedin: "{{linkedin}}" } } },
    ] }),
    summary: (a) => `Every month over ${a.segment}: check for job changes and update ${a.crm}.`,
  },
  {
    key: "scoring", name: "Account scoring and routing", job: "Scoring", entity: "company",
    description: "Every week, score your accounts on fit and signals, put them in tiers and tell the team about the top ones.",
    trigger: { type: "segment", every: "weekly" }, questions: [Q.segment, Q.industry, Q.employees, Q.slack],
    build: (a) => ({ entity: "company", source: { type: "input" }, writeback: true, destinations: toSlack(a, "{{tier.label}} === 'Tier 1'"), columns: [
      fit(a),
      { key: "hiring", name: "Hiring signal", kind: "enrichment", config: { op: "hiring.signals", input: { domain: "{{domain}}", roles: ["growth", "marketing", "sales"] } }, run_condition: "{{fit.verdict}} !== 'drop'" },
      { key: "funding", name: "Funding", kind: "enrichment", config: { op: "signal.funding", input: { domain: "{{domain}}" } }, run_condition: "{{fit.verdict}} !== 'drop'" },
      { key: "tier", name: "Tier", kind: "branch", config: { rules: [{ label: "Tier 1", when: "{{fit.verdict}} === 'keep' && (!!{{hiring.title}} || !!{{funding.round}})" }, { label: "Tier 2", when: "{{fit.verdict}} === 'keep'" }], else: "Tier 3" } },
    ] }),
    summary: (a) => `Every week over ${a.segment}: score fit, check hiring and funding, tier each account, post Tier 1 to ${a.slack}.`,
  },
  {
    key: "visitors", name: "Website visitors to accounts", job: "Inbound", entity: "company", needs: "Needs our snippet on your website",
    description: "Turn companies visiting your site into accounts, check fit and find the right person.",
    trigger: { type: "webhook" }, questions: [], build: () => ({ entity: "company", source: { type: "input" }, writeback: true, destinations: [], columns: [] }), summary: () => "",
  },
];

// A builder's own play, made step by step. Never rebuilt from answers; not in the gallery.
TEMPLATES.push({
  key: "custom", name: "Custom play", job: "Custom", entity: "company", hidden: true,
  description: "Built step by step by your team.", trigger: { type: "manual" }, questions: [],
  build: () => { throw new Error("A custom play has no template to build from"); }, summary: () => "",
});

export const getTemplate = (key: string) => {
  const t = TEMPLATES.find((x) => x.key === key);
  if (!t) throw new Error(`Unknown play template ${key}`);
  return t;
};

/** Answers in the person's words → the fields templates read (employee range as numbers, country list, etc.). */
export function normalizeAnswer(field: string, answer: string): Record<string, any> | "vague" {
  const t = answer.trim();
  const list = (s: string) => s.split(/,| and |\//i).map((x) => x.trim()).filter(Boolean);
  switch (field) {
    case "employees": {
      const s = t.toLowerCase().replace(/,/g, "");
      if (/suggest|not sure|you pick/.test(s)) return { employees_min: 11, employees_max: 200 };
      const n = (s.match(/\d+/g) ?? []).map(Number);
      if (n.length >= 2) return { employees_min: Math.min(n[0], n[1]), employees_max: Math.max(n[0], n[1]) };
      if (n.length === 1 && /under|up to|less/.test(s)) return { employees_min: 1, employees_max: n[0] };
      if (n.length === 1 && /over|more|\+/.test(s)) return { employees_min: n[0], employees_max: 100000 };
      return "vague";
    }
    case "countries":
      if (/^anywhere|global|worldwide/i.test(t)) return "vague";
      return { countries: /us and canada/i.test(t) ? ["United States", "Canada"] : /uk and eu/i.test(t) ? ["United Kingdom", "European Union"] : /keep it global/i.test(t) ? ["Global"] : list(t) };
    case "personas":
    case "roles":
      if (/decision makers?|anyone|whoever/i.test(t) || !list(t).length) return "vague";
      return { [field]: list(t) };
    case "exclusions": return { exclusions: /no exclusions|none/i.test(t) ? [] : list(t) };
    default: return { [field]: t };
  }
}

export const VAGUE_FOLLOWUP: Record<string, Question> = {
  employees: { field: "employees", question: "That's hard to search on. Roughly how many employees?", options: ["11 to 50", "51 to 200", "201 to 1,000", "Not sure, suggest one"], why: "We need numbers to filter on." },
  countries: { field: "countries", question: "Anywhere works, but data and send times vary by region. Start with one?", options: ["United States", "US and Canada", "UK and EU", "Keep it global"], why: "Starting narrow makes the first results better." },
  personas: { field: "personas", question: "Which titles count as the decision maker?", options: ["Founder or CEO", "Head of Growth", "CMO", "VP Marketing"], multi: true, why: "Specific titles find the right person." },
  roles: { field: "roles", question: "Which roles exactly?", options: ["Growth marketing", "Paid social", "SDR", "Engineering"], multi: true, why: "We match job posts on these." },
};

/** Pick a template from a plain description (the demo stand-in for the customer's Claude choosing one). */
export function pickTemplate(text: string): string {
  const t = text.toLowerCase();
  if (/hiring|job post|open role/.test(t)) return "hiring";
  if (/fund|raised|news/.test(t)) return "funding_news";
  if (/job change|changed jobs|champion|moved/.test(t)) return /crm|hygiene|update/.test(t) ? "crm_jobs" : "champions";
  if (/inbound|form|demo request|lead comes in/.test(t)) return "inbound";
  if (/meeting|pre-call|precall|call prep/.test(t)) return "precall";
  if (/lookalike|like our|similar to/.test(t)) return "lookalikes";
  if (/score|tier|prioriti/.test(t)) return "scoring";
  if (/website|domain list|csv|upload/.test(t)) return "websites";
  if (/personali[sz]/.test(t)) return "personalised";
  return "tam";
}
