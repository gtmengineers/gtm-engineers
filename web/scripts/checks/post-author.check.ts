// Checks: a post keeps the person or page it was approved for; changing Post as is only for new posts, and
// choosing someone else on one scheduled post is the yes for that post.
// Run: npm run check:merge -- post-author (web/).
import assert from "node:assert/strict";

process.env.NEXT_PUBLIC_APP_MODE = "live";
(globalThis as any).window = { addEventListener() {} };
(globalThis as any).document = { addEventListener() {}, visibilityState: "visible" };
const { gtm } = await import("../../src/lib/gtm");
const { gtmNow, set } = await import("../../src/lib/gtm/state");
const A = await import("../../src/lib/gtm/li-author");
const post = (id: string) => gtmNow().social.posts.find((p) => p.id === id)!;

const sam = { urn: "urn:li:person:Sam", name: "Sam" }, acme = { urn: "urn:li:organization:1", name: "Acme" };
const li = (postAs: string | null, pages = [acme]) => ({ people: [{ person: "profile", ...sam, status: "active" }], authors: [{ ...sam, page: false }, ...pages.map((x) => ({ ...x, page: true }))], postAs });
A.setLiNow(li(acme.urn));

// Approving keeps the page chosen today; the screen says so.
const id = gtm.writeNew("text", "profile", "Hello there");
assert.equal(A.goesOutAs(gtmNow(), post(id)), "Acme", "a draft follows Post as");
gtm.approvePost(id);
assert.deepEqual(post(id).postAs, acme);

// One scheduled before posts kept their author stays with the old choice when Post as changes.
const old = gtm.writeNew("text", "profile", "Older"); set((g) => { const p = g.social.posts.find((x) => x.id === old)!; p.state = "scheduled"; });
const was = li(acme.urn); gtm.keepAuthors(was); A.setLiNow(li(sam.urn));
assert.deepEqual([post(id).postAs, post(old).postAs], [acme, acme]);
const next = gtm.writeNew("text", "profile", "New"); gtm.approvePost(next);
assert.deepEqual(post(next).postAs, sam, "a new post follows the new choice");

// Someone else for one scheduled post: chosen on the post, still scheduled, and in its history.
const c = A.authorOf("profile", li(sam.urn)); gtm.setAccount(id, c.account, c.author);
assert.deepEqual([post(id).state, post(id).postAs], ["scheduled", sam]);
assert.match(post(id).log[0]!.text, /goes out as: Sam/);

// The page isn't connected any more: said, still the chosen one, and offered only as a name.
const gone = li(sam.urn, []);
assert.equal(A.authorGone(post(old), gone), true);
assert.equal(A.authorValue(post(old), gone), acme.urn);
assert.deepEqual(A.authorChoices(post(old), [{ id: "profile", name: "Sam" }], gone).map((x) => [x.value, !!x.gone]), [["profile", false], [acme.urn, true]]);
// The founder isn't connected: nobody else is written down for them.
A.setLiNow({ people: [{ person: "profile", ...sam, status: "expired" }], authors: [{ urn: "urn:li:person:Ana", name: "Ana", page: false }], postAs: "urn:li:person:Ana" });
assert.equal(A.authorFor("profile"), undefined);
// A post moved to the company page is posted by hand, so it's off the schedule.
gtm.setAccount(next, "page");
assert.deepEqual([post(next).state, post(next).postAs], ["ready", undefined]);
console.log("post author: ok");
process.exit(0);   // the store keeps its save timer open
