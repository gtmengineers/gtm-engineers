// Node's Warmly visitor provider (pipeline/abm/providers/warmly.ts) on a fake Warmly: what each answer becomes, and the
// refusals. For crates/areas/src/abm/providers.rs tests. fetch is replaced; nothing calls out.
// Run from .pa-ref: PROVIDER_MODE=mock npx tsx <this file> <out.json>
import { writeFileSync } from "node:fs";
const { warmly } = await import(process.cwd() + "/pipeline/abm/providers/warmly.ts");
const since = new Date("2026-12-20T00:00:00.000Z");
const answers: any[] = [
  { status: "completed", output: { success: true, accounts: [
    { company: { domain: "acme.com", name: "Acme" }, lastSeen: "2026-12-21T10:00:00Z", pageVisits: ["/pricing", { url: "https://acme-site.com/x" }, { path: "demo" }, ""] },
    { account: { website: "https://beta.io/about", companyName: "Beta" }, last_seen: "2026-12-21T11:00:00Z", pages: [{ page: "/blog" }] },
    { domain: "old.com", lastSeen: "2026-12-01T00:00:00Z" },
    { company: { name: "No domain" }, lastSeen: "2026-12-21T00:00:00Z" },
  ] } },
  { status: "done", output: { data: { accounts: [{ companyDomain: "gamma.dev", seenAt: "2026-12-22T09:30:00.000Z" }] } } },
  { status: "done", output: [{ domain: "delta.co", "Seen At": "2026-12-21" }] },
  { status: "failed", output: { success: false, error: "Organization not found" } },
  { status: "completed", output: { success: false } },
];
const out: any[] = [];
for (const a of answers) {
  (globalThis as any).fetch = async () => new Response(JSON.stringify(a), { status: 202, headers: { "content-type": "application/json" } });
  try { out.push({ answer: a, found: await warmly.poll({ apiKey: "k", organization: "o" }, since) }); }
  catch (e: any) { out.push({ answer: a, error: e.message, status: e.status }); }
}
for (const status of [401, 429, 500]) {
  (globalThis as any).fetch = async () => new Response("{}", { status });
  try { await warmly.check({ apiKey: "k", organization: "o" }); out.push({ http: status, ok: true }); }
  catch (e: any) { out.push({ http: status, error: e.message, status: e.status }); }
}
writeFileSync(process.argv[2]!, JSON.stringify({ since: since.toISOString(), cases: out }, null, 1));
