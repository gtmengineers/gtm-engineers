// @demo-data — read only by lib/data/demo/creatives.ts.
import type { MediaWorkRow } from "@/contracts/linkedin";
// Creatives demo data (Fernway, made up). Brand: navy #1e2a5a, coral, Inter. Products: Fernway CLM, Clause Library.
// The campaign in flight: "SOC 2 in a day" (3 proof ads from the ad library wait for Sarah, as in the frame's Work).
import type { AdSpec } from "../../linkedin/_shared/visuals";

export const IDEAS: { id: string; title: string; why: string; quote: string; on: boolean }[] = [
  { id: "i1", title: "SOC 2 in a day, not a quarter", why: "Buyers' words: “the audit ate our quarter” (G2 reviews, 14 mentions)", quote: "The evidence hunt took longer than the audit.", on: true },
  { id: "i2", title: "0 missed renewals in 3 months", why: "Your proof: Brightwell Legal (Knowledge)", quote: "We stopped finding renewals after they happened.", on: true },
  { id: "i3", title: "Your clause library is lying to you", why: "Competitors' live ads all say “AI”; none talk about stale clauses", quote: "Half our templates were two versions old.", on: true },
  { id: "i4", title: "Find any clause in 3 seconds", why: "Search is the top feature in your demo requests", quote: "I search by what it says, not the file name.", on: false },
  { id: "i5", title: "Renewals you can see coming", why: "Matches the Evaluating stage in ABM", quote: "", on: false },
];

export const PICS: { idea: string; ad: AdSpec; check?: "spelling" | "logo" }[] = [
  { idea: "SOC 2 in a day, not a quarter", ad: { layout: "product", headline: "SOC 2 in a day, not a quarter", sub: "Every contract and clause your auditor asks for, in one place.", cta: "Book a demo", look: "navy" } },
  { idea: "SOC 2 in a day, not a quarter", ad: { layout: "bold", headline: "The audit took one day.", sub: "Because every DPA was already in Fernway.", cta: "See how", look: "paper" } },
  { idea: "0 missed renewals in 3 months", ad: { layout: "stat", big: "0", headline: "missed renewals in 3 months", sub: "Brightwell Legal, after moving renewals to Fernway.", cta: "Read the story", look: "paper" } },
  { idea: "0 missed renewals in 3 months", ad: { layout: "quote", headline: "We stopped finding renewals after they happened.", sub: "Ops lead, Brightwell Legal", cta: "Read the story", look: "navy" } },
  { idea: "Your clause library is lying to you", ad: { layout: "bold", headline: "Your clause library is lying to you.", sub: "Fernway checks every clause against what you signed.", cta: "Try it free", look: "coral" } },
  { idea: "Your clause library is lying to you", ad: { layout: "check", headline: "Clauses you can trust", cta: "See how it works", look: "paper" }, check: "spelling" },
];

export const SIZES = [
  { id: "li-1x1", label: "LinkedIn · square", ratio: "1:1" as const }, { id: "li-4x5", label: "LinkedIn · tall", ratio: "4:5" as const },
  { id: "li-wide", label: "LinkedIn · wide", ratio: "1.91:1" as const }, { id: "meta-9x16", label: "Meta · story", ratio: "9:16" as const },
];

export const APPROVED: { id: string; ad: AdSpec; ratio: "1:1" | "4:5" | "1.91:1" | "9:16"; where: string; kind: "Picture" | "Video"; when: string }[] = [
  { id: "a1", ad: { layout: "product", headline: "SOC 2 in a day, not a quarter", sub: "Every contract your auditor asks for, in one place.", cta: "Book a demo", look: "navy" }, ratio: "4:5", where: "LinkedIn · Meta", kind: "Picture", when: "Dec 4" },
  { id: "a2", ad: { layout: "stat", big: "0", headline: "missed renewals in 3 months", sub: "Brightwell Legal", cta: "Read the story", look: "paper" }, ratio: "1:1", where: "LinkedIn", kind: "Picture", when: "Dec 3" },
  { id: "a3", ad: { layout: "quote", headline: "We stopped finding renewals after they happened.", sub: "Ops lead, Brightwell Legal", cta: "Read the story", look: "navy" }, ratio: "1:1", where: "Meta", kind: "Picture", when: "Dec 3" },
  { id: "a4", ad: { layout: "bold", headline: "Your clause library is lying to you.", cta: "Try it free", look: "coral" }, ratio: "4:5", where: "LinkedIn · Newsletter", kind: "Picture", when: "Nov 28" },
  { id: "a5", ad: { layout: "check", headline: "Renewals you can see coming", cta: "See how it works", look: "paper" }, ratio: "1.91:1", where: "Google", kind: "Picture", when: "Nov 26" },
  { id: "a6", ad: { layout: "product", headline: "Find any clause in 3 seconds", cta: "Book a demo", look: "paper" }, ratio: "4:5", where: "Meta", kind: "Picture", when: "Nov 21" },
];

export const SWIPES: { id: string; title: string; board: string; tags: string[]; from: string; why: string }[] = [
  { id: "s1", title: "Big number, one line", board: "Hooks", tags: ["big number", "social proof"], from: "LinkedIn · Ramp", why: "One number does the whole pitch; the logo stays small." },
  { id: "s2", title: "Customer quote over a photo", board: "Proof", tags: ["quote", "photo"], from: "LinkedIn · Gong", why: "A real face and a plain quote read as honest." },
  { id: "s3", title: "Before / after table", board: "Hooks", tags: ["comparison"], from: "X · @legalopsdaily", why: "Two columns make the change obvious in a second." },
  { id: "s4", title: "Checklist carousel cover", board: "Carousels", tags: ["checklist", "carousel"], from: "LinkedIn · Nina Raman", why: "Saved 3× more than her text posts." },
  { id: "s5", title: "Product UI, one feature lit", board: "Product", tags: ["product UI"], from: "Chrome extension · Notion", why: "Shows the thing; one highlight tells you where to look." },
  { id: "s6", title: "Bold claim, coral block", board: "Hooks", tags: ["bold claim"], from: "Instagram export", why: "High contrast stops the scroll." },
];

export const SHOTS = [
  { t: "0–3 s", who: "Presenter", line: "Your auditor asks for 38 documents.", big: "38 DOCUMENTS", how: "AI shot", img: "/video/fx/headline-slam.jpg" },
  { t: "3–7 s", who: "Voice-over", line: "Most teams spend a quarter finding them.", big: "A QUARTER", how: "My clip", img: "/video/fx/k-room.jpg" },
  { t: "7–11 s", who: "Graphic", line: "Fernway keeps every contract and DPA in one place.", big: "ONE PLACE", how: "Graphic", img: "/video/fx/k-tiles.jpg" },
  { t: "11–15 s", who: "Presenter", line: "We sent our auditor one link.", big: "ONE LINK", how: "AI shot", img: "/video/fx/word-pop-line.jpg" },
  { t: "15–18 s", who: "Graphic", line: "SOC 2 in a day. fernway.io", big: "BOOK A DEMO", how: "Graphic", img: "/video/fx/follow-card.jpg" },
];

export const MOMENTS = [
  { t: "0:00", line: "Renewals don't sneak up on you.", fx: "Headline slam", img: "/video/fx/headline-slam.jpg" },
  { t: "0:04", line: "They sneak up on your calendar.", fx: "Word pop", img: "/video/fx/word-pop-line.jpg" },
  { t: "0:09", line: "Here's the 90-day list we use.", fx: "Phone in hand", img: "/video/fx/k-phone.jpg" },
  { t: "0:15", line: "One owner per contract.", fx: "Line by line", img: "/video/fx/line-by-line-slide.jpg" },
  { t: "0:22", line: "Five clauses, twenty minutes.", fx: "Count up", img: "/video/fx/count-up.jpg" },
  { t: "0:31", line: "That's the whole trick.", fx: "Raw take card", img: "/video/fx/raw-take-card.jpg" },
  { t: "0:38", line: "Grab the checklist below.", fx: "Comment call", img: "/video/fx/comment-cta.jpg" },
];

export const CLIPS = [
  { t: "Why our first CLM rollout failed", at: "04:12", len: "38 s", keep: true, img: "/video/fx/k-behind.jpg" },
  { t: "The 90-day renewal list", at: "11:40", len: "44 s", keep: true, img: "/video/fx/k-moody.jpg" },
  { t: "What auditors read first", at: "19:05", len: "31 s", keep: true, img: "/video/fx/k-room.jpg" },
  { t: "A named owner beats a reminder", at: "27:51", len: "29 s", keep: true, img: "/video/fx/k-chips.jpg" },
  { t: "Audience question: AI redlining", at: "36:20", len: "52 s", keep: false, img: "/video/fx/k-cards.jpg" },
  { t: "Pricing for small teams", at: "41:02", len: "24 s", keep: false, img: "/video/fx/k-chat.jpg" },
];

export const PRESENTERS = [
  { name: "Maya", sub: "Made up · calm, 30s", photo: "/lp-photos/p-emily-carter-600.webp" },
  { name: "Daniel", sub: "Made up · warm, 40s", photo: "/lp-photos/p-dan-brooks-600.webp" },
  { name: "Sarah Kim", sub: "Your own · permission from Sarah Kim, Dec 2", photo: "/lp-photos/p-sarah-chen-600.webp" },
];

export const FX_CREDIT = "Effect previews use footage by Adam Lyttle and Trent Peek (CC BY)";

/** What the agent is doing (Work panel, Waiting on you, needs-you count): served as `creatives.home`. */
export const WORK: MediaWorkRow[] = [
  { id: "n1", group: "needs", title: "Approve 3 draft ads", sub: "SOC 2 in a day · from the ad library · 4:5", primary: { label: "Review 3 ads", open: "make:pictures" } },
  { id: "n2", group: "needs", title: "Pick a hook: Renewals in 42 seconds", sub: "Short video · 3 options", primary: { label: "Pick a hook", open: "editor:hook" } },
  { id: "r1", group: "running", title: "Making slides: 5 clauses to check", sub: "Slide 4 of 10 · about 8 min left · $0.28", progress: [4, 10] },
  { id: "w1", group: "waiting", who: "Marcus", title: "Marcus approves 4 pictures: Clause library launch", sub: "Waiting for Marcus since 11:20 AM · reminded tomorrow 9:00" },
  { id: "s1", group: "scheduled", title: "X bookmarks sync", sub: "Off · $0.10 per 100 posts", primary: { label: "Turn on" } },
  { id: "d1", group: "done", title: "Approved: SOC 2 in a day · 4 sizes", sub: "Dec 4 · LinkedIn, Meta" },
  { id: "d2", group: "done", title: "Approved: Brightwell quote · 1:1", sub: "Dec 3 · Meta" },
  { id: "d3", group: "done", title: "Video: Renewals in 42 seconds", sub: "Dec 2 · downloaded" },
];
