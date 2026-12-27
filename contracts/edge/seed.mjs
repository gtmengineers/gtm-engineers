// Test pages for the edge check: writes files + list.tsv (R2 key → file) into the folder given. Each go.acme.com page
// is also stored for 127.0.0.1 (wrangler dev shows every request as that host).
import { writeFileSync, mkdirSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";
const out = process.argv[2]; mkdirSync(out, { recursive: true });
const sha = (t) => createHash("sha256").update(t).digest("hex").slice(0, 40);
const H = "go.acme.com", P = (s, f) => `lp-sites/${H}/${s}/${f}`;
const page = (n, form) => `<!doctype html><html><body><main><h1>${n}</h1>${form ? '<!--lp-form--><form method="post"><input name="email"></form><!--/lp-form-->' : ""}</main></body></html>`;
const files = {
  [P("plain", "default.html")]: page("plain base", false),
  [P("form", "default.html")]: page("form base", true),
  [P("ebook", "default.html")]: page("ebook base", true) + '<template id="lp-sent"><p>Your copy: <a href="/a/pub1/ed1?t=x">$& read</a></p></template>',
  [P("aud", "routes.json")]: JSON.stringify({ v: 1, pageId: "pg_aud", stamp: "s1", holdout: 30, versions: [
    { id: "ver_li", file: "va", held: "ha", audience: { match: "all", rules: [{ field: "utm_source", values: ["LinkedIn"] }] } },
    { id: "ver_us", file: "vb", held: "hb", audience: { match: "any", rules: [{ field: "industry", values: ["saas"] }, { match: "all", rules: [{ field: "country", values: ["usa"] }] }] } },
    { id: "ver_camp", file: "vc", held: "hc", audience: { match: "all", rules: [{ field: "utm_campaign", values: ["Q1 Push"] }] } }] }),
  [P("aud", "default.html")]: page("aud base", true), [P("aud", "va.html")]: page("aud linkedin", true), [P("aud", "ha.html")]: page("aud held li", true),
  [P("aud", "vb.html")]: page("aud us", true), [P("aud", "vc.html")]: page("aud campaign", true),
  [P("aud", sha("abcdef12.tok123456") + ".html")]: page("aud for Acme Corp", true),
  [P("old", "routes.json")]: JSON.stringify({ v: 1, moved: "/aud" }),
  [P("evil", "routes.json")]: JSON.stringify({ moved: "https://evil.example" }), [P("evil", "default.html")]: page("evil base", false),
  [P("bad", "routes.json")]: "{not json", [P("bad", "default.html")]: page("bad base", false),
  [P("pre", "routes.json")]: JSON.stringify({ v: 1, pageId: "pg_pre", stamp: "s", holdout: 0, prefix: "/resources", versions: [] }),
  [P("pre", "default.html")]: page("pre base", true),
  [P("nofile", "routes.json")]: JSON.stringify({ v: 1, pageId: "pg_nf", stamp: "s", holdout: 0, versions: [{ id: "ver_x", audience: { match: "all", rules: [{ field: "utm_source", values: ["x"] }] } }] }),
  [P("nofile", "default.html")]: page("nofile base", false),
  [P("cty", "routes.json")]: JSON.stringify({ v: 1, pageId: "pg_c", stamp: "s", holdout: 0, versions: [{ id: "ver_de", file: "vde", held: "hde", audience: { match: "all", rules: [{ field: "country", values: ["DE"] }] } }] }),
  [P("cty", "default.html")]: page("cty base", false), [P("cty", "vde.html")]: page("cty de", false),
  [P("fail", "default.html")]: page("fail base", true),
  [P("big", "default.html")]: "<!doctype html><main><h1>big</h1><!--lp-form-->F<!--/lp-form-->" + "<p>Ünïcödé 😀 é</p>".repeat(9000) + "</main>",
  [P("badutf", "default.html")]: Buffer.from([...Buffer.from("<main>bad "), 0xff, 0xfe, ...Buffer.from(" utf8<!--lp-form-->F<!--/lp-form--></main>")]),
  [`lp-sites/${H}/sitemap.xml`]: '<?xml version="1.0"?><urlset><url><loc>https://go.acme.com/aud</loc></url></urlset>',
  "lp-sites/www.beta.io/robots.txt": "User-agent: *\nDisallow: /x\n",
  "lp-sites/127.0.0.1/robots.txt": "User-agent: *\nDisallow: /direct\n",
  "lp-sites/www.beta.io/home/default.html": page("beta home", true),
};
const list = []; let i = 0;
for (const [k, v] of Object.entries(files)) {
  const f = join(out, `f${i++}`); writeFileSync(f, v); list.push(`${k}\t${f}`);
  if (k.startsWith(`lp-sites/${H}/`)) list.push(`${k.replace(`lp-sites/${H}/`, "lp-sites/127.0.0.1/")}\t${f}`);
}
writeFileSync(join(out, "list.tsv"), list.join("\n") + "\n");
console.log(`${list.length} objects`);
