// Checks: a newsletter goes out on any day of the week, and twice a week lands on the chosen day and three
// days later, never in the past. Run: npm run check:merge -- newsletter-days (web/).
import assert from "node:assert/strict";

process.env.NEXT_PUBLIC_APP_MODE = "live";
(globalThis as any).window = { addEventListener() {} };
const { nextIssueDate } = await import("../../src/lib/gtm/issue-date");

const now = new Date("2026-12-27T00:00:00"); // a Sunday
const day = (d: Date) => d.toDateString().slice(0, 10);
let d = new Date("2026-12-29T00:00:00"); const got: string[] = [];
for (let i = 0; i < 4; i++) { d = nextIssueDate(d, now, "twice a week", 2); got.push(day(d)); }
assert.deepEqual(got, ["Fri Jan 01", "Tue Jan 05", "Fri Jan 08", "Tue Jan 12"]);
assert.equal(day(nextIssueDate(new Date("2026-06-01T00:00:00"), now, "twice a week", 6)), "Tue Dec 29", "long silent: the next one is ahead of today");
for (let w = 0; w < 7; w++) assert.equal(nextIssueDate(new Date("2026-12-28T00:00:00"), now, "weekly", w).getDay(), w);
console.log("newsletter days: ok");
