// Node's LinkedIn readers (parseMe, parseOrg) and "Connected as" readers (whoami READERS, publicWho) on fixed inputs,
// for crates/areas/tests/connections_vectors.rs. Readers get fixed answers per action ("THROW" = the call fails).
import { writeFileSync } from "node:fs";
const L = await import(process.cwd() + "/pipeline/connections/linkedin.ts");
const W = await import(process.cwd() + "/pipeline/connections/whoami.ts");
const me = [
  { sub: "abc123", name: "Ana Diaz", picture: "https://media.licdn.com/a.jpg", email: "ana@fernway.com" },
  { data: { sub: "x9", given_name: "Bo", family_name: "Li", picture: "http://insecure/p.jpg" } },
  { response_data: { localizedFirstName: { localized: { en_US: "Cy" } }, lastName: "Ng", vanityName: "cy ng", id: "urn:li:person:Q1" } },
  { data: null, name: "  ", author_id: "" , profile: "see urn:li:person:Zed-9 here" },
  { profilePicture: { "displayImage~": { elements: [{ identifiers: [{ identifier: "https://x/1" }] }, { identifiers: [{ identifier: "https://x/2" }] }] } }, person_id: 77, public_profile_url: "https://www.linkedin.com/in/me" },
  null, "text", [], { response_dict: { firstName: { localized: {} }, sub: "s" } },
];
const orgs = [
  { organization: "urn:li:organization:123", organization_details: { localizedName: "Fernway", vanityName: "fernway", logo_url: "https://l/1.png" } },
  { data: { organizationUrn: "urn:li:organization:9", "organization~": { name: { localized: { en_US: "Nine Inc" } } } } },
  { organization: "urn:li:organization:abc" },
  { some: { deep: "urn:li:organization:55" }, localizedName: "Deep Co" },
  { organization: "urn:li:organization:7", details: { name: "Plain", logoUrl: "http://no" }, vanityName: "a/b" },
  {}, null,
];
const reader = async (tool: string, run: Record<string, unknown>, ask: unknown) => {
  const R = (W.READERS as any)[tool];
  const r = (slug: string) => { const v = run[slug]; if (v === "THROW" || v === undefined) return Promise.reject(new Error("no")); return Promise.resolve(v); };
  const a = () => (ask === "THROW" || ask === undefined ? Promise.reject(new Error("no")) : Promise.resolve(ask));
  try { const out = await R(r, a); return { ok: true, out: out ?? null }; } catch { return { ok: false }; }
};
const cases: [string, Record<string, unknown>, unknown][] = [
  ["github", { GITHUB_GET_THE_AUTHENTICATED_USER: { login: "ana" }, GITHUB_LIST_ORGANIZATIONS_FOR_THE_AUTHENTICATED_USER: { data: [{ login: "fernway" }, { login: "acme" }] } }, undefined],
  ["github", { GITHUB_GET_THE_AUTHENTICATED_USER: { data: { login: "bo" } }, GITHUB_LIST_ORGANIZATIONS_FOR_THE_AUTHENTICATED_USER: [{ login: "one" }] }, undefined],
  ["github", { GITHUB_GET_THE_AUTHENTICATED_USER: { name: "x" } }, undefined],
  ["github", {}, undefined],
  ["github", { GITHUB_GET_THE_AUTHENTICATED_USER: { login: "c" }, GITHUB_LIST_ORGANIZATIONS_FOR_THE_AUTHENTICATED_USER: Array.from({ length: 17 }, (_, i) => ({ login: `o${i}` })) }, undefined],
  ["search-console", { GOOGLE_SEARCH_CONSOLE_LIST_SITES: { siteEntry: [{ siteUrl: "a", permissionLevel: "siteOwner" }, { siteUrl: "b", permissionLevel: "siteUnverifiedUser" }, { siteUrl: "c" }] } }, { email: "ana@fernway.com" }],
  ["search-console", { GOOGLE_SEARCH_CONSOLE_LIST_SITES: { siteEntry: [{ siteUrl: "a", permissionLevel: "siteOwner" }] } }, "THROW"],
  ["search-console", {}, { data: { email: "x@y.z" } }],
  ["search-console", {}, "THROW"],
  ["analytics", { GOOGLE_ANALYTICS_LIST_ACCOUNT_SUMMARIES: { accountSummaries: [{ displayName: "Main", propertySummaries: [1, 2] }, { propertySummaries: [3] }] } }, { email: "a@b.c" }],
  ["analytics", { GOOGLE_ANALYTICS_LIST_ACCOUNT_SUMMARIES: { accountSummaries: [] } }, "THROW"],
  ["analytics", {}, "THROW"],
  ["slack", { SLACK_TEST_AUTH: { ok: true, team: "Fernway", user: "ana", url: "https://fernway.slack.com/" } }, undefined],
  ["slack", { SLACK_TEST_AUTH: { team: "Fernway" } }, undefined],
  ["slack", { SLACK_TEST_AUTH: { user: " bo " } }, undefined],
  ["slack", { SLACK_TEST_AUTH: {} }, undefined],
  ["hubspot", { HUBSPOT_WHO_AM_I: { portalId: 4242, hub_domain: "fernway.com", user: "ana@fernway.com" } }, undefined],
  ["hubspot", { HUBSPOT_WHO_AM_I: { data: { hub_id: "77", user: "ana" } } }, undefined],
  ["hubspot", { HUBSPOT_WHO_AM_I: { uiDomain: "app.hubspot.com" } }, undefined],
  ["hubspot", { HUBSPOT_WHO_AM_I: {} }, undefined],
  ["salesforce", { SALESFORCE_WHO_AM_I: { email: "ana@fernway.com", organization_name: "Fernway", instance_url: "https://fernway.my.salesforce.com" } }, undefined],
  ["salesforce", { SALESFORCE_WHO_AM_I: { preferred_username: "bo@x.com" } }, undefined],
  ["salesforce", { SALESFORCE_WHO_AM_I: { instanceUrl: "https://x" } }, undefined],
  ["webflow", { WEBFLOW_GET_TOKEN_AUTHORIZED_BY: { email: "ana@fernway.com" }, WEBFLOW_LIST_WEBFLOW_SITES: { sites: [{ displayName: "Main" }, { shortName: "blog" }, {}] } }, undefined],
  ["webflow", { WEBFLOW_GET_TOKEN_AUTHORIZED_BY: { firstName: "Ana", lastName: "Diaz" } }, undefined],
  ["webflow", { WEBFLOW_LIST_WEBFLOW_SITES: [] }, undefined],
  ["webflow", {}, undefined],
];
const who = [{ label: "Connected as a", hover: "h", for: "x", ok: true }, { label: "Connected as a", for: null, ok: false }, { label: "" }, null, { label: 5 }, "x"];
const out = {
  me: me.map((m) => ({ in: m, out: L.parseMe(m) })),
  orgs: orgs.map((o) => ({ in: o, out: L.parseOrg(o) })),
  readers: await Promise.all(cases.map(async ([tool, run, ask]) => ({ tool, run, ask: ask === undefined ? "THROW" : ask, got: await reader(tool, run, ask) }))),
  publicWho: who.map((w) => ({ in: w, out: W.publicWho(w) })),
};
writeFileSync(process.argv[2]!, JSON.stringify(out, null, 1));
