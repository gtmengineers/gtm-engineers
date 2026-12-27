// What a chat or the server writes arrives on the screens without the browser's own checks and details: a post that
// names a competitor and an account whose size nobody knows must not look checked, or be given made-up facts.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { keepDone, postFlags, sameFlags } from "../../src/lib/gtm/shared";
import { startAccount } from "../../src/lib/abm-flow";
import { showSender } from "../../src/components/agent-outbound/live-bits";
import { atLabel } from "../../src/lib/gtm/state";
import type { Post } from "../../src/lib/gtm/types";

const post = { id: "p", title: "x", text: "80% of teams miss a renewal.", state: "review", flags: [] } as unknown as Post;
const found = postFlags(post);
assert.ok(found.some((f) => f.level === "red" && f.text.includes("80%")), "a number with no source is flagged");
assert.equal(sameFlags(post.flags, found), false);
assert.equal(sameFlags(found, postFlags(post)), true, "checked again: nothing to save");
const ok = found.map((f) => ({ ...f, done: true }));
assert.ok(keepDone(ok, postFlags(post)).every((f) => f.done), "what the person marked OK stays OK");
assert.match(readFileSync("src/app/agent/linkedin/_ui/live.tsx", "utf8"), /if \(known\) gtm\.checkPost\(p\.id\)/);
assert.match(readFileSync("src/app/agent/newsletter/_ui/live-issue.tsx", "utf8"), /if \(known\) gtm\.checkIssue\(i\.id\)/);

// A write that stopped says so, and "write it yourself" takes it off your AI (it did nothing while the text was empty).
const li = readFileSync("src/app/agent/linkedin/_ui/live.tsx", "utf8");
assert.match(li, /const mine = \(\) => \{ gtm\.takeOver\(p\.id\); setEditing\(true\); \}/);
assert.ok(li.indexOf("p.writeFailed ? (") < li.indexOf("it keeps writing"), "the failure is shown before the spinner");

const live = { by: "You", quarter: "Q1 2027" };
const bare = startAccount({ name: "Acme", domain: "acme.com", starts: "target", owner: "–", why: "Added in a chat" }, 0, live);
assert.equal(bare.industry, ""); assert.equal(bare.employees, 0);
const full = startAccount({ name: "Acme", domain: "acme.com", starts: "target", owner: "–", why: "x", industry: "Software", employees: 80 }, 0, live);
assert.equal(full.industry, "Software"); assert.equal(full.employees, 80);
assert.match(readFileSync("src/lib/abm-flow-store.tsx", "utf8"), /x\.priority = tier/, "the tier asked for in the chat is kept");
// The landing page editor is an embedded page: without its own height it was a 150px strip beside the chat.
assert.match(readFileSync("src/components/agent-frame/old-screen.tsx", "utf8"), /absolute inset-0 size-full/);
// "Every size" was a grey button with no reason when no brand was saved; the server makes them without one.
const more = readFileSync("src/app/agent/creatives/_ui/live-more.tsx", "utf8");
assert.doesNotMatch(more, /disabled=\{busy \|\| !brand/); assert.match(more, /No brand saved yet/);
// The sender's name is the sending tool's to fill: said in words on screen, everything else as written.
assert.equal(showSender("Hi {{first_name}}\n\nBest, {{sendingAccountFirstName}}"), "Hi {{first_name}}\n\nBest, ‹your first name›");
// A creative's time comes as ISO and reads in the person's own zone; an older one is already words.
assert.equal(atLabel("2026-12-27T17:53:00Z"), new Date("2026-12-27T17:53:00Z").toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }));
assert.equal(atLabel("Dec 27, 5:53 PM"), "Dec 27, 5:53 PM");
assert.match(readFileSync("src/app/agent/creatives/_ui/live.tsx", "utf8"), /atLabel\(m\.at\)/);
// A new company's first picture comes from chat: the server saves only `made`, and the rest must still be there.
assert.equal((readFileSync("src/lib/gtm/hooks.ts", "utf8").match(/creatives: \{ \.\.\.i\.creatives, /g) ?? []).length, 2);
console.log("chat work checks: ok");
process.exit(0);
