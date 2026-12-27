// Golden vectors for the PR area's pure helpers: Node's answers, read by crates/areas/tests/pr_vectors.rs.
// Run from .pa-ref (the Node app root): env -i PATH="$PATH" HOME=… TZ=UTC node_modules/.bin/tsx <this file> <out.json>
import { writeFileSync } from "node:fs";
const NOW = Date.parse("2026-11-03T10:00:00.000Z");
Date.now = () => NOW;
const root = process.cwd();
const D = await import(root + "/pipeline/pr/digests.ts");
const DA = await import(root + "/pipeline/pr/data.ts");
const GP = await import(root + "/pipeline/pr/guest-posts.ts");
const L = await import(root + "/pipeline/pr/listings.ts");
const A = await import(root + "/pipeline/pr/answers.ts");
const P = await import(root + "/pipeline/pr/pitches.ts");
const PD = await import(root + "/pipeline/pr/podcasts.ts");
const R = await import(root + "/lib/pr-rules.ts");
const F = await import(root + "/pipeline/pr/fixtures.ts");

const RECEIVED = Date.parse("2026-11-03T13:00:00.000Z");
const out: Record<string, unknown> = {};

// Digests.
const generic = `Reporter: Ana Silva\nOutlet: Ops Today\nTopic: Procurement teams and contract renewals\nDeadline: Friday 5pm ET\nReply to: ana@opstoday.example\nLooking for: Procurement leads; B2B only\nDetails: Short quotes on how you track renewals.`;
const digests: [string | null, string][] = [
  ["HARO", F.HARO_SAMPLE.text], ["Source of Sources", F.SOS_SAMPLE.text], ["Help a B2B Writer", F.B2B_SAMPLE.text],
  ["HARO", F.HARO_CONFIRM.text], ["Help a B2B Writer", generic], ["Source of Sources", F.SOS_SAMPLE.text.replace(/QUERY:/g, "TOPIC:")],
  ["HARO", F.HARO_SAMPLE.text.replace(/\n/g, "\r\n")], ["HARO", F.HARO_SAMPLE.text.replace(/ /g, "\u00a0")], [null, generic],
];
out.digests = digests.map(([source, text]) => ({ source, text, out: D.parseDigest(source as any, text, new Date(RECEIVED)) }));
const deadlines = ["5:00 PM EST - 6 November", "12:00 PM EST - 5 November", "November 6, 2026, 12:00 PM ET", "Nov 4, 5pm PT", "2026-11-05 17:00 GMT",
  "Friday 5pm ET", "Tomorrow", "ASAP", "Nov 30", "December 2 at noon", "3pm EST Nov 9", "6 Nov 2026 09:30 BST", "1/12/2026", "",
  "Monday, November 9 at 11:59 PM PST", "Nov 4, 5pm PDT", "2026-11-07T10:00:00Z", "10am CET 8 November", "Jan 5"];
out.deadlines = deadlines.map((s) => ({ in: s, out: D.parseDeadline(s, new Date(RECEIVED)) }));
const froms = [F.HARO_SAMPLE.from, F.SOS_SAMPLE.from, F.B2B_SAMPLE.from, "x@mail.mentionmatch.com", "Dana <dana@gmail.com>", "HARO <haro@helpareporter.com.evil.example>",
  "noreply@connectively.us", "Reporter <reporter@helpareporter.net>", "", "plain text no address", "Weird <A.B@Mail.SourceOfSources.com>."];
out.sources = froms.map((f) => ({ in: f, source: D.sourceOf(f), address: D.addressOf(f) }));
out.criteria = [
  [undefined, "Looking for founders. Must have switched tools."], ["CFOs or finance directors only. UK data preferred.", ""],
  ["- In-house counsel\n- Real numbers", "x"], ["Finance leaders; UK-based preferred; must share real renewal data", ""],
  [undefined, "No vendors please. Experts only, e.g. lawyers."], ["", "Please be a CMO at a SaaS company with 50+ staff."],
].map(([req, wants]) => ({ req: req ?? null, wants, out: D.criteriaOf(req, wants as string) }));
out.formats = [[undefined, "Please share survey data"], ["Email answers", ""], [undefined, "Happy to do a 15-minute call"], ["Phone interview", ""], [undefined, "Quick quotes please"], ["", "numbers and stats"]]
  .map(([fmt, text]) => ({ fmt: fmt ?? null, text, out: D.formatOf(fmt, text as string) }));
out.html = ["<p>Hello<br>World</p><script>x()</script><style>.a{}</style>", "<div>A &amp; B &lt;c&gt; &nbsp;d</div>\n\n\n\n<p>e</p>", "plain"]
  .map((h) => ({ in: h, out: D.htmlToText(h) }));
out.links = ["see https://a.example/x and https://a.example/x, (https://b.example/y) <https://c.example/z> https://d.example", "none"]
  .map((t) => ({ in: t, out: D.linksOf(t) }));

// Data helpers.
out.dates = ["2 hours ago", "3 days ago", "1 week ago", "5 min ago", "2 months ago", "Oct 30, 2026", "2026-10-29T08:00:00Z", "2026-10-29", "yesterday", "", null, 1730000000000, "10 days ago"]
  .map((v) => ({ in: v, out: DA.dateOf(v, NOW) }));
const news = [
  { title: "Auto-renewals are costing mid-size companies", url: "https://bizdaily.example/auto-renewals", date: "2 hours ago", publisher: "Biz Daily" },
  { title: "Quillbase raises", url: "https://www.techwire.example/q", publishedDate: "2026-11-02T10:00:00.000Z", author: "Sam Ortiz", snippet: "  lots   of   space " },
  { title: "", url: "https://x.example" }, { title: "No link" }, { name: "Alt keys", link: "https://alt.example/a", source: { name: "Alt" }, authors: ["Ann Lee", "Bo"] },
  { title: "Obj author", url: "https://o.example/a", author: { name: "Jo Park" }, published_at: "Oct 30, 2026", description: "d" },
];
out.news = news.map((r) => ({ in: r, out: DA.newsRow(r, NOW) }));
out.bylines = ["# Renewal traps\nBy Priya Raman\n\nCompanies miss...", "Title\nBy The Editorial Team\n", "x\nWritten by Ana de Souza\n", "Author: Marco Bell | Oct 3",
  "by staff", "BY JOHN SMITH\n", "No author here.", "Posted by Admin", "By Dr. Lena Ortiz, MD\n"].map((t) => ({ in: t, out: DA.bylineOf(t) }));
out.names = ["Priya Raman", "Ana de Souza", "The Editorial Team", "Admin", "J", "Mary-Kate O'Neil", "John Smith Jr Esq Extra Long Name Here", "staff writer", "Lena Ortiz"]
  .map((n) => ({ in: n, out: DA.plausibleName(n) }));
out.reviews = ["Fernway Reviews\n4.7 out of 5\n8 reviews\n...", "Rated 4.5/5 from 1,204 reviews", "No reviews yet", "4.9 stars (312 ratings)", "1 review"]
  .map((t) => ({ in: t, out: DA.reviewsOf(t) }));
const showBody = { podcasts: { items: [{ uri: "spotify:show:4rOoJ6Egrf8K2IrywzwOMk", name: "Legal Ops Weekly", publisher: "Jamie Lee", description: "Weekly talk on legal operations. More at legalopsweekly.com" }, { external_urls: { spotify: "https://open.spotify.com/show/abc123" }, name: "Second", publisher: "P", type: "show" }] } };
const epBody = { episodes: [{ uri: "spotify:episode:aaa111", name: "Contract renewals without spreadsheets", release_date: "2026-10-28" }, { uri: "spotify:episode:bbb222", name: "Hiring your first legal ops lead", release_date: "2026-10-21" }, { type: "episode", name: "No uri", releaseDate: { isoString: "2026-10-30T00:00:00Z" } }] };
out.shows = [showBody, {}, { data: [showBody.podcasts.items[0]] }].map((b) => ({ in: b, out: DA.showsOf(b) }));
out.episodes = [epBody, {}].map((b) => ({ in: b, out: DA.episodesOf(b) }));
out.siteOf = ["Weekly talk on legal operations. More at legalopsweekly.com", "Visit https://www.show.example/about for more", "no site", "email me@host.example"]
  .map((t) => ({ in: t, out: PD.siteOf(t) }));

// Guest posts.
const results = [
  { url: "https://legalopsjournal.example/write-for-us", title: "Write for us | Legal Ops Journal" }, { url: "https://www.medium.com/tag/legal-ops", title: "Legal ops on Medium" },
  { url: "https://guestpostlists.example/blogs", title: "300+ sites that accept guest posts" }, { url: "https://contractcorner.example/contribute", title: "Contribute – Contract Corner" },
  { url: "https://legalopsjournal.example/guest-post-guidelines", title: "Guest post guidelines" }, { link: "https://alt.example/contribute", title: "Alt" }, { url: "not a url" },
];
out.sites = [{ in: results, out: GP.sitesFrom(results) }];
out.maxWords = ["Posts between 800 and 1,200 words.", "Max 1500 words", "up to 2,000 words please", "no limit mentioned", "1000-1500 words", "Under 900 words.", "minimum 600 words"]
  .map((t) => ({ in: t, out: GP.maxWords(t) }));
const draft = "## Renewals nobody owns\n\n" + "Small legal teams lose renewals. ".repeat(150) + "\n\nWe wrote up the checklist at [Fernway](https://fernway.io/guides/renewals).\n\nDana Cole is COO at Fernway.";
out.checkDraft = [[draft, "fernway.io", 1200], [draft + " https://fernway.io/a https://www.fernway.io/b", "fernway.io", 500], ["short — with a dash", "fernway.io", null], ["", "x.example", null]]
  .map(([t, site, max]) => ({ text: t, site, max, out: GP.checkDraft(t as string, site as string, max as number | null) }));
out.guidelines = ["Write for us\n\nWe publish guides for legal ops teams. Posts between 800 and 1,200 words. Pitch editor@legalopsjournal.example first.\nhttps://legalopsjournal.example/blog/x", "", "x".repeat(2000)]
  .map((t) => ({ in: t, out: GP.guidelinesOf(t) }));

// Rules, answers, pitches.
const profile = (over: any = {}) => ({ company: "Fernway", site: "fernway.io", offerings: ["Contract management software"], buyers: "Legal ops", sellerType: "saas", facts: ["Founded in 2019", "Used by 400 B2B teams"],
  proof: [{ id: "p1", fact: "Northwind cut contract review from 5 days to 2 days", type: "case study" }], topics: ["contract renewals"],
  spokesperson: { name: "Dana Cole", title: "COO", email: "dana@fernway.io", bio: "Dana runs operations at Fernway." }, competitors: [{ domain: "quillbase.com", name: "quillbase" }], ...over });
const profiles = [profile(), profile({ spokesperson: { name: "", title: "", email: "", bio: "" }, proof: [], company: "", site: "" }), profile({ proof: [{ id: "n", fact: "73% faster", type: "number" }] })];
out.profiles = profiles;
const answers = ["We moved 400 contracts out of shared drives in six weeks. Northwind cut contract review from 5 days to 2 days.", "We grew 73% — fast.", "", "word ".repeat(160),
  "[Add a customer result here]", "Prices rose 3.5%, then 12,000 users."];
out.answers = answers.flatMap((t) => profiles.map((_, pi) => [undefined, "", "x@y.example"].map((reply_to) => ({ answer: t, profile: pi, replyTo: reply_to ?? null, out: A.checkAnswer(t, profiles[pi] as any, reply_to === undefined ? {} : { reply_to }) })))).flat();
out.composeAnswer = [["  Hello there.  ", 0, "Dana Whitfield"], ["x", 1, ""], ["y", 0, " Lead space"]].map(([a, pi, name]) => ({ answer: a, profile: pi, name, out: A.compose(a as string, profiles[pi as number] as any, { journalist_name: name as string }) }));
const articles = [{ title: "Renewal traps in contract software", url: "u1" }, { title: "Procurement renewals checklist for finance", url: "u2" }, { title: "Something else entirely here", url: "u3" }, { title: "Fourth article about renewal traps contract", url: "u4" }];
out.tied = ["Your piece \"Renewal traps in contract software\" made a point.", "Loved your recent work.", "Your procurement renewals checklist was spot on.", "renewal traps", "Fourth article about renewal traps contract"]
  .map((o) => ({ opening: o, out: R.tiedTo(articles, o) }));
const pitches = [{ subject: "A view", body: "Small teams miss renewals.\n\n{proof}", exclusive: "", embargo: null, competitor_ok: false },
  { subject: "Quillbase news", body: "Unlike Quillbase, we cut review time by 73% in 2025 with 3 people.", exclusive: "exclusive", embargo: null, competitor_ok: false },
  { subject: "x", body: "word ".repeat(200), exclusive: "embargo", embargo: "2026-11-20T00:00:00.000Z", competitor_ok: true },
  { subject: "y", body: "Needs [add a customer result] — here", exclusive: "", embargo: null, competitor_ok: true }];
const msgs = [{ opening: "Your piece \"Renewal traps in contract software\" made a point.", to_email: "p@x.example", email_status: "verified" }, { opening: "", to_email: null, email_status: null },
  { opening: "Loved your recent work.", to_email: "a@b.example", email_status: "unverified" }, { opening: "Your procurement renewals checklist was spot on.", to_email: "a@b.example", email_status: "catch_all" }];
out.articles = articles;
out.pitches = pitches;
out.msgs = msgs;
out.checks = pitches.flatMap((pi, a) => msgs.map((m, b) => profiles.map((pr, c) => ({ pitch: a, msg: b, profile: c, body: P.bodyOf(pi as any, pr as any), out: P.checksFor(pi, m, articles, pr as any, { email_status: m.email_status as any }) })))).flat();
out.composePitch = [["Opening.", "Body.", "Priya Raman", 0], ["  o ", " b ", "", 1]].map(([o, b, n, pi]) => ({ opening: o, body: b, name: n, profile: pi, out: P.compose(o as string, b as string, n as string, profiles[pi as number] as any) }));
out.workingDays = [["2026-11-03T10:00:00.000Z", 4], ["2026-11-06T10:00:00.000Z", 1], ["2026-11-07T10:00:00.000Z", 1], ["2026-11-03T10:00:00.000Z", 0], ["2026-12-31T23:00:00.000Z", 3]]
  .map(([from, n]) => ({ from, n, out: P.addWorkingDays(from as string, n as number).toISOString() }));
out.keywords = [[0, "contract management"], [0, ""], [1, "CRM Software"], [0, "  "]].map(([pi, cat]) => ({ profile: pi, category: cat, out: L.keywordFor(profiles[pi as number] as any, cat as string) }));
out.keywords = [...(out.keywords as any[]), { profile: -1, category: "", out: L.keywordFor(profile({ offerings: [], topics: [] }) as any, "") }];
out.constants = { OPT_OUT: R.OPT_OUT, ANSWER_MAX_WORDS: R.ANSWER_MAX_WORDS, PITCH_MAX_WORDS: R.PITCH_MAX_WORDS, COOL_DOWN_DAYS: R.COOL_DOWN_DAYS, REVIEW_BAR: L.REVIEW_BAR, SOURCES: D.SOURCES };

writeFileSync(process.argv[2]!, JSON.stringify(out, null, 1) + "\n");
console.log("pr vectors:", Object.entries(out).map(([k, v]) => `${k} ${Array.isArray(v) ? v.length : 1}`).join(", "));
