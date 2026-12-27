// Checks: what the browser and the server must agree on: an address for a title in any script, what counts as
// a leftover, and whose words are a yes to naming a competitor.
// Run: npm run check:merge -- writing-rules (web/).
import assert from "node:assert/strict";
import { slugFor } from "../../src/lib/markdown";
import { leftoversInText } from "../../src/lib/article";
import { asksToName, namedCompetitors } from "../../src/lib/page-review";

assert.deepEqual(["合同续签 指南", "دليل تجديد العقود", "계약 갱신", "Café & crème", "!!!"].map(slugFor),
  ["合同续签-指南", "دليل-تجديد-العقود", "계약-갱신", "cafe-creme", "page"]);

for (const ok of ["合同续签前，请先查看通知日期。", "## First step\n\nFind the notice date.\n\nSecond step\n\nTell the owner.", "See [Your guide to renewals](/guides/renewals).", "Short and done."])
  assert.deepEqual(leftoversInText(ok), [], ok);
assert.deepEqual(leftoversInText("1. First step\n2. Second step"), ["First step"]);
assert.deepEqual(leftoversInText("# Title only"), ["no text yet"]);
assert.ok(leftoversInText("Text\n\nNew paragraph.").includes("New paragraph"));

assert.ok(asksToName("Compare us with Stonehelm", "stonehelm") && asksToName("Include our competitors", "stonehelm"));
assert.ok(!asksToName("Don't mention Stonehelm. Keep it short.", "stonehelm"));
const page = (x: object) => ({ keyword: "renewals", versions: [{ v: 1, at: "", by: "claude", blocks: [{ id: "a", kind: "p", text: "Stonehelm does this too." }] }], ...x }) as never;
assert.deepEqual(namedCompetitors(page({}), ["stonehelm.com"]).map((n) => n.toLowerCase()), ["stonehelm"], "not asked for: waits for a yes");
for (const yes of [{ competitorsOk: ["stonehelm"] }, { instructions: "Compare us with Stonehelm" }, { notes: [{ text: "Add how Stonehelm does it" }] }])
  assert.deepEqual(namedCompetitors(page(yes), ["stonehelm.com"]), [], JSON.stringify(yes));
console.log("writing rules: all checks passed");
process.exit(0);
