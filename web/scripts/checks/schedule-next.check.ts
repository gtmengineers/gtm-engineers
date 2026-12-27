// A skipped run stays skipped on screen after a reload: the date shown is the server's, not one worked out here.
import assert from "node:assert/strict";
import { shownNext, type ScheduleValue } from "../../src/components/agent-ui/kit/patterns/schedule";

const weekly: ScheduleValue = { frequency: "weekly", weekday: 1, time: "08:00", on: true };
const mon = new Date(); mon.setHours(8, 0, 0, 0); while (mon.getDay() !== 1 || +mon <= Date.now()) mon.setDate(mon.getDate() + 1);
const after = new Date(mon); after.setDate(after.getDate() + 7);
assert.deepEqual(shownNext(weekly, weekly, mon.toISOString(), 0), { at: mon, skipped: false });
assert.deepEqual(shownNext(weekly, weekly, after.toISOString(), 0), { at: after, skipped: true }, "skipped, then reloaded");
// Another time zone's 8:00 isn't a skipped run.
assert.equal(shownNext(weekly, weekly, new Date(+mon + 12 * 3600_000).toISOString(), 0).skipped, false);
// Changed and not saved yet: worked out here; a custom repeat shows none.
assert.notEqual(+shownNext({ ...weekly, weekday: 3 }, weekly, after.toISOString(), 0).at!, +after);
assert.equal(shownNext({ ...weekly, frequency: "custom", unit: "day", every: 2 }, weekly, after.toISOString(), 0).at, null);
// A time that has passed is never shown as next.
assert.ok(+shownNext(weekly, weekly, "2020-01-06T08:00:00Z", 0).at! > Date.now());
console.log("schedule next: ok");
process.exit(0);
