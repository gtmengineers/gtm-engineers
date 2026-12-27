// An article's lists read the same wherever they were made: the server's conversion (its stored expectations, shared
// with the Rust test same_as_the_app), a pasted article, and what publishing writes. Bullets stay bullets.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { markdownToBlocks } from "../../src/lib/import-article";
import { liveScore } from "../../src/lib/score";
import { bare, blocksToHtml, blocksToMarkdown } from "../../src/lib/markdown";

type B = Parameters<typeof blocksToMarkdown>[0];
type Page = Parameters<typeof liveScore>[0];
const { markdown, scores } = JSON.parse(readFileSync("../crates/server/vectors/mcp-text.json", "utf8")) as { markdown: { md: string; blocks: { kind: string; text: string }[] }[]; scores: { page: Page; markdown: string; title: string; score: object | null }[] };
const lists = (bs: { kind: string; text: string }[]) => bs.filter((b) => b.kind === "list").map((b) => ({ numbered: /^\d/.test(b.text), items: b.text.split("\n").map(bare) }));
let n = 0;
for (const c of markdown) {
  assert.deepEqual(lists(markdownToBlocks(c.md)), lists(c.blocks), c.md);
  n += lists(c.blocks).length;
}
assert.ok(n >= 4, "the stored cases have lists");

// Its Content Score is the same number in the editor and for the AI tools.
for (const c of scores) {
  const blocks = [{ id: "t", kind: "h1", text: c.title }, ...markdownToBlocks(c.markdown).filter((b) => b.kind !== "h1").map((b) => ({ ...b, text: b.kind === "list" ? b.text.replace(/^• /gm, "") : b.text }))] as B;
  const got = liveScore(c.page, blocks, []);
  assert.equal(!!got, !!c.score, c.page.keyword);
  if (got && c.score) assert.deepEqual(JSON.parse(JSON.stringify(Object.fromEntries(Object.keys(c.score).map((k) => [k, got[k as keyof typeof got]])))), c.score, c.page.keyword);
}

// The server keeps a bullet as a plain line, a pasted article as "• one": both publish as bullets.
for (const text of ["one\ntwo", "• one\n• two"]) {
  const b = [{ id: "a", kind: "list", text }] as B;
  assert.equal(blocksToMarkdown(b), "- one\n- two");
  assert.match(blocksToHtml(b), /<ul><li>one<\/li><li>two<\/li><\/ul>/);
}
assert.equal(blocksToMarkdown([{ id: "a", kind: "list", text: "1. one\n2. two" }] as B), "1. one\n2. two");

// A bullet keeps its bold words and its link, in Markdown and on the page.
const rich = [{ id: "a", kind: "list", text: "**Notice period**: when to say so\nSee our renewal calendar\n* a starred one" }] as B;
const o = { links: [{ url: "/blog/renewal-calendar", anchor: "renewal calendar", placed: true }] };
assert.equal(blocksToMarkdown(rich, o), "- **Notice period**: when to say so\n- See our [renewal calendar](/blog/renewal-calendar)\n- a starred one");
assert.match(blocksToHtml(rich, o), /<li>See our <a [^>]*href="\/blog\/renewal-calendar"[^>]*>renewal calendar<\/a><\/li>/);
console.log("article lists: ok");
