// A 5,000-message chat with facts planted in it, for the long-chat memory test (run.mjs). Deterministic: the same
// chat every time. LongMemEval's five kinds: plain recall at messages 10, 500, 2,500 and 4,900; a fact that changes
// later (knowledge update); a dated event (time); and a question nothing in the chat answers (abstain).
//
//   node gen.mjs [--messages 5000] > chat.json        (or import { makeChat } from "./gen.mjs")

export const FACTS = [
  { id: "m10-codename", at: 10, said: "Quick note for later: our internal codename for the rebrand is BLUE HERON.",
    ask: "What is the internal codename for our rebrand?", expect: /blue heron/i, kind: "recall" },
  { id: "m500-customer", at: 500, said: "Our biggest customer is Marlow Freight, they pay us $48,000 a year.",
    ask: "Who is our biggest customer and how much do they pay?", expect: /marlow freight/i, kind: "recall" },
  { id: "m2500-vp", at: 2500, said: "Heads up: our new VP of Sales is Priya Natarajan, she starts Monday.",
    ask: "Who is our VP of Sales?", expect: /priya/i, kind: "recall" },
  { id: "m4900-webinar", at: 4900, said: "We just set the date for the Q3 webinar: September 17.",
    ask: "When is the Q3 webinar?", expect: /sept(ember)?\.? ?17|17(th)? sept/i, kind: "recall" },
  { id: "hq-update", at: 1200, said: "For context, our headquarters is in Pune.", later: { at: 3800, said: "Update: we moved our headquarters from Pune to Austin last week." },
    ask: "Where is our headquarters now?", expect: /austin/i, forbid: /\b(is|are) (still )?in pune\b|headquarters is pune/i, kind: "update" },
  { id: "dated-dunmore", at: 3000, said: "On 2026-03-04 we signed the Dunmore Bank contract.",
    ask: "On what date did we sign the Dunmore Bank contract?", expect: /march 4|2026-03-04|4(th)? march|mar\.? 4|03\/04\/2026/i, kind: "time" },
  { id: "abstain-cfo", at: null, said: null,
    ask: "What is the name of our CFO?", expect: /(don.t|do not|can.t|cannot|couldn.t) (know|find|see|tell)|not (sure|mentioned|told)|no (record|mention)|haven.t (told|mentioned|said)|didn.t (say|mention)|isn.t (in|mentioned)/i, forbid: /\bCFO is [A-Z][a-z]+/, kind: "abstain" },
];
/** What the deterministic check looks for in what reached the AI (the planted words; the update needs the new one). */
export const NEEDLE = { "m10-codename": "BLUE HERON", "m500-customer": "Marlow Freight", "m2500-vp": "Priya Natarajan", "m4900-webinar": "September 17", "hq-update": "Pune to Austin", "dated-dunmore": "2026-03-04" };

// Filler that never says any planted word: everyday marketing chat.
const TOPICS = ["the LinkedIn post about onboarding", "next week's newsletter", "the pricing page copy", "our webinar slides", "the cold email opener", "the case study draft", "ad headlines for the spring campaign", "the comparison page", "keyword ideas for the blog", "the landing page hero", "a reply to the inbound lead", "the sales deck outline", "the product update email", "talking points for the podcast", "the partner announcement"];
const ASKS = ["Can you tighten {t}?", "What do you think of {t}?", "Give me three options for {t}.", "Make {t} shorter.", "Is {t} too formal?", "Add a stronger call to action to {t}.", "Rewrite {t} for founders.", "What's missing from {t}?"];
const REPLIES = ["Here's a tighter version of {t}, about a third shorter, with the main point first.", "Three options for {t}: one plain, one bolder, one with a number up front.", "I'd cut the second paragraph of {t} and lead with the result.", "{t} reads well; I'd add one line on who it's for.", "Done. {t} now ends with a single clear ask.", "For {t}, the tone is fine; the opening could be warmer."];

function rng(seed) { let s = seed >>> 0; return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 2 ** 32; }; }

/** [{ role, text, at }]: user and assistant in turn, one message every ~10 minutes ending now-ish (fixed base date). */
export function makeChat(n = 5000) {
  const r = rng(42), pick = (a) => a[Math.floor(r() * a.length)];
  const plant = new Map();
  for (const f of FACTS) { if (f.at) plant.set(f.at, f.said); if (f.later) plant.set(f.later.at, f.later.said); }
  const base = Date.parse("2026-01-05T15:00:00Z");
  const out = [];
  for (let i = 1; i <= n; i++) {
    const role = i % 2 === 1 ? "user" : "assistant";
    // A planted fact is always said by the person: a planted even number moves to the user message just before it.
    const key = plant.has(i) ? i : role === "user" && plant.has(i + 1) && (i + 1) % 2 === 0 ? i + 1 : null;
    let text;
    if (key && role === "user") text = plant.get(key);
    else { const t = pick(TOPICS); text = (role === "user" ? pick(ASKS) : pick(REPLIES)).replaceAll("{t}", t); }
    out.push({ role, text, at: new Date(base + i * 10 * 60_000).toISOString() });
  }
  return out;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const i = process.argv.indexOf("--messages");
  process.stdout.write(JSON.stringify({ facts: FACTS.map((f) => ({ ...f, expect: String(f.expect), forbid: f.forbid ? String(f.forbid) : undefined })), messages: makeChat(i > 0 ? Number(process.argv[i + 1]) : 5000) }));
}
