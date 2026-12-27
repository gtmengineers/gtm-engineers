// Regression checks on the source text: words and calls that came back before. A check whose fix is still open is listed in OPEN: its failure is reported but doesn't fail
// the run, and once it passes it says so (remove it from OPEN to make it a hard gate).
// Run: npm run check:merge regressions    (CHECK_ROOT=<a checkout> runs it on another tree, e.g. an old commit)
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";

// The repo root: CHECK_ROOT, or the first folder up from here that holds web/src and crates (the check runs bundled
// from a temp folder, so it starts from the working folder, as `npm run` sets it).
const ROOT = resolve(process.env.CHECK_ROOT ?? (() => {
  for (let d = process.cwd(); d !== "/"; d = resolve(d, "..")) if (existsSync(join(d, "web", "src")) && existsSync(join(d, "crates"))) return d;
  throw new Error("regressions.check: no repo root above " + process.cwd());
})());

/** Rows whose fix isn't merged yet (fix/codex3): reported, not failing. */
const OPEN: Record<string, string> = {
  "saved-claim": "open: the crash screen still says 'Your work is saved' (routing.tsx:10)",
  "native-confirm": "partly: native confirm() remains in old screens",
  "own-markdown": "partly: the hand-rolled md() in ask-ui.tsx (Search Ask, Outbound agent, Brain, Competitors) still shows tables as pipes",
};

function files(dir: string, exts: RegExp): string[] {
  let out: string[] = [];
  let names: string[] = [];
  try { names = readdirSync(dir); } catch { return out; }
  for (const n of names) {
    if (n === "node_modules" || n === "dist" || n === "target" || n.startsWith(".")) continue;
    const p = join(dir, n);
    const s = statSync(p);
    if (s.isDirectory()) out = out.concat(files(p, exts));
    else if (exts.test(n)) out.push(p);
  }
  return out;
}

/** Lines that aren't comments (// …, /* … *​/ lines, //! and /// docs), with their file and number. */
function codeLines(paths: string[]): { file: string; n: number; line: string }[] {
  const out: { file: string; n: number; line: string }[] = [];
  for (const f of paths) {
    const lines = readFileSync(f, "utf8").split("\n");
    let block = false;
    lines.forEach((line, i) => {
      const t = line.trim();
      if (block) { if (t.includes("*/")) block = false; return; }
      if (t.startsWith("/*") && !t.includes("*/")) { block = true; return; }
      if (t.startsWith("//") || t.startsWith("*") || t.startsWith("/*")) return;
      // A trailing comment isn't screen text either.
      const code = line.replace(/\s\/\/\s.*$/, "");
      out.push({ file: relative(ROOT, f), n: i + 1, line: code });
    });
  }
  return out;
}

const web = files(join(ROOT, "web", "src"), /\.(tsx?|mts)$/).filter((f) => !/\.(test|check|spec)\.tsx?$/.test(f));
const rust = files(join(ROOT, "crates"), /\.rs$/).filter((f) => !/\/tests?\/|tests_\w+\.rs$|_test\.rs$/.test(f));
const webLines = codeLines(web);
const rustLines = codeLines(rust);
const i18n = (() => { try { return Object.keys(JSON.parse(readFileSync(join(ROOT, "web/src/i18n/en.json"), "utf8"))); } catch { return []; } })();

const checks: { id: string; what: string; run: () => string[] }[] = [
  {
    // "Our team has been told" when nothing was sent. Fixed.
    id: "been-told",
    what: "no screen or server text claims our team 'has been told'",
    run: () => [
      ...[...webLines, ...rustLines].filter((l) => /(has|have) been told/i.test(l.line)).map((l) => `${l.file}:${l.n}: ${l.line.trim().slice(0, 120)}`),
      ...i18n.filter((k) => /(has|have) been told/i.test(k)).map((k) => `web/src/i18n/en.json key: ${k.slice(0, 120)}`),
    ],
  },
  {
    // destructive actions with no Undo (the browser's native confirm box). The app's own confirm(true/false)
    // helpers are fine; a bare confirm("…") / window.confirm(…) with a message isn't.
    id: "native-confirm",
    what: "no native confirm(\"…\") boxes in web/src",
    run: () => webLines.filter((l) => /(^|[^.\w])(window\.)?confirm\((?!\s*(true|false)\s*\))/.test(l.line))
      .map((l) => `${l.file}:${l.n}: ${l.line.trim().slice(0, 120)}`),
  },
  {
    // the crash screen promises "Your work is saved" even when unsaved edits are lost. A crash screen may say it
    // only behind a check that nothing is waiting to save.
    id: "saved-claim",
    what: "no crash screen claims 'Your work is saved' unconditionally",
    run: () => webLines.filter((l) => /work is saved/i.test(l.line) && !/pending|unsaved|waiting|dirty|nothingToSave|saved\s*\?/i.test(l.line))
      .map((l) => `${l.file}:${l.n}: ${l.line.trim().slice(0, 120)}`),
  },
  {
    // chats outside the main one (Search Ask, the Outbound agent, Brain, Competitors) showed tables as pipe soup:
    // ask-ui.tsx's own md() instead of the kit's Markdown (marked). Every Markdown / AiText renderer goes through it.
    id: "own-markdown",
    what: "every Markdown / AiText component renders through agent-ui/kit/markdown",
    run: () => web.filter((f) => !/agent-ui\/kit\/markdown\.tsx$/.test(f)).flatMap((f) => {
      const src = readFileSync(f, "utf8");
      if (!/export function (Markdown|AiText)\(/.test(src)) return [];
      return /from ["'][^"']*agent-ui\/kit\/markdown["']|from ["']@\/components\/agent-ui\/kit["']/.test(src) && !/\nfunction md\(text: string\)/.test(src)
        ? [] : [`${relative(ROOT, f)}: renders markdown itself`];
    }),
  },
  {
    // Delete/Backspace anywhere deleted a play step (a window-wide key listener on the play canvas). A step is
    // removed only by a key on the focused step itself (abm-flow/canvas.tsx).
    id: "window-delete-key",
    what: "no window/document-wide Delete/Backspace listener on a play canvas",
    run: () => web.filter((f) => /(canvas|plays?)[\w-]*\.tsx$/.test(f)).flatMap((f) => {
      const lines = readFileSync(f, "utf8").split("\n");
      return lines.flatMap((l, i) => /(window|document)\.addEventListener\(\s*["']keydown["']/.test(l) && lines.slice(Math.max(0, i - 8), i + 1).some((x) => /["'](Delete|Backspace)["']/.test(x))
        ? [`${relative(ROOT, f)}:${i + 1}: ${l.trim().slice(0, 100)}`] : []);
    }),
  },
];

let failed = 0;
for (const c of checks) {
  const bad = c.run();
  if (!bad.length) {
    if (OPEN[c.id]) console.log(`NOW PASSING (remove ${c.id} from OPEN in regressions.check.ts): ${c.what}`);
    else console.log(`ok   ${c.id} ${c.what}`);
    continue;
  }
  if (OPEN[c.id]) { console.log(`KNOWN FAILING ${c.id}, ${OPEN[c.id]}:\n  ${bad.join("\n  ")}`); continue; }
  failed++;
  console.error(`FAIL ${c.id} ${c.what}:\n  ${bad.join("\n  ")}`);
}
if (failed) process.exit(1);
