// Outbound plays on the canvas. Pure: no database, no React, so the play page, the API and the tests share it.
//
// An Outbound play stays what the table engine runs: a source, an ordered list of steps (each a column, with an
// optional run_condition formula) and destinations. The canvas is a picture of that list, and every edit is an edit
// of the list. So the canvas can only show shapes the engine can run:
//   Start → (If → Do)… in column order. An If is a step's run_condition; "else skip" goes on to the next block.
//   The first branch column is a Split with one path per label. Steps after it sit on the path(s) their condition
//   picks ("{{route.label}} === 'Hiring now'", or depending on a step that's only on that path); steps for everyone sit
//   on the "Everyone" row where the paths meet again.
//   Destinations end the row they belong to.
// specToGraph → graphToSpec gives back the same spec (tested for every template in pipeline/e2e-plays-canvas.ts).
import type { PlaySpec, Step, Destination, Trigger } from "../pipeline/plays/templates";

export const BLOCK_W = 210;
export const IF_W = 150;
export const BLOCK_H = 72;
export const GAP = 64;          // between blocks on a row
export const ROW_H = 122;       // between rows

export type BKind = "start" | "if" | "do" | "split" | "dest" | "end";
export interface Block {
  id: string; kind: BKind; x: number; y: number; w: number;
  title: string; line: string;
  path: string;                 // its row: the region, then "+1", "+2"… after each split on it (for dragging along a row)
  region: string;               // "main" (Start's line) or a path of a split ("route=Hiring now", nested: "a=X>b=Y")
  route?: Lane[];               // the paths from Start to here (absent: everyone)
  lane?: string[];              // the innermost path's labels (absent: everyone)
  order: number;                // where it sits in the step list (destinations: 1000 + i)
  key?: string;                 // the column (do, if, split)
  step?: Omit<Step, "run_condition">;
  cond?: string;                // a step's run_condition, a destination's `when` (raw, editable)
  dest?: number; destSpec?: Omit<Destination, "when">;
  labels?: string[];            // split: its labels; end: the labels that stop here
}
export interface Edge { id: string; from: string; to: string; kind: "next" | "yes" | "skip" | "path"; label?: string }
export interface Graph {
  entity: PlaySpec["entity"]; source: PlaySpec["source"]; writeback: boolean;
  blocks: Block[]; edges: Edge[];
  splits: { key: string; labels: string[] }[];
}

// ---- Words ------------------------------------------------------------------------------------------------------------
const REF = /\{\{\s*([\w]+)(?:\.[\w.]+)?\s*\}\}/g;
export const refsOf = (v: unknown): string[] => {
  const out = new Set<string>();
  const walk = (x: unknown) => {
    if (typeof x === "string") for (const m of x.matchAll(REF)) out.add(m[1]!);
    else if (Array.isArray(x)) x.forEach(walk);
    else if (x && typeof x === "object") Object.values(x).forEach(walk);
  };
  walk(v);
  return [...out];
};
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const article = (s: string) => (/^[aeiou]/i.test(s) ? `an ${s}` : `a ${s}`);
const FIELD: Record<string, string> = { domain: "domain", company: "company name", full_name: "name", email: "email", linkedin: "LinkedIn link", title: "job title", employees: "employee count", headline: "headline" };

/** The same as the server's readable(): a condition in plain words, as a fallback. */
export function readable(expr: string | null | undefined): string {
  if (!expr) return "";
  return expr
    .replace(/!!\{\{\s*([\w]+)(?:\.([\w]+))?\s*\}\}/g, (_, k, f) => `has ${k}${f && !["label", "verdict", "name", "email"].includes(f) ? ` ${f}` : ""}`)
    .replace(/\{\{\s*([\w]+)(?:\.[\w.]+)?\s*\}\}/g, "$1")
    .replace(/\s*!==\s*/g, " is not ").replace(/\s*===\s*/g, " is ").replace(/\s*&&\s*/g, " and ").replace(/\s*\|\|\s*/g, " or ")
    .replace(/'/g, "").replace(/_/g, " ").replace(/[()]/g, "").replace(/\s+/g, " ").trim();
}

/** Top-level `a && b && c` parts, or null when the formula has parentheses or `||` at the top (then it's shown raw-ish). */
function andParts(cond: string): string[] | null {
  const parts: string[] = []; let depth = 0, cur = "";
  for (let i = 0; i < cond.length; i++) {
    const ch = cond[i]!;
    if (ch === "(") depth++; else if (ch === ")") depth--;
    if (depth === 0 && cond.startsWith("&&", i)) { parts.push(cur.trim()); cur = ""; i++; continue; }
    if (depth === 0 && cond.startsWith("||", i)) return null;
    cur += ch;
  }
  parts.push(cur.trim());
  return parts.filter(Boolean);
}

/** One step's condition in the customer's words: "Fit is Keep", "Has a work email". `skipLane` drops the split's own
 *  part (the path already shows it). */
export function condWords(cond: string | undefined | null, columns: { key: string; name: string }[], skipLane?: string | string[]): string {
  if (!cond?.trim()) return "";
  const name = (k: string) => columns.find((c) => c.key === k)?.name.replace(/\?$/, "") ?? FIELD[k] ?? k.replace(/_/g, " ");
  const parts = andParts(cond);
  if (!parts) return cap(readable(cond));
  const out: string[] = [];
  for (const p of parts) {
    let m = p.match(/^\{\{\s*(\w+)\.(verdict|label)\s*\}\}\s*(===|!==)\s*'([^']+)'$/);
    if (m) { if (m[2] === "label" && (Array.isArray(skipLane) ? skipLane.includes(m[1]!) : m[1] === skipLane)) continue; out.push(`${name(m[1]!)} ${m[3] === "===" ? "is" : "isn't"} ${cap(m[4]!)}`); continue; }
    m = p.match(/^!!\s*\{\{\s*(\w+)(?:\.(\w+))?\s*\}\}$/);
    if (m) { const n = name(m[1]!); out.push(`Has ${article(columns.some((c) => c.key === m![1]) ? n.toLowerCase().replace(/^icp /, "ICP ") : n)}`); continue; }
    m = p.match(/^!\s*\{\{\s*(\w+)(?:\.(\w+))?\s*\}\}$/);
    if (m) { out.push(`No ${name(m[1]!).toLowerCase()}`); continue; }
    m = p.match(/^\{\{\s*(\w+)\s*\}\}$/);
    if (m) { out.push(`${name(m[1]!)}: yes`); continue; }
    if (p === "true") continue;
    out.push(cap(readable(p)));
  }
  return out.join(" and ");
}

/** What a step fills, in one plain line. No supplier names. */
export function fillsLine(s: Pick<Step, "kind" | "config">): string {
  const c = s.config ?? {};
  switch (s.kind) {
    case "judge": return "Keep, Unsure or Drop, with why";
    case "waterfall":
      return c.wtype === "phone" ? "Their direct or mobile number" : c.wtype === "personal_email" ? "Their personal email" : c.wtype === "linkedin" ? "Their LinkedIn link"
        : c.wtype === "domain" ? "The company's domain" : c.wtype === "company" ? "Industry, size, founded, location" : "Their work email, checked";
    case "enrichment": {
      const op = String(c.op ?? "");
      return op === "decision_maker" ? `Name and title of ${c.input?.titles?.length ? c.input.titles.slice(0, 2).join(" or ") : "the best match"}`
        : op === "hiring.signals" ? "Their latest job post for the roles you help" : op === "signal.funding" ? "Latest round: stage, amount, date"
        : op === "signal.news" ? "Their latest notable news" : op === "signal.job_change" ? "Whether they moved, and where"
        : op === "people.at_company" ? "People for your titles" : op === "tech.stack" ? "Tools found on their site" : "Data for each row";
    }
    case "research": return c.report ? "Report: the business, how they sell, signals, gaps" : "One answer from the web, with its source";
    case "ai": return "Your Claude writes it";
    case "formula": return c.merge ? "The first step with a value" : "Worked out from other steps";
    case "branch": { const l = [...(c.rules ?? []).map((r: any) => r.label), c.else].filter(Boolean); return l.length ? `${l.slice(0, -1).join(", ")} or ${l.at(-1)}` : "Sorts each row"; }
    case "action": return c.action === "crm" ? `Each row into ${c.app === "salesforce" ? "Salesforce" : "HubSpot"}` : c.action === "slack" ? `A message per row to ${c.channel ?? "Slack"}`
      : c.action === "write_table" ? "Each row into another table" : c.action === "audience" ? `Each email into “${c.audience ?? "an audience"}”` : c.action === "app" ? `${String(c.tool ?? "An action")} in ${c.app ?? "your app"}` : "Each row to your URL";
    case "lookup": case "api": case "code": return "Your team's own step";
    case "link": return c.take === "__count" ? "How many rows match in another table" : "A value from another table";
    default: return "";
  }
}

export function destTitle(d: Pick<Destination, "type" | "label" | "config">): string {
  const app = String(d.config?.app ?? "");
  if (d.type === "sequencer") return `Send to ${app === "instantly" ? "Instantly" : "Smartlead"}`;
  if (d.type === "crm") return `${/^update/i.test(d.label) ? "Update" : "Add to"} ${app === "salesforce" ? "Salesforce" : "HubSpot"}`;
  if (d.type === "slack") return `Post to ${d.config?.channel ?? "Slack"}`;
  return "Send to a webhook";
}

// ---- Paths (which split labels a step runs for) -----------------------------------------------------------------------
/** One step down a split: the split's key and the labels a row took. A block's `route` is the list from Start. */
export interface Lane { key: string; labels: string[] }
export interface Split { key: string; labels: string[]; order: number }
export const splitLabels = (s: Pick<Step, "config">) => (s.config?.ai ? [...(s.config.ai.labels ?? [])] : [...(s.config?.rules ?? []).map((r: any) => r.label), s.config?.else].filter(Boolean)) as string[];
const labelRe = (key: string) => new RegExp(`\\{\\{\\s*${key}\\.label\\s*\\}\\}\\s*(===|!==)\\s*'([^']+)'`, "g");

/** A condition that names the split ("{{route.label}} === 'Hiring now'") picks its labels; one that depends on a step
 *  that's only on some paths inherits them; anything else runs for everyone. */
export function lanesFor(cond: string | undefined, key: string, labels: string[], laneOf: Record<string, string[]>): string[] {
  if (!cond) return labels;
  const refs = [...cond.matchAll(labelRe(key))];
  if (refs.length) return labels.filter((l) => refs.every(([, op, v]) => (op === "===" ? l === v : l !== v)));
  const deps = refsOf(cond).filter((k) => laneOf[k] && laneOf[k]!.length < labels.length);
  return deps.length ? labels.filter((l) => deps.every((k) => laneOf[k]!.includes(l))) : labels;
}
/** The same for every split before a step: only the splits it's held to (some labels, not all). */
function ctxFor(cond: string | undefined, before: Split[], ctxOf: Record<string, Record<string, string[]>>): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const s of before) {
    const laneOf = Object.fromEntries(Object.entries(ctxOf).filter(([, c]) => c[s.key]).map(([k, c]) => [k, c[s.key]!]));
    const l = lanesFor(cond, s.key, s.labels, laneOf);
    if (l.length && l.length < s.labels.length) out[s.key] = l;
  }
  return out;
}
const routeId = (route: Lane[]) => (route.length ? route.map((l) => `${l.key}=${l.labels.join("|")}`).join(">") : "main");
const sameRoute = (a: Lane[], b: Lane[]) => routeId(a) === routeId(b);

/** The formula that keeps a step on some paths. One label: `=== 'X'`; several: `!==` each label left out. */
export function laneCond(key: string, lane: string[], labels: string[]): string {
  if (lane.length === 1) return `{{${key}.label}} === '${lane[0]}'`;
  return labels.filter((l) => !lane.includes(l)).map((l) => `{{${key}.label}} !== '${l}'`).join(" && ");
}
const andJoin = (a?: string, b?: string) => [a, b].map((x) => x?.trim()).filter(Boolean).join(" && ") || undefined;

/** A condition's parts that only pick a path of these splits (`lane`), and the rest (`own`, the step's own check). */
export function condSplit(cond: string | undefined | null, keys: string[]): { lane: string; own: string } {
  const c = cond?.trim() ?? "";
  const parts = c ? andParts(c) : [];
  if (!parts || !keys.length) return { lane: "", own: c };
  const isLane = (p: string) => keys.some((k) => new RegExp(`^\\{\\{\\s*${k}\\.label\\s*\\}\\}\\s*(===|!==)\\s*'[^']+'$`).test(p));
  return { lane: parts.filter(isLane).join(" && "), own: parts.filter((p) => !isLane(p)).join(" && ") };
}
/** The innermost path of a route as a formula (what a new step there gets), or "" when it's everyone. */
export function routeCond(splits: Pick<Split, "key" | "labels">[], route: Lane[] | undefined): string {
  const l = route?.at(-1); const s = l && splits.find((x) => x.key === l.key);
  return l && s && l.labels.length && l.labels.length < s.labels.length ? laneCond(l.key, l.labels, s.labels) : "";
}
/** A step's (or destination's) new condition from its own part, keeping it on its path. */
export function onRoute(g: Pick<Graph, "splits">, route: Lane[] | undefined, cond: string | undefined, own: string | null): string | null {
  const { lane } = condSplit(cond, (route ?? []).map((l) => l.key));
  return andJoin(lane || routeCond(g.splits, route), own ?? undefined) ?? null;
}

// ---- spec → graph -----------------------------------------------------------------------------------------------------
// Each step sits in a region: Start's own line ("main"), or a path of a split (its route). A region is drawn as a line,
// left to right; a split on it opens its paths below, and the line goes on to the right of the longest path, where the
// paths meet again. Splits can follow one another, or sit on a path of another split (nested).
export function specToGraph(spec: PlaySpec): Graph {
  const cols: Step[] = spec.columns ?? [];
  const dests: Destination[] = spec.destinations ?? [];
  const named = cols.map((c) => ({ key: c.key, name: c.name }));
  const splits: Split[] = cols.map((c, i) => ({ c, i })).filter(({ c }) => c.kind === "branch" && splitLabels(c).length).map(({ c, i }) => ({ key: c.key, labels: splitLabels(c), order: i }));
  const blocks: Block[] = [];
  const edges: Edge[] = [];
  let eid = 0;
  const edge = (from: string, to: string, kind: Edge["kind"], label?: string) => edges.push({ id: `e${eid++}`, from, to, kind, ...(label ? { label } : {}) });

  // Which paths each step is held to, then which region it sits in. A step held to several splits sits on the path of
  // the latest one in its region (its If says the rest in words).
  const ctxOf: Record<string, Record<string, string[]>> = {};
  const splitRoute: Record<string, Lane[]> = {};
  const routeFor = (order: number, ctx: Record<string, string[]>) => {
    let route: Lane[] = []; const used = new Set<string>();
    for (;;) {
      const s = splits.filter((x) => x.order < order && ctx[x.key] && !used.has(x.key) && sameRoute(splitRoute[x.key] ?? [], route)).at(-1);
      if (!s) return route;
      route = [...route, { key: s.key, labels: ctx[s.key]! }]; used.add(s.key);
    }
  };
  type Item = { col?: number; dest?: number };
  const regions = new Map<string, { route: Lane[]; items: Item[] }>();
  const regionOf = (route: Lane[]) => { const id = routeId(route); if (!regions.has(id)) regions.set(id, { route, items: [] }); return regions.get(id)!; };
  regionOf([]);
  cols.forEach((c, i) => {
    const ctx = ctxFor(c.run_condition, splits.filter((s) => s.order < i), ctxOf);
    ctxOf[c.key] = ctx;
    const route = routeFor(i, ctx);
    if (splits.some((s) => s.key === c.key)) splitRoute[c.key] = route;
    regionOf(route).items.push({ col: i });
  });
  dests.forEach((d, j) => regionOf(routeFor(Infinity, ctxFor(d.when, splits, ctxOf))).items.push({ dest: j }));

  blocks.push({ id: "start", kind: "start", x: 0, y: 0, w: BLOCK_W, title: "Start", line: "", path: "main", region: "main", order: -1 });

  type Inc = { ends: string[]; skips: string[]; paths: { from: string; label: string }[] };
  const none = (): Inc => ({ ends: [], skips: [], paths: [] });
  /** Lays a region's line from (x0, y0). `cont`: rows leaving it go on to a step after the paths meet. */
  const lay = (rid: string, x0: number, y0: number, inc: Inc, cont: boolean): { x: number; h: number; out: Inc } => {
    const R = regions.get(rid)!; const route = R.route; const keys = route.map((l) => l.key);
    const at = { region: rid, ...(route.length ? { route, lane: route.at(-1)!.labels } : {}) };
    let x = x0, h = 1, seg = 0, cur = inc;
    const path = () => (seg ? `${rid}+${seg}` : rid);
    const link = (id: string, first = true) => {
      for (const e of cur.ends) edge(e, id, "next");
      for (const s of cur.skips) edge(s, id, "skip", "else skip");
      for (const p of cur.paths) edge(p.from, id, first ? "path" : "next", first ? p.label : undefined);
    };
    const fan: Block[] = [];
    R.items.forEach((it, n) => {
      if (it.col !== undefined) {
        const c = cols[it.col]!;
        const { run_condition, ...step } = c;
        const own = condWords(run_condition, named, keys);
        const sp = splits.find((s) => s.key === c.key);
        const f: Block | null = own ? { id: `if:${c.key}`, kind: "if", x, y: y0, w: IF_W, title: "If", line: own, path: path(), ...at, order: it.col, key: c.key } : null;
        if (f) { blocks.push(f); link(f.id); x += IF_W + GAP; }
        const d: Block = { id: `${sp ? "split" : "do"}:${c.key}`, kind: sp ? "split" : "do", x, y: y0, w: BLOCK_W, title: c.name, line: fillsLine(c), path: path(), ...at, order: it.col, key: c.key, step, ...(run_condition !== undefined ? { cond: run_condition } : {}), ...(sp ? { labels: sp.labels } : {}) };
        blocks.push(d);
        if (f) { edge(f.id, d.id, "yes"); cur = { ends: [d.id], skips: sp ? [] : [f.id], paths: [] }; } else { link(d.id); cur = { ends: [d.id], skips: [], paths: [] }; }
        x += BLOCK_W + GAP;
        if (!sp) return;
        // The split's paths, stacked below; then the line goes on where they meet.
        const rest = n < R.items.length - 1;
        const goesOn = rest || cont;
        const lanes = [...regions.entries()].filter(([, r]) => r.route.length === route.length + 1 && sameRoute(r.route.slice(0, -1), route) && r.route.at(-1)!.key === sp.key)
          .sort((a, b) => sp.labels.indexOf(a[1].route.at(-1)!.labels[0]!) - sp.labels.indexOf(b[1].route.at(-1)!.labels[0]!));
        const covered = new Set(lanes.flatMap(([, r]) => r.route.at(-1)!.labels));
        const uncovered = sp.labels.filter((l) => !covered.has(l));
        const sx = x + 30;
        // When some labels go straight on, that line stays straight and the paths sit below it.
        let yy = rest && uncovered.length && lanes.length ? y0 + ROW_H : y0;
        let maxX = sx; const outs = none();
        for (const [lid, r] of lanes) {
          const lr = lay(lid, sx, yy, { ends: [], skips: [], paths: [{ from: d.id, label: r.route.at(-1)!.labels.join(" · ") }] }, goesOn);
          outs.ends.push(...lr.out.ends); outs.skips.push(...lr.out.skips); outs.paths.push(...lr.out.paths);
          maxX = Math.max(maxX, lr.x); yy += lr.h * ROW_H;
        }
        if (uncovered.length) {
          if (goesOn) outs.paths.push({ from: d.id, label: uncovered.join(" · ") });
          else {
            const er = [...route, { key: sp.key, labels: uncovered }];
            const end: Block = { id: `end:${sp.key}`, kind: "end", x: sx, y: yy, w: IF_W, title: "Stops here", line: "Kept in Accounts", path: routeId(er), region: routeId(er), route: er, lane: uncovered, order: 999, labels: uncovered };
            blocks.push(end); edge(d.id, end.id, "path", uncovered.join(" · "));
            yy += ROW_H; maxX = Math.max(maxX, sx + IF_W + GAP);
          }
        }
        h = Math.max(h, (yy - y0) / ROW_H);
        cur = outs; seg++;
        x = lanes.length ? maxX + 30 : sx;
      } else {
        const j = it.dest!; const { when, ...rest } = dests[j]!;
        const w = condWords(when, named, keys);
        const line = [rest.type === "sequencer" ? "After your review" : rest.type === "crm" ? "Adds each person" : rest.type === "slack" ? "One message per run" : "Each row to your URL", w ? `when ${/^[A-Z]{2}/.test(w) ? w : w.charAt(0).toLowerCase() + w.slice(1)}` : ""].filter(Boolean).join(" · ");
        fan.push({ id: `dest:${j}`, kind: "dest", x, y: y0 + fan.length * ROW_H, w: BLOCK_W, title: destTitle(rest), line, path: path(), ...at, order: 1000 + j, dest: j, destSpec: rest, ...(when !== undefined ? { cond: when } : {}) });
      }
    });
    // Destinations fan out from the line's last block.
    fan.forEach((f, k) => { blocks.push(f); link(f.id, k === 0); });
    if (fan.length) { cur = none(); x += BLOCK_W + GAP; h = Math.max(h, fan.length); }
    return { x, h, out: cur };
  };
  lay("main", BLOCK_W + GAP, 0, { ends: ["start"], skips: [], paths: [] }, false);
  return { entity: spec.entity, source: spec.source, writeback: !!spec.writeback, blocks, edges, splits: splits.map(({ key, labels }) => ({ key, labels })) };
}

// ---- graph → spec -----------------------------------------------------------------------------------------------------
export function graphToSpec(g: Graph): PlaySpec {
  const cols = g.blocks.filter((b) => b.step).sort((a, b) => a.order - b.order)
    .map((b) => ({ ...b.step!, ...(b.cond !== undefined ? { run_condition: b.cond } : {}) }) as Step);
  const dests = g.blocks.filter((b) => b.kind === "dest").sort((a, b) => a.order - b.order)
    .map((b) => { const d = { ...b.destSpec! } as Destination; if (b.cond !== undefined) d.when = b.cond; return d; });
  return { entity: g.entity, source: g.source, columns: cols, writeback: g.writeback, destinations: dests };
}

/** Same JSON, whatever the key order (the database keeps specs as jsonb, which doesn't keep key order either). */
export function sameSpec(a: unknown, b: unknown): boolean {
  const norm = (v: any): any => (Array.isArray(v) ? v.map(norm) : v && typeof v === "object" ? Object.fromEntries(Object.keys(v).filter((k) => v[k] !== undefined).sort().map((k) => [k, norm(v[k])])) : v);
  return JSON.stringify(norm(a)) === JSON.stringify(norm(b));
}

// ---- Edits (each one returns a new spec, or a reason it can't be done) -------------------------------------------------
export type EditResult = { spec: PlaySpec; error?: undefined } | { spec?: undefined; error: string };
const clone = (s: PlaySpec): PlaySpec => JSON.parse(JSON.stringify(s));
const colsOf = (s: PlaySpec) => s.columns ?? [];

/** A step that uses a column has to come after it. */
export function orderProblem(spec: PlaySpec): string | null {
  const cols = colsOf(spec);
  const at = new Map(cols.map((c, i) => [c.key, i]));
  for (const [i, c] of cols.entries()) {
    for (const r of refsOf([c.config, c.run_condition ?? ""])) {
      const j = at.get(r);
      if (j !== undefined && j >= i) return `${c.name} uses ${cols[j]!.name}, so it has to come after it`;
    }
  }
  return null;
}

/** Who uses this step (other steps or destinations). */
export function usedBy(spec: PlaySpec, key: string): string[] {
  return [...colsOf(spec).filter((c) => c.key !== key && refsOf([c.config, c.run_condition ?? ""]).includes(key)).map((c) => c.name),
    ...(spec.destinations ?? []).filter((d) => refsOf(d.when ?? "").includes(key)).map((d) => destTitle(d))];
}

export function uniqueKey(spec: PlaySpec, base: string): string {
  const slug = base.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "").replace(/^(\d)/, "s_$1").slice(0, 30) || "step";
  const have = new Set(colsOf(spec).map((c) => c.key));
  let k = slug; for (let i = 2; have.has(k); i++) k = `${slug}_${i}`;
  return k;
}

/** Where a new step goes: after a step (or at the start), on a path (its route from Start; absent: everyone). */
export interface Place { after?: string | null; route?: Lane[] }
const specSplits = (cols: Step[]) => cols.filter((c) => c.kind === "branch").map((c) => ({ key: c.key, labels: splitLabels(c) }));

export function addStep(spec: PlaySpec, step: Step, at: Place = {}): EditResult {
  const s = clone(spec); const cols = colsOf(s);
  if (cols.some((c) => c.key === step.key)) return { error: `There's already a step called ${step.key}` };
  const i = at.after ? cols.findIndex((c) => c.key === at.after) : -1;
  if (at.after && i < 0) return { error: "That step isn't in the play any more" };
  // On a path: the innermost path's rule (a nested path's split only runs on its own path, so that's enough).
  const run_condition = andJoin(routeCond(specSplits(cols), at.route) || undefined, step.run_condition);
  const next: Step = { ...step, ...(run_condition ? { run_condition } : {}) };
  if (!run_condition) delete (next as any).run_condition;
  cols.splice(i + 1, 0, next);
  s.columns = cols;
  const bad = orderProblem(s);
  return bad ? { error: bad } : { spec: s };
}

/** Moves a step to just after `after` (null: first) or just before `before`. Refused if it would come before a step it uses. */
export function moveStep(spec: PlaySpec, key: string, to: { after?: string | null; before?: string }): EditResult {
  const s = clone(spec); const cols = colsOf(s);
  const i = cols.findIndex((c) => c.key === key);
  if (i < 0) return { error: "That step isn't in the play any more" };
  const [it] = cols.splice(i, 1);
  let j: number;
  if (to.before) { j = cols.findIndex((c) => c.key === to.before); if (j < 0) return { error: "That step isn't in the play any more" }; }
  else if (to.after) { j = cols.findIndex((c) => c.key === to.after) + 1; if (j <= 0) return { error: "That step isn't in the play any more" }; }
  else j = 0;
  cols.splice(j, 0, it!);
  s.columns = cols;
  const bad = orderProblem(s);
  return bad ? { error: bad } : { spec: s };
}

export function removeStep(spec: PlaySpec, key: string): EditResult {
  const c = colsOf(spec).find((x) => x.key === key);
  if (!c) return { error: "That step isn't in the play any more" };
  const users = usedBy(spec, key);
  if (users.length) return { error: `${users[0]} uses ${c.name}. Remove or change that first` };
  const s = clone(spec); s.columns = colsOf(s).filter((x) => x.key !== key);
  return { spec: s };
}

/** A step's "Only run if" (null or "" removes it). Checked so it only uses steps before it. */
export function setCondition(spec: PlaySpec, key: string, cond: string | null): EditResult {
  const s = clone(spec); const c = colsOf(s).find((x) => x.key === key);
  if (!c) return { error: "That step isn't in the play any more" };
  if (cond?.trim()) c.run_condition = cond.trim(); else delete c.run_condition;
  const bad = orderProblem(s);
  return bad ? { error: bad } : { spec: s };
}

export function patchStep(spec: PlaySpec, key: string, patch: { name?: string; config?: Record<string, any> }): EditResult {
  const s = clone(spec); const c = colsOf(s).find((x) => x.key === key);
  if (!c) return { error: "That step isn't in the play any more" };
  if (patch.name !== undefined) { if (!patch.name.trim()) return { error: "Give the step a name" }; c.name = patch.name.trim(); }
  if (patch.config) c.config = { ...c.config, ...patch.config };
  const bad = orderProblem(s);
  return bad ? { error: bad } : { spec: s };
}

/** The split's paths: label + rule, then the label for everything else. Steps on a path that's gone go back to everyone. */
export function setSplit(spec: PlaySpec, key: string, rules: { label: string; when: string }[], other: string): EditResult {
  const s = clone(spec); const c = colsOf(s).find((x) => x.key === key && x.kind === "branch");
  if (!c) return { error: "That split isn't in the play any more" };
  const labels = [...rules.map((r) => r.label.trim()), other.trim()];
  if (labels.some((l) => !l)) return { error: "Name every path" };
  if (new Set(labels).size !== labels.length) return { error: "Each path needs its own name" };
  if (rules.some((r) => !r.when.trim())) return { error: "Say when each path is taken" };
  c.config = { ...c.config, rules: rules.map((r) => ({ label: r.label.trim(), when: r.when.trim() })), else: other.trim() };
  const bad = orderProblem(s);
  return bad ? { error: bad } : { spec: s };
}

export function addDest(spec: PlaySpec, d: Destination, route?: Lane[]): EditResult {
  const s = clone(spec);
  const when = andJoin(routeCond(specSplits(colsOf(s)), route) || undefined, d.when);
  const out: Destination = { ...d }; if (when) out.when = when; else delete out.when;
  if (out.type === "sequencer" && (s.destinations ?? []).some((x) => x.type === "sequencer")) return { error: "The play already sends to a sequencer" };
  s.destinations = [...(s.destinations ?? []), out];
  return { spec: s };
}
export function removeDest(spec: PlaySpec, i: number): EditResult {
  if (!(spec.destinations ?? [])[i]) return { error: "That destination isn't in the play any more" };
  const s = clone(spec); s.destinations = (s.destinations ?? []).filter((_, j) => j !== i);
  return { spec: s };
}
export function setDestWhen(spec: PlaySpec, i: number, when: string | null): EditResult {
  const s = clone(spec); const d = (s.destinations ?? [])[i];
  if (!d) return { error: "That destination isn't in the play any more" };
  if (when?.trim()) d.when = when.trim(); else delete d.when;
  return { spec: s };
}

/** The place "+ Add step" uses for the selected block: after it, on its path. */
export function placeFor(g: Graph, blockId: string | null | undefined, label?: string): Place {
  const b = g.blocks.find((x) => x.id === blockId);
  const steps = g.blocks.filter((x) => x.kind === "do" || x.kind === "split").sort((a, c) => a.order - c.order);
  const lastKey = steps.at(-1)?.key ?? null;
  if (!b) return { after: lastKey };
  // One path of a split (its panel's "+ Add step" on a path): after the path's last step, else right after the split.
  if (b.kind === "split" && label && b.key) {
    const route = [...(b.route ?? []), { key: b.key, labels: [label] }];
    const on = steps.filter((x) => x.order > b.order && x.route && x.route.length > route.length - 1 && x.route[route.length - 1]!.key === b.key && x.route[route.length - 1]!.labels.includes(label));
    return { after: on.at(-1)?.key ?? b.key, route };
  }
  if (b.kind === "start") return { after: null };
  if (b.kind === "do" || b.kind === "if" || b.kind === "split") return { after: b.key ?? null, ...(b.route ? { route: b.route } : {}) };
  // A destination or a path's end: the last step on that path, else the split it hangs off, else the last step.
  const onPath = steps.filter((x) => x.region === b.region);
  return { after: onPath.at(-1)?.key ?? b.route?.at(-1)?.key ?? lastKey, ...(b.route ? { route: b.route } : {}) };
}

/** Block ids in a row, left to right (for dragging a step along its row). */
export function rowSteps(g: Graph, path: string): Block[] {
  return g.blocks.filter((b) => b.kind === "do" && b.path === path).sort((a, b) => a.x - b.x);
}

/** Lays a stored graph out again (Tidy up): the layout is always the one specToGraph makes. */
export const tidy = (spec: PlaySpec) => specToGraph(spec);

/** "Start" in words, from the trigger and the source. */
export function startLine(spec: Partial<PlaySpec>, trigger?: Trigger | null): string {
  const t = trigger ?? { type: "manual" as const };
  const every = (e?: string) => (e === "daily" ? "day" : e === "monthly" ? "month" : "week");
  const src = spec.source as any;
  const what = src?.type === "search" ? "Find companies" : src?.type === "engagers" ? `People engaging on ${src.platform === "x" ? "X" : "LinkedIn"}`
    : t.type === "csv" ? "A CSV you upload" : t.type === "webhook" ? "Each one your tool sends" : t.type === "segment" ? "A segment" : spec.entity === "person" ? "People you send in" : "Companies you send in";
  const when = t.type === "schedule" || (t.type === "segment" && t.every) ? `every ${every(t.every)}` : t.type === "segment" && t.only_new ? "new members" : t.type === "manual" ? "when you start it" : "";
  return [what, when].filter(Boolean).join(" · ");
}

// ---- "+ Add step" (grouped like the ABM canvas: Find · Your Claude writes · Reach · Logic) ----------------------------
// Ids are the table's "+ Add enrichment" catalog ids (pipeline/outbound/columns.ts), plus a fit check, a split and the
// destinations. The server turns an id into a step with the same builder the table uses.
/** A field a step asks for before it's added (the table's own "+ Add enrichment" fields for the same item). */
export interface AskField { key: string; label: string; type: "text" | "long" | "select" | "tables" | "tablecol" | "columns" | "input"; options?: [string, string][]; placeholder?: string; of?: string; when?: [string, string]; optional?: true }
export interface MenuItem { id: string; group: "Find" | "Your Claude writes" | "Reach" | "Logic"; label: string; line: string; kind: string; ask?: { label: string; placeholder: string }; form?: AskField[]; dest?: true; waterfall?: true }
export const MENU: MenuItem[] = [
  { id: "work_email", group: "Find", label: "Work email", line: "Their work email, checked before it's kept", kind: "waterfall", waterfall: true },
  { id: "phone", group: "Find", label: "Mobile phone", line: "Their direct or mobile number", kind: "waterfall", waterfall: true },
  { id: "linkedin", group: "Find", label: "LinkedIn URL", line: "Their LinkedIn profile link", kind: "waterfall", waterfall: true },
  { id: "personal_email", group: "Find", label: "Personal email", line: "Their personal address", kind: "waterfall", waterfall: true },
  { id: "company", group: "Find", label: "Company details", line: "Industry, size, founded, location", kind: "waterfall", waterfall: true },
  { id: "domain", group: "Find", label: "Domain", line: "The company's website, from its name", kind: "waterfall", waterfall: true },
  { id: "decision_maker", group: "Find", label: "Decision maker", line: "Name and title of the best match for your roles", kind: "enrichment" },
  { id: "hiring", group: "Find", label: "Hiring", line: "Their latest job post in growth, sales or ops", kind: "enrichment" },
  { id: "funding", group: "Find", label: "Funding", line: "Latest round: stage, amount, date", kind: "enrichment" },
  { id: "news", group: "Find", label: "News", line: "Their latest notable news", kind: "enrichment" },
  { id: "job_change", group: "Find", label: "Job change", line: "Whether they moved lately, and where", kind: "enrichment" },
  { id: "tech", group: "Find", label: "Tech stack", line: "Tools found on their website", kind: "enrichment" },
  { id: "link", group: "Find", label: "Look up in another table", line: "A value from the matching row there, or how many match", kind: "link",
    form: [{ key: "table_id", label: "In table", type: "tables" }, { key: "match", label: "Match this", type: "input" }, { key: "there", label: "With this column there", type: "tablecol", of: "table_id" }, { key: "take", label: "Bring back", type: "tablecol", of: "table_id", options: [["__count", "How many rows match"]] }] },
  { id: "research", group: "Find", label: "Research", line: "One answer from the web, with its source", kind: "research", ask: { label: "Question", placeholder: "Do they list partners on their site?" } },
  { id: "ai", group: "Your Claude writes", label: "AI step", line: "Your Claude writes or pulls out something, per row", kind: "ai", ask: { label: "What your Claude writes", placeholder: "One opening line for {{full_name}} about {{news}}" } },
  { id: "dest_instantly", group: "Reach", label: "Send to Instantly", line: "After your review", kind: "dest", dest: true },
  { id: "dest_smartlead", group: "Reach", label: "Send to Smartlead", line: "After your review", kind: "dest", dest: true },
  { id: "dest_hubspot", group: "Reach", label: "Add to HubSpot", line: "Each person, with what the play found", kind: "dest", dest: true },
  { id: "dest_salesforce", group: "Reach", label: "Add to Salesforce", line: "Each person, with what the play found", kind: "dest", dest: true },
  { id: "crm_push", group: "Reach", label: "Create or update in CRM", line: "Each row as a contact, as it runs", kind: "action",
    form: [{ key: "app", label: "CRM", type: "select", options: [["hubspot", "HubSpot"], ["salesforce", "Salesforce"]] }, { key: "mode", label: "When they're already there", type: "select", options: [["update", "Update them"], ["create", "Create only"]] }] },
  { id: "slack", group: "Reach", label: "Slack message per row", line: "One message for each row", kind: "action",
    form: [{ key: "channel", label: "Channel", type: "text", placeholder: "#sales" }, { key: "message", label: "Message", type: "long", placeholder: "{{full_name}} at {{company}} looks ready" }] },
  { id: "audience", group: "Reach", label: "Add to ad audience", line: "Each email into a Meta, Google or LinkedIn audience", kind: "action",
    form: [{ key: "platform", label: "Platform", type: "select", options: [["meta", "Meta"], ["google", "Google"], ["linkedin", "LinkedIn"]] }, { key: "audience", label: "Audience", type: "text", placeholder: "Q4 ops leads" }] },
  { id: "app", group: "Reach", label: "Any app", line: "An action in one of your connected apps", kind: "action",
    form: [{ key: "app", label: "App", type: "text", placeholder: "pipedrive" }, { key: "tool", label: "Action", type: "text", placeholder: "PIPEDRIVE_CREATE_PERSON" }, { key: "args", label: "Fields (JSON)", type: "long", placeholder: '{"name": "{{full_name}}", "email": "{{email}}"}', optional: true }] },
  { id: "dest_slack", group: "Reach", label: "Post to Slack", line: "One message per run", kind: "dest", dest: true, ask: { label: "Channel", placeholder: "#sales" } },
  { id: "dest_webhook", group: "Reach", label: "Send to a webhook", line: "Each row as JSON to your URL", kind: "dest", dest: true, ask: { label: "URL", placeholder: "https://hooks.example.com/…" } },
  { id: "fit", group: "Logic", label: "Fit check", line: "Keep, Unsure or Drop, with why", kind: "judge" },
  { id: "split", group: "Logic", label: "Split into paths", line: "Each row takes one path, by rules", kind: "branch" },
  { id: "write_table", group: "Logic", label: "Write to another table", line: "Copies each row's values into another table", kind: "action",
    form: [{ key: "table_id", label: "Table", type: "tables", options: [["new", "A new table"]] }, { key: "new_name", label: "New table name", type: "text", placeholder: "Leads to call", when: ["table_id", "new"] }, { key: "copy", label: "Values to copy", type: "columns" }] },
  { id: "formula", group: "Logic", label: "Formula", line: "A value worked out from other steps", kind: "formula", ask: { label: "Formula", placeholder: "{{employees}} > 50 ? 'Mid' : 'Small'" } },
];

/** Ready-made "Only run if" choices for a step: the steps before it, in words. */
export function condChoices(spec: PlaySpec, key: string): [string, string][] {
  const cols = spec.columns ?? [];
  const i = cols.findIndex((c) => c.key === key);
  const before = (i < 0 ? cols : cols.slice(0, i)).filter((c) => c.kind !== "branch");
  const named = cols.map((c) => ({ key: c.key, name: c.name }));
  const out: string[] = [];
  for (const c of before) {
    if (c.kind === "judge") out.push(`{{${c.key}.verdict}} === 'keep'`, `{{${c.key}.verdict}} !== 'drop'`);
    else if (c.kind === "waterfall" && !c.config?.wtype) out.push(`!!{{${c.key}.email}}`);
    else if (c.kind === "enrichment" && c.config?.op === "decision_maker") out.push(`!!{{${c.key}.name}}`);
    else out.push(`!!{{${c.key}}}`);
  }
  return [["", "Always"], ...out.map((x) => [x, condWords(x, named)] as [string, string])];
}

// ---- What a new step can read --------------------------------------------------------------------------------------------
const BASE_FIELDS: Record<string, string[]> = { company: ["company", "domain", "employees", "country"], person: ["full_name", "title", "company", "domain", "email", "linkedin"] };
const KNOWN_FIELDS: Record<string, string[]> = { decision_maker: ["name", "first_name", "title", "linkedin_url"], "signal.job_change": ["new_domain", "new_company", "title"] };
/** Fields a source brings beyond the base ones (engagers bring headline, the post they engaged with, who posted). */
export const sourceInputs = (spec: PlaySpec) => ((spec.source as any)?.type === "engagers" ? ["headline", "engaged", "watched", "linkedin"] : []);
/** The row's own fields, then each step up to `after` (and its named parts): what a new step there can read. */
export function inputsBefore(spec: PlaySpec, after: string | null | undefined): { value: string; label: string }[] {
  const cols = spec.columns ?? [];
  const upto = after ? cols.findIndex((c) => c.key === after) + 1 : 0;
  const out = [...(BASE_FIELDS[spec.entity] ?? []), ...sourceInputs(spec)].map((k) => ({ value: k, label: k.replace(/_/g, " ") }));
  for (const c of cols.slice(0, upto)) {
    if (c.kind === "action") continue;
    out.push({ value: c.key, label: c.name });
    const fields = c.kind === "waterfall" ? (c.config?.wtype ? [] : ["email"]) : KNOWN_FIELDS[c.config?.op] ?? [];
    for (const f of fields) out.push({ value: `${c.key}.${f}`, label: `${c.name} › ${f}` });
  }
  return out;
}
