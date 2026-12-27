"use client";
// The draft editor's dialogs: Optimize with your AI, Humanize, Versions, Top pages used.
import { useState } from "react";
import { fmt, Modal } from "@/components/shell";
import { act, helpers } from "@/lib/store";
import { TERM_SENTENCE } from "@/lib/demo-lazy";
import { PLACEHOLDER } from "@/lib/search-kit";
import { basis, liveScore, siteNum } from "@/lib/score";
import { isLive } from "@/lib/mode";
import { detectAi } from "@/lib/humanize";
import type { Block, Page } from "@/lib/types";

export type Proposal = { id: string; label: string; blockId: string; add: string };
/** What "Optimize with your AI" suggests: missing terms and facts, each worked into a fitting paragraph as plain advice. */
export function proposals(p: Page, blocks: Block[], L: NonNullable<ReturnType<typeof liveScore>>): Proposal[] {
  const paras = blocks.filter((b) => b.kind === "p" && !b.text.startsWith("Related:") && !b.source && b.text !== PLACEHOLDER);
  if (!paras.length) return [];
  const sectionOf = (term: string) => {
    const sec = p.outline?.sections.find((x) => x.terms.includes(term));
    const h = sec ? blocks.findIndex((b) => b.kind === "h2" && b.text === sec.h) : -1;
    const inSec = h >= 0 ? blocks.slice(h + 1).find((b) => b.kind === "p" && paras.includes(b)) : undefined;
    return inSec ?? paras[1] ?? paras[0]!;
  };
  const out: Proposal[] = [];
  // Live: no ready-made contract sentences in their draft; their Your AI adds terms in its own words.
  L.terms.filter((t) => !isLive() && (t.state === "missing" || t.state === "low") && TERM_SENTENCE[t.term]).slice(0, 5).forEach((t) => out.push({ id: `t:${t.term}`, label: `Adds “${t.term}”`, blockId: sectionOf(t.term).id, add: TERM_SENTENCE[t.term]! }));
  // Each fact goes to the paragraph whose section it fits best (shared words with the heading and text), spread out.
  const used = new Map<string, number>();
  L.facts.filter((f) => !f.covered).forEach((f) => {
    const words = f.text.toLowerCase().match(/[a-z]{5,}/g) ?? [];
    const fit = (b: Block) => { const i = blocks.indexOf(b); const h = blocks.slice(0, i).reverse().find((x) => x.kind === "h2")?.text ?? ""; const hay = `${h} ${b.text}`.toLowerCase(); return words.filter((w) => hay.includes(w.slice(0, 6))).length - (used.get(b.id) ?? 0) * 2; };
    const best = [...paras].sort((a, b) => fit(b) - fit(a))[0]!;
    used.set(best.id, (used.get(best.id) ?? 0) + 1);
    out.push({ id: `f:${f.id}`, label: "Adds a fact the top pages and AI answers state", blockId: best.id, add: f.text });
  });
  return out;
}

export function OptimizeModal({ p, props, onClose }: { p: Page; props: Proposal[]; onClose: () => void }) {
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
  const [on, setOn] = useState<Set<string>>(new Set(props.map((x) => x.id)));
  const blocks = helpers.current(p).blocks;
  const head = (id: string) => { const i = blocks.findIndex((b) => b.id === id); return blocks.slice(0, i).reverse().find((b) => b.kind === "h2")?.text ?? "Introduction"; };
  const apply = () => {
    const byBlock = new Map<string, string[]>();
    props.filter((x) => on.has(x.id)).forEach((x) => byBlock.set(x.blockId, [...(byBlock.get(x.blockId) ?? []), x.add]));
    act.applyEdits(p.id, [...byBlock.entries()].map(([blockId, adds]) => ({ blockId, text: `${blocks.find((b) => b.id === blockId)!.text} ${adds.join(" ")}` })), `${on.size} addition${on.size > 1 ? "s" : ""}`);
    onClose();
  };
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Optimize with your AI</h2>
      <div className="small sub">{props.filter((x) => x.id.startsWith("t:")).length > 0 && `${plural(props.filter((x) => x.id.startsWith("t:")).length, "term")} to add`}{props.some((x) => x.id.startsWith("t:")) && props.some((x) => x.id.startsWith("f:")) && " · "}{props.filter((x) => x.id.startsWith("f:")).length > 0 && `${plural(props.filter((x) => x.id.startsWith("f:")).length, "fact")} the top pages and AI answers state`}. Untick any you don't want; they're added as a new version you can undo.</div>
      <div className="col" style={{ gap: 8, maxHeight: 420, overflow: "auto" }}>
        {props.map((x) => <label key={x.id} className="optrow"><input type="checkbox" checked={on.has(x.id)} onChange={(e) => setOn((s0) => { const n = new Set(s0); if (e.target.checked) n.add(x.id); else n.delete(x.id); return n; })} /><div className="grow"><div className="tiny dim">{x.id.startsWith("f:") ? "Fact" : x.label} · in “{head(x.blockId)}”</div><div className="small"><span className="dim">…</span> <ins>{x.add}</ins></div></div></label>)}
      </div>
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!on.size} onClick={apply}>Add {on.size} to the draft</button></div>
    </Modal>
  );
}

export function HumanizeModal({ p, onClose }: { p: Page; onClose: () => void }) {
  const blocks = helpers.current(p).blocks; const { flagged } = detectAi(blocks);
  const [on, setOn] = useState<Set<number>>(new Set(flagged.map((_, i) => i)));
  const apply = () => {
    const next = new Map<string, string>();
    flagged.forEach((x, i) => { if (!on.has(i)) return; const t = next.get(x.blockId) ?? blocks.find((b) => b.id === x.blockId)!.text; next.set(x.blockId, t.replace(x.sentence, x.rewrite)); });
    act.applyEdits(p.id, [...next.entries()].map(([blockId, text]) => ({ blockId, text })), `humanized ${on.size} sentence${on.size > 1 ? "s" : ""}`);
    onClose();
  };
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Humanize with your AI</h2>
      <div className="small sub">Your AI rewrites these plainly. Untick any to keep; saved as a new version you can undo.</div>
      <div className="col" style={{ gap: 8, maxHeight: 420, overflow: "auto" }}>
        {flagged.map((x, i) => <label key={i} className="optrow"><input type="checkbox" checked={on.has(i)} onChange={(e) => setOn((s0) => { const n = new Set(s0); if (e.target.checked) n.add(i); else n.delete(i); return n; })} /><div className="grow"><div className="tiny dim">{x.why}</div><div className="small dim" style={{ textDecoration: "line-through" }}>{x.sentence}</div><div className="small"><ins>{x.rewrite}</ins></div></div></label>)}
      </div>
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!on.size} onClick={apply}>Rewrite {on.size} sentence{on.size > 1 ? "s" : ""}</button></div>
    </Modal>
  );
}

export function VersionsModal({ p, onClose }: { p: Page; onClose: () => void }) {
  const cur = helpers.current(p);
  const [pick, setPick] = useState(p.versions.length > 1 ? p.versions[p.versions.length - 2]!.v : cur.v);
  const old = p.versions.find((x) => x.v === pick)!;
  const oldText = new Set(old.blocks.map((b) => b.text)); const curText = new Set(cur.blocks.map((b) => b.text));
  return (
    <Modal onClose={onClose} wide>
      <div className="spread"><h2 style={{ margin: 0 }}>Versions</h2><div className="row small">Compare <select aria-label="Version" className="input" style={{ width: 200 }} value={pick} onChange={(e) => setPick(Number(e.target.value))}>{p.versions.map((x) => <option key={x.v} value={x.v}>Version {x.v} · {x.by === "you" ? "you" : "your AI"} · {x.at.replace(/:\d\d$/, "")}</option>)}</select> with the current version {cur.v}</div></div>
      <div className="grid2" style={{ maxHeight: 460, overflow: "auto" }}>
        <div className="col" style={{ gap: 8 }}><b className="small">Version {old.v}</b>{old.blocks.map((b) => <div key={b.id} className={`vblk ${curText.has(b.text) ? "" : "del"}`}>{b.text}</div>)}</div>
        <div className="col" style={{ gap: 8 }}><b className="small">Version {cur.v} (current)</b>{cur.blocks.map((b) => <div key={b.id} className={`vblk ${oldText.has(b.text) ? "" : "add"}`}>{b.text}</div>)}</div>
      </div>
      <div className="row" style={{ justifyContent: "flex-end" }}>{p.state === "review" && pick !== cur.v && <button className="btn" onClick={() => { act.restoreVersion(p.id, pick); onClose(); }}>Restore version {pick}</button>}<button className="btn primary" onClick={onClose}>Done</button></div>
    </Modal>
  );
}

export function CompetitorsModal({ p, onClose }: { p: Page; onClose: () => void }) {
  const r = p.research!; const top = p.basisTop ?? 5;
  const b = basis(r, top);
  return (
    <Modal onClose={onClose} wide>
      <h2 style={{ margin: 0 }}>Which top pages set the targets</h2>
      <div className="small sub"><span title="Words, headings, terms and the Content Score are measured against these. The next one down takes the place of any you untick.">Untick any page that isn't a fair comparison · at least 3</span></div>
      <div className="seg" style={{ alignSelf: "flex-start" }}>{([3, 5, 10] as const).map((n) => <button key={n} className={top === n ? "on" : ""} onClick={() => act.setBasis(p.id, n)}>Top {n}</button>)}</div>
      <table className="dt"><thead><tr><th /><th className="num">#</th><th>Page</th><th className="num">Authority</th><th className="num">Words</th><th className="num">Headings</th></tr></thead>
        <tbody>{r.serp.filter((x) => !x.mine).map((x) => { const used = b.pool.some((y) => y.url === x.url); return (
          <tr key={x.url} style={{ opacity: !x.readable ? 0.45 : 1 }}><td><input type="checkbox" title={!used && !x.excluded ? "Pick a larger set to include it" : undefined} disabled={!x.readable || (used && r.serp.filter((y) => y.readable && !y.excluded && !y.mine).length <= 3) || (!used && !x.excluded)} checked={used} onChange={() => act.excludeSerp(p.id, x.url)} /></td><td className="num">{x.pos}</td><td><div className="small" style={{ fontWeight: 600 }}>{x.title}</div><div className="tiny dim">{x.url.replace("https://", "")}{!x.readable ? " · couldn't be read" : ""}</div></td><td className="num">{siteNum(x, "authority")}</td><td className="num">{x.readable ? fmt(x.words) : "—"}</td><td className="num">{x.readable ? x.headings : "—"}</td></tr>); })}</tbody></table>
      <div className="spread"><span className="small">Targets now: <b>{fmt(b.words[0])}–{fmt(b.words[1])} words</b> from {b.pool.length} pages.</span><button className="btn primary" onClick={onClose}>Done</button></div>
    </Modal>
  );
}
