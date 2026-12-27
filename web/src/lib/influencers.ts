// The influencer finder: launches like yours → who quoted and reposted them → today's price asks (the
// person sends each; X lets no tool send mass DMs) → their prices → who to pay within the budget. Shared by the server
// (pipeline/b/goal-jobs.ts, records goal.LAUNCHES.<id> / goal.PEOPLE.<id>) and the demo. Reading X is paid and parked
// until before go-live: until then the lists are recorded samples and say "Test numbers".

export type Launch = { key: string; url: string; title: string; source: "yours" | "picked"; views?: number; test?: boolean };
export type Booster = {
  key: string; name: string; handle: string; followers: number; bio: string;
  /** Launch keys they quoted or reposted. */ launches: string[];
  how: "quoted" | "reposted" | "both";
  state: "new" | "asked" | "price" | "picked" | "no";
  price?: number; format?: "quote" | "post" | "thread";
  askedOn?: string; test?: boolean;
  /** Their private price-form link's token (made when they're asked). */ link?: string;
  /** Where the price came from: their own form, or typed in from a reply. */ from?: "form" | "typed";
  /** What they wrote with it (the form's note). */ note?: string;
  /** Their public email (bio or site), when they list one: they're emailed first. */ email?: string;
  /** The day their email went to the sending tool. */ emailedOn?: string;
  /** The day they were put on the DM list, and the day the person said they sent it. */ dmDue?: string; dmSentOn?: string;
  /** What came back from the email: a reply or an unsubscribe keeps them off the DM list; a bounce puts them on it. */ emailAnswer?: "replied" | "unsubscribed" | "bounced";
};
/** How the asks go out: the sending tool (Instantly or Smartlead) and its campaign; the X account's DM pace. */
export type Outreach = { sender?: "Instantly" | "Smartlead"; campaignId?: string; inboxes?: number; perDay?: number; warmed?: boolean; max?: number };
export type FinderSummary = { launches: number; people: number; asked: number; prices: number; picked: number; spent: number; budget: number; test: boolean };

/** X post links pasted by the person → launches (any x.com / twitter.com status link; the post id is the key). */
export function launchLinks(text: string): Launch[] {
  const out = new Map<string, Launch>();
  for (const m of text.matchAll(/https?:\/\/(?:www\.|mobile\.)?(?:x|twitter)\.com\/([A-Za-z0-9_]{1,15})\/status(?:es)?\/(\d{6,25})/g)) {
    out.set(m[2]!, { key: m[2]!, url: `https://x.com/${m[1]}/status/${m[2]}`, title: `@${m[1]}'s launch`, source: "yours" });
  }
  return [...out.values()];
}

function seeded(key: string) { let h = 2166136261; for (const c of key) h = Math.imul(h ^ c.charCodeAt(0), 16777619); return () => { h = Math.imul(h ^ (h >>> 15), 2246822507); h = Math.imul(h ^ (h >>> 13), 3266489909); return ((h ^= h >>> 16) >>> 0) / 4294967296; }; }

// Made-up launches and people for the recorded samples (no real accounts).
const MAKERS = ["Plainform", "Ledgerly", "Shiftboard", "Quillstack", "Northpass", "Tallyho", "Briefcase", "Relaywork", "Ordinal", "Patchbay", "Keelson", "Trellis", "Loomwise", "Fieldnote", "Copperline", "Sundial", "Waypost", "Harborly", "Mintlane", "Gridstone", "Larkspur", "Kitebase"];
const FIRST = ["Maya", "Jordan", "Priya", "Sam", "Elena", "Marcus", "Dana", "Theo", "Aisha", "Lucas", "Nora", "Omar", "Grace", "Ben", "Ivy", "Caleb", "Zoe", "Leo", "Hana", "Rafael", "Chloe", "Diego", "Tara", "Nate"];
const LAST = ["Chen", "Brooks", "Patel", "Rivera", "Kim", "Okafor", "Lindqvist", "Hart", "Nguyen", "Silva", "Moreau", "Walsh", "Ito", "Reyes", "Shah", "Cole", "Bauer", "Ford"];
const BIOS = ["Building in public. Ex-PM.", "Founder · writing about B2B growth", "Ops nerd. Tools I actually use.", "Indie hacker · 3 exits", "Product videos and launch teardowns", "SaaS marketing, weekly threads", "Dev tools · open source", "Angel investor · seed stage B2B", "No-code builder, ops automations", "RevOps · what works in pipeline"];

/** 20 launches like yours from the launch-video directory (recorded sample while reads are off). */
export function sampleLaunches(offer: string, n = 20): Launch[] {
  const r = seeded(`launches:${offer}`);
  return MAKERS.slice(0, n).map((m, i) => ({ key: `t${1800000000000000000 + i * 7919}`, url: `https://x.com/${m.toLowerCase()}/status/${1800000000000000000 + i * 7919}`, title: `${m}: ${["launch video", "public launch", "v2 launch", "launch day"][i % 4]}`, source: "picked" as const, views: Math.round(100_000 + r() * 1_900_000), test: true }));
}

/** Who quoted and reposted each launch, deduped (recorded sample while reads are off): about 55 a launch, with overlap. */
export function samplePeople(launches: Launch[], key: string): Booster[] {
  const r = seeded(`people:${key}`);
  const by = new Map<string, Booster>();
  for (const l of launches) {
    const n = 40 + Math.floor(r() * 30);
    for (let i = 0; i < n; i++) {
      const f = FIRST[Math.floor(r() * FIRST.length)]!, la = LAST[Math.floor(r() * LAST.length)]!;
      const handle = `${f}${la}`.toLowerCase() + (r() < 0.4 ? "_" + ["builds", "ops", "growth", "ships", "hq"][Math.floor(r() * 5)] : "");
      const quoted = r() < 0.45;
      const was = by.get(handle);
      if (was) { if (!was.launches.includes(l.key)) was.launches.push(l.key); if ((was.how === "quoted") !== quoted) was.how = "both"; continue; }
      const e = seeded(`email:${handle}`)();   // about half list an email (own draw: the people stay the same)
      by.set(handle, { key: handle, name: `${f} ${la}`, handle, followers: Math.round(Math.exp(6.5 + r() * 5.2)), bio: BIOS[Math.floor(r() * BIOS.length)]!, launches: [l.key], how: quoted ? "quoted" : "reposted", state: "new", test: true,
        ...(e < 0.55 ? { email: `${f.toLowerCase()}@${e < 0.3 ? `${la.toLowerCase()}.co` : "gmail.com"}` } : {}) });
    }
  }
  return [...by.values()].sort((a, b) => b.followers - a.followers);
}

/** The order they're asked in: people who boosted more launches like yours first, then reach. */
export const askOrder = (a: Booster, b: Booster) => b.launches.length - a.launches.length || b.followers - a.followers;

/** The price ask the person sends from their own X account (a draft; they can change it). */
export function askMessage(p: Pick<Booster, "name">, o: { company: string; offer: string; by?: string; link?: string }): string {
  return `Hi ${p.name.split(" ")[0]}, we're launching ${o.company}${o.by ? ` on ${o.by}` : " soon"}: ${o.offer}. You shared a few launches like ours, so I wanted to ask: do you take paid quote posts? What's your price for a quote post, a post or a thread?${o.link ? ` Reply here, or put it in this 30-second form: ${o.link}` : ""}`;
}

/** A typed reply's price: "$300", "300 for a quote", "250 per thread". */
export function readPrice(text: string): { price: number; format?: Booster["format"] } | null {
  const m = text.match(/\$?\s?(\d[\d,]*(?:\.\d+)?)\s*(k\b)?/i);
  if (!m) return null;
  const price = dollars(`${m[1]}${m[2] ?? ""}`);
  if (price === null) return null;
  const format = /thread/i.test(text) ? "thread" : /quote/i.test(text) ? "quote" : /post|tweet/i.test(text) ? "post" : undefined;
  return { price, ...(format ? { format } : {}) };
}
/** A price typed by a person: "300", "$1,200", "1.5k". Commas only between thousands ("300,50" is refused, not read
 *  as $30,050); $1 to $1,000,000; nothing else. */
export function dollars(s: string): number | null {
  const t = String(s ?? "").replace(/[$\s]/g, "").toLowerCase();
  const m = t.match(/^(\d{1,3}(?:,\d{3})+|\d+)(\.\d{1,2})?(k)?$/);
  if (!m) return null;
  // Cents are kept: a typed $1,250.75 must not come back as $1,251.
  const n = Math.round(Number(`${m[1]!.replace(/,/g, "")}${m[2] ?? ""}`) * (m[3] ? 1000 : 1) * 100) / 100;
  return Number.isFinite(n) && n >= 1 && n <= 1_000_000 ? n : null;
}

/** Cost per 1,000 followers: the main measure when picking. */
export const perK = (p: Pick<Booster, "price" | "followers">) => (p.price && p.followers ? (p.price / p.followers) * 1000 : Infinity);

/** Who to pay within the budget: cheapest reach first, people who boosted more launches like yours ahead at the
 *  same price; never over the budget. */
export function pickWithin(people: Booster[], budget: number): { keys: string[]; total: number; reach: number; line: string } {
  const priced = people.filter((p) => p.price && (p.state === "price" || p.state === "picked"))
    .sort((a, b) => perK(a) / (1 + 0.25 * (a.launches.length - 1)) - perK(b) / (1 + 0.25 * (b.launches.length - 1)));
  const keys: string[] = []; let total = 0, reach = 0;
  for (const p of priced) if (total + p.price! <= budget) { keys.push(p.key); total += p.price!; reach += p.followers; }
  const line = keys.length ? `${keys.length} people for $${total.toLocaleString("en-US")} of $${budget.toLocaleString("en-US")}: ${reach.toLocaleString("en-US")} followers, $${(total / reach * 1000).toFixed(2)} per 1,000` : "No one fits the budget yet";
  return { keys, total, reach, line };
}

export type FinderGroup = "asked" | "price" | "picked" | "new" | "no" | "all";
const RANK = { picked: 0, price: 1, asked: 2, new: 3, no: 4 } as const;
/** One group of people for the page (300 at most) and the count of every group: the work to do first (asked, waiting
 *  for a price), then prices, picks, not asked. */
export function finderGroup(people: Booster[], want?: string): { state: FinderGroup; counts: Record<FinderGroup, number>; rows: Booster[] } {
  const counts = { asked: 0, price: 0, picked: 0, new: 0, no: 0, all: people.length } as Record<FinderGroup, number>;
  for (const p of people) counts[p.state]++;
  const order: FinderGroup[] = ["asked", "price", "picked", "new", "no", "all"];
  const state = order.includes(want as FinderGroup) && counts[want as FinderGroup] ? (want as FinderGroup) : order.find((k) => counts[k] > 0) ?? "all";
  const rows = people.filter((p) => state === "all" || p.state === state).sort((a, b) => RANK[a.state] - RANK[b.state] || b.launches.length - a.launches.length || b.followers - a.followers).slice(0, 300);
  return { state, counts, rows };
}

export function finderSummary(launches: Launch[], people: Booster[], budget: number): FinderSummary {
  const picked = people.filter((p) => p.state === "picked");
  return {
    launches: launches.length, people: people.length,
    asked: people.filter((p) => p.state === "asked" || p.state === "price" || p.state === "picked" || (p.state === "no" && !!p.askedOn)).length,
    prices: people.filter((p) => p.price).length,
    picked: picked.length, spent: picked.reduce((n, p) => n + (p.price ?? 0), 0), budget,
    test: launches.some((l) => l.test) || people.some((p) => p.test),
  };
}

/** Price replies while the price form isn't built: in the demo and test, about 31% of the asked reply with a price. */
export function sampleReplies(people: Booster[], key: string): Booster[] {
  const r = seeded(`replies:${key}`);
  return people.map((p) => p.state !== "asked" || r() > 0.31 ? p : { ...p, state: "price" as const, price: Math.max(40, Math.round((p.followers / 1000) * (2 + r() * 9) / 10) * 10), format: (["quote", "post", "thread"] as const)[Math.floor(r() * 3)] });
}

// ── Sending the asks: email where there's one, a DM from their own X account otherwise ──────────
/** DMs a day from an X account that hasn't been sending them: under 10 on day 1, 10–15, 15–20, then about 5 more a
 *  day up to the cap (30–50 is a safe day). An account that already sends DMs starts at the cap. */
export const DM_RAMP = [8, 12, 18, 24, 30, 35, 40, 45, 50];
export const dmCap = (daysSent: number, o: Pick<Outreach, "warmed" | "max"> = {}) => { const max = Math.min(50, o.max ?? 40); return o.warmed ? max : Math.min(max, DM_RAMP[Math.min(daysSent, DM_RAMP.length - 1)]!); };
/** Days the person has sent DMs on before today (the ramp counts sending days, not calendar days). */
export const dmDays = (people: Booster[], today: string) => new Set(people.map((p) => p.dmSentOn).filter((d): d is string => !!d && d < today)).size;
const DAY = 86_400_000;
const daysBetween = (a: string, b: string) => Math.round((Date.parse(b) - Date.parse(a)) / DAY);
/** Emailed, no answer two days later: they go on the DM list too. */
export const EMAIL_THEN_DM_DAYS = 2;

/** Today's asks: everyone with an email not yet emailed; today's DMs (already on the list, then the next ones). */
export function readyToday(people: Booster[], today: string, o: Outreach = {}) {
  const day = dmDays(people, today);
  const cap = dmCap(day, o);
  const email = people.filter((p) => p.state === "new" && p.email && !p.emailedOn).sort(askOrder);
  const sent = people.filter((p) => p.dmSentOn === today).length;
  const due = people.filter((p) => p.dmDue === today && !p.dmSentOn && p.state !== "no");
  const next = people.filter((p) => !p.dmDue && !p.dmSentOn && ((p.state === "new" && !p.email) || (p.state === "asked" && p.emailedOn && (p.emailAnswer === "bounced" || (!p.emailAnswer && daysBetween(p.emailedOn, today) >= EMAIL_THEN_DM_DAYS)))))
    // Emailed and quiet first (they've heard of us), then the rest in ask order.
    .sort((a, b) => Number(!!b.emailedOn) - Number(!!a.emailedOn) || askOrder(a, b));
  const room = Math.max(0, cap - sent - due.length);
  return { day: day + 1, cap, sent, due, add: next.slice(0, room), email, left: Math.max(0, next.length - room) };
}

/** The email ask: same words as the DM, a subject, and one follow-up three days later in the same thread. */
export function emailAsk(p: Pick<Booster, "name">, o: { company: string; offer: string; by?: string; link?: string }) {
  const first = p.name.split(" ")[0];
  return {
    subject: `Paid post for ${o.company}'s launch?`,
    body: `Hi ${first},\n\nWe're launching ${o.company}${o.by ? ` on ${o.by}` : " soon"}: ${o.offer}. You shared a few launches like ours on X, so I wanted to ask: do you take paid posts? What would you charge for a quote post, a post or a thread?\n\n${o.link ? `It takes 30 seconds here: ${o.link}\n\n` : ""}Thanks!`,
    followup: `Hi ${first}, just bringing this back up in case it got buried.${o.link ? ` If you're open to it, your price goes here: ${o.link}` : ""}`,
  };
}
/** The finder's today block (chief.finder summary.today). */
export type FinderToday = { day: number; cap: number; sent: number; dms: Booster[]; toAdd: number; emailReady: number; emailPreview: Booster[]; emailed: number; withEmail: number;
  sender: Outreach["sender"] | null; inboxes: number | null; perDay: number | null; warmed: boolean };

/** The finder's "today": the DM list (sent ones kept, in order), the ramp, emails ready and how they go out. */
export function todayOf(people: Booster[], o: Outreach, day = new Date().toISOString().slice(0, 10)): FinderToday {
  const r = readyToday(people, day, o);
  return { day: r.day, cap: r.cap, sent: r.sent, dms: people.filter((p) => p.dmDue === day && p.state !== "no").sort((a, b) => Number(!!a.dmSentOn) - Number(!!b.dmSentOn)).slice(0, 60),
    toAdd: r.add.length, emailReady: r.email.length, emailPreview: r.email.slice(0, 5), emailed: people.filter((p) => p.emailedOn).length, withEmail: people.filter((p) => p.email).length,
    sender: o.sender ?? null, inboxes: o.inboxes ?? null, perDay: o.perDay ?? null, warmed: !!o.warmed };
}

/** Answers to the price-ask emails (from the sending tool) onto the people: the strongest answer wins. */
export function withEmailAnswers(people: Booster[], answers: { email: string; kind: NonNullable<Booster["emailAnswer"]> }[]): { people: Booster[]; changed: Booster[] } {
  const RANK = { bounced: 1, unsubscribed: 2, replied: 3 } as const;
  const by = new Map<string, NonNullable<Booster["emailAnswer"]>>();
  for (const a of answers) { const k = a.email.toLowerCase(); const was = by.get(k); if (!was || RANK[a.kind] > RANK[was]) by.set(k, a.kind); }
  const changed: Booster[] = [];
  const out = people.map((p) => {
    const a = p.email && p.emailedOn ? by.get(p.email.toLowerCase()) : undefined;
    if (!a || (p.emailAnswer && RANK[p.emailAnswer] >= RANK[a])) return p;
    const n = { ...p, emailAnswer: a, ...(a === "unsubscribed" && p.state === "asked" ? { state: "no" as const } : {}) };
    changed.push(n); return n;
  });
  return { people: out, changed };
}
