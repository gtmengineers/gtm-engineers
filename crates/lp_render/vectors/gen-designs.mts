// Compiles lib/lp-designs.ts + lib/lp-samples.ts into src/designs_data.json and src/designs_samples.json for designs.rs.
// Each design is run through fromDesign with marker seeds, so the data holds the full page (design sections plus the
// type's recipe sections) with the seed's slots as ⟦YOU⟧, ⟦OFFER:lower⟧, ⟦customers⟧ …, and, where a slot falls back
// when the seed field is empty, the fallback words under `if_empty`.
// Run from .pa-ref (this file by absolute path): node_modules/.bin/tsx <this> <crate src dir>
import { writeFileSync } from "node:fs";
const D = await import(process.cwd() + "/lib/lp-designs.ts");
const S = await import(process.cwd() + "/lib/lp-samples.ts");
const out = process.argv[2]!;
const M = (n: string) => `\uE000${n}\uE001`;
const CUST = Array.from({ length: 10 }, (_, i) => M(`C${i}`));
const FIELDS = ["YOU", "OFFER", "BUYER", "PROOFTITLE", "PROOFBODY", "customers"] as const;
const key = { YOU: "you", OFFER: "offer", BUYER: "buyer", PROOFTITLE: "proofTitle", PROOFBODY: "proofBody" } as Record<string, string>;
const full: any = { customers: CUST };
for (const f of FIELDS) if (f !== "customers") full[key[f]!] = M(f);
const seedWithout = (f: string) => ({ ...full, ...(f === "customers" ? { customers: [] } : { [key[f]!]: "" }) });
const tpl = (s: string) => {
  let x = s.split(CUST.slice(0, 8).join("\n")).join("⟦customers⟧");
  for (const f of FIELDS) if (f !== "customers") x = x.split(M(f)).join(`⟦${f}⟧`).split(M(f.toLowerCase())).join(`⟦${f}:lower⟧`);
  if (/[\uE000\uE001]/.test(x)) throw new Error("marker left: " + JSON.stringify(x));
  return x;
};
const without = (s: string, f: string) => f === "customers" ? s.split(CUST.slice(0, 8).join("\n")).join("") : s.split(M(f)).join("").split(M(f.toLowerCase())).join("");
const now = new Date(0);
const designs = D.DESIGNS.map((d: any) => {
  const A = D.fromDesign(d.key, full, now);
  const B = Object.fromEntries(FIELDS.map((f) => [f, D.fromDesign(d.key, seedWithout(f), now)]));
  const shape = (p: any) => p.sections.map((x: any) => `${x.kind}/${x.layout ?? ""}`).join(",");
  for (const f of FIELDS) if (shape(B[f]) !== shape(A)) throw new Error(`${d.key}: sections change without ${f}`);
  const sections = A.sections.map((sa: any, i: number) => {
    let keys = Object.keys(sa.f);
    for (const f of FIELDS) { const kb = Object.keys(B[f].sections[i].f); if (kb.some((k) => !keys.includes(k))) { if (keys.some((k) => !kb.includes(k))) throw new Error(`${d.key}: key order ${i}`); keys = kb; } }
    const f: Record<string, unknown> = {};
    for (const k of keys) {
      const a = sa.f[k] ?? "";
      const alts: Record<string, string> = {};
      for (const fl of FIELDS) { const b = B[fl].sections[i].f[k] ?? ""; if (b !== without(a, fl)) alts[fl] = tpl(b); }
      if (Object.keys(alts).length > 1) throw new Error(`${d.key}: two fallbacks in ${i}.${k}`);
      f[k] = Object.keys(alts).length ? { t: tpl(a), if_empty: alts } : tpl(a);
    }
    return { kind: sa.kind, ...(sa.layout ? { layout: sa.layout } : {}), f };
  });
  const parts: Record<string, unknown> = {};
  // A design with no parts of its own gets companyParts (the hero's headline and sub) at fromDesign time; designs.rs
  // computes those from the filled hero, so they are left out of the data.
  const own = JSON.stringify(A.parts) !== JSON.stringify(D.companyParts(A.sections));
  if (own) for (const [id, r] of Object.entries(A.parts)) {
    const pos = A.sections.findIndex((x: any) => id.startsWith(x.id + "."));
    parts[`${pos}.${id.slice(A.sections[pos].id.length + 1)}`] = JSON.parse(tpl(JSON.stringify(r)));
  }
  return { key: d.key, type: d.type, name: d.name, hint: d.hint, topic: d.topic, theme: D.designTheme(d), sections, parts };
});
writeFileSync(out + "/designs_data.json", JSON.stringify({ types: D.DESIGN_TYPES, designs }, null, 1) + "\n");
writeFileSync(out + "/designs_samples.json", JSON.stringify({ firms: S.FIRMS, topics: S.TOPICS, timeRows: S.TIME_ROWS }, null, 1) + "\n");
