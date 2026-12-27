// Node's warehouse helpers on fixed inputs, for crates/areas/tests/wh_vectors.rs.
import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
const S = await import(process.cwd() + "/pipeline/wh/store.ts");
const C = await import(process.cwd() + "/pipeline/wh/contracts.ts");
const M = await import(process.cwd() + "/pipeline/wh/metrics.ts");
const H = await import(process.cwd() + "/pipeline/wh/connectors/hubspot.ts");
// sync.ts keeps plain() private: take its own text.
const src = readFileSync(process.cwd() + "/pipeline/wh/sync.ts", "utf8");
const body = src.slice(src.indexOf("function plain(e: unknown): string {"), src.indexOf("/** Daily safety net"));
const plain = new Function(body.replace("function plain(e: unknown): string {", "return function plain(e) {").replace(/\(e as Error\)/g, "e") + "")();
const dims = [{}, { page: "/vapt", query: "vapt services" }, { query: "vapt services", page: "/vapt" }, { page: "" }, { page: "(not set)" }, { campaign: "123", account: "9" },
  { ad: "1", adset: "", campaign: "c" }, { query: "café “quotes” 😀", n: 5 }, { period: "month" }, { channel: "Organic Search" }, { a: null, b: "x" }];
const datas = [{ stage: "won" }, { id: 1, n: 1.5, s: "ü", a: [1, 2.0, null], o: { z: 1, a: 2 } }, [], "x", 3.0, { big: 1e21, small: 1e-7 }];
const errs = ["Request failed: 401 Unauthorized", "Bearer abc.def failed", "{\"message\":\"Quota exceeded for this property\"}", "<!DOCTYPE html><html>", "403 Forbidden", "permission denied",
  "fetch failed", "ETIMEDOUT", "invalid_grant", "token expired", "Connect Search Console first", "sk-abc123 leaked", "x".repeat(300), "Reconnect Search Console", "No Search Console property matches acme.com · pick one on Connections",
  "{\"error\":{\"message\":\"ab\"}}", "something else", "403 no permission · {\"error\":\"nope\"}"];
// enableSource's history start (setUTCMonth then the 1st), at fixed dates.
const hist = ["2026-12-18T10:00:00Z", "2026-12-31T10:00:00Z", "2026-03-31T00:00:00Z", "2026-05-31T23:59:00Z", "2024-02-29T00:00:00Z", "2026-01-15T00:00:00Z"].flatMap((at) => [0, 6, 16, 24].map((months) => {
  const from = new Date(at); from.setUTCMonth(from.getUTCMonth() - months); from.setUTCDate(1);
  return { at, months, out: from.toISOString().slice(0, 10) };
}));
const doms = ["acme.com", "https://www.Acme.com/x", " www.corvanelabs.com ", "", "http://sub.acme.io:8080/a", "not a url", "ACME.CO.UK", null, 42];
const out = {
  dims: dims.map((d) => ({ in: d, key: S.dimsKey(d as any) })),
  hash: datas.map((d) => ({ in: d, out: require_hash(d) })),
  plain: errs.map((e) => ({ in: e, out: plain(new Error(e)) })),
  hist,
  windows: [1, 7, 30, 365].map((days) => ({ days, today: "2026-12-18", out: M.windows(days, new Date("2026-12-18T15:00:00Z")) })),
  domains: doms.map((d) => ({ in: d, out: H.domainOf(d) })),
  contracts: C.CONTRACTS,
  odcs: C.CONTRACTS.map((t: any) => C.odcs(t)),
};
function require_hash(d: unknown) { return createHash("sha1").update(JSON.stringify(d)).digest("hex"); }
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
