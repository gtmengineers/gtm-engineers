"use client";
// A text field with personalization tags as chips. The words are stored as plain text with {{key|fallback}}
// tags; here each tag shows as a chip, set its fallback by clicking it, and insert one from a searchable menu (the {}
// button, or type "{"). The tag menu is grouped by source, with a fallback per tag.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { GROUPS, GROUP_TINT, TAG, TAGS, parseTags, tagText, type TagDef } from "@/lib/abm-lp-tags";

const CSS = `
.tgi{position:relative}
.tgi-box{min-height:36px;padding:7px 40px 7px 10px;border-radius:var(--r-md);background:var(--bg);box-shadow:var(--ring2);font-size:var(--t-base);line-height:24px;white-space:pre-wrap;word-break:break-word;outline:0;cursor:text}
.tgi-box:focus,.tgi.on .tgi-box{box-shadow:var(--focus)}
.tgi-box:empty:before{content:attr(data-ph);color:var(--n400)}
.tgi-ins{position:absolute;right:5px;top:5px;height:26px;min-width:28px;padding:0 6px;border:0;border-radius:6px;background:transparent;color:var(--n500);font:600 12px var(--mono);cursor:pointer}
.tgi-ins:hover,.tgi-ins.on{background:var(--acc-bg);color:var(--acc-ink)}
.tchip{display:inline-flex;align-items:center;gap:4px;height:22px;margin:0 1px;padding:0 7px 0 6px;border-radius:6px;font-size:12.5px;font-weight:550;line-height:22px;vertical-align:1px;cursor:pointer;user-select:none;white-space:nowrap}
.tchip i{width:6px;height:6px;border-radius:50%;flex:none}
.tchip s{text-decoration:none;font-weight:400;opacity:.7}
.tchip:hover{filter:brightness(.96)}
.tgm{position:absolute;z-index:40;left:0;right:0;top:calc(100% + 6px);max-width:420px;margin-left:auto;background:var(--bg);border-radius:12px;box-shadow:var(--pop);overflow:hidden}
.tgm input{width:100%;border:0;border-bottom:1px solid var(--line);padding:10px 12px;font:inherit;font-size:var(--t-base);outline:0;background:transparent}
.tgm-l{max-height:320px;overflow-y:auto;padding:4px}
.tgm-g{padding:8px 8px 4px;font-size:11px;font-weight:600;letter-spacing:.04em;text-transform:uppercase;color:var(--n450)}
.tgm-i{display:grid;grid-template-columns:auto 1fr auto;gap:2px 8px;align-items:center;width:100%;padding:6px 8px;border:0;border-radius:8px;background:transparent;text-align:left;font:inherit;cursor:pointer;color:inherit}
.tgm-i.on{background:var(--acc-bg)}
.tgm-i i{width:7px;height:7px;border-radius:50%}
.tgm-i b{font-size:var(--t-md);font-weight:550}
.tgm-i em{font-style:normal;font-size:11.5px;color:var(--n500);grid-column:2/4;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.tgm-i u{text-decoration:none;font-size:11px;color:var(--n450);white-space:nowrap}
.tgm-i u.lo{color:var(--wn)}
.tgf{position:absolute;z-index:41;width:260px;background:var(--bg);border-radius:12px;box-shadow:var(--pop);padding:12px;display:flex;flex-direction:column;gap:8px}
.hv{position:relative;display:inline-flex}
.hv>.hvb{display:none;position:absolute;z-index:50;left:50%;bottom:calc(100% + 6px);transform:translateX(-50%);width:max-content;max-width:260px;padding:7px 10px;border-radius:8px;background:var(--n900);color:#fff;font-size:12px;font-weight:400;line-height:1.4;white-space:normal;text-align:left;pointer-events:none}
.hv.r>.hvb{left:auto;right:-6px;transform:none}
.hv:hover>.hvb{display:block}
`;
export function TagStyles() { return <style>{CSS}</style>; }

/** A hover bubble: the explanation lives here, not in paragraphs on the screen. */
export function Hover({ tip, children, right }: { tip: ReactNode; children: ReactNode; right?: boolean }) {
  return <span className={`hv${right ? " r" : ""}`}>{children}<span className="hvb" role="tooltip">{tip}</span></span>;
}

const tint = (k: string) => GROUP_TINT[TAG[k]?.group ?? "Company"];
/** One tag as a chip element (also used by the canvas editor’s inline text). */
export function chip(key: string, fb: string): HTMLElement {
  const el = document.createElement("span");
  el.className = "tchip"; el.contentEditable = "false"; el.dataset.key = key; el.dataset.fb = fb;
  const c = tint(key); el.style.background = `${c}14`; el.style.color = c; el.style.boxShadow = `inset 0 0 0 1px ${c}38`;
  const dot = document.createElement("i"); dot.style.background = c; el.append(dot, document.createTextNode(TAG[key]?.label ?? key));
  if (fb) { const s = document.createElement("s"); s.textContent = `· ${fb}`; el.append(s); }
  el.title = fb ? `If missing: ${fb}` : "No fallback: click to set one";
  return el;
}
function paint(box: HTMLElement, value: string) {
  box.textContent = "";
  for (const s of parseTags(value)) box.append(s.t === "text" ? document.createTextNode(s.v) : chip(s.key, s.fb));
}
function serialize(n: Node): string {
  let out = "";
  n.childNodes.forEach((c, i) => {
    if (c.nodeType === 3) out += c.nodeValue ?? "";
    else if (c instanceof HTMLElement) {
      if (c.dataset.key) out += tagText(c.dataset.key, c.dataset.fb ?? "");
      else if (c.tagName === "BR") out += "\n";
      else { if (i > 0 && /^(DIV|P)$/.test(c.tagName)) out += "\n"; out += serialize(c); }
    }
  });
  return out;
}

export type TagData = { values?: Record<string, string>; have?: Record<string, number>; total?: number };

export function TagInput({ value, onChange, multiline, placeholder, onFocus, active, imageOnly, data, label }: {
  value: string; onChange: (v: string) => void; multiline?: boolean; placeholder?: string; onFocus?: () => void; active?: boolean;
  imageOnly?: boolean; data?: TagData; label: string;
}) {
  const box = useRef<HTMLDivElement>(null); const last = useRef<string | null>(null); const range = useRef<Range | null>(null);
  const [menu, setMenu] = useState(false); const [edit, setEdit] = useState<{ el: HTMLElement; fb: string; x: number; y: number } | null>(null);
  useLayoutEffect(() => { if (box.current && value !== last.current) { paint(box.current, value); last.current = value; } }, [value]);
  const emit = useCallback(() => { if (!box.current) return; const v = serialize(box.current).replace(/ /g, " "); last.current = v; onChange(v); }, [onChange]);
  const save = () => { const s = window.getSelection(); if (s?.rangeCount && box.current?.contains(s.getRangeAt(0).startContainer)) range.current = s.getRangeAt(0).cloneRange(); };
  const open = () => { save(); setMenu(true); };
  const insert = (t: TagDef) => {
    const b = box.current; if (!b) return;
    const el = chip(t.key, t.fallback);
    if (imageOnly) { b.textContent = ""; b.append(el); }
    else {
      let r = range.current;
      if (!r || !b.contains(r.startContainer)) { r = document.createRange(); r.selectNodeContents(b); r.collapse(false); }
      r.deleteContents(); r.insertNode(el);
      const prev = el.previousSibling; if (prev && !(prev.nodeType === 3 && /(^|\s)$/.test(prev.nodeValue ?? ""))) el.before(document.createTextNode(" "));
      const sp = document.createTextNode(" "); el.after(sp);
      const s = window.getSelection(); const nr = document.createRange(); nr.setStart(sp, 1); nr.collapse(true); s?.removeAllRanges(); s?.addRange(nr); range.current = nr;
    }
    setMenu(false); emit(); b.focus();
  };
  return (
    <div className={`tgi${active ? " on" : ""}`}>
      <div ref={box} className="tgi-box" contentEditable suppressContentEditableWarning role="textbox" aria-label={label} aria-multiline={!!multiline} data-ph={placeholder ?? ""}
        style={multiline ? { minHeight: 60 } : undefined}
        onFocus={onFocus} onInput={emit} onKeyUp={save} onMouseUp={save}
        onKeyDown={(e) => {
          if (e.key === "{") { e.preventDefault(); open(); }
          else if (e.key === "Enter") { e.preventDefault(); if (multiline) document.execCommand("insertText", false, "\n"); }
          else if (e.key === "Escape") setMenu(false);
        }}
        onPaste={(e) => { e.preventDefault(); const t = e.clipboardData.getData("text/plain"); document.execCommand("insertText", false, multiline ? t : t.replace(/\s*\n\s*/g, " ")); }}
        onClick={(e) => {
          const el = (e.target as HTMLElement).closest<HTMLElement>(".tchip"); if (!el || !box.current) return;
          const a = el.getBoundingClientRect(), o = box.current.getBoundingClientRect();
          setEdit({ el, fb: el.dataset.fb ?? "", x: Math.min(a.left - o.left, o.width - 260), y: a.bottom - o.top + 6 });
        }} />
      <button type="button" className={`tgi-ins${menu ? " on" : ""}`} title={imageOnly ? "Use a logo tag" : "Insert a personalization tag ( { )"} aria-label="Insert a tag" onMouseDown={(e) => { e.preventDefault(); save(); }} onClick={() => (menu ? setMenu(false) : open())}>{"{ }"}</button>
      {menu && <TagMenu onPick={insert} onClose={() => { setMenu(false); box.current?.focus(); }} imageOnly={imageOnly} data={data} />}
      {edit && <FallbackPop at={edit} onClose={() => setEdit(null)}
        onSave={(fb) => { const n = chip(edit.el.dataset.key!, fb.replace(/[{}|]/g, "").trim()); edit.el.replaceWith(n); setEdit(null); emit(); }}
        onRemove={() => { edit.el.remove(); setEdit(null); emit(); }} />}
    </div>
  );
}

function FallbackPop({ at, onSave, onRemove, onClose }: { at: { el: HTMLElement; fb: string; x: number; y: number }; onSave: (fb: string) => void; onRemove: () => void; onClose: () => void }) {
  const [fb, setFb] = useState(at.fb); const key = at.el.dataset.key!; const t = TAG[key];
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { const f = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) onClose(); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, [onClose]);
  return (
    <div ref={ref} className="tgf" style={{ left: Math.max(0, at.x), top: at.y }}>
      <span className="row small" style={{ gap: 6 }}><i style={{ width: 7, height: 7, borderRadius: 9, background: tint(key) }} /><b>{t?.label ?? key}</b><span className="tiny dim">{t?.group}</span></span>
      <label className="col tiny dim" style={{ gap: 4 }}>If an account has no value, show
        <input className="input" autoFocus value={fb} onChange={(e) => setFb(e.target.value)} placeholder={t?.image ? "Nothing (no picture)" : "Leave empty to use the part’s fallback"} onKeyDown={(e) => { if (e.key === "Enter") onSave(fb); if (e.key === "Escape") onClose(); }} /></label>
      <span className="row" style={{ gap: 6 }}><button type="button" className="btn primary small" onClick={() => onSave(fb)}>Save fallback</button><span className="grow" /><button type="button" className="btn ghost small" onClick={onRemove}>Remove tag</button></span>
    </div>
  );
}

/** The tag menu: search, grouped by where the value comes from, with the preview account's value and coverage. */
export function TagMenu({ onPick, onClose, imageOnly, data, style }: { onPick: (t: TagDef) => void; onClose: () => void; imageOnly?: boolean; data?: TagData; style?: React.CSSProperties }) {
  const [q, setQ] = useState(""); const [i, setI] = useState(0); const ref = useRef<HTMLDivElement>(null);
  const list = useMemo(() => TAGS.filter((t) => (imageOnly ? t.image : !t.image) && (!q || `${t.label} ${t.group} ${t.hint}`.toLowerCase().includes(q.toLowerCase()))), [q, imageOnly]);
  useEffect(() => { const f = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node) && !(e.target as HTMLElement).closest?.(".tgi-ins")) onClose(); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, [onClose]);
  useEffect(() => { ref.current?.querySelector(".tgm-i.on")?.scrollIntoView({ block: "nearest" }); }, [i]);
  let n = -1;
  return (
    <div ref={ref} className="tgm" style={style} onMouseDown={(e) => { if ((e.target as HTMLElement).tagName !== "INPUT") e.preventDefault(); }}>
      <input autoFocus value={q} placeholder="Search tags" aria-label="Search tags" onChange={(e) => { setQ(e.target.value); setI(0); }}
        onKeyDown={(e) => { if (e.key === "ArrowDown") { e.preventDefault(); setI((x) => Math.min(list.length - 1, x + 1)); } else if (e.key === "ArrowUp") { e.preventDefault(); setI((x) => Math.max(0, x - 1)); } else if (e.key === "Enter") { e.preventDefault(); if (list[i]) onPick(list[i]!); } else if (e.key === "Escape") onClose(); }} />
      <div className="tgm-l">
        {!list.length && <div className="small dim" style={{ padding: 12 }}>No tag matches “{q}”</div>}
        {GROUPS.map((g) => { const items = list.filter((t) => t.group === g); if (!items.length) return null; return (
          <div key={g}><div className="tgm-g">{g}</div>
            {items.map((t) => { n++; const k = n; const val = data?.values?.[t.key]; const have = data?.have?.[t.key] ?? 0; const total = data?.total ?? 0; return (
              <button type="button" key={t.key} className={`tgm-i${k === i ? " on" : ""}`} onMouseEnter={() => setI(k)} onClick={() => onPick(t)}>
                <i style={{ background: GROUP_TINT[g] }} /><b>{t.label}</b>
                {total > 0 ? <u className={have < total ? "lo" : ""} title={`${have} of ${total} accounts have a value`}>{have}/{total}</u> : <u />}
                <em>{val ? (t.image ? "Picture" : val) : t.hint}</em>
              </button>); })}</div>); })}
      </div>
    </div>
  );
}
