"use client";
// The canvas editor's side panels: Sections (outline with thumbnails, hide, drag, Changed marks, + Add section), Chat (the
// customer's own Claude changes this version), Brand (read-only), the selected block's properties and "Shows in", the
// + Add version popover (plain-word rules, reach estimate) and the section library.
import { linkWorks } from "@/lib/lp-publish-check";
import Link from "next/link";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Icon } from "@/components/icons";
import { TagInput } from "@/components/tag-input";
import { FIELDS, KIND_LABEL, type Kind, type LpAccount, type PartRule, type Section } from "@/lib/lp";
import { brandAccent, lpCss, renderLp, type Brand } from "@/lib/lp-render";
import { THEMES, brandColors, swatchOf, themeOf, type Theme } from "@/lib/lp-themes";
import { lookOf } from "@/lib/lp-looks";
import { audienceWords, PALETTE, type Audience, type Cond, type CondField, type PageVersion } from "@/lib/lp-versions";
import { BASE, LIBRARY, fieldChanged, fieldIn, fieldShown, isHidden, reach, sampleFields, sectionChanged, type EditModel, type Scope } from "@/lib/lp-edit";
import { toAudienceAccount } from "@/lib/lp-versions";
import { KINDS_FOR, pickFor, proofName, rankProof, targetOf, type ProofItem } from "@/lib/lp-proof";
import { layoutCount, layoutOf, layoutsFor, usesField, type LayoutDef } from "@/lib/lp-layouts";
import type { Ebook } from "@/lib/lp-ebook";
import { STAGES, STAGE_LABEL } from "@/lib/abm-flow";
import { ListPictures, PictureShelf, picturePart } from "./pictures";
import { DESK, PHONE, Scaled, Thumb, VTile, colorOf, nameOf, scopeCss, sectionName, versionOf } from "./shared";

// ---- The page's own design (palette, type, look) for thumbnails ----------------------------------------------------------------
/** The page's palette, type and look (its hero's `theme`, `colors`, `look`), so the Layout picker and the section library
 *  draw in the page's own design, not the brand color. */
export type PageLook = { theme?: string; colors?: string; look?: string };
export const pageLookOf = (sections: Section[]): PageLook => { const h = sections.find((x) => x.kind === "hero")?.f ?? {}; return { theme: h.theme, colors: h.colors, look: h.look }; };
function designOf(brand: Brand, pl: PageLook | undefined, verAccent?: string) {
  const th = themeOf(pl?.theme); const own = !!th && !brandColors(pl?.colors);
  const b: Brand = th ? { ...brand, fonts: { head: th.head, body: th.body } } : brand;
  const accent = verAccent ?? (own ? th!.accent : brandAccent(brand));
  return { brand: b, accent, themeKey: th ? `${th.key}${own ? "" : ":brand"}` : undefined, cls: lpClassOf(pl) };
}
const lpClassOf = (pl: PageLook | undefined) => { const th = themeOf(pl?.theme), look = lookOf(pl?.look); return `lp${look ? ` k-${look}` : ""}${th ? ` t-${th.key}` : ""}`; };
/** The page's own background (palette, else look), behind the library's big preview so a short section sits on it. */
const pageBgOf = (pl: PageLook | undefined) => { const th = themeOf(pl?.theme), look = lookOf(pl?.look); return th?.bg ?? (look === "dark" ? "#0a0a0f" : look === "warm" ? "#fcfaf6" : "#ffffff"); };

// ---- Sections ---------------------------------------------------------------------------------------------------------------
export function SectionsPane({ m, vid, thumbs, sel, onSelect, onHide, onMove, onAdd }: {
  m: EditModel; vid: string; thumbs: Record<string, string>; sel: string | null;
  onSelect: (sid: string) => void; onHide: (sid: string, hidden: boolean) => void; onMove: (sid: string, to: number) => void; onAdd: () => void;
}) {
  const [drag, setDrag] = useState<string | null>(null); const [over, setOver] = useState<number | null>(null);
  const color = colorOf(m, vid); const cls = lpClassOf(pageLookOf(m.sections));
  return (
    <div className="lpe-pane" onDragEnd={() => { setDrag(null); setOver(null); }}>
      {m.sections.map((s, i) => {
        const hid = isHidden(m, vid, s.id); const ch = vid !== BASE && sectionChanged(m, vid, s.id) && !hid;
        return (
          <div key={s.id} className={`lpe-srow${sel === s.id ? " sel" : ""}${hid ? " hid" : ""}${over === i && drag && drag !== s.id ? " drop" : ""}`} draggable
            onDragStart={(e) => { setDrag(s.id); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", s.id); }}
            onDragOver={(e) => { if (!drag) return; e.preventDefault(); setOver(i); }}
            onDrop={(e) => { e.preventDefault(); if (drag && drag !== s.id) onMove(drag, i); setDrag(null); setOver(null); }}
            onClick={() => onSelect(s.id)} title="Drag to reorder">
            <Thumb html={thumbs[s.id] ?? ""} w={54} h={34} scope="lpe-sc" cls={cls} />
            <span className="nm">{sectionName(s.kind)}</span>
            {ch ? <span className="ch" style={{ color }}><i style={{ background: color }} />Changed</span> : null}
            <button type="button" className="eye" aria-label={hid ? "Show this section" : "Hide this section"} title={hid ? (vid === BASE ? "Show for everyone" : `Show in ${nameOf(m, vid)}`) : (vid === BASE ? "Hide for everyone" : `Hide in ${nameOf(m, vid)} only`)}
              onClick={(e) => { e.stopPropagation(); onHide(s.id, !hid); }}><Icon name={hid ? "lock" : "eye"} size={14} /></button>
          </div>
        );
      })}
      <button type="button" className="lpe-addsec" onClick={onAdd}><Icon name="plus" size={13} />Add section</button>
    </div>
  );
}

// ---- Chat: the customer's own Claude ------------------------------------------------------------------------------------------
export type Msg = { who: "me" | "ai"; text: string; steps?: { text: string; done: boolean; fail?: boolean }[]; state?: "working" | "done" | "soon" | "error"; jobId?: string; canUndo?: boolean; connect?: boolean; dropped?: string[] };
export function ChatPane({ msgs, vname, busy, draft, setDraft, onSend, onUndo, base }: { msgs: Msg[]; vname: string; busy: boolean; draft: string; setDraft: (s: string) => void; onSend: (t: string) => void; onUndo: (jobId: string) => void; base: boolean }) {
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => { end.current?.scrollIntoView({ block: "end" }); }, [msgs.length, msgs.at(-1)?.steps?.length]);
  const send = () => { const t = draft.trim(); if (t && !busy) { onSend(t); setDraft(""); } };
  return (
    <div className="lpe-chat">
      <div className="lpe-chatlog">
        {!msgs.length && <div className="lpe-hint"><Icon name="sparkles" size={14} />{base ? "Your Claude changes versions. Pick one above, or edit Base on the page." : `Your Claude changes the ${vname} version: words, proof, pictures. Every change shows on the page, with undo.`}</div>}
        {msgs.map((x, i) => x.who === "me" ? <div key={i} className="lpe-me">{x.text}</div> : (
          <div key={i} className="lpe-ai"><div className="lpe-who"><Icon name="sparkles" size={14} />Your Claude</div>
            {x.steps?.length ? <div className="lpe-steps">{x.steps.map((s, j) => <div key={j} className={!s.done && x.state !== "working" ? "dim" : ""}><span className={`ck${s.fail ? " fail" : s.done ? "" : x.state === "working" && !x.steps!.slice(0, j).some((p) => !p.done) ? " run" : " wait"}`}>{s.done ? <Icon name="check" size={10} /> : s.fail ? <Icon name="x" size={10} /> : null}</span>{s.text}</div>)}</div> : x.state === "working" ? <div className="dim">Starting…</div> : null}
            {x.text && <div className={x.state === "error" ? "er" : x.state === "soon" ? "dim" : ""}>{x.text}</div>}
            {x.dropped?.length ? <div className="lpe-dropped"><b>Left out</b>{x.dropped.map((d, j) => <span key={j}>{d}</span>)}</div> : null}
            {x.connect && <Link className="btn small" href="/settings/your-ai" style={{ alignSelf: "flex-start" }}>Connect your Claude</Link>}
            {x.canUndo && x.jobId && <button type="button" className="btn small" style={{ alignSelf: "flex-start" }} disabled={busy} onClick={() => onUndo(x.jobId!)}><Icon name="undo" size={12} />Undo this change</button>}
          </div>))}
        <div ref={end} />
      </div>
      <div className="lpe-ask">
        <textarea rows={2} value={draft} disabled={base} placeholder={base ? "Pick a version to ask for a change…" : "Ask for a change to this version…"} aria-label="Ask your Claude"
          onChange={(e) => setDraft(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); } }} />
        <button type="button" className="send" aria-label="Send" disabled={base || busy || !draft.trim()} onClick={send}><Icon name="send" size={14} /></button>
      </div>
    </div>
  );
}

// ---- Brand (read-only) ---------------------------------------------------------------------------------------------------------
export function BrandPane({ brand }: { brand: Brand }) {
  return (
    <div className="lpe-pane lpe-brand">
      <h4>Logo</h4>
      <div className="lg">{brand.logoUrl ? <img src={brand.logoUrl} alt="" referrerPolicy="no-referrer" /> : <span className="bm">{(brand.name || "•").slice(0, 1)}</span>}<b>{brand.name || "No name yet"}</b></div>
      <h4>Colors</h4>
      <div className="sw">{(brand.colors.length ? brand.colors : ["#3b45e0"]).slice(0, 6).map((c) => <i key={c} style={{ background: c }} title={c} />)}</div>
      <h4>Fonts</h4>
      <div className="small"><span style={{ fontFamily: brand.fonts.head }}>{brand.fonts.head}</span> · <span className="dim">headings</span><br /><span style={{ fontFamily: brand.fonts.body }}>{brand.fonts.body}</span> · <span className="dim">text</span></div>
      <Link className="btn small" href="/company/brand" style={{ justifySelf: "start" }}>Edit brand<Icon name="arrow" size={12} /></Link>
    </div>
  );
}

// ---- Right panel: the selected block ------------------------------------------------------------------------------------------
const ILLOS: { k: string; label: string; bg: string }[] = [
  { k: "", label: "None", bg: "linear-gradient(135deg,#eef0ff,#c9cdfa)" }, { k: "factory", label: "Factory", bg: "linear-gradient(135deg,#fff3e2,#f5d9b3)" },
  { k: "bank", label: "Bank", bg: "linear-gradient(135deg,#e3f4f7,#bfe3ea)" }, { k: "office", label: "Office", bg: "linear-gradient(135deg,#f1f1f3,#d1d1d8)" },
];
export function RightPanel({ m, vid, sel, scope, setScope, brand, accounts, onField, onReset, onAccent, onRewrite, onHide, onRemove, onVersion, onDeleteVersion, onReady, parts, proof, ebooks, onProof, onLayout, onPalette }: {
  proof?: Record<string, ProofItem>; ebooks?: Record<string, Ebook>; onProof: (sid: string, ids: string[]) => void; onLayout: (sid: string, layout: string) => void;
  onPalette: (sid: string, p: Required<PageLook>) => void;
  m: EditModel; vid: string; sel: { sid: string; key?: string } | null; scope: Scope; setScope: (s: Scope) => void; brand: Brand; accounts: LpAccount[];
  onField: (sid: string, key: string, v: string) => void; onReset: (sid: string, key?: string) => void; onAccent: (c: string | undefined) => void; onRewrite: (sid: string, key?: string) => void;
  onHide: (sid: string, h: boolean) => void; onRemove: (sid: string) => void; onVersion: (p: Partial<PageVersion>) => void; onDeleteVersion: () => void; onReady: (r: boolean) => void; parts: Record<string, PartRule>;
}) {
  const v = versionOf(m, vid);
  const s = sel ? m.sections.find((x) => x.id === sel.sid) : null;
  const firstRef = useRef<HTMLDivElement>(null);
  useEffect(() => { firstRef.current?.querySelector<HTMLElement>(".on-sel")?.scrollIntoView({ block: "nearest" }); }, [sel?.sid, sel?.key]);
  const tagData = useMemo(() => ({ total: accounts.length, have: Object.fromEntries([...new Set(accounts.flatMap((a) => Object.keys(a.tags ?? {})))].map((k) => [k, accounts.filter((a) => a.tags?.[k]).length])) }), [accounts]);
  if (!s) return <aside className="lpe-right">{v ? <VersionCard m={m} v={v} accounts={accounts} onVersion={onVersion} onDelete={onDeleteVersion} onReady={onReady} /> : <div className="lpe-empty"><Icon name="pen" size={18} /><span>Click any block on the page to change it</span></div>}</aside>;
  const pic = s.kind === "hero" && (usesField(s, "illo") || usesField(s, "image"));
  // Only the fields this layout uses (the rest are kept for other layouts); the hero's picture has its own picker.
  // The design palette (theme + colors) has its own picker below, not text fields.
  const fields = FIELDS[s.kind].filter((f) => usesField(s, f.key) && !(s.kind === "hero" && (f.key === "illo" || f.key === "image" || f.key === "theme" || f.key === "colors")));
  const look = pageLookOf(m.sections);

  const changedHere = v ? sectionChanged(m, vid, s.id) : false;
  const accents = [...new Set([v?.color, ...brand.colors.filter((c) => /^#[0-9a-f]{6}$/i.test(c) && !/^#(f|e)/i.test(c)), "#3b45e0", "#0e7490", "#12121a"].filter(Boolean) as string[])].slice(0, 6);
  const curAccent = v?.accent ?? brand.colors.find((c) => /^#[0-9a-f]{6}$/i.test(c) && !/^#(f|e)/i.test(c)) ?? "#3b45e0";
  const top = sel?.key ? fields.filter((f) => f.key === sel.key) : [];
  const rest = fields.filter((f) => f.key !== sel?.key);
  const field = (f: (typeof fields)[number]) => {
    // Proof from the library shows here too (the canvas shows it), with whose it is.
    const shown = fieldShown(m, vid, s.id, f.key, proof); const val = shown.value; const ch = v ? fieldChanged(m, vid, s.id, f.key) : false;
    const ai = parts[`${s.id}.${f.key}`]?.how === "claude";
    return (
      <div key={f.key} className={`lpe-fld${sel?.key === f.key ? " on-sel" : ""}`}>
        <span className="lab">{f.label.replace(/\s*\(.*\)/, "")}{ch && <i className="chg" style={{ background: v!.color }} title={`Changed in ${v!.name}`} />}{ai && <span className="ai" title="Your Claude writes this per company">Per company</span>}
          {ch && <button type="button" className="lnk" onClick={() => onReset(s.id, f.key)} >Reset</button>}</span>
        {shown.from && <span className="lpe-pf" title="Typing here makes these this version's own words; Reset brings the proof back">From proof: {shown.from}</span>}
        {f.link && f.key === "image" ? <>
            <PictureShelf value={val} onPick={(path) => onField(s.id, f.key, path)} />
            <input className="input" value={val} placeholder="Or a picture link (https://…)" onChange={(e) => onField(s.id, f.key, e.target.value)} aria-label={f.label} /></>
          : f.link ? <input className="input" value={val} placeholder="https://… or #section" onChange={(e) => onField(s.id, f.key, e.target.value)} aria-label={f.label} />
          : f.list ? <>
            <textarea className="input" rows={Math.min(6, Math.max(2, val.split("\n").length))} value={val} onChange={(e) => onField(s.id, f.key, e.target.value)} aria-label={f.label} title="One per line" />
            {picturePart(f.label) >= 0 && <ListPictures value={val} label={f.label} onChange={(x) => onField(s.id, f.key, x)} />}</>
          : <TagInput value={val} onChange={(x) => onField(s.id, f.key, x)} label={f.label} multiline={f.long} data={tagData} />}
        {f.link && !linkWorks(val) && <span className="tiny" role="alert" style={{ color: "var(--er)" }}>This link won’t work. Use https://…, a #section, an email address or tel: and a number.</span>}
      </div>);
  };
  return (
    <aside className="lpe-right" ref={firstRef}>
      <h4>{sectionName(s.kind)}{sel?.key ? ` · ${FIELDS[s.kind].find((f) => f.key === sel.key)?.label.replace(/\s*\(.*\)/, "").toLowerCase() ?? sel.key}` : ""}</h4>
      {top.map(field)}
      {top.length > 0 && <div className="row" style={{ gap: 6 }}><button type="button" className="btn small" onClick={() => onRewrite(s.id, sel?.key)}><Icon name="sparkles" size={13} />Rewrite</button></div>}
      {pic && <>
        <h4>Hero picture</h4>
        <div className="lpe-imgpick">{ILLOS.map((x) => <button type="button" key={x.k} className={fieldIn(m, vid, s.id, "illo") === x.k ? "on" : ""} style={{ background: x.bg }} title={x.label} onClick={() => onField(s.id, "illo", x.k)}><span>{x.label}</span></button>)}</div>
        <PictureShelf value={fieldIn(m, vid, s.id, "image")} onPick={(path) => onField(s.id, "image", path)} />
        <input className="input" placeholder="Or a picture link (https://…)" value={fieldIn(m, vid, s.id, "image")} onChange={(e) => onField(s.id, "image", e.target.value)} aria-label="Picture link" />
      </>}
      {v && proof && KINDS_FOR[s.kind] && s.kind !== "asset" && <ProofPicker kind={s.kind} v={v} chosen={v.overrides[s.id]?.proof ?? []} proof={proof} onPick={(ids) => onProof(s.id, ids)} />}
      {s.kind === "asset" && s.f.asset && ebooks?.[s.f.asset] && <>
        <h4>Ebook edition</h4>
        <select className="input" value={fieldIn(m, vid, s.id, "edition_id")} onChange={(e) => onField(s.id, "edition_id", e.target.value)} aria-label="Ebook edition">
          <option value="">{v ? `Auto · the one for ${v.name}` : "Auto · each version gets its own"}</option>
          <option value="base">Base edition</option>
          {ebooks[s.f.asset]!.editions.map((e) => <option key={e.id} value={e.id}>{e.name}</option>)}
        </select>
      </>}
      {/* Below the words, so text fields come first. */}
      {s.kind === "hero" && <PalettePicker look={look} brand={brand} inVersion={!!v} onPick={(p) => onPalette(s.id, p)} />}
      {layoutCount(s.kind) > 1 && <LayoutPicker s={s} brand={brand} accent={v?.accent} look={look} inVersion={!!v} onPick={(k) => onLayout(s.id, k)} />}
      <h4>Accent color</h4>
      {v ? <div className="lpe-sw">{accents.map((c) => <button type="button" key={c} aria-label={c} className={c.toLowerCase() === curAccent.toLowerCase() ? "on" : ""} style={{ background: c, outlineColor: c }} onClick={() => onAccent(c)} />)}</div>
        : <div className="lpe-sw">{accents.slice(0, 3).map((c) => <i key={c} style={{ background: c }} />)}<Link className="tiny lnk" href="/company/brand">From your brand</Link></div>}
      {v && <>
        <h4>Shows in</h4>
        <div className="seg lpe-seg"><button type="button" className={scope === "all" ? "on" : ""} onClick={() => setScope("all")} title="Edits change Base; every version without its own words follows">All versions</button><button type="button" className={scope === "only" ? "on" : ""} onClick={() => setScope("only")}>Only {v.name}</button></div>
        <button type="button" className="btn small" style={{ justifySelf: "start" }} disabled={!changedHere} onClick={() => onReset(s.id)}><Icon name="undo" size={13} />Reset to Base</button>
      </>}
      <h4>{top.length ? "More in this section" : "In this section"}</h4>
      {rest.map(field)}
      <div className="row" style={{ gap: 6, marginTop: 4 }}>
        {!top.length && <button type="button" className="btn small" onClick={() => onRewrite(s.id)}><Icon name="sparkles" size={13} />Rewrite</button>}
        <button type="button" className="btn small" onClick={() => onHide(s.id, !isHidden(m, vid, s.id))}><Icon name="eye" size={13} />{isHidden(m, vid, s.id) ? "Show" : v ? `Hide in ${v.name}` : "Hide"}</button>
        {!v && <button type="button" className="btn small ghost danger" onClick={() => onRemove(s.id)}>Remove section</button>}
      </div>
    </aside>
  );
}

/** Proof from the library for this block, best for the version's audience first. None ticked = auto. */
function ProofPicker({ kind, v, chosen, proof, onPick }: { kind: string; v: PageVersion; chosen: string[]; proof: Record<string, ProofItem>; onPick: (ids: string[]) => void }) {
  const t = targetOf(v.audience, { industries: [v.name] });
  const ranked = rankProof(Object.values(proof), KINDS_FOR[kind] ?? [], t).slice(0, 8);
  const auto = pickFor(kind, undefined, proof, t);
  const many = kind === "logos";
  const toggle = (id: string) => onPick(many ? (chosen.includes(id) ? chosen.filter((x) => x !== id) : [...chosen, id].slice(0, 6)) : chosen[0] === id ? [] : [id]);
  return (
    <>
      <h4>Proof{many ? " · up to 6" : ""}</h4>
      {!ranked.length ? <div className="small dim">No approved proof yet. <Link className="lnk" href="/company/brand#proof">Add proof</Link></div> : <div className="lpe-proof">
        {!chosen.length && <span className="tiny dim">Auto: {auto.items.map(proofName).join(", ") || "none"}{auto.why ? ` · ${auto.why}` : ""}</span>}
        {ranked.map(({ item, why }) => <label key={item.id} className={chosen.includes(item.id) ? "on" : ""}><input type={many ? "checkbox" : "radio"} checked={chosen.includes(item.id)} onChange={() => toggle(item.id)} onClick={() => { if (!many && chosen[0] === item.id) onPick([]); }} />
          <span><b>{proofName(item)}</b><em>{why}</em></span></label>)}
        {chosen.length > 0 && <button type="button" className="lnk tiny" style={{ alignSelf: "flex-start" }} onClick={() => onPick([])}>Back to auto</button>}
      </div>}
    </>
  );
}

function VersionCard({ m: _m, v, accounts, onVersion, onDelete, onReady }: { m: EditModel; v: PageVersion; accounts: LpAccount[]; onVersion: (p: Partial<PageVersion>) => void; onDelete: () => void; onReady: (r: boolean) => void }) {
  const [edit, setEdit] = useState(false);
  const n = reach(v.audience, accounts.map(toAudienceAccount));
  return (
    <div className="col" style={{ gap: 12 }}>
      <h4>Version</h4>
      <div className="row" style={{ gap: 8 }}><VTile color={v.color} letter={v.letter} size={22} /><input className="input" value={v.name} onChange={(e) => onVersion({ name: e.target.value })} aria-label="Version name" style={{ flex: 1 }} /></div>
      <h4>Who sees it</h4>
      {edit ? <RuleBuilder value={v.audience} onChange={(a) => onVersion({ audience: a })} accounts={accounts} /> : <div className="small">{audienceWords(v.audience)} <button type="button" className="lnk" onClick={() => setEdit(true)}>Change</button></div>}
      <span className="lpe-est">≈ {n} of your target companies</span>
      <h4>Status</h4>
      <div className="seg lpe-seg"><button type="button" className={v.status === "draft" ? "on" : ""} onClick={() => onReady(false)} title="Only you see it, in the editor and Preview">Draft</button><button type="button" className={v.status === "ready" ? "on" : ""} onClick={() => onReady(true)} title="Visitors who match see it">Ready</button></div>
      <h4>Color</h4>
      <div className="lpe-sw">{PALETTE.slice(1, 8).map((p) => <button type="button" key={p.hex} aria-label={p.name} className={p.hex === v.color ? "on" : ""} style={{ background: p.hex, outlineColor: p.hex }} onClick={() => onVersion({ color: p.hex })} />)}</div>
      <div className="small dim">{Object.keys(v.overrides).length} blocks changed · everything else follows Base</div>
      <button type="button" className="btn small ghost danger" style={{ justifySelf: "start", alignSelf: "flex-start" }} onClick={onDelete}>Delete version</button>
    </div>
  );
}

// ---- who sees it: plain-word rules ---------------------------------------------------------------------------------------------
type Kindish = "industry" | "size" | "title" | "list" | "stage" | "utm";
const RULES: { k: Kindish; label: string }[] = [{ k: "industry", label: "Industry" }, { k: "size", label: "Company size" }, { k: "title", label: "Job title" }, { k: "list", label: "Account list" }, { k: "stage", label: "Stage" }, { k: "utm", label: "Came from" }];
const kindOf = (c: Cond): Kindish => (c.field === "utm_source" || c.field === "utm_campaign" ? "utm" : c.field === "tier" || c.field === "country" ? "industry" : c.field) as Kindish;
const asCond = (k: Kindish, prev?: Cond): Cond => (k === "size" ? { field: "size", min: 200 } : k === "utm" ? { field: "utm_campaign", values: [] } : k === "stage" ? { field: "stage", values: ["aware"] } : { field: k as CondField, values: prev && kindOf(prev) === k ? prev.values : [] });
export function RuleBuilder({ value, onChange, accounts }: { value: Audience; onChange: (a: Audience) => void; accounts: LpAccount[] }) {
  const conds = value.rules.filter((r): r is Cond => !("rules" in r));
  const industries = useMemo(() => [...new Set(accounts.map((a) => a.industry).filter((x): x is string => !!x))].sort(), [accounts]);
  const lists = useMemo(() => [...new Set(accounts.flatMap((a) => (a as LpAccount & { lists?: string[] }).lists ?? []))], [accounts]);
  const set = (i: number, c: Cond) => onChange({ ...value, rules: conds.map((x, j) => (j === i ? c : x)) });
  const vals = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);
  return (
    <div className="lpe-rules">
      {conds.map((c, i) => {
        const k = kindOf(c);
        return (
          <div key={i} className="lpe-rule">
            {i > 0 && <button type="button" className="andor" onClick={() => onChange({ ...value, match: value.match === "all" ? "any" : "all" })} title="Switch between and / or">{value.match === "all" ? "and" : "or"}</button>}
            <select className="dd" value={k} onChange={(e) => set(i, asCond(e.target.value as Kindish, c))} aria-label="Rule">{RULES.map((r) => <option key={r.k} value={r.k}>{r.label}</option>)}</select>
            {k === "industry" && <><span>is</span><input className="dd grow" list="lpe-ind" value={(c.values ?? []).join(", ")} placeholder="Manufacturing, Automotive" onChange={(e) => set(i, { field: "industry", values: vals(e.target.value) })} aria-label="Industries" /><datalist id="lpe-ind">{industries.map((x) => <option key={x} value={x} />)}</datalist></>}
            {k === "size" && <><input className="dd num" type="number" min={1} value={c.min ?? ""} placeholder="200" onChange={(e) => set(i, { ...c, min: Number(e.target.value) || undefined })} aria-label="At least" /><span>to</span><input className="dd num" type="number" min={1} value={c.max ?? ""} placeholder="any" onChange={(e) => set(i, { ...c, max: Number(e.target.value) || undefined })} aria-label="At most" /><span>people</span></>}
            {k === "title" && <><span>contains</span><input className="dd grow" value={(c.values ?? []).join(", ")} placeholder="procurement, legal" onChange={(e) => set(i, { field: "title", values: vals(e.target.value) })} aria-label="Job title words" /></>}
            {k === "list" && (lists.length ? <><span>is</span><select className="dd grow" value={c.values?.[0] ?? ""} onChange={(e) => set(i, { field: "list", values: [e.target.value] })} aria-label="Account list"><option value="">Pick a list</option>{lists.map((l) => <option key={l}>{l}</option>)}</select></> : <span className="dim tiny">No account lists yet</span>)}
            {k === "stage" && <><span>is</span><select className="dd grow" value={c.values?.[0] ?? "aware"} onChange={(e) => set(i, { field: "stage", values: [e.target.value] })} aria-label="Stage">{STAGES.map((s) => <option key={s} value={s}>{STAGE_LABEL[s]}</option>)}</select></>}
            {k === "utm" && <><select className="dd" value={c.field} onChange={(e) => set(i, { field: e.target.value as CondField, values: c.values })} aria-label="Which tag"><option value="utm_campaign">campaign</option><option value="utm_source">source</option></select><input className="dd grow" value={(c.values ?? []).join(", ")} placeholder={c.field === "utm_source" ? "linkedin" : "mfg-playbook"} onChange={(e) => set(i, { field: c.field, values: vals(e.target.value) })} aria-label="utm value" /></>}
            <button type="button" className="x" aria-label="Remove rule" onClick={() => onChange({ ...value, rules: conds.filter((_, j) => j !== i) })}><Icon name="x" size={12} /></button>
          </div>);
      })}
      <button type="button" className="lnk tiny" style={{ justifySelf: "start" }} onClick={() => onChange({ ...value, rules: [...conds, asCond(conds.length ? "size" : "industry")] })}><Icon name="plus" size={11} />{conds.length ? (value.match === "all" ? "And…" : "Or…") : "Add a rule"}</button>
    </div>
  );
}

export function AddVersion({ m, accounts, onClose, onMake, busy }: { m: EditModel; accounts: LpAccount[]; onClose: () => void; onMake: (b: { name: string; audience: Audience; copyFrom?: string; note: string }) => void; busy: boolean }) {
  const [name, setName] = useState(""); const [aud, setAud] = useState<Audience>({ match: "all", rules: [{ field: "industry", values: [] }] });
  const [from, setFrom] = useState(BASE); const [note, setNote] = useState("");
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(onClose); close.current = onClose;
  useEffect(() => { const f = (e: MouseEvent) => { const t = e.target as HTMLElement; if (ref.current && !ref.current.contains(t) && !t.closest(".lpe-addv") && !t.closest(".lpe-libm")) close.current(); }; const k = (e: KeyboardEvent) => { if (e.key === "Escape") close.current(); }; document.addEventListener("mousedown", f); addEventListener("keydown", k); return () => { document.removeEventListener("mousedown", f); removeEventListener("keydown", k); }; }, []);
  const n = reach(aud, accounts.map(toAudienceAccount));
  const guess = (aud.rules[0] as Cond | undefined)?.values?.[0] ?? "";
  const nm = name.trim() || guess;
  const ok = !!nm && aud.rules.some((r) => ("values" in r && r.values?.length) || ("min" in r && (r.min || r.max)));
  return (
    <div className="lpe-pop" ref={ref} role="dialog" aria-label="New version">
      <b>New version</b>
      <input className="input" value={name} placeholder={guess ? `Name · ${guess}` : "Name, like Manufacturing"} onChange={(e) => setName(e.target.value)} aria-label="Version name" autoFocus />
      <div className="lpe-rb"><span className="k">Who sees it</span><RuleBuilder value={aud} onChange={setAud} accounts={accounts} /><span className="lpe-est">≈ {n} of your target companies</span></div>
      <div className="lpe-rb"><span className="k">Start from</span>
        <div className="seg lpe-seg" style={{ flexWrap: "wrap" }}><button type="button" className={from === BASE ? "on" : ""} onClick={() => setFrom(BASE)}>Base page</button>{m.versions.slice(0, 3).map((v) => <button type="button" key={v.id} className={from === v.id ? "on" : ""} onClick={() => setFrom(v.id)}>{v.name} version</button>)}</div></div>
      <div className="lpe-rb"><span className="k">Tell your Claude (optional)</span><textarea className="input" rows={2} value={note} placeholder="Plant and procurement buyers, our Bosch story, the Manufacturing playbook" onChange={(e) => setNote(e.target.value)} aria-label="Note for your Claude" /></div>
      <button type="button" className="btn primary" disabled={!ok || busy} onClick={() => onMake({ name: nm, audience: aud, copyFrom: from === BASE ? undefined : from, note: note.trim() })}><Icon name="sparkles" size={13} />{busy ? "Making…" : "Make version"}</button>
    </div>
  );
}

// ---- section library and layouts ---------------------------------------------------------------------------------------------
/** One section in one layout, rendered by the page renderer (its own HTML out of the fragment). */
function layoutHtml(s: Pick<Section, "kind" | "f"> & { id?: string }, layout: string, brand: Brand, accent?: string, pl?: PageLook) {
  const id = s.id ?? `lib_${s.kind}`;
  if (pl?.theme) { const d = designOf(brand, pl, accent); brand = d.brand; accent = d.accent; }
  const vv = accent ? { id: "lib", name: "", color: accent, accent } : null;
  const r = renderLp([{ id, kind: s.kind, f: s.f, layout } as Section], brand, { tagMode: "chips", version: vv, form: { action: "#", disabled: true } });
  if (typeof document === "undefined") return "";
  const t = document.createElement("template"); t.innerHTML = r.html;
  return t.content.querySelector(`[data-sid="${CSS.escape(id)}"]`)?.outerHTML ?? "";
}
/** A thumbnail rendered only once it scrolls into view (the library has ~70). */
function LazyThumb({ make, w, h, scope, root, cls }: { make: () => string; w: number; h: number; scope: string; root?: React.RefObject<HTMLElement | null>; cls?: string }) {
  const ref = useRef<HTMLDivElement>(null); const [html, setHtml] = useState("");
  const mk = useRef(make); mk.current = make;
  useEffect(() => {
    const el = ref.current; if (!el) return;
    const io = new IntersectionObserver((es) => { if (es.some((e) => e.isIntersecting)) { setHtml(mk.current()); io.disconnect(); } }, { root: root?.current ?? null, rootMargin: "200px" });
    io.observe(el); return () => io.disconnect();
  }, [root]);
  useEffect(() => { if (html) setHtml(mk.current()); }, [make]); // eslint-disable-line react-hooks/exhaustive-deps
  return <div ref={ref} style={{ width: w, height: h }}>{html ? <Thumb html={html} w={w} h={h} scope={scope} cls={cls} /> : <div className="lpe-th lpe-thload" style={{ width: w, height: h }} />}</div>;
}

/** The hero's design colors: the page's palette, the 30 design palettes (lib/lp-themes.ts) and "Use my brand colors". */
function PalettePicker({ look, brand, inVersion, onPick }: { look: PageLook; brand: Brand; inVersion: boolean; onPick: (p: Required<PageLook>) => void }) {
  const th = themeOf(look.theme); const mine = !th || brandColors(look.colors);
  const own = [...new Set(brand.colors.filter((c) => /^#[0-9a-f]{6}$/i.test(c)))].slice(0, 3); const brandDots = own.length ? own : [brandAccent(brand)];
  // A dark palette goes with the dark page style; leaving one for a light palette drops it.
  const pick = (t: Theme) => onPick({ theme: t.key, colors: mine && th ? "brand" : "", look: t.mode === "dark" ? "dark" : lookOf(look.look) === "dark" ? "" : look.look ?? "" });
  const dots = (t: Theme) => swatchOf(t);
  return (
    <>
      <h4>Design colors<span className="tiny dim" style={{ textTransform: "none", letterSpacing: 0, fontWeight: 500 }}>{th ? th.name : "Your brand"}</span></h4>
      {inVersion && <div className="lpe-laynote">Colors are the same in every version</div>}
      {th && <div className="lpe-pal-cur" title={mine ? "This design with your brand color" : th.name}>
        {(mine ? [dots(th)[0], brandAccent(brand)] : dots(th)).map((c, i) => <i key={i} style={{ background: c }} />)}<span className="small">{th.name}{mine ? " · your brand color" : ""}</span></div>}
      <div className="lpe-pal" role="listbox" aria-label="Design palettes">
        {THEMES.map((t) => { const [a, b] = dots(t); const on = th?.key === t.key; return (
          <button type="button" key={t.key} role="option" aria-selected={on} className={on ? "on" : ""} title={t.name} aria-label={t.name} style={{ background: a }} onClick={() => { if (!on) pick(t); }}>
            <i style={{ background: b }} /></button>); })}
      </div>
      {th && <label className="lpe-pal-brand" title="Keep this design's type and neutrals, with your brand color">
        <input type="checkbox" checked={mine} onChange={(e) => onPick({ theme: th.key, colors: e.target.checked ? "brand" : "", look: look.look ?? "" })} />
        <span>Use my brand colors</span>{brandDots.map((c) => <i key={c} style={{ background: c }} />)}</label>}
    </>
  );
}

/** The right panel's Layout picker: every layout of this kind, drawn with this section's own words. */
function LayoutPicker({ s, brand, accent, look, inVersion, onPick }: { s: Section; brand: Brand; accent?: string; look?: PageLook; inVersion: boolean; onPick: (k: string) => void }) {
  const cur = layoutOf(s);
  const d = useMemo(() => designOf(brand, look, accent), [brand, look, accent]);
  const css = useMemo(() => scopeCss(lpCss(d.brand, d.accent, "all", d.themeKey), "lpe-lay"), [d]);
  const key = JSON.stringify([s.f, look]);
  return (
    <div className="lpe-lay lpe-layp">
      <style>{css}</style>
      <h4>Layout<span className="tiny dim" style={{ textTransform: "none", letterSpacing: 0, fontWeight: 500 }}>{layoutsFor(s.kind).find((l) => l.key === cur)?.name}</span></h4>
      {inVersion && <div className="lpe-laynote">Layout is the same in every version</div>}
      <div className="lpe-laygrid">
        {layoutsFor(s.kind).map((l) => <button type="button" key={l.key} className={l.key === cur ? "on" : ""} title={l.hint} aria-pressed={l.key === cur} onClick={() => { if (l.key !== cur) onPick(l.key); }}>
          <LazyThumb key={key} make={() => layoutHtml(s, l.key, brand, accent, look)} w={232} h={140} scope="lpe-lay" cls={d.cls} /><span>{l.name}</span></button>)}
      </div>
    </div>
  );
}

export function SectionLibrary({ brand, accent, look, onAdd, onClose }: { brand: Brand; accent?: string; look?: PageLook; onAdd: (k: Kind, layout: string) => void; onClose: () => void }) {
  const kinds = useMemo(() => LIBRARY.flatMap((g) => g.kinds), []);
  const [kind, setKind] = useState<Kind>("hero"); const [dev, setDev] = useState<"desk" | "phone">("desk");
  const [pick, setPick] = useState<string>(layoutsFor("hero")[0]!.key); const [hover, setHover] = useState<string | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  const sample = useMemo(() => Object.fromEntries(kinds.map((k) => [k, sampleFields(k, brand.name || "Your company")])) as Record<Kind, Record<string, string>>, [kinds, brand.name]);
  const d = useMemo(() => designOf(brand, look, accent), [brand, look, accent]);
  const css = useMemo(() => scopeCss(lpCss(d.brand, d.accent, "all", d.themeKey), "lpe-lib"), [d]);
  const shown = hover ?? pick; const def = layoutsFor(kind).find((l) => l.key === shown) ?? layoutsFor(kind)[0]!;
  const big = useMemo(() => layoutHtml({ kind, f: sample[kind] }, def.key, brand, accent, look), [kind, def.key, sample, brand, accent, look]);
  const close = useRef(onClose); close.current = onClose;
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === "Escape") close.current(); }; addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, []);
  const go = (k: Kind) => { setKind(k); setPick(layoutsFor(k)[0]!.key); setHover(null); grid.current?.scrollTo({ top: 0 }); };
  return (
    <>
      <div className="scrim" onClick={onClose} />
      <div className="lpe-libm lpe-lib" role="dialog" aria-label="Add a section">
        <style>{css}</style>
        <div className="hd"><b>Add a section</b><span className="grow" /><button type="button" className="btn ghost small" onClick={onClose} aria-label="Close"><Icon name="x" size={14} /></button></div>
        <div className="bd">
          <nav className="rail" aria-label="Section kinds">
            {LIBRARY.map((g) => <div key={g.group}><div className="gh">{g.group}</div>
              {g.kinds.map((k) => <button type="button" key={k} className={kind === k ? "on" : ""} onClick={() => go(k)}>{KIND_LABEL[k]}<span className="n">{layoutCount(k)}</span></button>)}</div>)}
          </nav>
          <div className="grid" ref={grid} onMouseLeave={() => setHover(null)}>
            <div className="gh">{KIND_LABEL[kind]} · {layoutCount(kind)} {layoutCount(kind) === 1 ? "layout" : "layouts"}</div>
            <div className="cards">
              {layoutsFor(kind).map((l: LayoutDef) => <button type="button" key={`${kind}-${l.key}`} className={`card${pick === l.key ? " on" : ""}`} onMouseEnter={() => setHover(l.key)} onClick={() => setPick(l.key)} onDoubleClick={() => onAdd(kind, l.key)} title={l.hint}>
                <LazyThumb make={() => layoutHtml({ kind, f: sample[kind] }, l.key, brand, accent, look)} w={252} h={150} scope="lpe-lib" root={grid} cls={d.cls} /><span><b>{l.name}</b><em>{l.hint}</em></span></button>)}
            </div>
          </div>
          <div className="pvw">
            <div className="row" style={{ justifyContent: "space-between", gap: 8 }}><span><b>{def.name}</b><span className="tiny dim" style={{ display: "block" }}>{KIND_LABEL[kind]}</span></span>
              <div className="seg"><button type="button" className={dev === "desk" ? "on" : ""} onClick={() => setDev("desk")} aria-label="Desktop">Desktop</button><button type="button" className={dev === "phone" ? "on" : ""} onClick={() => setDev("phone")} aria-label="Phone">Phone</button></div></div>
            <div className={`pv ${dev}`} style={{ background: pageBgOf(look), minHeight: 180 }}><Scaled width={dev === "desk" ? DESK : PHONE} className="lpe-lib"><div className="lpw"><div className={d.cls} dangerouslySetInnerHTML={{ __html: big }} /></div></Scaled></div>
            <button type="button" className="btn primary" onClick={() => onAdd(kind, def.key)}><Icon name="plus" size={13} />Add {def.name.toLowerCase()}</button>
          </div>
        </div>
      </div>
    </>
  );
}

export function Pop({ children, onClose, className = "" }: { children: ReactNode; onClose: () => void; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  // Stable listeners (onClose in a ref): a listener re-added on every render can be dropped mid-event.
  const close = useRef(onClose); close.current = onClose;
  useEffect(() => { const f = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node) && !(e.target as HTMLElement).closest("[data-pop-anchor]")) close.current(); }; const k = (e: KeyboardEvent) => { if (e.key === "Escape") close.current(); }; document.addEventListener("mousedown", f); addEventListener("keydown", k); return () => { document.removeEventListener("mousedown", f); removeEventListener("keydown", k); }; }, []);
  return <div ref={ref} className={`lpe-menu ${className}`}>{children}</div>;
}
