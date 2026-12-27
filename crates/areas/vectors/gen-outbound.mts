// Node's Outbound pure helpers on fixed inputs, for crates/areas/tests/outbound_vectors.rs.
import { writeFileSync } from "node:fs";
const imp = (f: string) => import(process.cwd() + `/pipeline/outbound/${f}.ts`);
const Sp = await imp("spin"), Si = await imp("similarity"), C = await imp("checks"), F = await imp("frameworks"), O = await imp("offer");
const D = await imp("diagnose"), Sh = await imp("shared"), N = await imp("needs"), V = await imp("views"), R = await imp("registries");

const spins = ["{Hi|Hello|Hey} {{first_name}},", "Plain text", "{a|b} and {c|d|e}", "{{company}} {x|y}", "{only}", "{a|{b|c}}", "Nested {one|two} {{first_name}} {three|four|five|six}", "", "{|empty}", "Short {a|b|c|d|e|f|g|h|i|j} {k|l|m|n|o|p|q|r|s|t} {u|v|w|x}"];
const sets = { subject: "{Quick question|A thought|{{company}} contracts}", greeting: "{Hi|Hello} {{first_name}},", cta: "{Worth a look?|Open to seeing it?}", signoff: "{Best|Thanks},\n{{sendingAccountFirstName}}", ps: "", optout: "{Not for you? Just say so.|Reply stop and I won't write again.}", followup: "{Bumping this up.|Any thoughts?|Circling back.}" };
const seeds = Array.from({ length: 9 }, (_, i) => `row-${i}-${"x".repeat(i)}`);
let counts = Sp.countPicks([]);
const picks = seeds.map((s) => Sp.pickAll(sets, counts, s));
const used: Record<string, number> = {};
const variants = seeds.map((s) => Sp.pickVariant(["A", "B", "C"], used, s));

const texts = ["We help legal teams sign contracts in two days. It saves hours every week.", "We help legal teams sign contracts in two days. Your team is hiring.", "Totally different words here! Nothing shared?", "We help legal teams sign contracts in two days.\nAnother line", "Short."];
const emails = [
  { subject: "Quick question", body: "Hi Ana,\n\nWe help legal teams sign contracts in two days.\n\nWorth a look?\n\nBest,\n{{sendingAccountFirstName}}\n\nNot for you? Just say so.", followup: "Bumping this up.", words: 14, optout: "Not for you? Just say so." },
  { subject: "FREE!!! Act now, guaranteed results", body: "Hi {{first_name}}, [Company] is {great|good}. Click here 😀 to buy now. Free for a short call this week?", followup: "", words: 90, optout: "" },
  { subject: "re: your contracts at acme corp and the many other things we could talk about today", body: "Hello there. We worked with Acme Legal. PS one more thing", followup: "Any thoughts?", words: 40, optout: "Reply stop." },
];
const setCases = [{ sets, unnamed: [], ps: false }, { sets: { ...sets, subject: "{Acme Legal saved 3 days|Hi}", cta: "Free for a call this week?", ps: "" }, unnamed: ["Acme Legal"], ps: true }, { sets: { subject: "", greeting: "", cta: "", signoff: "", ps: "", optout: "", followup: "" }, unnamed: [], ps: false }];

const haves = [{ proof: true, asset: true, type: "front_end", guarantee: true, pain: true, signal: true }, { proof: false, asset: false, type: "asset", guarantee: false, pain: false, signal: true }, { proof: true, asset: false, type: "free_sample", guarantee: false, pain: true, signal: false }];
const sigs = [["Hiring a head of operations, posted 3 days ago", "Acme"], ["Raised Series B (Oct 2026)", "Acme"], ["Moved to Globex · New role", "Globex"], ["", "Acme"], ["Acme is hiring 3 lawyers.", "Acme"], ["Opened a new office in Austin", "Initech"]];
const facts = [{ company: "Acme", title: "Head of Operations", signal: "Hiring a head of operations", promise: "We cut contract review time in half.", proof: "a law firm cut review time by 40%" }, { company: "", promise: "Contracts signed in two days", signal: "" }, { company: "Globex", title: "Legal Counsel", promise: "we help teams close faster", proof: null, signal: "Raised Series B" }];
const mocks = [];
for (const f of F.FRAMEWORKS) for (const [i, x] of facts.entries()) for (const attempt of [0, 1, 2]) mocks.push({ f: f.id, facts: i, attempt, shorter: attempt === 2, avoid: attempt === 1 ? [F.demoMiddle(f, x, 0)] : [], out: F.demoMiddle(f, x, attempt, attempt === 1 ? [F.demoMiddle(f, x, 0)] : [], attempt === 2) });
const prompts = F.FRAMEWORKS.map((f: any, i: number) => ({ f: f.id, o: { promise: "Contracts signed in two days", type: "front_end", asset: i % 2 ? "https://x.com/guide" : null, proof: i % 3 ? "a law firm cut review time by 40%" : null, cta: "soft", avoid: i === 2 ? ["We help teams."] : [], reasons: i === 3 ? ["Too long", "Names a client"] : [] } })).map((x: any) => ({ ...x, out: F.writerPrompt(F.framework(x.f), x.o) }));

const answers = [{}, { saturation: "low", demand: "generation", different: "clearly", guarantee: true }, { saturation: "high", demand: "capture", different: "same" }, { saturation: "some", demand: "generation", different: "somewhat" }];
const proofs = [null, { client: "Acme Legal", kind: "a law firm", result: "cut review time by 40%", ok_to_name: true }, { client: "Acme", kind: "accounting firm", result: "saved 3 days a month", ok_to_name: false }, { client: "X", kind: "", result: "closed 2x faster.", ok_to_name: false }, { client: "Y", kind: "The insurer", result: "", ok_to_name: false }];

const diag = [
  { contacts: 40, replies: 0, positive: 0, bounces: 0, meetings: 0 },
  { contacts: 1200, emails: 2400, replies: 30, positive: 4, bounces: 90, meetings: 1, groups: [{ key: "p1", name: "Hiring", contacts: 800, positive: 1, bounces: 70, emails: 1600, href: "/outbound/plays/p1" }, { key: "p2", name: "Funding", contacts: 400, positive: 3, emails: 800 }] },
  { contacts: 1500, replies: 3, positive: 0, bounces: 10, meetings: 0, fit: { judged: 100, keep: 30 } },
  { contacts: 1500, replies: 60, positive: 6, bounces: 10, meetings: 0, median_reply_minutes: 600, others: { pcpl: 300, senders: 5 } },
  { contacts: 900, replies: 40, positive: 9, bounces: 5, meetings: 5, median_reply_minutes: 30 },
  { contacts: 5000, replies: 2, positive: 1, bounces: 20, meetings: 0, groups: [{ key: "a", name: "A", contacts: 3000, positive: 0 }, { key: "b", name: "B", contacts: 2000, positive: 1 }] },
  { contacts: 600, replies: 20, positive: 2, bounces: 3, meetings: 0 },
];
const limits = [null, { pcpl_good: 300, bounce: "0.05", nope: 1, min_contacts: -5 }, { pcpl_broken: 800 }];

const breakdowns = [
  { industries: ["Dentists"], niche: "", locations: ["Austin, TX"], places: [] },
  { industries: [], niche: "B2B SaaS companies", locations: ["United States"], places: [] },
  { industries: ["Law firms & legal practices"], locations: ["UK"], places: [] },
  { industries: ["Plumbers"], locations: [], places: ["Dallas, TX", "Houston, TX"] },
  { industries: ["Accountants"], locations: ["Canada", "Toronto"], places: [] },
  { industries: [], niche: "", locations: [], places: [] },
  { industries: ["Veterinarians"], locations: ["Germany"], places: ["Berlin"] },
  { industries: ["Roofing contractors"], locations: ["Somewhere Else Entirely Far Away Land"], places: [] },
];
const sources = [{ kind: "maps" }, { kind: "database" }, { kind: "directory", url: "https://www.ada.org/find-a-dentist/page/3?x=1" }, { kind: "directory", origin: "https://Members.Example.org/list/", url: "x" }, { kind: "directory", url: "not a url" }];

const cells = [{}, { hiring: { title: "Account Executive", posted: "3 days ago" } }, { hiring: { title: "head of ops" }, funding: { round: "Series A", date: "Oct 2026" }, news: { title: "Opened in Austin" }, job: { changed: true, new_company: "Globex" }, fit: { reason: "Fits" }, about: { answer: "They sell CLM" } }, { fit: { reason: "Right size and industry" }, about: "A string about" }];
const needs = [[], [{ app: "instantly", name: "Instantly", why: "Sends the messages you approve", required: true, connected: false }], [{ app: "instantly", name: "Instantly", why: "Sends the messages you approve", required: true, connected: false }, { app: "slack", name: "Slack", why: "Posts to #sales", required: true, connected: false }, { app: "hubspot", name: "HubSpot or Salesforce", why: "Skips companies", required: false, connected: false }]];
const tfields = [[], ["send"], ["send", "slack", "crm", "industry"]];
const states = [{ locations: ["Austin, TX"] }, { locations: ["texas"] }, { places: ["Miami"], locations: [] }, { locations: ["United States"] }, { locations: ["Portland, OR"], places: ["Seattle, WA"] }];

const out = {
  versions: spins.map((s) => ({ in: s, out: Sp.versions(s), cap3: Sp.versions(s, 3), has: Sp.hasSpin(s) })),
  picks: { sets, seeds, picks, counts, resolved: picks.map((p: any) => Sp.resolve(sets, p)), variants, used },
  overlap: texts.flatMap((a) => texts.map((b) => Si.overlap(a, b))),
  texts,
  repeated: Si.repeatedSentences(texts),
  uses: texts.map((t) => Si.usesSentence(t, new Set(["We help legal teams sign contracts in two days."]))),
  words: texts.concat(["{{first_name}} hi  there", "", "  a\tb\nc "]).map((t) => C.wordCount(t)),
  unfilled: ["Hi {{first_name}}", "Hi {{sendingAccountFirstName}}", "Hi [Name]", "{a|b}", "{x}", "clean"].map((t) => C.unfilled(t)),
  emails: emails.map((e) => ({ e, soft: C.checkEmail(e, { cta: "soft", ctaKind: null, unnamed: ["Acme Legal"] }), hard: C.checkEmail(e, { cta: "hard", ctaKind: "soft", unnamed: [] }) })),
  subjects: ["Quick question", "RE: hello", "Free money!!!", "a b c d e f g h i j", "{{company}} and you", ""].map((s) => ({ in: s, out: C.subjectProblems(s) })),
  sets: setCases.map((c) => ({ ...c, out: C.checkSets(c.sets, { unnamed: c.unnamed, ps: c.ps }), n: C.setProblemCount(C.checkSets(c.sets, { unnamed: c.unnamed, ps: c.ps })) })),
  assemble: [{ subject: "S", greeting: "Hi Ana,", middle: "We help.", cta: "Worth a look?", signoff: "Best,\n{{sendingAccountFirstName}}", ps: "PS one thing", optout: "Reply stop.", followup: "Bump." }, { subject: "S", greeting: "", middle: "M", cta: "", signoff: "", ps: "", optout: "", followup: "" }].map((p) => ({ in: p, out: C.assemble(p), words: C.bodyWords(p) })),
  available: haves.map((h) => ({ in: h, out: F.available(h).map((f: any) => f.id) })),
  signals: sigs.map(([r, c]) => ({ raw: r, co: c, out: F.signalPhrase(r, c) })),
  facts, mocks, prompts,
  scores: ["front_end", "asset", "free_sample"].flatMap((t) => answers.map((a) => ({ type: t, a, out: O.score(t, a) }))),
  proofs: proofs.map((p) => ({ in: p, out: O.proofLine(p) })),
  limits: limits.map((l) => ({ in: l, out: D.limitsOf(l) })),
  diag: diag.flatMap((d) => limits.map((l) => ({ in: d, limits: l, out: D.diagnose(d, D.limitsOf(l)) }))),
  markets: breakdowns.map((b) => ({ in: b, out: Sh.marketOf(b), industry: Sh.industryKey(b) })),
  sources: sources.map((s) => ({ in: s, out: Sh.sourceKey(s) })),
  why: cells.map((c) => ({ in: c, out: V.whyHere(c) })),
  needs: needs.map((n) => ({ in: n, out: N.missingMessage(n) })),
  tneeds: tfields.map((f) => ({ in: f, out: N.templateNeeds({ questions: f.map((field) => ({ field })) }) })),
  states: states.map((s) => ({ in: s, out: R.stateOf(s) })),
};
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
