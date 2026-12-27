// Run by contracts/edge/run.sh.
// Same requests to the TypeScript Worker (3870) and the Rust Worker (3871); compares status, headers that matter, body,
// and what the app received. Random cookie ids are normalised; a fresh-visitor holdout pick may land on either file.
import { readFileSync, writeFileSync } from "node:fs";
const LOG = process.argv[2];
const T = "abcdef12.tok123456";
const cases = [];
const add = (name, host, path, o = {}) => cases.push({ name, host, path, ...o });
const G = "go.acme.com", PH = "pages.own.test";
add("ping via path", PH, "/lp-site/go.acme.com/_lp/ping");
add("ping on subdomain (no)", G, "/_lp/ping");
add("bad host", "localhost", "/plain");
add("bad host via path", PH, "/lp-site/x/plain");
add("plain", G, "/plain"); add("plain trailing slash", G, "/plain/"); add("plain deeper path", G, "//plain/x/y");
add("plain HEAD", G, "/plain", { method: "HEAD" });
add("missing slug", G, "/nope"); add("bad slug", G, "/Bad_Slug"); add("root", G, "/");
add("long slug", G, "/" + "a".repeat(81));
add("sitemap", G, "/sitemap.xml"); add("sitemap missing", "www.beta.io", "/sitemap.xml");
add("robots default", G, "/robots.txt"); add("robots own", "www.beta.io", "/robots.txt");
add("robots via path → page lookup", PH, "/lp-site/www.beta.io/robots.txt");
add("sitemap via path", PH, "/lp-site/go.acme.com/sitemap.xml");
add("sitemap POST", G, "/sitemap.xml", { method: "POST", body: "x=1" });
add("moved", G, "/old?utm_source=x&b=2"); add("moved no query", G, "/old"); add("moved bare ?", G, "/old?");
add("evil moved ignored", G, "/evil");
add("bad routes json", G, "/bad");
add("utm linkedin, cookie in", G, "/aud?utm_source=LINKEDIN", { cookie: "lpvid=abcdefgh123" });
add("utm linkedin, other cookie", G, "/aud?utm_source=linkedin", { cookie: "x=1; lpvid=zzzzzzzzzzzz" });
for (const id of ["aaaaaa", "bbbbbbbb", "cccccc1", "visitor-42", "Q_r-9xYz", "0123456789abcdefghijklmnopqrstuvwxyz0123456789"]) add(`holdout bucket ${id}`, G, "/aud?utm_source=LinkedIn", { cookie: `lpvid=${id}` });
add("utm linkedin, new visitor", G, "/aud?utm_source=LinkedIn", { fresh: true });
add("country US", G, "/aud", { cc: "US", cookie: "lpvid=abcdefgh123" });
add("country XX", G, "/aud", { cc: "XX" }); add("country lower", G, "/aud", { cc: "us" });
add("campaign", G, "/aud?utm_campaign=q1%20push", { cookie: "lpvid=abcdefgh123" });
add("forced v", G, "/aud?v=ver_us&utm_source=linkedin", { cookie: "lpvid=abcdefgh123" });
add("forced unknown v", G, "/aud?v=nope"); add("empty v", G, "/aud?v=&utm_campaign=Q1+Push", { cookie: "lpvid=abcdefgh123" });
add("no match base", G, "/aud?utm_source=google");
add("company link", G, `/aud?a=${T}`); add("company link + sent", G, `/aud?a=${T}&sent=1`);
add("forged link", G, "/aud?a=abcdef12.wrongtoken"); add("bad link shape", G, "/aud?a=x.y");
add("held file missing → default", G, "/aud?v=ver_us", { cookie: "lpvid=aaaaaa" });
add("no file field", G, "/nofile?utm_source=x");
add("country route, base", G, "/cty"); add("country route DE", G, "/cty", { cc: "DE" });
add("prefix page", G, "/pre"); add("sent", G, "/form?sent=1"); add("error", G, "/form?error=1");
add("sent no form", G, "/plain?sent=1"); add("sent+error", G, "/form?sent&error");
add("ebook sent", G, "/ebook?sent=1");
add("ebook path", G, "/a/pub1/ed1?t=abc"); add("ebook path POST", G, "/a/pub1/ed1", { method: "POST", body: "x" });
add("ebook bad", G, "/a/p/ed1");
add("PUT", G, "/plain", { method: "PUT" }); add("DELETE missing", G, "/nope", { method: "DELETE" });
add("form post", G, "/form", { method: "POST", body: "email=a%40b.com&v=ver_li" });
add("form post token", G, "/aud", { method: "POST", body: `email=x&a=${T}&v=ver_li` });
add("form post v base", G, "/aud", { method: "POST", body: "email=x&v=base" });
add("form post company v", G, "/aud", { method: "POST", body: "email=x&v=company:1" });
add("form post fails", G, "/fail", { method: "POST", body: "email=x" });
add("form post prefix", G, "/pre", { method: "POST", body: "email=x&v=ver_q" });
add("form post via path", PH, "/lp-site/www.beta.io/home", { method: "POST", body: "n=é😀&v=ok-1" });
add("form post big", G, "/form", { method: "POST", body: "email=x&note=" + "é".repeat(25000) });
add("form post moved", G, "/old", { method: "POST", body: "email=x" });
add("unicode path", G, "/caf%C3%A9");
add("big page with é and emoji", G, "/big"); add("big page sent", G, "/big?sent=1");
add("own robots (direct host)", G, "/robots.txt");
add("form post bad utf8", G, "/form", { method: "POST", body: new Uint8Array([101, 61, 0xff, 0xfe, 38, 118, 61, 0xc3]) });
add("page with bad utf8", G, "/badutf?sent=1");

// wrangler dev ignores the Host header (the Worker sees 127.0.0.1, which is PAGES_HOST here): every go.acme.com case
// runs directly (as host 127.0.0.1, seeded the same) and through /lp-site/go.acme.com; other hosts only through the path.
const all = [];
for (const c of cases) {
  if (c.host === G) { all.push({ ...c, name: c.name + " [direct]" }); all.push({ ...c, name: c.name + " [path]", path: "/lp-site/go.acme.com" + c.path }); }
  else if (c.host === PH || c.host === "localhost") all.push(c);
  else all.push({ ...c, path: `/lp-site/${c.host}` + c.path });
}
cases.length = 0; cases.push(...all);
const keep = ["content-type", "cache-control", "location", "x-robots-tag", "x-content-type-options", "referrer-policy", "x-from"];
async function run(port) {
  const out = [];
  writeFileSync(LOG, "");
  for (const c of cases) {
    const h = { host: c.host };
    if (c.cookie) h.cookie = c.cookie;
    if (c.cc) h["cf-ipcountry"] = c.cc;
    if (c.body) h["content-type"] = "application/x-www-form-urlencoded";
    const r = await fetch(`http://127.0.0.1:${port}${c.path}`, { method: c.method ?? "GET", headers: h, body: c.body, redirect: "manual" });
    let body = await r.text();
    const hd = {}; for (const k of keep) if (r.headers.get(k) != null) hd[k] = r.headers.get(k);
    const sc = r.headers.get("set-cookie");
    if (sc) hd["set-cookie"] = sc.replace(/lpvid=[\w-]{12}(?=;)/, "lpvid=<id>");
    if (c.fresh) body = body.replace(/aud (linkedin|held li)/, "aud <li or held>");
    out.push({ name: c.name, status: r.status, hd, body });
  }
  const app = readFileSync(LOG, "utf8").trim().split("\n").filter(Boolean);
  return { out, app };
}
const a = await run(3870), b = await run(3871);
let same = 0; const diffs = [];
a.out.forEach((x, i) => { const y = b.out[i]; if (JSON.stringify(x) === JSON.stringify(y)) same++; else diffs.push({ ts: x, rs: y }); });
const appSame = JSON.stringify(a.app) === JSON.stringify(b.app);
console.log(`${same}/${cases.length} answers the same; app received the same: ${appSame} (${a.app.length} vs ${b.app.length} calls)`);
for (const d of diffs) console.log(JSON.stringify(d, null, 1).slice(0, 1500));
writeFileSync(LOG + ".ts", a.app.join("\n")); writeFileSync(LOG + ".rs", b.app.join("\n"));
if (!appSame) a.app.forEach((l, i) => { if (l !== b.app[i]) console.log("APP ts", l.slice(0, 300), "\nAPP rs", (b.app[i] ?? "").slice(0, 300)); });
