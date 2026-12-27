// The app's translations (lib/i18n). English text is the key; catalogs live in src/i18n/<code>.json.
//   node scripts/i18n.mjs extract          → src/i18n/en.json: every t()/tn() string in the screens and every tr()/trn()
//                                             in the Rust server and the Mac app, with where it's used
//   node scripts/i18n.mjs status           → per language: how many are missing
//   node scripts/i18n.mjs check            → fails on a t() whose text isn't written out ("literal"), on placeholders
//                                             that differ between English and a translation, and on a stale en.json
//   node scripts/i18n.mjs translate de|all → only the missing strings, with the glossary and the language's tone rules,
//                                             to Codex (codex exec); placeholders checked; merged into the catalog
//   node scripts/i18n.mjs merge de file    → the same check + merge for an answer file from elsewhere
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { spawn } from "node:child_process";

const WEB = join(import.meta.dirname, "..");
const REPO = join(WEB, "..");
const SRC = join(WEB, "src");
const CAT = join(SRC, "i18n");
const WORK = join(REPO, ".dev", "i18n-work");
const LANGS = ["de", "fr", "es", "it", "nl", "pt", "sv", "da", "no", "fi", "ja"];
const TAGS = { de: "de-DE", fr: "fr-FR", es: "es-ES", it: "it-IT", nl: "nl-NL", pt: "pt-PT", sv: "sv-SE", da: "da-DK", no: "nb-NO", fi: "fi-FI", ja: "ja-JP" };
// The same variants as the website (gtmengineers-site/lib/i18n.ts).
const TONE = {
  de: "German (Germany). Formal \"Sie\" throughout, never \"du\". Short, plain business German; avoid long compound nouns when a shorter phrase works.",
  fr: "French (France). \"vous\" throughout. Short, plain business French. Use a non-breaking space before : ; ? ! as French typography does.",
  es: "Spanish (Spain). Use \"tú\" (informal, as modern Spanish SaaS does). Short, plain.",
  it: "Italian (Italy). Use \"tu\" (informal, as modern Italian SaaS does). Short, plain.",
  nl: "Dutch (Netherlands). Use \"je/jij\" (informal). Short, plain.",
  pt: "Portuguese (Portugal, not Brazil). Use \"tu\" forms as European Portuguese SaaS does, or neutral impersonal phrasing. Short, plain.",
  sv: "Swedish. \"du\" throughout. Short, plain.",
  da: "Danish. \"du\" throughout. Short, plain.",
  no: "Norwegian Bokmål (not Nynorsk). \"du\" throughout. Short, plain.",
  fi: "Finnish (standard). Plain, friendly; use the passive or imperative where Finnish UI copy normally does.",
  ja: "Japanese. Polite です/ます style for sentences; buttons and labels as short noun or verb phrases, as Japanese apps write them. No spaces between Japanese words.",
};

const read = (p, d) => { try { return JSON.parse(readFileSync(p, "utf8")); } catch { return d; } };
const write = (p, o) => writeFileSync(p, `${JSON.stringify(o, null, 2)}\n`);
const ph = (s) => new Set([...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]));

// ------------------------------------------------------------------------------------------------ the scanner

/** Reads a JS string literal at s[i] ('…', "…" or `…` without ${}); returns [value, end] or null. */
function literal(s, i) {
  const q = s[i];
  if (q !== '"' && q !== "'" && q !== "`") return null;
  let out = "", j = i + 1;
  while (j < s.length && s[j] !== q) {
    if (q === "`" && s[j] === "$" && s[j + 1] === "{") return null;
    if (s[j] === "\\") {
      const c = s[j + 1];
      const map = { n: "\n", t: "\t", r: "\r", "\\": "\\", "'": "'", '"': '"', "`": "`" };
      if (c === "u") { out += String.fromCharCode(parseInt(s.slice(j + 2, j + 6), 16)); j += 6; continue; }
      out += map[c] ?? c; j += 2; continue;
    }
    out += s[j++];
  }
  return [out, j + 1];
}
const skipWs = (s, i) => { while (i < s.length && /\s/.test(s[i])) i++; return i; };
/** Skips one argument (to the comma at depth 0); returns the index after the comma, or -1. */
function skipArg(s, i) {
  let d = 0;
  for (; i < s.length; i++) {
    const c = s[i];
    if (c === '"' || c === "'" || c === "`") { const l = literal(s, i); if (l) { i = l[1] - 1; continue; } }
    if ("([{".includes(c)) d++;
    else if (")]}".includes(c)) { if (d === 0) return -1; d--; }
    else if (c === "," && d === 0) return i + 1;
  }
  return -1;
}
const lineOf = (s, i) => s.slice(0, i).split("\n").length;

const files = (dir, ext, out = []) => {
  if (!existsSync(dir)) return out;
  for (const n of readdirSync(dir)) {
    if (n === "node_modules" || n === "target" || n.startsWith(".")) continue;
    const p = join(dir, n);
    if (statSync(p).isDirectory()) files(p, ext, out);
    else if (ext.test(n)) out.push(p);
  }
  return out;
};

/** Every string: Map<key, { refs, plural? }>, plus problems (non-literal first arguments). */
function scan() {
  const found = new Map();
  const bad = [];
  const add = (key, ref, plural) => {
    const e = found.get(key) ?? { refs: [] };
    if (!e.refs.includes(ref)) e.refs.push(ref);
    if (plural !== undefined) {
      if (e.plural !== undefined && e.plural !== plural) bad.push(`${ref}: "${key}" is used with two different plural forms ("${e.plural}", "${plural}")`);
      e.plural = plural;
    } else if (e.plural !== undefined) bad.push(`${ref}: "${key}" is both a tn() "one" text and a t() text; reword one of them`);
    found.set(key, e);
  };
  // The screens: files that import t/tn from lib/i18n.
  for (const p of files(SRC, /\.tsx?$/)) {
    const s = readFileSync(p, "utf8");
    if (!/from\s+["'](?:@\/lib\/i18n|(?:\.\.?\/)+(?:lib\/)?i18n)["']/.test(s) || p.startsWith(join(SRC, "lib", "i18n"))) continue;
    const rel = relative(REPO, p);
    for (const m of s.matchAll(/(?<![\w.$])(tn|t|msg)\(/g)) {
      const ref = `${rel}:${lineOf(s, m.index)}`;
      let i = skipWs(s, m.index + m[0].length);
      if (m[1] === "tn") {
        i = skipArg(s, i); if (i < 0) { bad.push(`${ref}: tn() needs (count, "one", "other")`); continue; }
        const one = literal(s, skipWs(s, i)); if (!one) { bad.push(`${ref}: tn()'s "one" text must be written out`); continue; }
        const j = skipArg(s, one[1]); const other = j < 0 ? null : literal(s, skipWs(s, j));
        if (!other) { bad.push(`${ref}: tn()'s "other" text must be written out`); continue; }
        add(one[0], ref, other[0]);
      } else {
        const l = literal(s, i);
        if (!l) { bad.push(`${ref}: ${m[1]}() needs its English text written out, not a variable or \${} (tx() is for text known only at run time)`); continue; }
        add(l[0], ref);
      }
    }
  }
  // The Rust server and the Mac app: tr(lang, "…"), cx.tr("…"), trn(lang, n, "…", "…"); the menus' t("…") / ta("…").
  const rust = [...files(join(REPO, "crates"), /\.rs$/), ...files(join(REPO, "desktop", "src-tauri", "src"), /\.rs$/)];
  const str = String.raw`"((?:[^"\\]|\\.)*)"`;
  const un = (x) => JSON.parse(`"${x}"`);
  for (const p of rust) {
    const s = readFileSync(p, "utf8");
    if (!s.includes("i18n") && !s.includes(".tr(")) continue;
    const rel = relative(REPO, p);
    for (const m of s.matchAll(new RegExp(String.raw`\btr\(\s*[A-Za-z_][\w.()]*\s*,\s*${str}`, "g"))) add(un(m[1]), `${rel}:${lineOf(s, m.index)}`);
    for (const m of s.matchAll(new RegExp(String.raw`\.tr\(\s*${str}`, "g"))) add(un(m[1]), `${rel}:${lineOf(s, m.index)}`);
    for (const m of s.matchAll(new RegExp(String.raw`\btrn\(\s*[^,]+,\s*[^,]+,\s*${str}\s*,\s*${str}`, "g"))) add(un(m[1]), `${rel}:${lineOf(s, m.index)}`, un(m[2]));
    // Messages kept to render later (gtm_core::i18n::msg / msgn: suggestion cards): msg("…", …), msgn(n, "…", "…", …).
    for (const m of s.matchAll(new RegExp(String.raw`\bmsg\(\s*${str}`, "g"))) add(un(m[1]), `${rel}:${lineOf(s, m.index)}`);
    for (const m of s.matchAll(new RegExp(String.raw`\bmsgn\(\s*[^,]+,\s*${str}\s*,\s*${str}`, "g"))) add(un(m[1]), `${rel}:${lineOf(s, m.index)}`, un(m[2]));
    if (p.endsWith(join("src-tauri", "src", "menu.rs"))) for (const m of s.matchAll(new RegExp(String.raw`\bta?\(\s*${str}`, "g"))) add(un(m[1]), `${rel}:${lineOf(s, m.index)}`);
  }
  // Rust doc examples in i18n.rs aren't strings anyone sees.
  for (const [k, e] of found) if (e.refs.every((r) => r.includes("crates/core/src/i18n.rs"))) found.delete(k);
  return { found, bad };
}

const sorted = (found) => Object.fromEntries([...found].sort(([a], [b]) => a.localeCompare(b)).map(([k, e]) => [k, e.plural !== undefined ? { plural: e.plural, refs: e.refs } : { refs: e.refs }]));

function extract() {
  const { found, bad } = scan();
  write(join(CAT, "en.json"), sorted(found));
  console.log(`i18n:extract ${found.size} strings → src/i18n/en.json`);
  if (bad.length) { console.error(bad.map((b) => `  ${b}`).join("\n")); process.exitCode = 1; }
}

/** Is a catalog entry a usable translation of the source entry? */
const done = (src, x) => (src.plural !== undefined ? !!(x && typeof x === "object" && x.other) : typeof x === "string" && x.length > 0);

function status() {
  const en = read(join(CAT, "en.json"), {});
  const n = Object.keys(en).length;
  console.log(`${n} strings`);
  for (const l of LANGS) {
    const c = read(join(CAT, `${l}.json`), {});
    const miss = Object.entries(en).filter(([k, e]) => !done(e, c[k])).length;
    const stale = Object.keys(c).filter((k) => !(k in en)).length;
    console.log(`  ${l}  ${String(n - miss).padStart(5)} done  ${String(miss).padStart(5)} missing${stale ? `  ${stale} unused` : ""}`);
  }
}

/** Problems with one translation of one source entry. */
function problems(key, src, x) {
  const out = [];
  if (src.plural !== undefined) {
    if (!x || typeof x !== "object") return [`"${key}": a plural needs { one?, other, … }`];
    const all = new Set([...ph(key), ...ph(src.plural)]);
    for (const [form, s] of Object.entries(x)) {
      for (const p of ph(s)) if (!all.has(p)) out.push(`"${key}" (${form}): {${p}} isn't in the English`);
    }
    for (const p of ph(src.plural)) if (x.other && !ph(x.other).has(p)) out.push(`"${key}" (other): {${p}} is missing`);
  } else {
    if (typeof x !== "string") return [`"${key}": should be a string`];
    const a = ph(key), b = ph(x);
    for (const p of a) if (!b.has(p)) out.push(`"${key}": {${p}} is missing`);
    for (const p of b) if (!a.has(p)) out.push(`"${key}": {${p}} isn't in the English`);
  }
  return out;
}

function check() {
  const { found, bad } = scan();
  const errs = [...bad];
  const en = read(join(CAT, "en.json"), null);
  if (!en) errs.push("src/i18n/en.json is missing: run npm run i18n:extract");
  else {
    const want = Object.keys(sorted(found)), have = Object.keys(en);
    const added = want.filter((k) => !(k in en)), gone = have.filter((k) => !found.has(k));
    if (added.length || gone.length) errs.push(`src/i18n/en.json is out of date (${added.length} new, ${gone.length} gone): run npm run i18n:extract`);
  }
  const src = Object.fromEntries([...found].map(([k, e]) => [k, e]));
  for (const l of LANGS) {
    const p = join(CAT, `${l}.json`);
    let c;
    try { c = JSON.parse(readFileSync(p, "utf8")); } catch (e) { errs.push(`src/i18n/${l}.json: ${e.message}`); continue; }
    for (const [k, x] of Object.entries(c)) if (src[k]) for (const m of problems(k, src[k], x)) errs.push(`${l}: ${m}`);
  }
  if (errs.length) { console.error(`check:i18n failed:\n${errs.map((e) => `  ${e}`).join("\n")}`); process.exit(1); }
  console.log(`check:i18n ok (${found.size} strings)`);
}

// ------------------------------------------------------------------------------------------------- translate

const run = (cmd, args, input, cwd) => new Promise((res) => {
  const p = spawn(cmd, args, { cwd, stdio: ["pipe", "pipe", "pipe"] });
  let out = "";
  p.stdout.on("data", (d) => { out += d; });
  p.stderr.on("data", (d) => { out += d; });
  p.on("close", (code) => res({ code, out }));
  p.stdin.end(input);
});

async function translateOne(l, batch = 300) {
  const en = read(join(CAT, "en.json"), {});
  const file = join(CAT, `${l}.json`);
  const cat = read(file, {});
  const glossary = readFileSync(join(CAT, "glossary.md"), "utf8");
  const forms = new Intl.PluralRules(TAGS[l]).resolvedOptions().pluralCategories;
  const todo = Object.entries(en).filter(([k, e]) => !done(e, cat[k]));
  if (!todo.length) { console.log(`${l}: nothing missing`); return; }
  mkdirSync(WORK, { recursive: true });
  for (let i = 0; i < todo.length; i += batch) {
    const part = todo.slice(i, i + batch);
    const input = part.map(([k, e]) => (e.plural !== undefined ? { key: k, one: k, other: e.plural, forms, where: e.refs.slice(0, 3) } : { key: k, where: e.refs.slice(0, 3) }));
    const outName = `${l}-${i / batch}-out.json`;
    const brief = `You are translating the user interface of GTM Engineers, a Mac app where AI agents do a B2B company's marketing (SEO, outbound email, ads, ABM). The people using it are non-technical B2B marketers.

Language: ${TONE[l]}

Rules:
- Keep it as short as the English, or shorter. Buttons and labels are tight on space. Same tone: plain, friendly, direct.
- Keep every {placeholder} exactly as written (same name, in braces); move it where the grammar needs it.
- Keep marketers' terms as marketers in that country use them. Never translate names: GTM Engineers, agent names, tool and brand names. See the glossary.
- Capitalization: as the language writes UI text (German nouns capitalized; most others sentence case). Keep a trailing "…" or "·" if the English has one.
- "where" says the file the text is in (a button, a menu, a hover hint …): use it for context; don't translate it.
- Plurals: items with "forms" need an object with one translation per listed plural category (CLDR) of this language, each using {count} where the number goes.

Glossary:
${glossary}

Input (JSON):
${JSON.stringify(input, null, 1)}

Write the file ${outName} in the current folder: one JSON object, {"<key exactly as given>": "<translation>"} for plain items and {"<key>": {"one": "…", "other": "…"}} (each listed form) for plural items. Every key, nothing else. Then stop.
`;
    writeFileSync(join(WORK, `${l}-${i / batch}-brief.md`), brief);
    console.log(`${l}: ${part.length} strings → codex (${outName})`);
    const r = await run("codex", ["exec", "--skip-git-repo-check", "-s", "workspace-write", "-C", WORK, "-"], brief, WORK);
    const got = read(join(WORK, outName), null);
    if (!got) {
      const why = r.out.split("\n").filter((x) => /^ERROR|error:/i.test(x)).slice(-3).join("\n") || r.out.slice(-600);
      console.error(`${l}: codex wrote no ${outName} (exit ${r.code})\n${why}`);
      process.exitCode = 1;
      if (/usage limit/i.test(r.out)) { stopped = true; console.error("Codex is out of usage: stopping. Run the same command again later; done strings are kept."); }
      if (stopped) return;
      continue;
    }
    merge(l, part, got);
  }
}

let stopped = false;

/** Checks a translation answer ({ key: translation }) against the English and adds the good ones to the catalog. */
function merge(l, part, got) {
  const file = join(CAT, `${l}.json`);
  const cat = read(file, {});
  let ok = 0; const errs = [];
  for (const [k, e] of part) {
    const x = got[k];
    if (x === undefined) { errs.push(`"${k}": not translated`); continue; }
    const p = problems(k, e, x);
    if (p.length) { errs.push(...p); continue; }
    cat[k] = x; ok++;
  }
  // Strings no longer in the app (en.json) go, so a catalog never carries dead text.
  const en = read(join(CAT, "en.json"), {});
  for (const k of Object.keys(cat)) if (!(k in en)) delete cat[k];
  write(file, Object.fromEntries(Object.entries(cat).sort(([a], [b]) => a.localeCompare(b))));
  console.log(`${l}: ${ok}/${part.length} merged${errs.length ? `; ${errs.length} left out:\n${errs.slice(0, 20).map((x) => `    ${x}`).join("\n")}` : ""}`);
}

/** `merge <code> <file>`: a translation answer from elsewhere (a translator, another run), checked the same way. */
function mergeFile(l, path) {
  if (!LANGS.includes(l) || !path) { console.error("node scripts/i18n.mjs merge <code> <answer.json>"); process.exit(1); }
  const en = read(join(CAT, "en.json"), {});
  const got = read(path, null);
  if (!got) { console.error(`${path} isn't JSON`); process.exit(1); }
  merge(l, Object.entries(en).filter(([k]) => k in got), got);
}

async function translate(which) {
  const list = !which || which === "all" ? LANGS : which.split(",");
  for (const l of list) if (!LANGS.includes(l)) { console.error(`Unknown language "${l}" (one of ${LANGS.join(", ")}, or all)`); process.exit(1); }
  // Four at a time.
  const q = [...list];
  await Promise.all(Array.from({ length: Math.min(4, q.length) }, async () => { while (q.length && !stopped) await translateOne(q.shift()); }));
}

const [cmd, arg, arg2] = process.argv.slice(2);
if (cmd === "extract") extract();
else if (cmd === "status") status();
else if (cmd === "check") check();
else if (cmd === "translate") await translate(arg);
else if (cmd === "merge") mergeFile(arg, arg2);
else { console.error("node scripts/i18n.mjs extract | status | check | translate <code>|all | merge <code> <file>"); process.exit(1); }
