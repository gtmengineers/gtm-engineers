// Node's Social, Write, Swipe and Infographics helpers on fixed inputs, for crates/areas/tests/social_vectors.rs.
// Also writes the 17 format skills as JSON (crates/areas/src/write/skills.json), so the Rust prompts use Node's words.
// Run from .pa-ref (the Node app root): tsx <this> <out.json> <skills.json>
import { writeFileSync } from "node:fs";
const NOW = Date.parse("2026-12-18T12:00:00.000Z");
Date.now = () => NOW;
const F = await import(process.cwd() + "/pipeline/write/format.ts");
const S = await import(process.cwd() + "/pipeline/write/skills.ts");
const CM = await import(process.cwd() + "/pipeline/social/comments.ts");
const T = await import(process.cwd() + "/pipeline/social/trending.ts");
const P = await import(process.cwd() + "/pipeline/social/publish.ts");
const SC = await import(process.cwd() + "/lib/swipe-core.ts");
const TG = await import(process.cwd() + "/pipeline/swipe/tag.ts");
const E = await import(process.cwd() + "/pipeline/infographics/engine.ts");
const I = await import(process.cwd() + "/pipeline/infographics/illustrate.ts");
const PDF = await import(process.cwd() + "/lib/pdf.ts");

const ago = (h: number) => new Date(NOW - h * 36e5).toISOString();
const long = "x".repeat(90);
const para = (n: number) => Array.from({ length: n }, (_, k) => `Renewal step ${k} keeps the notice date on one list your team checks each Monday.`).join(" ");
const nsrc = { kind: "text", text: "newsletter: Fernway Notes\nsite: fernway.com\n## Lead piece\nRenewals: https://fernway.com/blog/renewals\n## Call to action\nBook a demo" };
const slides = Array.from({ length: 8 }, (_, i) => ({ texts: [i ? "Point" : "Cut renewals missed to zero", "short body"] }));
const bro = Array.from({ length: 10 }, (_, i) => `Line ${i}`).join("\n");
const xsrc = { kind: "x", text: "The best GTM engineers build systems not tables and ship every single week", author: "Sam" };
const ship = { kind: "text", text: "The team's words: exporting invoices meant copying them. Changes: feat: CSV export for invoices" };
const prompts = (n: number, brand = 0) => ({ prompts: Array.from({ length: n }, (_, i) => ({ text: i < brand ? `Does Corvane Labs work with Splunk for a team of ${i + 5}?` : `Which SOC automation tool suits a ${i + 20}-person fintech security team on Splunk?` })) });
const kw = { kind: "text", text: "site: https://www.fernway.com/\n- contract software | 100\n- clm tool | 50\n- contract management | 80\n- renewal tracking | 10" };
const rsaSrc = { kind: "text", text: "## Ad group: Contracts\n## Ad group: Renewals" };
const H = (n: number) => Array.from({ length: n }, (_, i) => `Headline number ${i}`);
const checks: [string, unknown, unknown?][] = [
  ["linkedin-post", null], ["linkedin-post", "text"], ["linkedin-post", { text: "" }],
  ["linkedin-post", { text: `Short hook\n\nBody. Comment YES below #a #b #c` }], ["linkedin-post", { text: `${long}\n\nbody` }],
  ["linkedin-post", { text: "Who owns renewals?\n\nBody." }], ["linkedin-post", { text: `Cold email volume hides a targeting problem\n${bro}` }],
  ["linkedin-post", { text: "Hook here\n\nSee https://a.co and https://b.co. Let's dive in — the result? Great! " + "y".repeat(2000) }],
  ["linkedin-post", { text: "It's not a tool problem, it's a process problem. 𝐁𝐨𝐥𝐝 text. Am I wrong?" }],
  ["x-to-linkedin", { text: "Saw this from Sam on X.\n\nThey build systems not tables and ship every single week." }, xsrc],
  ["x-to-linkedin", { text: "Our team learned the same: shipping weekly beat planning." }, xsrc],
  ["x-to-linkedin", { text: "Credit given", credit: "Sam" }, xsrc],
  ["carousel", { angles: [{}, {}, {}], slides }], ["carousel", { angles: [{}], slides: slides.slice(0, 3) }],
  ["carousel", { angles: [1, 2], slides: [{ texts: ["One two three four five six seven eight nine ten"] }, { texts: [Array(60).fill("w").join(" ")] }, {}, {}, {}], post: "Delve in!" }],
  ["short-video", { beats: [] }], ["short-video", { beats: [{ say: "one two three four five six seven eight nine ten eleven twelve thirteen", caption: "a b c d e f g h", at: "0s" }, { say: "x" }], post: "ok" }],
  ["short-video", { beats: [{ say: "Short hook here", caption: "Three word *caption*\nfour words in it", at: "0:00" }] }],
  ["newsletter-section", { body: "too short", subjects: ["a", "b", "c"], preview: "x" }],
  ["newsletter-section", { body: "word ".repeat(300) + " https://a.co https://b.co https://c.co", subjects: ["Re: your renewals", "b", "c".repeat(60)], preview: "it has b in it" }],
  ["newsletter-issue", { subjects: [{ subject: "The 3-minute renewal check", preview: "Do it every Monday and no contract renews without a decision." }, { subject: "How we stopped surprise renewals", preview: "One list, one owner per contract, and a weekly look at what is due." }, { subject: "400 contracts, every date known", preview: "What one ops lead did in two weeks without hiring a lawyer." }],
    blocks: [{ kind: "heading", text: "Stop finding out from the invoice" }, { kind: "text", text: para(18) }, { kind: "button", text: "Read the full check", href: "https://fernway.com/blog/renewals" }, { kind: "divider", text: "" }, { kind: "heading", text: "New: approval routing" }, { kind: "text", text: para(8) }, { kind: "button", text: "Book a demo", href: "https://fernway.com/demo" }] }, nsrc],
  ["newsletter-issue", { subjects: [{ subject: "Re: your renewals", preview: "short" }], blocks: [{ kind: "text", text: "Too short." }, { kind: "button", text: "Go", href: "https://other.com/x" }, { kind: "quote", text: "x" }] }, nsrc],
  ["x-thread", { posts: ["see https://a.co", "2", "3", "4", "5", "6"] }], ["x-thread", { posts: ["a".repeat(300)] }],
  ["ai-prompts", prompts(22, 2), { kind: "text", text: "", author: "Corvane Labs" }], ["ai-prompts", prompts(22, 12), { kind: "text", text: "", author: "Corvane Labs" }],
  ["ai-prompts", { prompts: [{ text: "soc tools" }, { text: "What is a CLM?" }, { text: "what is contract software" }, { text: "What are renewals" }, { text: "soc tools" }] }, { kind: "text", text: "" }],
  ["talking-points", { points: [{ idea: "a", opening: "Who owns renewals?", posts: [] }] }],
  ["talking-points", { points: [{ opening: "Lists are dead weight.\nSignals win.", format: "list", posts: [1] }, { opening: "Lists again", format: "x", posts: [2] }, { opening: "z".repeat(240), format: "y", posts: [3] }] }, { kind: "text", text: "lists are dead weight signals win every time" }],
  ["content-atoms", { atoms: [{ text: "Why does onboarding fail?\n\nbody" }] }],
  ["content-atoms", { atoms: [{ text: long }, { text: "Comment below to get it" }, { text: "fine" }, { text: "q".repeat(2100) }] }],
  ["ship-post", { change: "CSV export", post: "We're excited to announce CSV export. It's 3x faster.", update: { body: "", subjects: [] } }, ship],
  ["ship-post", { change: "CSV export", post: "Exporting invoices meant copying them by hand.\n\nNow it's one click to a spreadsheet.", update: { body: "Invoices export to CSV now.", subjects: ["CSV export"] } }, ship],
  ["ship-post", { post: "" }],
  ["comment-picks", { picks: [{ post: 1, tier: 3, comment: "Great post! See https://x.co" }] }], ["comment-picks", { picks: [{ post: 1, tier: 2, comment: "One. Two. Three." }] }],
  ["comment-picks", { picks: [{ post: 2, tier: 1, comment: "Fair point on renewals. We saw it too. And again. Then more. Five." }, { post: 2, tier: 3, comment: "" }] }],
  ["ad-groups", { campaigns: [{ adGroups: [{ name: "Contract software and more words here", keywords: ["contract software", "clm tool"], landing: "https://fernway.com/x" }, { name: "B", keywords: ["clm tool", "made up"], landing: "https://other.com" }] }], unplaced: [] }, kw],
  ["ad-groups", { campaigns: [] }, kw],
  ["ad-group-names", { groups: [{ id: "g1", name: "Contracts", promise: "one two three", landing: "fernway.com/a" }, { id: "g2", name: "contracts", promise: "a b c d e f g h i j k l m", landing: "https://x.com" }, { id: "g3", name: "" }] }, { kind: "text", text: "site: fernway.com\n### g1 | camp | kw\n### g2 | camp | kw\n### g4 | camp | kw" }],
  ["rsa", { ads: [{ adGroup: "Contracts", headlines: H(15), descriptions: ["a", "b", "c", "d"], path1: "ok", path2: "has space" }, { adGroup: "Other", headlines: [...H(13), "Headline number 0", "A very long headline that goes past thirty!"], descriptions: ["x".repeat(95)] , path1: "x".repeat(20) }] }, rsaSrc],
  ["rsa", { ads: [{ adGroup: "Contracts", headlines: [...H(14), "SHOUTING words"], descriptions: ["B2B CRM is fine", "b", "c", "d"] }] }, rsaSrc],
  ["post-review", { top: [{ id: "zz" }], bottom: [], next: ["a"] }, { kind: "text", text: "id=p1 · …" }],
  ["post-review", { top: [{ id: "p1", why: "p1 was good" }, { id: "p2", why: Array(31).fill("w").join(" ") }], bottom: [{ id: "p1", lesson: "x" }], next: ["a", "b", "c"] }, { kind: "text", text: "id=p1 id=p2" }],
  ["blog-image", { alt: "Image of a chart", file: "Chart 1" }], ["blog-image", { alt: "A team reviewing renewal dates on one shared contract list", file: "renewal-list", texts: ["one two three four five six seven", "ok"] }],
];
const tells = ["Most cold email shouldn't be sent. Fix the reason first.", "It's not a tool problem, it's a process problem. Let's dive in! The result? 3x — fast.", "This is a game-changer for us", "Not just faster, but better.", "Visit https://a.co/!x", "plain", "We leverage synergy daily", "𝐁𝐨𝐥𝐝"];
const shared = [["The best GTM engineers build systems not tables", "they build systems not tables every week"], ["short text", "short text"], ["a b c d e f", "x a b c d e f y"], ["One, two! three four five six.", "one two three four five six"]];
const promptsFor = [
  [{ companyId: "c", format: "linkedin-post", source: { kind: "idea", text: "renewals" } }, ""],
  [{ companyId: "c", format: "x-to-linkedin", source: { kind: "x", title: "A post", text: "Body text", url: "https://x.com/a/status/1", author: "Sam", ageHours: 5 }, account: "page", extra: "keep it short" }, "Company: Fernway (fernway.com)\nTone: plain"],
  [{ companyId: "c", format: "rsa", source: { kind: "text", text: "z".repeat(13000) }, account: "profile" }, "v"],
  [{ companyId: "c", format: "carousel", source: { kind: "text", text: "z".repeat(13000), ageHours: 0 } }, ""],
];

// Comments: one post per author (their best), the last 48 hours first.
const rows = [
  { id: "a1", author: "Ana", role: "CEO", text: "Fresh one", url: "u1", posted_at: ago(2), likes: 5, comments: 1, shares: 0, topic: "GTM", rested: null },
  { id: "a2", author: " ana ", role: null, text: "Older but big", url: null, posted_at: ago(72), likes: 500, comments: 10, shares: 0, topic: "GTM", rested: null },
  { id: "b1", author: "Raj", role: null, text: "Raj low", url: null, posted_at: ago(10), likes: 1, comments: 0, shares: 0, topic: "GTM", rested: ago(50) },
  { id: "b2", author: "Raj", role: null, text: "Raj high", url: null, posted_at: ago(20), likes: 10, comments: 2, shares: 1, topic: "GTM", rested: ago(50) },
  { id: "c1", author: "", role: null, text: "No author", url: null, posted_at: null, likes: 3, comments: 0, shares: 0, topic: "SOC", rested: null },
  { id: "d1", author: "Old", role: "VP", text: "Old post", url: null, posted_at: ago(100), likes: 50, comments: 5, shares: 1, topic: "SOC", rested: null },
  { id: "e1", author: "Mid", role: null, text: "Fresh mid", url: null, posted_at: ago(30), likes: 2, comments: 0, shares: 0, topic: "SOC", rested: null },
];
const chosen = CM.choose(rows as any);
const posts = chosen.map((r: any, i: number) => ({ n: i + 1, id: r.id, author: r.author, role: r.role, url: r.url, text: r.text, postedAt: r.posted_at, likes: r.likes, comments: r.comments, topic: r.topic }));
const keep = [[{ post: 1, comment: "a" }, { post: 1, comment: "dup" }, { post: 99 }, { post: "2" }, null, { post: 3 }], "nope", Array.from({ length: 14 }, (_, i) => ({ post: (i % 6) + 1 }))];

// Publishing
const conns = [
  { person: "profile", user: "co", name: "Sam", status: "active", account_id: "ca_1", account_info: { urn: "urn:li:person:AbC", name: "Sam Rivera", pages: [{ urn: "urn:li:organization:111", name: "Corvane Labs" }, { urn: "urn:li:organization:222", name: "Fernway" }] }, account_info_at: null, prefs: null },
  { person: "mate1", user: "co_li_mate1", name: "Ana", status: "active", account_id: "ca_2", account_info: { urn: "urn:li:person:Ana", name: "Ana Ruiz", pages: [] }, account_info_at: null, prefs: null },
  { person: "mate2", user: "co_li_mate2", name: "Raj", status: "expired", account_id: "ca_3", account_info: { urn: "urn:li:person:Raj", name: "Raj", pages: [] }, account_info_at: null, prefs: null },
  { person: "mate3", user: "co_li_mate3", name: "", status: "active", account_id: "ca_4", account_info: null, account_info_at: null, prefs: null },
];
const noPages = [{ ...conns[1], person: "profile" }];
const authorCases = [
  [{ account: "page" }, { conns, postAs: "urn:li:organization:222" }], [{ account: "page" }, { conns, postAs: null }], [{ account: "page" }, { conns: noPages, postAs: null }],
  [{ account: "page" }, { conns: [], postAs: null }], [{ account: "page" }, { conns: [{ ...conns[2], person: "profile" }], postAs: null }],
  [{ account: "profile" }, { conns, postAs: "urn:li:person:Ana" }], [{ account: "profile" }, { conns, postAs: null }], [{ account: "profile" }, { conns: [conns[1]], postAs: null }],
  [{ account: "profile" }, { conns: [{ ...conns[2], person: "profile" }], postAs: null }], [{ account: "mate1" }, { conns, postAs: null }], [{ account: "mate2" }, { conns, postAs: null }],
  [{ account: "mate3" }, { conns, postAs: null }], [{ account: "nobody" }, { conns, postAs: null }], [{ account: "known" }, { conns, postAs: null }],
  [{ account: "page" }, { conns: [conns[1], { ...conns[0], person: "x" }], postAs: null }],
];
const nameOf = (id: string) => (id === "known" ? "Kim" : undefined);
const outcomes = [
  [{ social: { posts: [{ id: "p1", state: "scheduled", log: [] }] } }, { postId: "p1", ok: true, urn: "urn:li:share:1", url: "https://www.linkedin.com/feed/update/urn:li:share:1/", as: "Sam", note: "the first comment couldn't be added" }],
  [{ social: { posts: [{ id: "p1", state: "posted", postUrn: "urn:li:share:1", log: [] }] } }, { postId: "p1", ok: true, urn: "urn:li:share:1", url: null, as: "Sam" }],
  [{ social: { posts: [{ id: "p1", state: "scheduled", failed: { reason: "x", at: "y" } }] } }, { postId: "p1", ok: true, urn: null, url: null, as: "Sam" }],
  [{ social: { posts: [{ id: "p1", state: "scheduled", log: [{ at: "a", text: "b" }] }] } }, { postId: "p1", ok: false, reason: "LinkedIn is busy · try again in a few minutes" }],
  [{ social: { posts: [{ id: "p1", state: "review", log: [] }] } }, { postId: "p1", ok: false, reason: "x" }],
  [{ social: { posts: [] } }, { postId: "p1", ok: false, reason: "x" }],
];
const outNow = new Date("2026-12-03T09:05:00Z");

// Swipe
const tagIn = [
  { url: "https://www.linkedin.com/posts/abc", title: "3 things I learned", text: "3 things I learned building a company\n1. Hire slow" },
  { url: "https://facebook.com/ads/library/?id=1", title: "Free trial", desc: "No card needed. Trusted by 500 teams", hint: "image" },
  { url: "https://x.com/sam/status/1", title: "", text: "Unpopular opinion: you don't need a CRM?" },
  { url: "https://example.com/pricing", title: "Pricing plans", text: "Per month. Compare vs the alternative. Webinar next week 😂" },
  { url: "https://youtube.com/watch?v=1", title: "How to set up step-by-step", text: "" },
  { url: "https://mail.google.com/x", title: "Case study: how Acme cut costs", text: "I started this survey with a checklist template. Demo inside." },
];
const cleanIn = [
  { url: "https://x.com/a?token=1&q=2&API_KEY=3", title: "", folder: "-" }, { url: "ftp://x.com" }, { url: "javascript:alert(1)" }, { url: "https://u:p@x.com/p", title: "T", text: "body\u0001", note: "n", folder: "" },
  { url: "https://x.com", title: "t".repeat(301) }, { url: "https://x.com", image: "data:x" }, { url: "https://x.com", image: "https://img.com/a.png", tags: "a, b ,,c", type: "ad" }, { url: "https://x.com", tags: ["x", 5, ""], type: "bogus" },
  { url: "  https://Example.COM/Path?a=1#h  " }, { url: "https://x.com/" + "a".repeat(2100) }, { url: "" }, { url: 5 },
];
const guess = [["https://www.linkedin.com/posts/x", undefined, undefined], ["https://facebook.com/ads/library?x", undefined, undefined], ["https://x.com/a/status/1"], ["https://threads.net/x"], ["https://youtu.be/x"], ["https://mail.google.com/x"], ["https://a.com", "img", undefined], ["https://a.com", "img", "text"], ["https://a.com"]];
const plat = ["https://linkedin.com/x", "https://instagram.com", "https://adstransparency.google.com", "https://x.com/a", "https://twitter.com", "https://notx.com", "https://youtu.be/a", "https://tiktok.com", "https://reddit.com", "https://sub.substack.com", "https://a.com"];
const whys = [["Number hook", "List", "Data"], ["Humour"], ["Unknown", "Offer"], []];

// Infographics
const who = { name: "Ana Ruiz", site: "fernway.io" };
const plan1 = { title: "T", slides: [{ role: "single", texts: ["Title", "Swipe left", "Point A", "Point A"], arrangement: "Top to bottom" }] };
const planC = { title: "C", slides: [{ role: "cover", texts: ["Cover title"], arrangement: "Center" }, { role: "point", texts: ["1", "Step one", "Swipe →"], arrangement: "" }, { role: "closing", texts: ["Save this", "Follow Ana"], arrangement: "x" }] };
const brand = { name: "Fernway", colors: ["#1F3A5F", "#F2B134"], fonts: { head: "Inter", body: "" }, dos: ["One idea per image"], donts: ["Gavels"] };
const brand0 = { name: "the brand", colors: [], fonts: { head: "", body: "" }, dos: [], donts: [] };
const lookA = { id: "pop", name: "Bold pop", layout: "", finish: "Loud.", kind: "single" };
const lookB = { name: "Your look", layout: "A grid of 4", finish: "Soft.", kind: "carousel" };
const picIns = [
  { look: lookA, brand, w: who, plan: plan1, n: 0, hasExample: true, anchor: false },
  { look: lookB, brand: brand0, w: { name: "the author" }, plan: planC, n: 1, hasExample: true, anchor: true, fix: "Words wrong" },
  { look: { ...lookB, kind: "single" }, brand, w: who, plan: plan1, n: 0, hasExample: false, anchor: false },
  { look: lookB, brand, w: who, plan: planC, n: 2, hasExample: false, anchor: false },
];
const style = { name: "Clean", hint: "calm", font: "'Inter', sans-serif", hand: "Caveat" };
const builds = [
  { words: [" A ", "B", "A", ""], palette: ["#111111"], style, brand, template: { name: "list", hint: "a list" }, mode: "create", refCount: 2, slide: { n: 1, of: 3, role: "cover", anchor: false } },
  { words: ["X"], palette: [], style, brand: brand0, template: { name: "t", hint: "h" }, mode: "polish", refCount: 0, slide: { n: 2, of: 3, anchor: true }, fix: "Misspelled" },
  { words: ["X"], palette: [], style, brand, template: { name: "t", hint: "h" }, mode: "create", refCount: 0 },
];
const jpgs = [new Uint8Array([0xff, 0xd8, 1, 2, 3]), new Uint8Array([0xff, 0xd8, 9])];

const out = {
  now: NOW,
  skillText: Object.fromEntries(Object.keys(S.SKILLS).map((id) => [id, S.skillText(id)])),
  checks: checks.map(([f, o, src]) => ({ f, o: o ?? null, src: src ?? null, out: F.checkFormat(f as any, o, src as any) })),
  tells: tells.map((t) => ({ in: t, out: F.tells(t) })),
  shared: shared.map(([a, b]) => ({ a, b, out: F.sharedRun(a!, b!) })),
  prompts: promptsFor.map(([i, v]) => ({ i, voice: v, out: F.promptFor(i as any, v as string) })),
  choose: { rows, out: chosen.map((r: any) => r.id) },
  keep: keep.map((raw) => ({ raw, out: CM.keepPicks(raw, posts as any) })), posts,
  fromX: T.fromX({ output: { posts: [{ id: 1, text: "hi", authorName: "Ana", authorUsername: "ana", authorFollowers: "900", likeCount: 3, replyCount: 1, retweetCount: 2, quoteCount: 1, bookmarkCount: 4, createdUtc: 1765000000, media: [{ type: "video", url: "https://v" }] }, { id: 2, isReply: true }, { text: "no id" }, { id: "3", text: null, media: [{ type: "photo", mediaUrl: "https://p" }] }, { id: "4", authorFollowers: null, likeCount: "x", media: [] }] } }, "GTM"),
  fromXflat: T.fromX({ posts: [{ id: "9" }] }, "t"),
  fromLinkedIn: T.fromLinkedIn({ elements: [{ id: "1", content: "post", author: { name: "Raj", publicIdentifier: "raj", info: "i".repeat(130) }, linkedinUrl: "https://li/1", postImages: [{ url: "https://a" }, { url: "https://b" }], postedAt: { date: "2026-12-17T10:00:00Z" }, engagement: { likes: 4, comments: "2", shares: 1 } }, { id: "2" }, { id: "3", content: "x", postImages: [{}] }, { id: "4", content: "y", postImages: [{ url: "" }] }] }, "GTM"),
  fromLinkedInOut: T.fromLinkedIn({ output: { elements: [{ id: "5", content: "z" }] } }, "t"),
  escape: ["Post (with brackets) #tag @me [x] {y} <z> a*b_c~d|e\\f", "plain"].map((s) => ({ in: s, out: P.escapeLittleText(s) })),
  plain: ["401 Unauthorized", "403 Not enough permissions", "429 Too Many", "Duplicate post", "fetch failed", "502 bad gateway", "something odd", "Token expired", "scope missing", "ECONNRESET"].map((s) => ({ in: s, out: P.plain(s) })),
  authors: authorCases.map(([p, a]) => ({ p, a, out: (() => { const r = P.authorFor(p as any, a as any, nameOf); return "error" in r ? r : { urn: r.urn, name: r.name, person: (r.conn as any).person }; })() })),
  outcomes: outcomes.map(([doc, o]) => { const d = JSON.parse(JSON.stringify(doc)); const changed = P.applyOutcome(d, o as any, outNow); return { doc, o, changed, after: d }; }),
  outNow: outNow.toISOString(),
  ruleTags: tagIn.map((i) => ({ in: i, out: TG.ruleTags(i as any) })),
  clean: cleanIn.map((i) => ({ in: i, out: SC.cleanInput(i as any) })),
  guess: guess.map(([u, im, t]) => ({ u, im: im ?? null, t: t ?? null, out: SC.guessType(u!, im, t) })),
  platform: plat.map((u) => ({ in: u, out: SC.platformOf(u) })),
  why: whys.map((t) => ({ in: t, out: SC.whyFromTags(t) })),
  wordsOn: [[plan1, 0, who], [planC, 0, who], [planC, 1, { name: "Bo" }], [planC, 2, who]].map(([p, n, w]) => ({ p, n, w, out: E.wordsOn(p as any, n as number, w as any) })),
  makePrompt: picIns.map((p) => ({ in: p, out: E.makePrompt(p as any) })),
  buildPrompt: builds.map((p) => ({ in: p, out: I.buildPrompt(p as any) })),
  pdf: { w: 1080, h: 1080, out: Buffer.from(PDF.pdfFromJpegs(jpgs, 1080, 1080)).toString("base64"), jpgs: jpgs.map((j) => Buffer.from(j).toString("base64")) },
};
writeFileSync(process.argv[2]!, JSON.stringify(out, null, 1));
writeFileSync(process.argv[3]!, JSON.stringify(S.SKILLS, null, 1));
