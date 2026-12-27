// Node's Outbound sending/inbox/meeting pure helpers on fixed inputs, for crates/areas/tests/obsend_vectors.rs.
import { writeFileSync } from "node:fs";
const imp = (f: string) => import(process.cwd() + `/pipeline/outbound/${f}.ts`);
const Rp = await imp("replies"), B = await imp("bookings"), P = await imp("planner"), Ra = await imp("ramp"), Ru = await imp("rules");
const L = await imp("loop"), C = await imp("campaign"), M = await imp("more"), I = await imp("sender/instantly");

const replies = [
  "Yes, sounds interesting. Can you send more info?", "Not interested, thanks.", "Please remove me from your list", "unsubscribe",
  "I'm out of the office until Monday. For urgent matters contact jane.doe@acme.com", "John no longer works here.", "What does it cost?",
  "Let's book a call next Tuesday", "Not now, maybe in Q3", "I'm not the right person, talk to Sarah Lee, our Head of Finance", "pass",
  "Sure, happy to chat", "Hmm.", "", "Automatic reply: on leave", "Can you send the deck?", "Wrong person, try mike@acme.io",
];
const slotsT = [
  { hours_from: "09:00", days: [1, 2, 3, 4, 5], timezone: "America/New_York" },
  { hours_from: "10:30", days: [1, 3, 5], timezone: "Europe/London" },
  { hours_from: "08:00", days: [0, 6], timezone: "Asia/Kolkata" },
];
const froms = ["2026-12-18T10:00:00Z", "2026-12-19T23:30:00Z", "2026-03-31T12:00:00Z", "2026-11-30T00:00:00Z"];
const snoozes = ["Try me in Q1", "maybe q3", "next month please", "next year", "next quarter", "not now", "Q4 works", "q5 nope"];
const bookings = [
  { event: "invitee.created", payload: { email: "Ana@Acme.com", name: "Ana Diaz", uri: "https://cal/1", scheduled_event: { start_time: "2026-12-20T15:00:00Z" }, questions_and_answers: [{ question: "Company name", answer: " Acme Inc " }] } },
  { event: "invitee.canceled", payload: { email: "ana@acme.com", event: "ev-2", event_start_time: "2026-12-20T15:00:00Z" } },
  { triggerEvent: "BOOKING_CREATED", payload: { uid: "u1", startTime: "2026-12-21T09:30:00Z", attendees: [{ email: "Bo@X.io", name: "Bo" }], responses: { company: { label: "Your organisation", value: "X Labs" } } } },
  { triggerEvent: "BOOKING_CANCELLED", payload: { bookingId: 42, startTime: "2026-12-21T09:30:00Z", attendees: [{ email: "bo@x.io" }] } },
  { foo: 1 }, { event: "x" }, { triggerEvent: "BOOKING_CREATED" },
];
const kinds = ["confirm", "24h", "4h", "1h", "10m"];
const people = [null, "Ana Diaz", "  Bo", "Cy"];
const starts = ["2026-12-20T15:00:00Z", "2026-12-21T00:05:00Z", "2026-07-04T12:30:00Z"];
const plans = [
  { perDay: 200, mix: "google", reserve: false, prewarmed: true, start: "2026-12-18" },
  { perDay: 1000, mix: "mixed", reserve: true, prewarmed: false, start: "2026-12-18" },
  { perDay: 5, mix: "google", reserve: true, prewarmed: true, start: "2026-01-30" },
  { perDay: 50000, mix: "mixed", reserve: false, prewarmed: false, start: "2026-02-27" },
  { perDay: "75", mix: "google", reserve: false, prewarmed: false, start: "2026-12-18" },
];
const ramps = [{ start_date: "2026-12-01", warmup_days: 15, start_cap: 5, step: 1, target: 15 }, { start_date: "2026-12-10", warmup_days: 0, start_cap: 3, step: 2, target: 30 }];
const days = ["2026-11-30", "2026-12-01", "2026-12-15", "2026-12-16", "2026-12-20", "2027-01-30"];
const contacts = [
  ["I'm not the right person. Please contact Sarah Lee at sarah.lee@acme.com, our Head of Finance.", "bob@acme.com"],
  ["I've left the company. My successor is Tom Ford.", "x@acme.com"],
  ["Out of office. In my absence email ops-team@acme.com", "x@acme.com"],
  ["Maria handles this. She's our VP of Operations.", ""],
  ["Try jdoe@acme.com\n> On Mon, Bob wrote: talk to Someone Else", "bob@acme.com"],
  ["Thanks, I'll pass.", ""], ["Reach out to info@acme.com", ""], ["Please loop in Dana Scully (dana@fbi.gov)", ""],
  ["Wrong person — ask our CFO.", ""], ["contact frank@acme.com.", "frank@acme.com"],
];
const intents = ["wrong_person", "left", "ooo", "interested", "no"];
const nameTexts = ["Out of office, back Monday.", "Out of office, contact jim@acme.com", "Away. In my absence speak to Pat.", "hello"];
const scales = [
  { live_spec: { source: { type: "search", limit: 25 } } }, { live_spec: { source: { type: "search", limit: 5000 } }, live_trigger: { type: "schedule", every: "weekly" } },
  { live_spec: { source: { type: "search" } } }, { live_trigger: { type: "segment", every: "monthly" } }, { live_trigger: { type: "schedule", every: "daily" } }, {}, { live_trigger: { type: "webhook", every: "weekly" } },
];
const poisson = [[0, 0.5], [3, 2], [10, 3.3], [-1, 1], [2.5, 4], [50, 40]];
const offers = [
  { id: "o1", type: "asset", promise: "We cut month-end close by 3 days.", asset_url: "https://x/deck", answers: {} },
  { id: "o2", type: "front_end", promise: "A free contract audit", asset_url: null, answers: { guarantee: "yes" } },
  { id: "o3", type: "free_sample", promise: "Faster renewals", asset_url: null, answers: {} },
];
const proofs = [[], [{ client: "Acme", kind: "a fintech", result: "closed books 3 days faster.", timeframe: "in 2 months", ok_to_name: true }], [{ client: "Zed", kind: "the insurer", result: "saved $40k", timeframe: "", ok_to_name: false }], [{ client: "Q", kind: "", result: "cut churn", timeframe: "within a quarter", ok_to_name: false }]];
const haves = [{ pain: false, signal: false }, { pain: true, signal: true }, { pain: true, signal: false }];
const filters = [
  [{ col: "industry", op: "is", value: "Software" }], [{ col: "employees", op: "gt", value: "50" }, { col: "country", op: "is", value: "US" }],
  [{ col: "name", op: "contains", value: "acme" }, { col: "domain", op: "filled" }], [{ col: "notes", op: "empty" }, { col: "size", op: "lt", value: "1000" }],
  [{ col: "employees", op: "gt", value: "" }], [{ col: "city", op: "not", value: "Paris" }],
];
const values = [{ industry: "software", employees: "120", country: "US", name: "Acme Corp", domain: "acme.com" }, { industry: "Retail", employees: "1,200", country: "us", city: "Paris" }, { employees: "n/a", notes: "" }, {}];
const events = [
  { event_type: "email_sent", timestamp: "2026-12-18T10:00:00Z", campaign_id: "c1", lead_email: "Ana@Acme.com", email_account: "me@f.com", step: 1, variant: "0" },
  { event_type: "reply_received", timestamp: "2026-12-18T11:00:00Z", campaign_id: "c1", email: "ana@acme.com", eaccount: "me@f.com", email_id: "e9" },
  { event_type: "lead_meeting_booked", campaign_id: 7, lead_email: "x@y.z", step: "", variant: "abc", timestamp: "t" },
  { event_type: "weird", timestamp: "2026-01-01T00:00:00Z" },
];
const specs = [
  { name: "Q1", mailboxes: ["a@f.com", "b@f.com"], timezone: "America/New_York", unsubscribeHeader: true },
  { name: "EU", mailboxes: [], timezone: "Europe/London", hours: { from: "09:00", to: "16:00" }, days: [1, 2, 3], startDate: "2026-12-20", dailyLimit: 30, steps: [{ subject: "s", body: "b", delayDays: 2 }] },
];
const out = {
  intents: replies.flatMap((t) => [false, true].map((a) => ({ in: t, auto: a, out: Rp.ruleIntent(t, a) }))),
  slots: slotsT.flatMap((t) => froms.map((f) => ({ t, from: f, out: Rp.proposeSlots(t, new Date(f)) }))),
  snooze: snoozes.flatMap((t) => froms.map((f) => ({ in: t, from: f, out: Rp.snoozeDate(t, new Date(f)) }))),
  bookings: bookings.map((b) => ({ in: b, out: B.parseBooking(b) })),
  reminders: kinds.flatMap((k) => people.flatMap((n) => starts.map((s, i) => ({ kind: k, name: n, starts: s, video: i === 0 ? "https://v/1" : null, out: B.reminderText(k, { name: n, starts_at: s }, i === 0 ? "https://v/1" : null) })))),
  plans: plans.map((p) => ({ in: p, out: P.planSending(p) })),
  caps: ramps.flatMap((r) => days.map((d) => ({ r, day: d, out: Ra.plannedCap(r, d) }))),
  poisson: poisson.map(([k, l]) => ({ k, l, out: Ru.poissonLE(k, l) })),
  contacts: contacts.map(([t, f]) => ({ text: t, from: f, out: L.ruleContact(t, f) })),
  may_name: intents.flatMap((i) => nameTexts.map((t) => ({ intent: i, text: t, out: L.mayName(i, t) }))),
  scale: scales.map((p) => ({ in: p, out: L.scaleOf(p) })),
  frameworks: offers.flatMap((o) => proofs.flatMap((p) => haves.map((h) => ({ offer: o, proof: p, have: h, out: C.pickFrameworks(o, p, h) })))),
  mock_plans: offers.flatMap((o) => proofs.map((p) => ({ offer: o, proof: p, out: C.demoPlan(o, p, C.pickFrameworks(o, p, { pain: true, signal: true }), "Finance leaders") }))),
  passes: values.flatMap((v) => filters.map((f) => ({ values: v, filters: f, out: M.passes(v, f) }))),
  patch: filters.map((f) => ({ in: f, out: M.searchPatch(f) })),
  lines: [[0, 0, 0], [5, 2, 0], [1200, 0, 3]].map(([a, b, c]) => ({ a, b, c, out: M.lineOf({ added: a, already: b, blocked: c }) })),
  events: events.map((e) => ({ in: e, out: I.parseInstantlyEvent(e) })),
  bodies: specs.map((s) => ({ in: s, out: I.campaignBody(s) })),
  html: ["a & b < c", "line1\nline2\r\nline3", "\"quoted\" 'single'"].map((t) => ({ in: t, out: I.toHtml(t) })),
};
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
