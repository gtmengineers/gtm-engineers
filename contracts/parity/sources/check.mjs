// Settings › Where data comes from (/api/b/data-sources; step 5): the view for each role and signed out,
// picking sources, the Cloudflare account, and every refusal that happens before a free check. The DataForSEO login
// and Crawl4AI checks that would reach outside are left out: the app's DataForSEO address can't be pointed at a stub
// without changing it, so only their refusals that happen first are pressed (Rust's tests check the rest against a
// local stub). Crawl4AI addresses here are all refused by the address rules before any connection (no DNS either).
export const people = { e: "editor-src@example.com", v: "viewer-src@example.com" };
export const kinds = ["none"];
const P = "/api/b/data-sources";
const get = (who) => [who, P, undefined, undefined, "GET"];
const post = (b) => ["o", P, b];
export const presses = () => [
  get("o"),
  get("v"),
  get("e"),
  get("x"),
  ["e", P, { kind: "pages", source: "firecrawl" }],
  ["v", P, { kind: "pages", source: "firecrawl" }],
  ["x", P, { kind: "pages", source: "firecrawl" }],
  post({ kind: "pages", source: "firecrawl" }),
  post({ kind: "seo", source: "firecrawl" }),
  post({ kind: "seo", source: "crawl4ai" }),
  post({ kind: "toString", source: "treg" }),
  post({ kind: "__proto__", source: "treg" }),
  post({ kind: "nope", source: "treg" }),
  post({ kind: ["search"], source: "dataforseo" }),
  post({ kind: "ai", source: 5 }),
  post({ kind: "ai", source: "" }),
  post({ kind: "", source: "dataforseo" }),
  post({}),
  post("null"),
  post("not json"),
  post("[1,2]"),
  post({ cloudflareAccount: "nope" }),
  post({ cloudflareAccount: "0123456789abcdef0123456789abcdeg" }),
  post({ cloudflareAccount: " 0123456789ABCDEF0123456789abcdef ", kind: "pages", source: "cloudflare" }),
  post({ cloudflareAccount: 12 }),
  post({ dataforseo: "nocolon" }),
  post({ dataforseo: ":password" }),
  post({ dataforseo: "me@x.com:abc" }),
  post({ dataforseo: "me @x.com:password" }),
  post({ dataforseo: "   " }),
  post({ dataforseo: 5, kind: "ai", source: "dataforseo" }),
  post({ crawl4aiUrl: "ftp://x.example" }),
  post({ crawl4aiUrl: "localhost:11235" }),
  post({ crawl4aiUrl: "" }),
  post({ crawl4aiUrl: "http://127.0.0.1:11235/" }),
  post({ crawl4aiUrl: "http://localhost:11235" }),
  post({ crawl4aiUrl: "http://203.0.113.9:8080//" }),
  post({ crawl4aiUrl: "http://user:pw@8.8.8.8" }),
  post({ crawl4aiUrl: "http://[::1]:11235" }),
  post({ crawl4aiUrl: "http://db.internal:11235" }),
  post({ kind: "pages", source: "treg" }),
  get("o"),
];
export const tables = {
  secrets: `select name, value ~ '^[A-Za-z0-9_-]{16}\\.[A-Za-z0-9_-]{22}\\.[A-Za-z0-9_-]+$' as sealed, length(value) > 0 as filled from client_secrets where workspace_id = '$C' order by name`,
};
