// Node's website tag and personalised-page helpers on fixed inputs, for crates/areas/tests/abm_tag_vectors.rs.
import { writeFileSync } from "node:fs";
import { createHmac } from "node:crypto";
const SECRET = "test-secret-0123456789abcdef";
process.env.ABM_TAG_SECRET = SECRET;
const T = await import(process.cwd() + "/pipeline/abm/tag.ts");
const L = await import(process.cwd() + "/pipeline/abm/tag-loader.ts");
const E = await import(process.cwd() + "/pipeline/abm-lp/editor-js.ts");
const S = await import(process.cwd() + "/pipeline/abm-lp/site.ts");
const P = await import(process.cwd() + "/pipeline/abm/pages.ts");

const secrets: any[] = [];
for (const [s, db] of [[SECRET, undefined], [undefined, "postgres://u:p@h/db"], [undefined, undefined], ["short", "postgres://x"], ["", ""]] as const) {
  if (s === undefined) delete process.env.ABM_TAG_SECRET; else process.env.ABM_TAG_SECRET = s;
  if (db === undefined) delete process.env.DATABASE_URL; else process.env.DATABASE_URL = db;
  secrets.push({ env: s ?? null, db: db ?? null, out: T.secret() });
}
process.env.ABM_TAG_SECRET = SECRET; delete process.env.DATABASE_URL;

const CO = "7d6c1b7e-1f1a-4b55-9a51-3c2f0b0c1d2e";
const ips = [["203.0.113.9", CO, "2026-12-18"], ["none", CO, "2026-01-01"], ["2001:db8::1", "other", "2026-12-31"], ["", CO, "2026-12-18"]].map(([ip, c, d]) => ({ ip, company: c, day: d, out: T.ipHash(ip!, c!, d) }));
const tokens = ["AbCdEf123456", "xyz-_xyz-_00", "short1"].map((id) => {
  const sig = createHmac("sha256", SECRET).update(`tok|${CO}|${id}`).digest("base64url").slice(0, 16);
  const tok = `${id}.${sig}`;
  if (T.signedTokenId(CO, tok) !== id) throw new Error("sign formula differs");
  return { id, company: CO, token: tok, otherCompany: T.signedTokenId("other", tok) };
});
const NOW = Date.parse("2026-12-18T10:00:00.000Z");
const et = E && S.editToken(CO, "lp_page1", NOW);
const edit = {
  token: et, now: NOW,
  reads: [et, et + "x", et.replace(/^./, "Z"), "", "abc", "abc.def", et + ".more", "!!!." + et.split(".")[1]].map((t) => ({ t, now: NOW, out: S.readEditToken(t, NOW) }))
    .concat([{ t: et, now: NOW + 7200_000, out: S.readEditToken(et, NOW + 7200_000) }, { t: et, now: NOW + 7199_000, out: S.readEditToken(et, NOW + 7199_000) }]),
};
const loaders = [
  { k: "gtme_abcdefgh12345678", o: "http://localhost:3300", p: false, w: false, t: 400 },
  { k: "gtme_abcdefgh12345678", o: "https://app.example.com", p: true, w: true, t: 400, m: [{ p: "/pricing", s: ["#hero h1", ".x > p:nth-of-type(2)"] }, { p: "/", s: ["main a$&b"], i: true }] },
  { k: "gtme_x$'y", o: "https://ünï.example/$$", p: true, w: false, t: 400 },
].map((cfg) => ({ cfg, out: L.loaderFor(cfg as any) }));
const editors = [{ o: "http://localhost:3300", t: et }, { o: "https://ä.example", t: "a.b.$&c.$`" }].map((cfg) => ({ cfg, out: E.editorFor(cfg) }));
const ua = [null, "", "short ua", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120 Safari/537.36", "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)", "Mozilla/5.0 HeadlessChrome/120.0.0.0 Safari/537.36", "python-requests/2.31.0 something long", "Mozilla/5.0 (X11; Linux x86_64) Java/1.8 thing"].map((u) => ({ ua: u, out: T.isBotUa(u) }));
const regions = [{}, { "cf-ipcountry": "DE" }, { "cf-ipcountry": "us" }, { "cf-ipcountry": "XX" }, { "x-vercel-ip-country": "GB" }, { "cf-ipcountry": "", "x-country-code": "FR" }, { "x-country-code": " fr " }, { "cf-ipcountry": "USA" }].map((h) => ({ h, out: T.regionOf(new Headers(h)) }));
const tag = (domains: string[]) => ({ companyId: CO, key: "gtme_x", domains, consent: "eu_uk", personalize: true, installedAt: null, lastSeenAt: null, lastSeenUrl: null, check: null, identify: false });
const origins = [["https://acme.com", ["acme.com"]], ["https://www.acme.com", ["acme.com"]], ["https://shop.acme.com:8443", ["acme.com"]], ["https://evilacme.com", ["acme.com"]], ["ftp://acme.com", ["acme.com"]], [null, ["acme.com"]], ["null", ["acme.com"]], ["http://ACME.com", ["acme.com"]], ["https://acme.com.evil.io", ["acme.com"]], ["https://www.acme.com", ["www.acme.com"]], ["https://acme.com", []]]
  .map(([o, d]) => ({ origin: o, domains: d, out: T.originAllowed(tag(d as string[]) as any, o as any) }));
const domains = ["acme.com", " https://www.Acme.com/x?y ", "WWW.acme.co.uk", "", "http://", "acme", "a b.com", "xn--bcher-kva.ch", "bücher.ch", "acme.com:8080", "user@acme.com", "https://sub.acme.io/path"].map((d) => ({ in: d, out: T.normDomain(d) }));
const beacons = [
  "", "{", "[]", "null", '{"k":"gtme_a","j":1,"s":"abcd","x":1}', '{"k":"gtme_a","j":"1","s":"abcd","x":1}', '{"k":"gtme_a","j":1,"s":"ABCD","x":1}', '{"k":"gtme_a","j":1,"s":"abcd","x":0}',
  '{"k":"gtme_a","j":1,"s":"abcd","x":"12"}', '{"k":"gtme_a","j":1.0,"s":"abcd1234","x":[5],"p":"/pricing","u":"https://acme.com/pricing?a=1","r":"google.com","a":"tok.sig","c":1,"v":"pv_1","m":{"source":"li","medium":5,"campaign":"' + "c".repeat(150) + '","zz":"no"},"t":"title"}',
  '{"k":"gtme_a","j":1,"s":"abcd","x":1,"p":"nope","c":0,"m":[1]}', '{"k":"gtme_a","j":1,"s":"abcd","x":1,"c":true,"a":5,"u":7}', '{"k":5,"j":1,"s":"abcd","x":1}', '{"k":"gtme_a","j":1,"s":"abcd","x":true,"p":"/' + "é".repeat(400) + '"}',
  "x".repeat(4001),
].map((raw) => ({ raw, out: T.parseBeacon(raw) ?? null }));
const brain = { company: "Fernway", site: "fernway.com", offerings: [], buyers: "", facts: ["Cuts review time by 40%", "Used by 1,200 teams"], voice: "",
  proof: [{ id: "p1", fact: "Acme saved 30 hours a week", type: "case study", topics: ["logistics"], source: "acme-story.pdf" }, { id: "p2", fact: "Great tool", type: "quote", topics: [], source: "" }, { id: "p3", fact: "Fintech firm cut costs 12%", type: "number", topics: ["Fintech"], source: "https://www.x.com/y" }, { id: "p4", fact: "Not ranked", type: "other", topics: [], source: "" }],
  competitors: ["www.contractly.com", "ab.io", "ironclad.com"] };
const checks = [
  { swaps: {}, proofId: null, competitorOk: false },
  { swaps: { h1: "  ", case: { title: "x", quote: "y" } }, proofId: "p1", competitorOk: false },
  { swaps: { h1: "Faster than Contractly — 40% less review", sub: "Join 1,200 teams, 3x faster.", cta: { text: "Book a demo" }, case: { title: "a", quote: "b" } }, proofId: "p1", competitorOk: false },
  { swaps: { h1: "Ironclad users switch", case: { title: "a", quote: "b" } }, proofId: "gone", competitorOk: true },
  { swaps: { h1: "Ab testing for 99.5% uptime, 2,000.", case: { title: "a", quote: "b" } }, proofId: "p2", competitorOk: false },
].map((v) => ({ v, out: P.checkVersion(v as any, brain as any) }));
const picks = ["", "logistics", "fintech", "LOGISTICS", "retail"].map((ind) => ({ industry: ind, out: P.pickProof(brain.proof as any, ind) }));
const braces = ["Hi {{company.name|there}}, welcome", "{{company.name}} rocks", "plain", "x {stray} y {{ you.name | Fernway }} .", "{{bad tag}} ok"].map((s) => ({ in: s, out: S.noBraces(s, {}) }));
writeFileSync(process.argv[2]!, JSON.stringify({ secret: SECRET, company: CO, secrets, ips, tokens, edit, loaders, noop: L.LOADER_NOOP, editors, ua, regions, origins, domains, beacons, brain, checks, picks, braces }, null, 1));
console.log("ok");
process.exit(0);
