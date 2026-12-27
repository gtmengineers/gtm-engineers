"use client";
import { useState } from "react";
import { fmt, Tip } from "@/components/shell";
import { act, useStore } from "@/lib/store";
import { isProductPage, pageKind } from "@/lib/search-kit";
import { Icon } from "@/components/icons";
import { Empty } from "@/components/ui";
import { siteNum, basis } from "@/lib/score";
import type { Page } from "@/lib/types";

// ---------------------------------------------------------------------------------------------------------- Outline
/** Outline builder: your outline as a document on the left, what the top pages use on the right. */
export function OutlineBuilder({ p }: { p: Page }) {
  const s = useStore(); const o = p.outline!; const r = p.research;
  const [side, setSide] = useState<"headings" | "theirs" | "questions" | "terms">("headings");
  const [editing, setEditing] = useState<number | null>(null); const [draftH, setDraftH] = useState("");
  const editable = ["queued", "researching", "waiting_claude", "paused"].includes(p.state);
  const proof = (id?: string) => s.proof.find((x) => x.id === id);
  const inOutline = (h: string) => o.sections.some((x) => x.h.toLowerCase() === h.toLowerCase());
  const read = r ? r.serp.filter((x) => x.readable && !x.excluded).length : 0;
  const sections = o.sections.filter((x) => x.block !== ("skip" as string));
  const hasFaq = o.sections.some((x) => x.h === "FAQ");
  const hasResult = o.sections.some((x) => x.tag === "ours");
  const WHY: Record<string, [string, string]> = { everyone: ["Everyone covers it", "mute"], gap: ["Others do it badly", "warn"], ours: ["Only you have this", "acc"], needs: ["Needs your input", "bad"] };
  const target = (label: string, value: string, aim: string, ok: boolean | null) => (
    <div className="otarget"><div className="tiny dim">{label}</div><div className="row" style={{ gap: 8 }}><b style={{ fontSize: 16 }}>{value}</b>{ok === null ? null : <span className={`tag ${ok ? "good" : "warn"}`}>{ok ? "on target" : "check"}</span>}</div><div className="tiny dim">{aim}</div></div>
  );
  return (
    <div className="card col" style={{ gap: 16 }}>
      <div className="spread">
        <h2 style={{ margin: 0 }}>Outline</h2>
        <span className="small dim">{editable ? "Edit it until your AI starts writing; the draft follows it." : "Your AI wrote the draft from this outline. To change it now, comment on the draft."}</span>
      </div>
      <div className="well small"><b>Angle:</b> {o.angle}</div>
      {r && <div className="otargets">
        {target("Words", `${fmt(basis(r, p.basisTop ?? 5).words[0])}–${fmt(basis(r, p.basisTop ?? 5).words[1])}`, `from the top ${p.basisTop ?? 5} results`, null)}
        {target("Sections", String(sections.length), `top pages use ${Math.max(4, r.headings.length - 1)}–${r.headings.length + 2}`, sections.length >= Math.max(4, r.headings.length - 1) && sections.length <= r.headings.length + 2)}
        {target("FAQ", hasFaq ? "Yes" : "No", `on ${r.headings.find((h) => h.h === "FAQ")?.share ?? 5} of the ${read} top pages`, hasFaq)}
        {target("Your proof", hasResult ? "Yes" : "Not yet", hasResult ? "a customer result" : "add a customer result", hasResult)}
      </div>}
      <div className="obuild">
        <div className="odoc">
          <div className="orow"><span className="hchip">H1</span><b style={{ fontSize: 16 }}>{o.title}</b></div>
          <div className="orow"><span className="hchip meta">Meta</span><span className="small sub">{o.meta}</span></div>
          {o.sections.map((x, i) => {
            const skip = x.block === ("skip" as string);
            return (
              <div key={x.h + i} className={`osec${skip ? " skip" : ""}`}>
                <div className="row" style={{ flexWrap: "nowrap", gap: 12 }}>
                  <span className="hchip">{skip ? "—" : "H2"}</span>
                  {editing === i
                    ? <input aria-label="Heading" autoFocus className="input" style={{ padding: "4px 8px" }} value={draftH} onChange={(e) => setDraftH(e.target.value)} onBlur={() => { act.outlineRename(p.id, i, draftH); setEditing(null); }} onKeyDown={(e) => { if (e.key === "Enter") { act.outlineRename(p.id, i, draftH); setEditing(null); } if (e.key === "Escape") setEditing(null); }} />
                    : <b className="grow" style={{ cursor: editable ? "text" : "default" }} onClick={() => { if (editable && !skip) { setEditing(i); setDraftH(x.h); } }}>{x.h}{x.added ? <span className="tag mute" style={{ marginLeft: 8 }}>added by you</span> : null}</b>}
                  <span className={`tag ${WHY[x.tag]![1]}`}>{WHY[x.tag]![0]}</span>
                  {editable && <span className="octl"><button className="btn ghost small" title="Move up" disabled={i === 0} onClick={() => act.outlineMove(p.id, i, -1)}>↑</button><button className="btn ghost small" title="Move down" disabled={i === o.sections.length - 1} onClick={() => act.outlineMove(p.id, i, 1)}>↓</button><button className="btn ghost small" title="Remove this section" onClick={() => act.outlineRemove(p.id, i)}>✕</button></span>}
                </div>
                <div className="ometa">
                  <span>Answers: {x.question}</span>
                  {x.note ? <span>{x.note}</span> : null}
                  {x.proofId && proof(x.proofId) ? <span className="srcchip" style={{ marginTop: 0 }}>Your example · {proof(x.proofId)!.fact.slice(0, 60)}…</span> : null}
                  {x.terms.map((t) => <span key={t} className="tchip">{t}</span>)}
                </div>
              </div>
            );
          })}
        </div>
        {r && <div className="oside">
          <div className="tabs" style={{ marginBottom: 8 }}>{([["headings", "Headings"], ["theirs", "Their outlines"], ["questions", "Questions"], ["terms", "Terms"]] as const).map(([k, l]) => <button key={k} className={side === k ? "on" : ""} onClick={() => setSide(k)}>{l}</button>)}</div>
          {side === "headings" && <>
            <div className="tiny dim">Headings on the {read} top pages we read. Add one to your outline.</div>
            {r.headings.map((h) => <div key={h.h} className="oitem"><div className="grow"><div className="small">{h.h}</div><div className="obar"><i style={{ width: `${(Math.min(h.share, read) / Math.max(read, 1)) * 100}%` }} /></div><div className="tiny dim">on {Math.min(h.share, read)} of {read}</div></div>{inOutline(h.h) ? <span className="tiny" style={{ color: "var(--good)" }}>✓ In outline</span> : editable ? <button className="btn small" onClick={() => act.outlineAdd(p.id, h.h, `What should a reader know about ${h.h.toLowerCase()}?`)}>+ Add</button> : null}</div>)}
          </>}
          {side === "theirs" && <>
            <div className="tiny dim">Each top page's own outline. Add any heading to yours.</div>
            {r.serp.filter((x) => x.readable && !x.mine).slice(0, 5).map((x, i) => { const hs = r.headings.filter((_, j) => (j + i) % 3 !== 0).map((h) => h.h); return (
              <details key={x.url} className="small" open={i === 0}><summary style={{ cursor: "pointer" }}><b>#{x.pos} {x.url.split("/")[2]}</b> <span className="dim">· {fmt(x.words)} words</span></summary>
                <div className="tiny dim" style={{ margin: "4px 0" }}>H1 · {x.title}</div>
                {hs.map((h) => <div key={h} className="oitem"><span className="hchip">H2</span><div className="grow small">{h}</div>{inOutline(h) ? <span className="tiny" style={{ color: "var(--good)" }}>✓</span> : editable ? <button className="btn small" onClick={() => act.outlineAdd(p.id, h, `What should a reader know about ${h.toLowerCase()}?`)}>+ Add</button> : null}</div>)}
              </details>); })}
          </>}
          {side === "questions" && <>
            <div className="tiny dim">What people ask Google about “{p.keyword}”.</div>
            {r.questions.map((q) => { const covered = o.sections.some((x) => x.question === q); return <div key={q} className="oitem"><div className="grow small">{q}</div>{covered ? <span className="tiny" style={{ color: "var(--good)" }}>✓ Answered</span> : editable ? <button className="btn small" onClick={() => act.outlineAdd(p.id, q.replace(/\?$/, ""), q)}>+ Add</button> : null}</div>; })}
          </>}
          {side === "terms" && <>
            <div className="tiny dim">Times each appears on the top pages. The draft should land in the range.</div>
            {r.terms.map((t) => { const used = o.sections.some((x) => x.terms.includes(t.term)); return <div key={t.term} className="oitem"><div className="grow small">{t.term}</div><span className="tiny dim">{t.min}–{t.max}×</span>{used ? <span className="tiny" style={{ color: "var(--good)" }}>✓ planned</span> : <span className="tiny dim">not planned</span>}</div>; })}
          </>}
        </div>}
      </div>
      <div className="grid2">
        <div className="small"><b>Links from this page</b>{o.linksOut.length ? o.linksOut.map((l) => <div key={l.url} className="dim">“{l.anchor}” → {l.url}</div>) : <div className="dim">None</div>}</div>
        <div className="small"><b>Links to this page from your site</b> <span className="dim">(confirmed at review)</span>{o.linksIn.map((l) => <div key={l.url} className="dim">{l.url}</div>)}</div>
      </div>
      <div className="tiny dim">Marked up for Google as {pageKind(p.keyword, p.action, p.url) === "product" || isProductPage(p.action, p.url) ? "a software product" : "an article"} with FAQ.</div>
    </div>
  );
}

// ---------------------------------------------------------------------------------------------------------- Brief
export function Brief({ p }: { p: Page }) {
  useStore();
  const [kw, setKw] = useState(p.keyword); const [rt, setRt] = useState<"ranks" | "ai">("ranks");
  const r = p.research; const o = p.outline;
  return (
    <div className="col" style={{ gap: 16 }}>
      {(p.state === "queued" || p.state === "paused" || p.state === "proposed") && (
        <section className="cpplan">
          {p.why && <div className="cpwhy small"><Icon name="target" size={14} />{p.why}</div>}
          <div className="cpfield">
            <label className="small" htmlFor="cp-kw">Main keyword</label>
            <div className="row">
              <input id="cp-kw" className="input" style={{ maxWidth: 360 }} value={kw} onChange={(e) => setKw(e.target.value)} />
              {kw.trim() !== p.keyword && kw.trim() && <button className="btn" onClick={() => act.editQueuedKeyword(p.id, kw)}>Use “{kw.trim()}”</button>}
            </div>
          </div>
          {p.related.length > 0 && <div className="cpfield"><span className="small">Also covers</span><div className="row" style={{ gap: 4 }}>{p.related.map((x) => <button key={x} className="tag mute tagbtn" title="Make this the main keyword" onClick={() => setKw(x)}>{x}</button>)}</div></div>}
        </section>
      )}

      {p.state === "waiting_claude" && (
        <div className="card col" style={{ gap: 12, boxShadow: "0 0 0 2px var(--accent)" }}>
          <h2 style={{ margin: 0 }}>Connect your AI to write this page</h2>
          <div className="small sub" title="Your own Claude or ChatGPT writes it, on your plan. One sign-in on their page; we never see your password. Drafts wait until it's connected.">Your own Claude or ChatGPT writes it, then it comes to you for review.</div>
          <div className="row"><button className="btn primary" onClick={() => act.connect("claude", true)}>Connect your AI</button><span className="tiny dim">Needs your own paid Claude or ChatGPT plan.</span></div>
        </div>
      )}

      {!r && p.state === "researching" && <div className="card row"><span className="spin" /> Reading the top 10 results for “{p.keyword}”…</div>}
      {!r && !["queued", "paused", "proposed", "researching"].includes(p.state) && <Empty icon="file" title="No brief yet" text="It's built when the page starts." />}

      {o && <OutlineBuilder p={p} />}
      {r && (
        <>
          {/*: the research in one card, the outline stays the page's main job. */}
          <div className="card col" style={{ gap: 12 }}>
            <div className="spread"><h2 style={{ margin: 0 }}>Research</h2>
              <span className="small dim">Top pages run <b>{fmt(basis(r, p.basisTop ?? 5).words[0])}–{fmt(basis(r, p.basisTop ?? 5).words[1])} words</b> · <b>{p.url === "/" && p.action === "improve" ? "List articles" : r.contentType}</b> ranks · Google AI Overview <b>{r.aiOverview.present ? "shown" : "not shown"}</b></span></div>
            <div className="chips" role="tablist" aria-label="Research">{(["ranks", "ai"] as const).map((k) => <button key={k} role="tab" aria-selected={rt === k} className={rt === k ? "on" : ""} onClick={() => setRt(k)}>{k === "ranks" ? "Who ranks today" : "What AI answers say"}</button>)}</div>
            {rt === "ranks" ? <>
              <span className="tiny dim">Exclude a result that isn't a fair comparison; the targets recalculate.</span>
            <table className="dt">
              <thead><tr><th className="num">#</th><th>Page</th><th className="num"><Tip text="Site strength, 0–100">Authority</Tip></th><th className="num">Linking sites</th><th className="num">Words</th><th className="num">Headings</th><th>FAQ</th><th>Updated</th><th /></tr></thead>
              <tbody>{r.serp.map((x) => (
                <tr key={x.url} style={{ opacity: x.excluded || !x.readable ? 0.45 : 1 }}>
                  <td className="num">{x.pos}</td><td><div style={{ fontWeight: 600 }}>{x.title}</div><div className="tiny dim">{x.url.replace("https://", "")}</div></td>
                  <td className="num">{siteNum(x, "authority")}</td><td className="num">{siteNum(x, "refDomains")}</td><td className="num">{x.readable ? fmt(x.words) : <Tip text="The site blocked our reader. It still ranks here; it's just left out of the length and headings.">not read</Tip>}</td><td className="num">{x.headings}</td><td>{x.faq ? "✓" : ""}</td><td className="small">{x.updated}</td>
                  <td>{x.readable && ["researching", "queued"].includes(p.state) ? <button className="btn ghost small" onClick={() => act.excludeSerp(p.id, x.url)}>{x.excluded ? "Include" : "Exclude"}</button> : x.excluded ? <span className="tiny dim">excluded</span> : null}</td>
                </tr>))}</tbody>
            </table>
            </> : <>
              <span className="tiny dim">When we researched it, before your page. Your tracked questions are checked every Monday in AI visibility.</span>
              <div className="well small"><b>Google AI Overview:</b> {r.aiOverview.text}</div>
              {r.aiAnswers.map((a) => <div key={a.engine} className="well small"><b>{a.engine}:</b> {a.says} <span className="dim">Cites {a.cited.join(", ")}.</span></div>)}
            </>}
          </div>
        </>
      )}

    </div>
  );
}
