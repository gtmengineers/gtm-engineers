"use client";
// Video editor: the Look side panel (fonts, colors, captions) and the text inspector.
import type { TextStyle, Board, Look } from "@/video/v2/kit";
import { TEXT_PRESETS } from "@/components/video-effects";
import { useFontPreview, type V2View } from "./shared";
import { useState, useEffect } from "react";

// ── Whole-video settings, shown in place of the list (not a pop-up): captions, the brand, rules ──
type BrandT = { logoText: string; colors: string[]; fonts: { head: string; body: string }; logoUrl?: string } | undefined;
const CAP_PRESETS: { name: string; style: TextStyle | null }[] = [{ name: "Reel (default)", style: null }, ...TEXT_PRESETS.map((p) => ({ name: p.name, style: p.style as TextStyle }))];
function CapSample({ t, frame }: { t: TextStyle | null; frame: string }) {
  useFontPreview(t?.font, t?.weight, "Say it like you mean it");
  const st = t ?? { font: "Instrument Serif", color: "#F2EEE3", bg: "box", bgColor: "#1F3A2E" } as TextStyle;
  const box = st.bg === "box" || st.bg === "pill" ? { background: st.bgColor ?? "#1F3A2E", borderRadius: st.bg === "pill" ? 99 : 6, padding: "2px 8px" } : {};
  return <span className="ve-capimg" style={{ backgroundImage: `url(${frame})` }}>
    <span style={{ fontFamily: st.font ? `'${st.font}'` : undefined, fontWeight: st.weight, fontStyle: st.italic ? "italic" : undefined, color: st.color ?? "#fff", textTransform: st.upper ? "uppercase" : undefined, WebkitTextStroke: st.stroke ? `${Math.max(0.6, st.stroke / 5)}px ${st.strokeColor ?? "#000"}` : undefined, textShadow: st.shadow ? "0 2px 8px rgba(0,0,0,.7)" : undefined, ...box }}>
      Say it <b style={{ color: st.active || undefined, background: st.bg === "word" ? (st.bgColor ?? "#111") : undefined, padding: st.bg === "word" ? "0 4px" : undefined }}>like</b> you mean it</span></span>;
}
export function SidePanel({ kind, view, board, brand, frame, onBack, onApply, onUnrule }: { kind: "text" | "brand" | "rules"; view: V2View; board: Board; brand: BrandT; frame: string;
  onBack: () => void; onApply: (look: Look | null, captionStyle: string | undefined, what: string) => void; onUnrule: (id: string) => void }) {
  const [cap, setCap] = useState<TextStyle | null>(board.look?.captions ?? null);
  const [look, setLook] = useState<Look>(board.look ?? {});
  const pal = look.palette;
  const brandPal = brand && brand.colors.length >= 2 ? { ink: brand.colors[0], gold: brand.colors[1], paper: brand.colors.find((c, i) => i > 1 && /^#?(f|e|d)/i.test(c.replace("#", ""))) ?? "#F7F4EE", dim: brand.colors[3] ?? brand.colors[0] } : null;
  return (
    <div className="ve-side">
      <div className="ve-sidehd"><button className="ve-icon" onClick={onBack}>← This moment</button><b>{kind === "text" ? "Text & captions" : kind === "brand" ? "Brand" : "Your rules"}</b><span className="vx-mute">{kind === "rules" ? "Claude follows these on every video" : "For the whole video"}</span></div>
      {kind === "text" && <>
        <section className="ve-sect"><span className="ve-lab">Caption style</span>
          <div className="ve-caps">{CAP_PRESETS.map((p) => (
            <button key={p.name} className={(cap === null && p.style === null) || (cap && p.style && cap.font === p.style.font && cap.bg === p.style.bg) ? "on" : ""} onClick={() => setCap(p.style ? { ...p.style } : null)}>
              <CapSample t={p.style} frame={frame} /><b>{p.name}</b></button>))}</div></section>
        {cap && <section className="ve-sect"><span className="ve-lab">Fine-tune: font, size, colors, highlight, background, position</span>
          <TextInspector key={JSON.stringify(cap).slice(0, 80)} value={cap} kind="captions" onApply={(t) => onApply({ ...look, captions: t }, "", "New captions")} /></section>}
        {!cap && <button className="vx-export ve-applybtn" onClick={() => onApply({ ...look, captions: undefined }, "caption-clip-wipe", "Reel captions")}>Use these captions</button>}
        <section className="ve-sect"><span className="ve-lab">Words on screen (big words, labels)</span>
          <div className="ve-fsets">{FONTSETS.map(([id, nm]) => <button key={id} className={(look.fonts ?? "reel") === id ? "on" : ""} onClick={() => setLook({ ...look, fonts: id })}>{nm}</button>)}</div>
          {look.fonts !== board.look?.fonts && <button className="vx-export ve-applybtn" onClick={() => onApply({ ...look, captions: board.look?.captions }, undefined, "New fonts")}>Use {FONTSETS.find(([id]) => id === look.fonts)?.[1]} fonts</button>}</section>
      </>}
      {kind === "brand" && <>
        {brand && brandPal && <section className="ve-sect ve-brand">
          <span className="ve-lab">Your brand</span>
          <div className="ve-brandrow">{brand.logoUrl ? <img src={brand.logoUrl} alt="" referrerPolicy="no-referrer" /> : <b>{brand.logoText}</b>}
            <span className="ve-swl">{brand.colors.map((c) => <i key={c} style={{ background: c }} title={c} />)}</span><span className="vx-mute">{brand.fonts.head}</span></div>
          <div className="vx-row"><button className="vx-export" onClick={() => onApply({ ...look, palette: brandPal }, undefined, "Your brand")}>Use my brand</button><a className="vx-ghost" href="/company/brand">Edit my brand</a></div></section>}
        {!brand && <section className="ve-sect ve-brand"><span className="ve-lab">Your brand</span><span className="vx-mute">Add your colors, fonts and logo once; every video can use them.</span><a className="vx-ghost" href="/company/brand" style={{ justifySelf: "start" }}>Add my brand</a></section>}
        <section className="ve-sect"><span className="ve-lab">{brand ? "Or pick colors" : "Colors"}</span>
          <div className="ve-pals">{PALETTES.map(([id, nm, p]) => (
            <button key={id} className={pal?.ink?.toLowerCase() === p.ink.toLowerCase() ? "on" : ""} onClick={() => setLook({ ...look, palette: { ...p } })}>
              <span className="ve-palimg" style={{ background: p.ink }}><b style={{ color: p.paper }}>Big <span style={{ color: p.gold }}>words</span></b></span>{nm}</button>))}</div>
          <div className="sb2-row"><span>Your own</span>{(["ink", "paper", "gold"] as const).map((k) => <label key={k} className="ve-cpick"><input type="color" value={look.palette?.[k] ?? PALETTES[0][2][k]} onChange={(e) => setLook({ ...look, palette: { ...(look.palette ?? PALETTES[0][2]), [k]: e.target.value } })} />{k === "ink" ? "Background" : k === "paper" ? "Text" : "Highlight"}</label>)}</div>
          {JSON.stringify(look.palette) !== JSON.stringify(board.look?.palette) && <button className="vx-export ve-applybtn" onClick={() => onApply(look, undefined, "New colors")}>Use these colors</button>}</section>
      </>}
      {kind === "rules" && <section className="ve-sect">
        {(view.rules ?? []).length ? <ul className="ve-rules">{view.rules!.map((r) => <li key={r.id}><span>“{r.text}”{r.from && <em> · from {r.from}</em>}</span><button className="vx-ghost" onClick={() => onUnrule(r.id)}>Remove</button></li>)}</ul>
          : <span className="vx-mute">None yet. When you ask Claude for a change, it's saved here and used on every next video.</span>}</section>}
    </div>
  );
}

// ── Text inspector: full text styling for captions and a shot's words ──────────────────────────────────────────
type GF = [string, string, number[], number];
let gfCache: GF[] | null = null;
function TextInspector({ value, kind, onApply, disabled, noPresets }: { value: TextStyle; kind: "captions" | "words"; onApply: (t: TextStyle) => void; disabled?: boolean; noPresets?: boolean }) {
  const [t, setT] = useState<TextStyle>(value);
  const [fonts, setFonts] = useState<GF[]>(gfCache ?? []);
  const [fq, setFq] = useState("");
  const [fopen, setFopen] = useState(false);
  useEffect(() => { if (!gfCache) fetch("/video/google-fonts.json").then((r) => r.json()).then((d) => { gfCache = d; setFonts(d); }).catch(() => {}); }, []);
  useFontPreview(t.font, t.weight, "Your words light up as you say them HARDER and harder 0123");
  const up = (p: Partial<TextStyle>) => setT((x) => ({ ...x, ...p }));
  const fam = fonts.find((f) => f[0] === t.font);
  const list = fonts.filter((f) => !fq || f[0].toLowerCase().includes(fq.toLowerCase())).slice(0, 60);
  const cat: Record<string, string> = { S: "Sans", s: "Serif", D: "Display", H: "Handwriting", M: "Mono" };
  return (
    <div className="sb2-ti">
      <div className="sb2-tiprev" style={{ fontFamily: t.font ? `'${t.font}'` : undefined, fontWeight: t.weight, fontStyle: t.italic ? "italic" : undefined, color: t.color, letterSpacing: t.tracking != null ? `${t.tracking}em` : undefined, textTransform: t.upper ? "uppercase" : undefined, WebkitTextStroke: t.stroke ? `${Math.max(1, t.stroke / 3)}px ${t.strokeColor ?? "#000"}` : undefined, textShadow: t.shadow ? `0 3px ${8 + 16 * t.shadow}px rgba(0,0,0,.6)` : undefined }}>
        <span style={t.bg && t.bg !== "none" && t.bg !== "word" ? { background: t.bgColor ?? "#1f3a2e", borderRadius: t.bg === "pill" ? 99 : 8, padding: "2px 10px" } : undefined}>
          {kind === "captions" ? <>Your words <b style={{ color: t.active || undefined }}>light up</b> as you say them</> : <>HARDER and harder</>}</span>
      </div>
      {kind === "captions" && !noPresets && <div className="sb2-presets">{TEXT_PRESETS.map((p) => <button key={p.name} onClick={() => setT({ ...(p.style as TextStyle) })}>{p.name}</button>)}</div>}
      <div className="sb2-row"><span>Font</span>
        <span className="sb2-fontpick">
          <button className="sb2-field" onClick={() => setFopen(!fopen)} style={{ fontFamily: t.font ? `'${t.font}'` : undefined }}>{t.font ?? "Video's font"} ▾</button>
          {fopen && <span className="sb2-fontlist">
            <input className="sb2-field" placeholder="Search 600 Google Fonts" value={fq} onChange={(e) => setFq(e.target.value)} autoFocus />
            {list.map((f) => <FontRow key={f[0]} f={f} label={cat[f[1]] ?? ""} on={f[0] === t.font} onPick={() => { up({ font: f[0], weight: f[2].includes(t.weight ?? 0) ? t.weight : f[2].includes(700) ? 700 : f[2][0] }); setFopen(false); }} />)}
          </span>}
        </span></div>
      <div className="sb2-row"><span>Weight</span><select className="sb2-field" value={t.weight ?? ""} onChange={(e) => up({ weight: Number(e.target.value) || undefined })}>
        <option value="">Default</option>{(fam?.[2] ?? [300, 400, 500, 600, 700, 800, 900]).map((w) => <option key={w} value={w}>{w}</option>)}</select>
        {(!fam || fam[3] === 1) && <button className={`sb2-tog ${t.italic ? "on" : ""}`} onClick={() => up({ italic: !t.italic })}>Italic</button>}
        <button className={`sb2-tog ${t.upper ? "on" : ""}`} onClick={() => up({ upper: !t.upper })} title="Uppercase">AA</button></div>
      <Slider label="Size" min={24} max={kind === "captions" ? 120 : 220} value={t.size ?? (kind === "captions" ? 58 : 110)} unit="px" onChange={(v) => up({ size: v })} />
      <div className="sb2-row"><span>Color</span><input type="color" value={t.color ?? "#ffffff"} onChange={(e) => up({ color: e.target.value })} />
        {kind === "captions" && <><span className="sb2-sub">Highlight (word being said)</span><input type="color" value={t.active || "#ffd23f"} onChange={(e) => up({ active: e.target.value })} /><button className={`sb2-tog ${t.active ? "on" : ""}`} onClick={() => up({ active: t.active ? "" : "#ffd23f" })}>{t.active ? "On" : "Off"}</button></>}</div>
      <div className="sb2-row"><span>Outline</span><input type="range" min={0} max={14} value={t.stroke ?? 0} onChange={(e) => up({ stroke: Number(e.target.value) })} /><input type="color" value={t.strokeColor ?? "#000000"} onChange={(e) => up({ strokeColor: e.target.value })} /></div>
      <Slider label="Shadow" min={0} max={10} value={Math.round((t.shadow ?? 0) * 10)} onChange={(v) => up({ shadow: v / 10 })} />
      <div className="sb2-row"><span>Background</span><span className="sb2-seg">{((kind === "captions" ? ["none", "box", "pill", "word"] : ["none", "box", "pill"]) as NonNullable<TextStyle["bg"]>[]).map((b) => <button key={b} className={(t.bg ?? (kind === "captions" ? "box" : "none")) === b ? "on" : ""} onClick={() => up({ bg: b })}>{b === "word" ? "Per word" : b[0].toUpperCase() + b.slice(1)}</button>)}</span>
        {t.bg && t.bg !== "none" && <><input type="color" value={t.bgColor ?? "#1f3a2e"} onChange={(e) => up({ bgColor: e.target.value })} /><input type="range" min={10} max={100} value={Math.round((t.bgOpacity ?? 1) * 100)} onChange={(e) => up({ bgOpacity: Number(e.target.value) / 100 })} title="Opacity" /></>}</div>
      <Slider label="Letter spacing" min={-10} max={30} value={Math.round((t.tracking ?? 0) * 100)} onChange={(v) => up({ tracking: v / 100 })} />
      {kind === "captions" && <>
        <Slider label="Position" min={300} max={1500} value={t.y ?? 1185} unit="px from top" onChange={(v) => up({ y: v })} />
        <Slider label="Words at a time" min={1} max={8} value={t.words ?? 4} onChange={(v) => up({ words: v })} />
        <div className="sb2-row"><span>Animation</span><span className="sb2-seg">{(["rise", "pop", "fade", "none"] as const).map((a) => <button key={a} className={(t.anim ?? "rise") === a ? "on" : ""} onClick={() => up({ anim: a })}>{a[0].toUpperCase() + a.slice(1)}</button>)}</span></div>
      </>}
      <div className="vx-row"><button className="vx-export" disabled={disabled} onClick={() => onApply(t)}>{kind === "captions" ? "Apply to all captions" : "Apply to this shot"}</button><button className="vx-ghost" onClick={() => setT({})}>Reset</button></div>
    </div>
  );
}
function FontRow({ f, label, on, onPick }: { f: GF; label: string; on: boolean; onPick: () => void }) {
  useFontPreview(f[0], undefined, f[0]);
  return <button className={`sb2-fontrow ${on ? "on" : ""}`} onClick={onPick} style={{ fontFamily: `'${f[0]}'` }}>{f[0]}<small>{label}</small></button>;
}
function Slider({ label, min, max, value, unit = "", onChange }: { label: string; min: number; max: number; value: number; unit?: string; onChange: (v: number) => void }) {
  return <div className="sb2-row"><span>{label}</span><input type="range" min={min} max={max} value={value} onChange={(e) => onChange(Number(e.target.value))} /><em>{value}{unit && ` ${unit}`}</em></div>;
}

// ── Look: font set, colors, captions (library styles or a custom text style) ──────────────────────────────────────
const FONTSETS = [["reel", "Reel mix"], ["clean", "Clean"], ["editorial", "Editorial"], ["bold", "Bold"], ["tech", "Tech"]] as const;
const PALETTES = [["green", "Brand green", { ink: "#1F3A2E", paper: "#F2EEE3", gold: "#C9A45C", dim: "#86A592" }], ["noir", "Ink and cream", { ink: "#141414", paper: "#F5F1E8", gold: "#E8B931", dim: "#8C8C8C" }],
  ["blue", "Blue", { ink: "#1B3FD1", paper: "#FFFFFF", gold: "#FFD23F", dim: "#9AAAF2" }], ["ember", "Ember", { ink: "#7A1F12", paper: "#FFF4E8", gold: "#FF9E3D", dim: "#C98B7E" }]] as const;
