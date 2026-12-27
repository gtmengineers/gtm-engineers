// Checks: approving a post keeps the picture it was approved with; changing that picture (a new version, an
// earlier one picked, another infographic) asks for approval again; a post that missed its time can be posted now or later.
// Run: npm run check:merge -- approved-picture (web/).
import assert from "node:assert/strict";

process.env.NEXT_PUBLIC_APP_MODE = "live";
(globalThis as any).window = { addEventListener() {} };
(globalThis as any).document = { addEventListener() {}, visibilityState: "visible" };
let up = true; const asked: string[] = [];
(globalThis as any).fetch = async (url: string, init?: { body?: string }) => {
  assert.equal(url, "/api/social/unschedule"); asked.push(JSON.parse(init!.body!).id);
  return up ? Response.json({ version: 2 }) : Response.json({ error: "It's going out right now", code: "posting" }, { status: 409 });
};
const { gtm, slidesOfPost, cantSend } = await import("../../src/lib/gtm");
const { gtmNow, set } = await import("../../src/lib/gtm/state");
const settle = () => new Promise((r) => setTimeout(r, 5));
const ver = (k: string) => ({ keys: [k], at: "", note: "", lookId: "", kind: "single" as const, plan: { title: "T" } as any, checks: [] });
const post = (id: string) => gtmNow().social.posts.find((p) => p.id === id)!;
const later = new Date(Date.now() + 86_400_000).toISOString();

const ig = gtm.newIg({ source: { kind: "idea", text: "Tips" }, lookId: "", kind: "single" });
gtm.addVersion(ig, ver("a"));
const id = gtm.writeNew("image", "profile", "Hello there"); const page = gtm.writeNew("image", "page", "For the page");
set((g) => { for (const p of g.social.posts) { p.infographicId = ig; p.slot = later; } });
gtm.approvePost(id); gtm.approvePost(page);
assert.deepEqual([post(id).state, post(page).state], ["scheduled", "ready"]);
assert.deepEqual(post(id).picture, { ig, keys: ["a"] }, "the approved picture is kept");

gtm.pickVersion(ig, 0); await settle();
assert.equal(asked.length, 0, "the same version again changes nothing");

gtm.addVersion(ig, ver("b")); await settle();
assert.deepEqual(asked, [id, page], "both are taken back for a new yes");
assert.deepEqual([post(id).state, post(page).state], ["review", "review"]);
assert.deepEqual(slidesOfPost(gtmNow(), post(id)), ["b"], "the draft shows the new picture");
gtm.approvePost(id);
assert.deepEqual(post(id).picture?.keys, ["b"]);

// The server can't take it off (it's going out): it goes out, and shows, with the approved picture.
up = false; gtm.pickVersion(ig, 0); await settle();
assert.equal(post(id).state, "scheduled");
assert.deepEqual(slidesOfPost(gtmNow(), post(id)), ["b"]);
up = true;

// Scheduled before pictures were kept with the post: the change keeps the one it had.
set((g) => { g.social.posts.find((p) => p.id === id)!.picture = undefined; });
gtm.addVersion(ig, ver("c")); await settle();
assert.deepEqual([post(id).state, post(id).picture?.keys], ["review", ["a"]]);

// Missed its time: a new time keeps everything and is approved again; or it's posted now.
set((g) => { const p = g.social.posts.find((x) => x.id === id)!; p.failed = { reason: "Missed its time (2026-01-01 09:00 UTC) · post it now or pick a new time", at: "" }; p.slot = "2026-01-01T09:00:00.000Z"; });
gtm.moveSlot(id, later); gtm.approvePost(id);
assert.deepEqual([post(id).state, post(id).slot, post(id).failed, post(id).text], ["scheduled", later, undefined, "Hello there"]);

// Longer than LinkedIn takes from an app: said before approving, never cut.
gtm.addVersion(ig, { ...ver("d"), keys: Array.from({ length: 21 }, (_, i) => `s${i}`) }); await settle();
assert.match(cantSend(gtmNow(), post(id)) ?? "", /up to 20 slides/);

console.log("approved picture: all checks passed");
process.exit(0);
