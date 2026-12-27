// lib/lp-publish-check.ts for crates/lp_render/src/publish_check.rs: the sample corpus it builds (src/publish_check.json)
// and publishCheck on every design's page plus edited ones (vectors/publish_check.json).
// Run from .pa-ref (absolute path to this file): env -i PATH="$PATH" HOME=… node_modules/.bin/tsx <this> <crate dir>
import { writeFileSync } from "node:fs";
const L = await import(process.cwd() + "/lib/lp.ts");
const D = await import(process.cwd() + "/lib/lp-designs.ts");
const E = await import(process.cwd() + "/lib/lp-edit.ts");
const S = await import(process.cwd() + "/lib/lp-samples.ts");
const C = await import(process.cwd() + "/lib/lp-publish-check.ts");
const out = process.argv[2]!;
// The corpus, built exactly as build() in lp-publish-check.ts (kept in step by the vectors below).
const SKIP = new Set(["link", "link2", "image", "illo", "video", "theme", "look", "colors", "mock", "bg", "fields", "button", "button2", "form_title",
  "legal", "legal_links", "rows", "shot_title", "edition", "length", "partner"]);
const PROOF: Record<string, string[]> = {
  hero: ["logos", "kpis", "stats"], logos: ["names", "quote", "who"], case: ["title", "body", "metric", "quote", "who", "stats", "before", "after", "cases"],
  quote: ["quote", "who", "items"], numbers: ["items"], speakers: ["items", "when"], pricing: ["plans"],
};
const CLAIM = /%|\$|\d[\d,]*\+|\b\d+(\.\d+)?x\b|\btimes\b|\btwice\b|\bSOC 2\b|\bISO \d|\bHIPAA\b|\b20\d\d\b/i;
const norm = (t: string) => t.replace(/\{\{[^}]*\}\}/g, "{}").replace(/\s+/g, " ").trim().toLowerCase();
const Y = "\u0001", O = "\u0002", B = "\u0003";
const esc = (t: string) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const exact: Record<string, string> = {}; const loose: string[] = []; const names = new Set<string>(); const firms = new Set<string>(S.FIRMS);
const add = (kind: string, key: string, value: string) => {
  if (SKIP.has(key) || !value) return;
  const proof = PROOF[kind]?.includes(key);
  for (const l of L.lines(value)) {
    const who = l.split(" | ").find((c: string) => / · /.test(c)) ?? (kind === "speakers" ? l : "");
    const m = who.match(/^([A-Z][a-z]+ [A-Z][a-z]+)\s*(?:·|\|)/); if (m) names.add(m[1]!);
    const co = who.match(/, ([A-Z][\w&’' ]+)$/); if (co) firms.add(co[1]!.trim());
    if (!proof && !CLAIM.test(l)) continue;
    const n = norm(l); if (n.length < 3) continue;
    if (/[\u0001-\u0003]/.test(n)) loose.push(`^${esc(n).replace(/[\u0001-\u0003]/g, ".+?")}$`); else if (!(n in exact)) exact[n] = kind;
  }
};
const topicOf = (k: string) => (S.topicOf ? S.topicOf(k) : S.TOPICS[k]);
for (const d of D.DESIGNS) for (const s of d.build({ you: Y, offer: O, buyer: B }, topicOf(d.topic)).sections) for (const [k, v] of Object.entries(s.f)) add(s.kind, k, v as string);
for (const kind of Object.keys(L.FIELDS)) for (const [k, v] of Object.entries(E.sampleFields(kind, Y))) add(kind, k, v as string);
for (const t of Object.values(S.TOPICS) as any[]) { add("numbers", "items", t.stats); add("quote", "items", t.quotes); add("speakers", "items", t.people); add("case", "who", t.story.who); firms.add(t.story.co); }
const byLen = (xs: Iterable<string>) => [...xs].sort((a, b) => b.length - a.length);
writeFileSync(out + "/src/publish_check.json", JSON.stringify({ exact, loose: [...new Set(loose)], names: byLen(names), firms: byLen(firms) }, null, 0) + "\n");

// Vectors: every design's page, then each with its sample words replaced, plus a few hand-made pages.
const cases: { page: unknown; out: unknown; line: string }[] = [];
const push = (page: any) => { const o = C.publishCheck(page); cases.push({ page, out: o, line: o.length ? C.problemLine(o) : "" }); };
const seed = { you: "Fernway", offer: "Contract management", buyer: "Head of Ops", customers: [] };
for (const d of D.DESIGNS) {
  const p = D.fromDesign(d.key, seed, new Date(0));
  push({ sections: p.sections });
  push({ sections: p.sections.map((s: any, i: number) => (i % 2 ? s : { ...s, hidden: true })) });
  push({ sections: p.sections.map((s: any) => ({ ...s, f: Object.fromEntries(Object.entries(s.f).map(([k, v]) => [k, SKIP.has(k) ? v : `Our own words ${k}`])) })) });
}
for (const kind of Object.keys(L.FIELDS)) push({ sections: [{ id: "s1", kind, f: E.sampleFields(kind, "Acme") }] });
const own = { id: "h", kind: "hero", f: { headline: "Contracts that renew on time", sub: "One list, one owner, for {{company.name|you}}", kpis: "60% | Faster review" } };
push({ sections: [own] });
push({ sections: [own], sample: true });
push({ sections: [own], site: { host: "x" } });
push({ sections: [{ ...own, f: { headline: "[Customer 1] loves it", sub: "Your company does it", social: "https://x.com/example" } }] });
push({ sections: [{ id: "n", kind: "nav", f: { links: "Home | /", social: "https://linkedin.com/company/example" } }] });
push({ sections: [own, { id: "q", kind: "quote", f: { title: "Teams", items: "Great | Sarah Chen · VP Operations, Northwind" } }] });
push({ sections: [own], versions: [
  { id: "v1", name: "Banks", status: "live", overrides: { h: { fields: { headline: "[Bank] saves 40%" } } } },
  { id: "v2", name: "Draft", status: "draft", overrides: { h: { fields: { headline: "[Bank] saves 40%" } } } },
  { id: "v3", name: "Hid", status: "live", overrides: { h: { hidden: true, fields: { headline: "[Bank] saves 40%" } } } },
] });
writeFileSync(out + "/vectors/publish_check.json", JSON.stringify({ cases }, null, 0) + "\n");
console.log(cases.length, "cases;", Object.keys(exact).length, "exact,", loose.length, "loose,", names.size, "names,", firms.size, "firms");
