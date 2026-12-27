// Node's Outbound table helpers on fixed inputs, for crates/areas/tests/obtables_vectors.rs. Also writes the
// "+ Add column" catalog (crates/areas/src/outbound/catalog.json), the regexes as their sources.
import { writeFileSync } from "node:fs";
const C = await import(process.cwd() + "/pipeline/outbound/columns.ts");
const P = await import(process.cwd() + "/pipeline/outbound/providers.ts");
const W = await import(process.cwd() + "/pipeline/outbound/waterfalls.ts");
const S = await import(process.cwd() + "/pipeline/outbound/search.ts");
const L = await import(process.cwd() + "/pipeline/outbound/listscore.ts");
const F = await import(process.cwd() + "/pipeline/outbound/finder.ts");
const A = await import(process.cwd() + "/pipeline/outbound/accounts.ts");
const SC = await import(process.cwd() + "/pipeline/outbound/schedules.ts");
const M = await import(process.cwd() + "/pipeline/outbound/more.ts");
const IO = await import(process.cwd() + "/pipeline/outbound/rowsio.ts");
const R = await import(process.cwd() + "/pipeline/outbound/recordtable.ts");
const T = await import(process.cwd() + "/pipeline/outbound/tabletools.ts");
const SV = await import(process.cwd() + "/pipeline/outbound/saved.ts");

const tryit = (f: () => any) => { try { return { ok: f() }; } catch (e: any) { return { error: String(e?.message ?? e) }; } };

const catalog = C.CATALOG.map((i: any) => ({ ...i, inputs: i.inputs.map((x: any) => ({ ...x, guess: x.guess.map((r: RegExp) => r.source) })) }));
writeFileSync(process.argv[3], JSON.stringify(catalog, null, 1));

const options = [
  { value: "company", label: "Company" }, { value: "domain", label: "Domain" }, { value: "full_name", label: "Name" }, { value: "title", label: "Title" },
  { value: "linkedin", label: "LinkedIn" }, { value: "email", label: "Email" }, { value: "employees", label: "Employees" }, { value: "location", label: "Location" },
  { value: "contact", label: "Decision maker" }, { value: "contact.name", label: "Decision maker › name" }, { value: "contact.linkedin_url", label: "Decision maker › linkedin url" },
  { value: "work_email", label: "Work email" }, { value: "work_email.email", label: "Work email › email" }, { value: "website", label: "Website" }, { value: "pdf_link", label: "PDF" },
];
const options2 = [{ value: "company_name", label: "Company" }, { value: "website", label: "Website" }, { value: "name", label: "Name" }, { value: "decision_maker", label: "DM" }, { value: "decision_maker.full_name", label: "DM full" }];
const guess = [options, options2, []].flatMap((o) => C.CATALOG.map((i: any) => ({ item: i.id, options: o, out: C.guessMapping(i, o) })));

const existing = ["company", "domain", "full_name", "work_email", "linkedin", "email", "title", "fit"];
const bodies: any[] = [
  { item: "work_email", mapping: { full_name: "full_name", domain: "domain" } },
  { item: "work_email", mapping: { linkedin_url: "linkedin" }, prefs: { mode: "custom", finders: [{ key: "hunter", on: true }, { key: "blitzapi", on: false }] }, region: "eu", auto_run: true },
  { item: "work_email", mapping: { full_name: "full_name" } },
  { item: "work_email", name: "Work email", mapping: { full_name: "=Ada Lovelace", domain: "=acme.com" } },
  { item: "phone", mapping: { linkedin_url: "linkedin" }, prefs: { mode: "custom", providers: [{ key: "leadocean", on: true }], check: "tomba", mobile_only: true } },
  { item: "phone", mapping: { company: "company" } },
  { item: "personal_email", mapping: { email: "email" } },
  { item: "linkedin", mapping: { email: "email", full_name: "full_name" } },
  { item: "domain", mapping: { company: "company" } },
  { item: "company", mapping: { domain: "domain" }, refresh_days: 30, refresh_at: { hour: 9, tz: "America/New_York", which: "empty" }, rerun_on_change: true },
  { item: "company", mapping: {} },
  { item: "find_people", mapping: { domain: "domain" }, text: "CFO, Controller\nVP Finance, extra", limit: 40 },
  { item: "find_people", mapping: { domain: "domain" }, text: "" },
  { item: "find_people", mapping: {} },
  { item: "decision_maker", mapping: { domain: "domain" } },
  { item: "job_change", mapping: { full_name: "full_name", company: "company", linkedin_url: "linkedin" } },
  { item: "hiring", mapping: { domain: "domain" } }, { item: "funding", mapping: { domain: "domain" } }, { item: "news", mapping: { domain: "domain" } }, { item: "tech", mapping: { domain: "domain" } },
  { item: "sig_ads", mapping: { domain: "domain" }, fields: { min: "25" } }, { item: "sig_traffic", mapping: { domain: "domain" } }, { item: "sig_tech", mapping: { domain: "domain" } },
  { item: "sig_site", mapping: { domain: "domain" }, fields: { words: "Ironclad, DocuSign" } }, { item: "sig_site", mapping: { domain: "domain" }, fields: { words: "" } },
  { item: "sig_jobs", mapping: { company: "company" }, fields: { words: "SOC 2" } }, { item: "sig_jobs", mapping: {}, fields: { words: "x" } },
  { item: "sig_migration", mapping: { domain: "domain" } }, { item: "sig_compliance", mapping: { company: "company" }, fields: { words: "HIPAA" } }, { item: "sig_rfp", mapping: { company: "company" } },
  { item: "sig_complaints", mapping: { company: "company" }, fields: { competitor: "Ironclad", words: "slow, pricey" } }, { item: "sig_complaints", mapping: { company: "company" }, fields: {} },
  { item: "sig_sec", mapping: { domain: "domain" }, fields: { words: "AI, cloud" } }, { item: "sig_sec", mapping: { domain: "domain" }, fields: {} },
  { item: "verify_email", mapping: { email: "email" } }, { item: "person_profile", mapping: { linkedin_url: "linkedin" } }, { item: "latest_posts", mapping: { linkedin_url: "linkedin" } },
  { item: "social_activity", mapping: { linkedin_url: "linkedin" } }, { item: "find_posts", mapping: { linkedin_url: "linkedin" }, text: "pricing, hiring" }, { item: "find_posts", mapping: { linkedin_url: "linkedin" }, text: " , " },
  { item: "find_companies_col", text: "SaaS in {{country}}", fields: { limit: "25" } }, { item: "find_companies_col", text: "" },
  { item: "new_hires", mapping: { domain: "domain" }, fields: { limit: "99" } },
  { item: "personality", mapping: { full_name: "full_name", title: "title", linkedin_url: "linkedin" } }, { item: "personality", mapping: { full_name: "full_name" } },
  { item: "similar_companies", mapping: { domain: "domain" } }, { item: "headcount", mapping: { domain: "domain" } },
  { item: "web_traffic", mapping: { domain: "domain" }, fields: { country: "GB" } }, { item: "web_traffic", mapping: { domain: "domain" }, fields: { country: "gb" } },
  { item: "open_roles", mapping: { company: "company" } }, { item: "open_roles", mapping: {} },
  { item: "domain_emails", mapping: { domain: "domain" }, fields: { department: "sales" } }, { item: "domain_emails", mapping: { domain: "domain" }, fields: { department: "" } },
  { item: "email_pattern", mapping: { full_name: "full_name", domain: "domain" } }, { item: "scrape_page", mapping: { url: "domain" } },
  { item: "read_file", mapping: { url: "domain" }, text: "the price" }, { item: "read_file", mapping: { url: "domain" }, text: "" },
  { item: "tidy_domain", mapping: { value: "domain" } }, { item: "tidy_company", mapping: { value: "company" } }, { item: "tidy_location", mapping: { value: "company" } },
  { item: "find_pattern", mapping: { value: "title" }, fields: { what: "email" } }, { item: "find_pattern", mapping: { value: "title" }, fields: { what: "own", pattern: "\\d+[a-z]" } },
  { item: "find_pattern", mapping: { value: "title" }, fields: { what: "own", pattern: "" } }, { item: "find_pattern", mapping: { value: "title" }, fields: { what: "own", pattern: "(" } }, { item: "find_pattern", mapping: { value: "title" }, fields: {} },
  { item: "spintax", text: "{Hi|Hello} {{full_name}}, {great|nice} work" }, { item: "spintax", text: "Hi {{full_name}}" }, { item: "spintax", text: "{{a}} and {x|y}" },
  { item: "round_robin", mapping: { key: "email" }, fields: { owners: "ann, bob\ncy" } }, { item: "round_robin", mapping: { key: "email" }, fields: { owners: "ann" } },
  { item: "wait", fields: { minutes: "240", then: ["work_email", "Bad Key", "fit"] } }, { item: "wait", fields: { minutes: "0" } }, { item: "wait", fields: {} },
  { item: "archive_row", run_condition: "  {{fit}} == 'drop' " },
  { item: "research", mapping: { company: "company", domain: "domain" }, text: "Do they sell to banks?" }, { item: "research", mapping: {}, text: "Q?" }, { item: "research", mapping: {}, text: "" },
  { item: "icp_score", mapping: { company: "company", domain: "domain", employees: "", title: "title" }, fields: { tiers: "4", also: ["fit", "contact.name", "Bad"] } },
  { item: "icp_score", mapping: { company: "company" }, fields: { tiers: "9" } },
  { item: "ai", text: "Write a line", fields: { outputs: "score: number\nfits: yes/no\nReason Why: text\n: none" } }, { item: "ai", text: "Write" }, { item: "ai", text: " " },
  { item: "formula", text: "{{a}} + 1" }, { item: "formula", text: "" },
  { item: "merge", merge: ["email", "work_email.email", ""] }, { item: "merge", merge: ["email"] },
  { item: "link", mapping: { match: "domain" }, fields: { table_id: "t1", there: "domain", take: "company", how: "all", op: "contains" } },
  { item: "link", mapping: { match: "domain" }, fields: { table_id: "t1", there: "domain" } }, { item: "link", mapping: { match: "domain" }, fields: { table_id: "new" } }, { item: "link", mapping: { match: "domain" }, fields: { table_id: "t1" } },
  { item: "instantly_lead", mapping: { email: "email", full_name: "full_name" }, fields: { what: "update" } }, { item: "smartlead_lead", mapping: { email: "email" }, fields: { what: "remove" } },
  { item: "hubspot_more", mapping: { email: "email" }, fields: { what: "deal", deal_name: "{{company}} deal", amount: "500" } }, { item: "hubspot_more", mapping: {}, fields: { what: "list" } },
  { item: "instantly_campaign", mapping: { email: "email", full_name: "full_name" }, fields: { target: "c1", target_name: "Q4" } }, { item: "smartlead_campaign", mapping: { email: "email" }, fields: {} },
  { item: "heyreach_campaign", mapping: { linkedin_url: "linkedin" }, fields: { target: "7", target_name: "Camp", account: "a1", sender: "s1" } }, { item: "heyreach_list", mapping: {}, fields: { target: "1" } },
  { item: "heyreach_tags", mapping: { linkedin_url: "linkedin" }, fields: { tags: "" } }, { item: "heyreach_tags", mapping: { linkedin_url: "linkedin" }, fields: { tags: "hot" } },
  { item: "attio_person", mapping: { email: "email" }, fields: {} }, { item: "attio_person", mapping: {}, fields: {} }, { item: "mixmax_sequence", mapping: { email: "email" }, fields: { target: "seq" } },
  { item: "luma_status", mapping: { email: "email" }, fields: { target: "evt", status: "approved" } }, { item: "lemlist_campaign", mapping: {}, fields: {} },
  { item: "http", fields: { method: "POST", url: "https://api.x.com/{{domain}}", fields: "a: {{company}}\nb: 2", headers: "X-Key: k", pick: " data.id " } }, { item: "http", fields: { url: "http://x" } },
  { item: "crm_push", mapping: { email: "email", full_name: "full_name" }, fields: { app: "salesforce", mode: "create", object: "contact" } }, { item: "crm_push", mapping: { email: "email" }, fields: {} },
  { item: "slack", fields: { channel: " #sales ", message: "New {{company}}", unfurl_links: "no" } }, { item: "slack", fields: { message: " " } },
  { item: "write_table", fields: { table_id: "t2", copy: ["company", "contact.name", "Bad"], rename: "company: Account", each: "email", update_by: "company", extra: "source: Outbound\n: x" } },
  { item: "write_table", fields: { table_id: "new", new_name: "Copy", copy: ["company"] } }, { item: "write_table", fields: { copy: [] } }, { item: "write_table", fields: { copy: ["company"] } },
  { item: "webhook", fields: { to: "zapier", url: "https://hooks.zapier.com/x", fields: "name: {{full_name}}" } }, { item: "webhook", fields: { url: "ftp://x" } },
  { item: "app", fields: { app: " Notion ", tool: "create_page", args: "title: {{company}}\nbody: x" } }, { item: "app", fields: { app: "x", tool: "y", args: "{\"a\":1}" } }, { item: "app", fields: { app: "x", tool: "y", args: "{bad" } }, { item: "app", fields: { app: "", tool: "" } },
  { item: "audience", mapping: { email: "email" }, fields: { platform: "linkedin", audience: " VIPs " } }, { item: "audience", mapping: { email: "email" }, fields: {} },
  { item: "nothing" }, { item: "verify_email", mapping: {} },
  { item: "research", mapping: { company: "company" }, text: "Q", name: "Company", refresh_days: 0 },
  { item: "ai", text: "x", name: "Work email!!", refresh_days: 500, refresh_at: { hour: 30, tz: "Nowhere/Zone", which: "bogus" } },
  { item: "crm_push", mapping: { email: "email" }, fields: {}, refresh_days: 7, rerun_on_change: true, auto_run: true },
];
const build = bodies.flatMap((b) => ["outbound", "abm"].map((agent) => ({ b, agent, out: tryit(() => C.buildSpec(b, new Set(existing), ["CFO", "VP Finance"], agent as any)) })));

const prefs = [undefined, null, {}, { mode: "custom", finders: [{ key: "hunter", on: true }, { key: "nope", on: true }, { key: "wiza", on: true, removed: true }], verifier: "zerobounce", catch_all: false, recheck_days: 900, cap_usd: 5 },
  { mode: "custom", finders: [], verifier: "nope", recheck_days: "x", cap_usd: "y", drop_role: null }, { cap_usd: 0.0001, recheck_days: 0.4 }];
const np = prefs.map((p) => ({ in: p ?? null, out: P.normalisePrefs(p as any) }));
const ep = prefs.slice(2).map((p) => ({ in: p, out: C.explicitPrefs(p as any), with_base: C.explicitPrefs(p as any, P.normalisePrefs({ mode: "custom", verifier: "enrow" } as any)) }));
const wprefs = [null, {}, { mode: "custom", providers: [{ key: "leadocean", on: true }, { key: "zzz", on: true }, { key: "wiza", on: true, removed: true }], check: "tomba", mobile_only: true, cap_usd: 9 }, { providers: [], check: "nope", cap_usd: "x" }];
const nw = W.WTYPES.flatMap((t: string) => wprefs.flatMap((p) => [false, true].map((exact) => ({ t, in: p, exact, out: W.normaliseW(t as any, p as any, exact) }))));

const filters: any[] = [
  { kind: "people", titles: ["CFO", "Controller"], seniority: ["VP"], departments: ["Finance"], size_min: 11, size_max: 200, industries: ["Legal"], technologies: ["NetSuite"], funding: ["Series A"], locations: ["United States"], keywords: ["contracts"] },
  { kind: "people", titles: ["CEO"], title_match: "exact", size_max: 100000 },
  { kind: "people" },
  { kind: "companies", industries: ["Software", "Fintech"], size_min: 50, locations: ["Germany"], founded_after: 2015, exclude: ["acme", "Globex"] },
  { kind: "companies", describe: "  SaaS in Austin  " },
  { kind: "companies", revenue_min: 1500000, revenue_max: 2.5e9, company_types: ["Private"], states: ["Texas"], cities: ["Austin"], raised_min: 5000000, raised_max: 900, founded_min: 2010, founded_max: 2020, rounds_min: 2, rounds_max: 4, postal_codes: ["78701"], not_postal_codes: ["10001"], size_bands: ["11-50", "1,001-5,000", "10,001+"], not_size_bands: ["1-10"] },
  { kind: "people", past_companies: ["Google"], started_within: 90.4, not_seniority: ["Entry"], not_departments: ["HR"], not_technologies: ["SAP"], not_keywords: ["crypto"], not_titles: ["Intern"], not_industries: ["Retail"], not_locations: ["India"], founded_min: 2000, rounds_max: 3 },
  { kind: "companies", size_min: 10 }, { kind: "companies", raised_max: 999 }, { kind: "companies", rounds_min: 2 },
];
const describe = filters.map((f) => ({ in: f, out: S.describe(f) }));
const rows: any[] = [
  { company: "Acme", domain: "https://www.acme.com/about", title: "CFO", industry: "Legal services", country: "US", employees: "120", founded: "2012", total_funding: "$6,000,000", funding_rounds: "3", postal_code: "78 701" },
  { company: "Globex", domain: "globex.com", title: "Intern", industry: "Retail", location: "Mumbai, India", employees: "5" },
  { name: "Initech", domain: "initech.io", title: "ceo", linkedin: "https://www.linkedin.com/in/bill/", email: "Bill@Initech.io", employees: "", started_at: "2000-01-01" },
  { company: "Hooli", domain: "hooli.com", title: "VP", employees: "20000", postal_code: "10001" },
  {},
];
const exFilters = [...filters, { kind: "people", exclude_list: ["initech.io", "linkedin.com/in/bill", "x@y.com"] }, { kind: "people", exclude_list: ["https://www.linkedin.com/in/bill/"] }, { kind: "companies", exclude_list: ["www.hooli.com/x"] }];
const excluded = exFilters.flatMap((f) => rows.map((r) => ({ f, r, out: S.leftOut(f, r) })));
const page = [{ domain: "a.com", company: "A" }, { domain: "https://a.com", company: "A" }, { domain: "a.com" }, { company: "B" }, { company: " b " }, {}, { domain: "c.com" }];
const per = [{ kind: "people", per_company: 1 }, { kind: "people", per_company: 2.6 }, { kind: "people" }, { kind: "companies", per_company: 1 }].flatMap((f) => [2, 10].map((n) => ({ f, n, out: S.perCompany(f as any, page, n) })));

const stats: any[] = [
  { rows: 0, entity: "company", fit: null, facts: [], listed: 0, views: [], email: { col: null, found: 0, untried: 0, misses: 0 }, people: false, signals: false },
  { rows: 1200, entity: "company", fit: { judged: 400, keep: 200, unsure: 100, drop: 100 }, facts: [{ key: "industry", label: "Industry", filled: 1000, top: "Software", topN: 900, distinct: 3 }, { key: "category", label: "Category", filled: 600, top: "Law firms", topN: 500, distinct: 9 }], listed: 300, views: [{ name: "A", count: 1100 }, { name: "B", count: 40 }], email: { col: "work_email", found: 300, untried: 700, misses: 200 }, people: true, signals: false },
  { rows: 25000, entity: "person", fit: { judged: 0, keep: 0, unsure: 0, drop: 0 }, facts: [], listed: 0, views: [], email: { col: "work_email", found: 100, untried: 0, misses: 5 }, people: true, signals: true },
  { rows: 400, entity: "company", fit: { judged: 400, keep: 390, unsure: 10, drop: 0 }, facts: [], listed: 400, views: [{ name: "x", count: 300 }], email: { col: null, found: 380, untried: 0, misses: 0 }, people: true, signals: true },
  { rows: 5000, entity: "company", fit: null, facts: [{ key: "listed_in", label: "Listed in", filled: 0, top: "", topN: 0, distinct: 0 }], listed: 0, views: [{ name: "big", count: 4000 }], email: { col: null, found: 0, untried: 0, misses: 0 }, people: false, signals: false },
  { rows: 3000, entity: "company", fit: null, facts: [], listed: 0, views: [{ name: "small", count: 20 }], email: { col: "e", found: 0, untried: 1, misses: 0 }, people: false, signals: false },
];
const plans = [null, { id: "p1", mode: "few", about: 800 }, { id: "p2", mode: "focused", about: 2000 }, { id: "p3", mode: "wide", about: 90000 }, { id: "p4", mode: "focused", about: 0 }];
const score = stats.flatMap((s) => plans.map((p) => ({ s, p, out: L.scoreList(s, p as any, { emails: 12.5, fit: 0.6 }) })));

const targets = ["acme.com\nhttps://www.Globex.com/about; Initech, initech.io", "https://www.linkedin.com/in/ada-l\nnothing here\n  \nHooli | hooli.com", "Umbrella Corp · umbrella.co.uk", "acme.com, Acme"];
const parse = targets.map((t) => ({ in: t, out: F.parseTargets(t) }));
const icps = [{}, { industries: ["Legal", "Accounting"], employees_min: 11, employees_max: 200, countries: ["United States", "Canada"], titles: ["Head of Operations", "COO"], offer: "x", never: ["Acme"] }, { employees_min: 0, employees_max: 100000, countries: ["Germany"], titles: ["VP of Sales"] }];
const icp = icps.map((i) => ({ in: i, line: A.icpLine(i as any), starters: A.starterAsks(i as any), ask: A.icpAsk(i as any), criteria: A.defaultCriteria(i as any) }));

const scheds = [null, {}, { days: "7.4", hour: "25", tz: "Asia/Kolkata", which: "errors", paused: true, cols: ["a", 3], dependents: 1 }, { days: 400, hour: null, tz: "Bad/Zone", which: "x" }, { days: -3, hour: "" }, { days: 2, hour: 0 }];
const clean = scheds.flatMap((s) => [undefined, { days: 3, hour: 5, tz: "Europe/London", which: "empty", skip_until: "2026-12-20T00:00:00.000Z", last_at: "x", cols: ["b"], dependents: true }].map((base) => ({ s, base: base ?? null, out: SC.cleanSched(s, base as any) })));
const now = new Date("2026-12-18T10:37:00.000Z");
const nextAt = [{ days: 1, hour: 9, tz: "America/New_York", which: "all", last_at: null }, { days: 7, hour: null, tz: "UTC", which: "all", last_at: "2026-12-15T08:00:00.000Z" }, { days: 2, hour: 23, tz: "Asia/Kolkata", which: "all", last_at: "2026-12-01T00:00:00.000Z", skip_until: "2026-12-25T00:00:00.000Z" }, { days: 0, hour: 3, tz: "UTC", which: "all" }, { days: 3, hour: 3, tz: "UTC", which: "all", paused: true }]
  .map((s) => ({ s, now: now.toISOString(), out: SC.nextAt(s as any, now) }));
const cols = [{ key: "a" }, { key: "b", depends_on: ["a.name"] }, { key: "c", depends_on: ["b"] }, { key: "d", depends_on: ["x"] }];
const pick = [{ cols: [] }, { cols: ["a"] }, { cols: ["a"], dependents: true }, { cols: ["zz", "d"], dependents: true }].map((s) => ({ s, out: SC.pickCols(cols, s as any).map((c: any) => c.key) }));

const pf = [[{ col: "name", op: "contains", value: "Ac" }], [{ col: "n", op: "gt", value: "10" }], [{ col: "n", op: "lt", value: "x" }], [{ col: "name", op: "is", value: " acme " }], [{ col: "name", op: "not", value: "acme" }], [{ col: "zz", op: "filled" }], [{ col: "zz", op: "empty" }], [{ col: "n", op: "gt", value: "" }], [{ col: "name", op: "weird" }]];
const passes = pf.flatMap((f) => [{ name: "Acme", n: "12 people" }, { name: "Globex", n: "" }].map((v) => ({ v, f, out: M.passes(v, f as any) })));
const patch = [[{ col: "employees", op: "gt", value: "50" }, { col: "Headcount", op: "lt", value: "500" }, { col: "country", op: "is", value: " US " }, { col: "industry", op: "is", value: "Legal" }, { col: "region", op: "contains", value: "x" }, { col: "size", op: "gt", value: "x" }]].map((f) => ({ f, out: M.searchPatch(f as any) }));

const bodiesIn = [null, 5, "x", [], { a: 1, _source: { z: 1 }, b: { c: 2 }, d: null, e: [1] }, [{ a: 1 }, null, [1], "s", { b: "x" }], { rows: [{ a: 1 }, { b: 2 }] }, { rows: "x", k: 1 }];
const rowsFrom = bodiesIn.map((b) => ({ in: b, out: IO.rowsFrom(b) }));
const recs = [{ name: "acme.com", key: "acme.com", attrs: { domain: "acme.com", employees: 50, fit: "keep", about: { x: 1 }, email_status: "valid", extra: "y", list: "target", customer: "yes", dnc: "yes", obj: [1] } }, { name: null, key: "k1", attrs: { company: "Globex Corp" } }, { name: "Ada", key: "ada@x.com", attrs: { title: "CFO", company: "X", full_name: "z", route: "" } }, { name: "Big Co", key: "b", attrs: null }];
const recordFields = ["company", "person"].flatMap((k) => recs.map((r) => ({ kind: k, r, out: R.recordFields(k as any, r as any) })));
const mentions = ["Hi @dana and @Bob@Kestrel.com, cc @dana. email x@y.com", "none", "@a.b+c @-x"].map((b) => ({ in: b, out: T.mentionsIn(b) }));
const prompts = ["Using {{domain}}, say what {{ company }} sells; {{contact.first_name}} and {{domain}}", "none", "{{9x}} {{a_b.c.d}}"];
const inputsOf = prompts.map((p) => ({ in: p, out: SV.inputsOf(p), render: SV.renderWith(p, { domain: "{{website}}", company: "{{co_name }}", contact: "{{person}}" }) }));
const meta = [null, { description: "x".repeat(250), inputs: { a: { label: "A", required: false }, "bad key": {}, b: {} }, examples: [{ input: "i" }, {}, { output: 5 }], starred: 1 }].map((m) => ({ in: m, out: SV.cleanMeta(m) }));
const lines = ["a: 1\nb:2:3\n: x\nnocolon\n c : d ", ""].map((t) => ({ in: t, out: C.lines(t) }));

writeFileSync(process.argv[2], JSON.stringify({ guess, build, np, ep, nw, describe, excluded, per, score, parse, icp, clean, nextAt, pick, passes, patch, rowsFrom, recordFields, mentions, inputsOf, meta, lines }, null, 1));
