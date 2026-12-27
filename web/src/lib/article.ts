// Blog workflow rules. One place for:
//   - what counts as an article page (another page of theirs is rewritten only when they picked that),
//   - the blanks and leftover filler a draft can't be approved or published with.
// Used by the browser (ideas, audit, approve, publish) and the server (the publish refusal), so both agree.

/** Folders that hold articles on most sites. A page directly inside one ("/blog/x") is an article. */
const ARTICLE_DIR = /^\/(?:[a-z0-9-]+\/)?(?:blog|blogs|guides?|articles?|insights|news|posts|learn|knowledge|knowledge-base|resources\/(?:blog|articles|guides))\/[^/?#]+/i;

/** The public path of a link or path ("https://x.com/a/b/?q" → "/a/b/"). */
export function pathOf(url: string | undefined): string {
  if (!url) return "";
  const u = url.trim();
  try { return new URL(/^https?:\/\//i.test(u) ? u : `https://x.invalid${u.startsWith("/") ? "" : "/"}${u}`).pathname; } catch { return ""; }
}

/** The site folder their posts go in, as a public path: "resources/blog" → "/resources/blog/"; content-only roots
 *  ("content/", "src/content/", "_posts") are dropped because the site doesn't serve them under that name. */
export function publicFolder(folder?: string): string {
  const f = (folder ?? "").replace(/^\/+|\/+$/g, "").replace(/^(?:src\/)?(?:content|public|pages|app)\//i, "").replace(/^_posts$/i, "blog");
  return f ? `/${f}/` : "";
}

/** Is this address one of the site's articles (blog post, guide), not a service, product or company page? */
export function isArticlePath(url: string | undefined, folder?: string): boolean {
  const p = pathOf(url); if (!p || p === "/") return false;
  const f = publicFolder(folder);
  if (f && p.toLowerCase().startsWith(f.toLowerCase()) && p.length > f.length) return true;
  return ARTICLE_DIR.test(p);
}

/** Where new articles go when nothing else says so: the GitHub default folder and the address before a target is picked
 *  ("content/guides" → fernway.io/guides/<slug>/). One value, so the preview, the approve dialog, publishing and
 *  repurposed posts never name different addresses. */
export const DEFAULT_ARTICLE_FOLDER = "content/guides";

export type Leftover = { blockId: string; kind: "blank" | "filler" | "empty"; text: string };
/** Said when the body has nothing in it. How long an article should be is
 *  the person's call. */
export const NO_TEXT = "no text yet";

/** Text the editor's Add buttons used to insert, and template lines a writer leaves behind. */
const FILLER = new Set(["new heading", "new paragraph", "new paragraph.", "1. first step\n2. second step", "lorem ipsum"]);
/** "[NEED: your result]", "[add a customer quote]", "[insert stat]", "[your scene]". */
const BLANK = /\[(?:NEED\b[^\]]*|(?:add|insert|your|placeholder|tbd|todo|before publish(?:ing)?|before you publish|replace with|editor.?s? note|note to (?:the )?editor)\b[^\]]*)\](?!\()/i;
/** The first blank in a piece of text (a LinkedIn post can't be approved or sent with one). */
export const blankIn = (text: string | undefined) => BLANK.exec(text ?? "")?.[0];

/** Everything in a draft that must be filled or removed before it can go out. */
export function leftovers(blocks: { id: string; kind: string; text: string }[]): Leftover[] {
  const out: Leftover[] = [];
  // The write-it-yourself skeleton's "Answer: …" lines are one thing to do (write those sections), not one each.
  const hints: string[] = [];
  for (const b of blocks) {
    if (b.kind === "image") continue;
    const t = (b.text ?? "").trim();
    const m = BLANK.exec(t);
    if (m) { out.push({ blockId: b.id, kind: "blank", text: m[0] }); continue; }
    // The write-it-yourself skeleton's "Answer: What is …?" is a hint (shown as a grey placeholder), not content.
    if (/^Answer: .+/.test(t)) { hints.push(b.id); continue; }
    if (FILLER.has(t.toLowerCase()) || /^lorem ipsum/i.test(t)) out.push({ blockId: b.id, kind: "filler", text: t.split("\n")[0]! });
    else if (!t && b.kind !== "h1") out.push({ blockId: b.id, kind: "empty", text: b.kind === "h2" ? "heading" : b.kind === "list" ? "list" : "paragraph" });
  }
  if (hints.length) out.push({ blockId: hints[0]!, kind: "empty", text: hints.length === 1 ? "section to write" : `${hints.length} sections to write` });
  const text = blocks.some((b) => !["h1", "h2", "image"].includes(b.kind) && (b.text ?? "").trim());
  if (!text && blocks.length) out.unshift({ blockId: (blocks.find((b) => b.kind !== "h1") ?? blocks[0]!).id, kind: "empty", text: NO_TEXT });
  return out;
}

/** "2 to fix before approving" in words: what each leftover is, plainly. */
export const leftoverLine = (l: Leftover) => (l.kind === "blank" ? `A blank to fill in: ${l.text}` : l.kind === "filler" ? `Leftover text: “${l.text}”`
  : l.text === NO_TEXT ? "The draft has no text yet. Write it first" : /sections? to write$/.test(l.text) ? `${/^\d/.test(l.text) ? l.text.replace(/^(\d+)/, "$1") : "1 section"} still to write: the grey hints show what each answers` : `An empty ${l.text}: type in it or delete it`);

/** Same check on finished HTML or Markdown (the server's last look before anything goes to their site). */
export function leftoversInText(text: string): string[] {
  const out: string[] = [];
  const m = BLANK.exec(text); if (m) out.push(m[0]);
  if (!text.replace(/<h[1-6][^>]*>[\s\S]*?<\/h[1-6]>/gi, " ").replace(/<[^>]+>/g, " ").replace(/^#+\s.*$/gm, " ").trim()) out.push(NO_TEXT);
  if (/(?:^|\n)1\. first step\n2\. second step(?:\n|$)|<ol>\s*<li>first step<\/li>\s*<li>second step<\/li>\s*<\/ol>/i.test(text)) out.push("First step");
  for (const f of ["New heading", "New paragraph", "Lorem ipsum"]) if (new RegExp(`(^|>|\\n)\\s*(?:\\d\\.\\s*)?${f}\\.?\\s*(<|\\n|$)`, "i").test(text)) out.push(f);
  return out;
}
