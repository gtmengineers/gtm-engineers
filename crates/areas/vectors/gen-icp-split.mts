// The app's "Who do you sell to?" splitter (lib/icp-split.ts) and onboarding seeds (pipeline/outbound/icps.ts
// icpsFromOnboarding), for crates/areas/tests/icp_split_vectors.rs. Run from .pa-ref:
//   cd .pa-ref && node_modules/.bin/tsx <worktree>/crates/areas/vectors/gen-icp-split.mts ../crates/areas/vectors/icp-split.json
import { writeFileSync } from "node:fs";
const S = await import(process.cwd() + "/lib/icp-split.ts");
const I = await import(process.cwd() + "/pipeline/outbound/icps.ts");
const texts = [
  "Legal ops at mid-market companies, procurement heads at big enterprises in the US and UK, and founders of small startups",
  "Founders and legal ops at B2B companies",
  "We sell to heads of IT at software companies, 50-500 people, in the US",
  "Our customers are mostly CFOs and controllers at manufacturing firms with 200+ employees",
  "VPs of sales; marketing leaders at SaaS companies in Canada",
  "Heads of IT",
  "Operations managers at logistics companies over 1,000 employees in Germany and France",
  "procurement at enterprise insurance firms, also HR teams at hospitals in India",
  "Mainly CTOs at fintech startups in Singapore, plus product managers at agencies",
  "Attorneys / paralegals at law firms 10-50 staff, the USA",
  "Owners of restaurants and hotels in Australia & New Zealand",
  "  ",
  "Sales teams",
  "Directors at 2k-10k person enterprises in the UAE; IT admins at schools",
  "Growth marketers at early-stage B2C companies in Brazil, Mexico",
];
const countries = ["", "United States", "Global", "worldwide only"];
const out = {
  split: texts.flatMap((t) => countries.map((c) => ({ text: t, country: c, out: S.splitIcps(t, { country: c }) }))),
  onboarding: [
    { buyers: "Founders and legal ops at B2B companies", offerings: ["Contract review", { name: "Clause library" }, "  ", "Renewals", "Fourth"], country: "United States" },
    { buyers: "  CFOs   at banks ", pitch: " We make close faster. " },
    { buyers: "", offerings: ["x"] },
    { buyers: "Legal ops at mid-market companies, founders of small startups", offerings: [], pitch: 3, country: "Global" },
  ].map((c) => ({ in: c, out: I.icpsFromOnboarding(c) })),
};
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
