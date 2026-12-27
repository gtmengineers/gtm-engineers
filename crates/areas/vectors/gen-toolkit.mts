// Golden vectors for crates/areas/src/toolkit (Node pipeline/tools/*): the pure parts' outputs on fixed inputs, plus the
// static tables (jobs, kinds, columns, countries, mock pools) the Rust port embeds. Runs offline, sample mode only:
//   cd .pa-ref && env -i PATH="$PATH" HOME="$PWD/../.dev/codex-home" DATABASE_URL=postgres://none@127.0.0.1:1/x \
//     PROVIDER_MODE=mock node_modules/.bin/tsx ../crates/areas/vectors/gen-toolkit.mts
// Dates are read as UTC (production runs in UTC); Rust reads them the same way.
process.env.TZ = "UTC";
delete process.env.TREG_TOKEN;
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const root = process.cwd();
const C: any = await import(root + "/pipeline/tools/catalog.ts");
const S: any = await import(root + "/pipeline/tools/shapes.ts");
const T: any = await import(root + "/pipeline/tools/things.ts");
const J: any = await import(root + "/pipeline/tools/jobs.ts");
const P: any = await import(root + "/pipeline/tools/providers.ts");
const K: any = await import(root + "/lib/countries.ts");
// Written next to this script (crates/areas/vectors, crates/areas/data/toolkit).
const out = fileURLToPath(new URL("../", import.meta.url));
const examples = JSON.parse(await readFile(root + "/pipeline/tools/examples.json", "utf8"));
const live = JSON.parse(await readFile(root + "/pipeline/tools/fixtures/live-standard.json", "utf8"));

// ---- static tables ------------------------------------------------------------------------------------------------
const src = await readFile(root + "/pipeline/tools/things.ts", "utf8");
const pools: Record<string, unknown> = {};
for (const name of ["FIRST", "LAST", "COMPANIES", "TITLES", "SAID", "POSTS", "KW"]) {
  const lit = src.match(new RegExp(`const ${name}(?:: [^=]+)? = (\\[[\\s\\S]*?\\]);\\n`))?.[1];
  if (!lit) throw new Error(`no pool ${name}`);
  pools[name] = JSON.parse(lit.replace(/,\s*\]$/, "]"));
}
const kinds = Object.fromEntries(T.knownTools().map((id: string) => [id, T.kindOf(id)]));
await writeFile(out + "data/toolkit/tables.json", JSON.stringify({ jobs: J.JOBS, dropped: [...J.DROPPED], kinds, columns: T.COLUMNS, home: T.HOME, noun: T.NOUN, countries: K.COUNTRIES, pools }, null, 1) + "\n");

// ---- vectors --------------------------------------------------------------------------------------------------------
const V: Record<string, any[]> = {};
const add = (op: string, args: unknown, fn: () => unknown) => {
  let r: any;
  try { r = { args, out: fn() }; } catch (e: any) { r = { args, error: { status: e.status ?? 0, message: String(e.message) } }; }
  (V[op] ??= []).push(JSON.parse(JSON.stringify(r)));
};
const credits = (usd: number) => Math.round((usd / 0.01) * 1e4) / 1e4;

const agents = [null, "outbound", "search", "creatives", "social", "pr", "nobody"];
const queries = ["", "email", "  Find   PEOPLE ", "google", "ai answer", "linkedin", "post", "news", "keyword", "video", "backlink", "phone", "zzzz", "companies hiring", "outbound"];
for (const [i, q] of queries.entries()) for (const a of [agents[i % agents.length], null]) add("find", { agent: a, query: q }, () => C.find({ agent: a ?? undefined, query: q }).map((t: any) => t.id));
// listFor without the database: find, "later" last, publicTool with the company's pick for the job.
const prefs: Record<string, any> = { "companies.search": { provider: "hunter", fallback: false, setBy: "u1" } };
for (const a of agents) for (const q of ["", "find"]) add("listFor", { agent: a, query: q, prefs }, () =>
  C.find({ agent: a ?? undefined, query: q }).sort((x: any, y: any) => Number(!!J.JOBS[x.id]?.later) - Number(!!J.JOBS[y.id]?.later)).map((t: any) => C.publicTool(t, credits, prefs[P.jobOf(t.endpoint) ?? ""])));

const valid = (f: any) => f.key === "country" ? "United States" : f.type === "enum" ? f.options[0] : f.type === "integer" || f.type === "number" ? "7" : f.type === "boolean" ? "true" : f.type === "array" ? "alpha, beta\ngamma" : f.key === "post_urn" ? "https://www.linkedin.com/posts/someone_activity-7212345678901234567-abcd" : `  Test ${f.key}  `;
for (const t of C.TOOLS) {
  add("publicTool", { id: t.id }, () => C.publicTool(t, credits));
  const ex = examples[t.id]?.asked;
  const first = t.fields[0]?.key;
  const inputs: any[] = [{}, Object.fromEntries(t.fields.map((f: any) => [f.key, valid(f)])), Object.fromEntries(t.fields.map((f: any) => [f.key, "not-a-valid-value"])),
    Object.fromEntries(t.fields.map((f: any) => [f.key, f.type === "integer" || f.type === "number" ? 100000.6 : f.type === "array" ? [" a ", "", 3] : f.key === "country" ? "uk" : f.type === "enum" ? "nope" : 42]))];
  if (first) inputs.push({ [first]: ex ?? "x", limit: -5 });
  for (const input of inputs) add("request", { id: t.id, input }, () => C.request(t, input));
  add("mockRows", { id: t.id, input: {} }, () => T.mockRows(t.id, {}));
  add("mockRows", { id: t.id, input: { q: "Month End Close", limit: 3 } }, () => T.mockRows(t.id, { q: "Month End Close", limit: 3 }));
  add("mockRows", { id: t.id, input: { linkedin_url: "https://www.linkedin.com/in/marcus-hale-148/", company_domain: "northwindfreight.com" } }, () => T.mockRows(t.id, { linkedin_url: "https://www.linkedin.com/in/marcus-hale-148/", company_domain: "northwindfreight.com" }));
  const e = examples[t.id];
  if (e) {
    add("readOwn", { id: t.id, body: e.body, input: {} }, () => S.readOwn(t.id, e.body, {}));
    add("readOwn", { id: t.id, body: e.body, input: { q: "q words", prompt: "a prompt", query: "a query" } }, () => S.readOwn(t.id, e.body, { q: "q words", prompt: "a prompt", query: "a query" }));
    add("readStandard", { body: e.body }, () => S.readStandard(e.body));
    add("rowsOf", { id: t.id, raw: e.body }, () => { const rows = C.rowsOf(t, e.body); return { rows, columns: C.columnsOf(rows) }; });
  }
  if (live[t.id]) {
    add("readOwn", { id: t.id, body: live[t.id], input: {} }, () => S.readOwn(t.id, live[t.id], {}));
    add("readStandard", { body: live[t.id] }, () => S.readStandard(live[t.id]));
    add("rowsOf", { id: t.id, raw: { output: live[t.id], _treg: { served_by: "x" } } }, () => { const rows = C.rowsOf(t, { output: live[t.id], _treg: { served_by: "x" } }); return { rows, columns: C.columnsOf(rows) }; });
  }
  add("sample", { id: t.id }, () => S.sample(t.id));
}
// The whole no-data run (sample rows, cost 0), as runCharged returns it before saving.
const noCharge = { hold: async () => { throw new Error("charged"); }, settle: async () => 0, refund: async () => {} };
for (const t of C.TOOLS) for (const input of [{}, { q: "Month End Close", limit: 3 }]) {
  let r: any;
  try { r = await C.run("c1", t.id, input, noCharge); delete r.ms; r = { args: { id: t.id, input }, out: r }; } catch (e: any) { r = { args: { id: t.id, input }, error: { status: e.status, message: e.message } }; }
  (V.runSample ??= []).push(JSON.parse(JSON.stringify(r)));
}
const probe = (op: string, id: string | null, body: unknown, input: unknown = {}) => add(op, op === "readOwn" ? { id, body, input } : { body }, () => op === "readOwn" ? S.readOwn(id, body, input) : S.readStandard(body));
// Helpers' JavaScript edges, through readers that use them (dates, numbers, links, html clean, brands).
const dates = ["2024-01-05", "2024-01-05T10:00:00Z", "2024-01-05T03:00:00", "2024-01-05 23:30:00", "2024-01-05T10:00:00.123+05:30", "2024-01", "2024", "Jan 5, 2024", "January 5, 2024 10:00 AM", "Mon, 05 Jan 2024 10:00:00 GMT", "Mon, 05 Jan 2024 10:00:00 +0200", "5 Jan 2024", "2024/01/05", "1/5/2024", "Fri Dec 13 2024 10:00:00 GMT+0000", "2 days ago", "yesterday", "2024-13-45", "", " 2024-02-30 ", 1700000000, 1700000000000, 0, -1, 1e15, "1700000000", null, true, { a: 1 }, ["2024-01-05"]];
const nums = [0, 1234567.891, 0.0005, 0.0015, 1.0005, -12.5, 2.5, 1e21, 123456789012345680000, 2.5e-7, 1e-6, 999.9995, 12, "12", "", null, true, false, [1, 2], { a: 1 }];
probe("readOwn", "companies-news", { data: [...dates.map((d, i) => ({ title: `d${i}`, published_date: d, word_count: nums[i % nums.length], url: ["https://a.com/x", "a.com", "www.x.co.uk/p", "ftp://x", "not a link", " http://y ", "hunter.io/x", "https://www.dataforseo.com/p", "https://moz.com/api/x"][i % 9] })), ...nums.map((n, i) => ({ title: `n${i}`, word_count: n, author: n, company_mentions: [{ name: "A" }, { name: n }] }))] });
probe("readOwn", "web-feed-read", { rows: [{ title: "t", summary: "<p>Hello&nbsp;<b>world</b> &amp; more</p>  \n\n <i>x</i>\t\ty" }, { title: "u", summary: null }, { title: " ", summary: "x" }, { title: "undefined thing" }, { title: "[object Object]" }] });
probe("readOwn", "web-answer", { answer: "Top picks: **Acme Corp**, **acme corp**, **Best tools:**, **Zed.**, **9lives**, **lower**, **One Two Three Four Five**, **Bolt**\n**Ramp**", citations: [{ title: "A", url: "https://a.com" }, { title: "B", url: "https://hunter.io/x" }] }, { query: " what is best " });
probe("readStandard", null, { metrics: { inlink_rank: 5, title_x: "t", nested: { a: 1 }, empty: "" }, url: "https://x.com" });
probe("readStandard", null, { answer: " An answer ", sources: [{ label: "L", url: "https://l.com" }, { url: "https://www.m.com/p" }, { title: "none" }] });
probe("readStandard", null, { keywords: ["a", "b"] });
probe("readStandard", null, { rows: [{ node: { cells: [{ titleCell: { title: "Reddit post" } }, { authorName: "bob", createdAt: "2024-01-01" }], groupId: "t3_abc" } }, { first_name: "A", last_name: "B", company: "A B", likes: 3, comments: 0, views: 9, rating: { value: 4.5 }, position: 2 }, { url: "https://www.site.com/a\nb" }] });
probe("readStandard", null, { summary: { backlinks: 10, referring_domains: 2 } });
probe("readStandard", null, "text");
for (const id of ["people-email-find", "people-phone-find", "people-enrich", "linkedin-user-posts", "companies-jobs", "companies-funding", "companies-tech-stack", "companies-news", "companies-products", "companies-acquisitions", "companies-website-evolution", "companies-founders", "companies-buying-intents", "companies-headcount-trend", "companies-linkedin-find", "people-personality-analyze", "companies-enrich", "web-backlinks-summary", "x-search-posts", "web-search"]) {
  for (const input of [{ linkedin_url: "https://www.linkedin.com/in/priya-shah-212" }, { linkedin_url: "https://www.linkedin.com/in/owen-123/" }, { linkedin_url: "https://linkedin.com/in/lena-ortiz" }, { domain: "https://www.lumenhealth.com" }, { company_domain: "acme.io" }, { target: "x.com" }, {}] as any[]) {
    const rows = T.mockRows(id, input).slice(0, id === "companies-jobs" && !input.domain ? 0 : 99);
    add("cellOf", { id, input, rows }, () => T.cellOf(id, input, rows));
  }
}
for (const q of ["https://www.linkedin.com/feed/update/urn:li:activity:7212345678901234567", "post two"]) {
  const rows = [...T.mockRows("linkedin-post-engagement", { postUrlOrUrn: q }), ...T.mockRows("linkedin-post-engagement", { postUrlOrUrn: "post two" }).slice(0, 8), { full_name: "No Link", how: "Liked", said: "" }, { full_name: "no link", how: "Commented", said: "hi" }];
  add("foldEngagers", { rows }, () => T.foldEngagers(rows));
}
for (const input of [{}, { z: " A ", a: 1, empty: " ", nil: null, arr: [" A ", "B"], obj: { a: 1 }, yes: true, n: 0, Big: "ÉCOLE Straße" }]) add("inputKey", { input }, () => C.inputKey(input));
for (const kind of Object.keys(T.COLUMNS)) { const tool = Object.keys(kinds).find((k) => kinds[k] === kind) ?? "x"; add("fromFlat", { kind, tool }, () => T.mockRows(tool, { q: "a b" }).map((r: any) => S.fromFlat(r, Object.fromEntries(T.COLUMNS[kind])))); }
for (const e of ["treg.companies.search", "treg.google.maps.reviews", "treg.people.email.find", "apify.x"]) add("choicesNow", { endpoint: e }, () => P.choicesNow(e));
const ch = P.choicesNow("treg.companies.search");
for (const [pick, pref] of [[undefined, undefined], ["best", { provider: "hunter", fallback: true }], [undefined, { provider: "hunter", fallback: false }], [undefined, { provider: null, fallback: false }], ["nobody", undefined], ["tomba", { provider: "hunter", fallback: false }]] as any[]) {
  add("routeFor", { pick: pick ?? null, pref: pref ?? null }, () => P.routeFor(pick, pref, ch) ?? null);
}
for (const pick of [null, "tomba", "nobody"]) add("costFor", { pick, endpoint: "treg.companies.search" }, () => P.costFor(pick, ch));
add("costFor", { pick: null, endpoint: "none" }, () => P.costFor(null, []));

await writeFile(out + "vectors/toolkit.json", JSON.stringify(V, null, 1) + "\n");
console.log(Object.entries(V).map(([k, v]) => `${k} ${v.length}`).join(", "), "=", Object.values(V).reduce((a, v) => a + v.length, 0));
process.exit(0);
