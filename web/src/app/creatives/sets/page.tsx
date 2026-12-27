"use client";
// Creatives › Creative sets. A set is one message made into on-brand variants, in the sizes for LinkedIn, Meta ads
// and Google ads. Social posts and Newsletter issues use them. Ideas from what's working (one row each), or New set
// (your own brief, in a dialog). Also lists what Social asked for.
// ?idea= comes from Competitors' "Make one like it": the dialog opens with their idea (never their words).
import { ToolLogo } from "@/components/tool-logo";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { AgentPage, Tile } from "@/components/gtm-ui";
import { Empty, ErrorLine, Glyph, List, PageHeader, Row, Section, Skel } from "@/components/ui";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { gtm, useGtm, type SizeId } from "@/lib/gtm";
import { SIZES } from "@/components/gtm-ui";
import { PayWith, usePay } from "@/components/own-keys";
import { payFor, type Pay } from "@/lib/ad-pay";
import { IDEA_CARDS } from "@/lib/demo-lazy";
import { isLive, walletOn } from "@/lib/mode";
import { useLiveSets } from "@/lib/gtm/sets-live";
import { useCredits } from "@/components/credits";
import { cents } from "@/lib/money";
import { MadeCard, madeChannel } from "@/components/made-ad";

const WHERE = ["LinkedIn", "Meta ads", "Google ads"];
// The sizes each channel makes (same list the maker uses in lib/gtm.tsx)
const CH: Record<string, SizeId[]> = { "LinkedIn": ["li-1x1", "li-1.91"], "Meta ads": ["meta-1x1", "meta-4x5", "meta-9x16"], "Google ads": ["google-1.91", "google-4x5"] };
/** Which channel a size is for, short, so the two squares (LinkedIn, Meta) read apart. */
const CHANNEL_SHORT: Record<string, string> = { "LinkedIn": "LinkedIn", "Meta feed": "Meta", "Stories & Reels": "Meta", "Google ads": "Google" };
const ANGLES = ["The problem", "The outcome", "Proof", "The offer", "How it works", "Before / after"];
/** A size in marketer words (never pixel sizes on screen; they're on hover). */
const sizeName = (z: SizeId) => ({ "1:1": "Square", "4:5": "Feed, tall", "9:16": "Story", "1.91:1": "Feed, wide", "3:1": "Header", "PDF": "Carousel" } as Record<string, string>)[SIZES[z].label.split(" · ")[0]!] ?? SIZES[z].label;

export default function CreativeSets() { return <AgentPage><Suspense><Body /></Suspense></AgentPage>; }

function Body() {
  const g = useGtm(); const router = useRouter(); const q = useSearchParams(); const open = q.get("c"); const idea = q.get("idea");
  const cr = g.creatives; const brand = cr.brand;
  const [title, setTitle] = useState(""); const [brief, setBrief] = useState(""); const [product, setProduct] = useState(""); const [where, setWhere] = useState<string[]>(["LinkedIn", "Meta ads"]);
  const [form, setForm] = useState(false); const [n, setN] = useState(4); const [angles, setAngles] = useState<string[]>(ANGLES.slice(0, 6));
  const [payPick, setPayPick] = useState<Pay | null>(null); const pay = usePay(payPick); const me = useCredits();
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); useLiveSets(g);
  const fresh = q.get("new");
  useEffect(() => { if (idea) { setTitle(idea.slice(0, 60)); setBrief(idea); setForm(true); } else if (fresh) setForm(true); }, [idea, fresh]);
  if (!brand) return <><PageHeader title="Creative sets" sub="Reading your brand…" /><div className="cgrid">{[0, 1, 2, 3].map((i) => <div key={i} className="ccard"><Skel h={190} r={8} /><Skel w="70%" /></div>)}</div></>;
  const fromAgents = cr.items.filter((c) => c.forKind === "post");
  const sizes = where.flatMap((w) => CH[w] ?? []); const total = n * sizes.length;
  const make = async (t: string, b: string, p?: string, opt?: { variants: number; angles: string[] }) => {
    // Live: one Make an ad picture per variant × size, paid from the wallet (or the customer's own key) on
    // the server; the set collects them as they finish.
    if (isLive()) {
      setBusy(true); setErr("");
      const prod = cr.products.find((x) => x.id === p);
      const r = await fetch("/api/ads/set", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
        headline: t, brief: [b, prod ? `Product: ${prod.name}${prod.line ? ` (${prod.line})` : ""}` : ""].filter(Boolean).join(". "), angles: opt?.angles ?? [], sizes, pay,
        brand: { name: brand.logoText, colors: brand.colors, fonts: brand.fonts, tone: brand.tone },
      }) }).then(async (x) => ({ ok: x.ok, j: await x.json().catch(() => ({})) })).catch(() => ({ ok: false, j: {} as Record<string, any> }));
      setBusy(false);
      if (!r.ok) { setErr(r.j.error || "Couldn't start. Try again."); return; }
      const id = gtm.makeCampaign(t, b, p || undefined, where, { ...opt!, jobs: r.j.jobs }); setForm(false); router.replace(`/creatives/sets?c=${id}`); return;
    }
    void payFor({ action: "creatives.image", units: (opt?.variants ?? 4) * Math.max(1, where.length), pay, ref: t }); const id = gtm.makeCampaign(t, b, p || undefined, where, opt); setForm(false); router.replace(`/creatives/sets?c=${id}`);
  };
  const each = me?.numbers ? me.prices?.["creatives.ad_image"] : undefined;
  const made = g.creatives.made ?? [];
  return (
    <>
      <PageHeader title="Creative sets" sub={<span title="One message in variants and sizes for LinkedIn, Meta ads and Google ads">{cr.campaigns.length} set{cr.campaigns.length === 1 ? "" : "s"} · {cr.items.length + made.filter((m) => m.campaignId).length} creatives</span>} actions={<button className="btn primary" onClick={() => { setTitle(""); setBrief(""); setProduct(""); setForm(true); }}><Icon name="sparkles" size={14} />New set</button>} />
      {!brand.confirmed && <div className="nudge" style={{ marginBottom: 28 }}><span className="ai">✦</span><div className="spread" style={{ gap: 12 }}><span className="small">Brand read from {brand.site}. Check it once.</span><Link className="btn small" href="/company/brand">Check brand</Link></div></div>}

      {/* Ideas open the same New set form; where it runs is chosen there, not here. */}
      {IDEA_CARDS.length > 0 && <Section title="Ideas" action={<span className="small dim">From your site, posts and search</span>}>
        <List>{IDEA_CARDS.map((k) => { const prod = cr.products.find((p) => p.id === k.productId)?.name; return (
          <Row key={k.id} icon={<Glyph icon="sparkles" tint="var(--ag-creatives)" />} title={<>{k.title}{prod && <span className="tag mute" style={{ marginLeft: 8 }}>{prod}</span>}</>} meta={k.why}
            right={<button className="btn small" onClick={() => { setTitle(k.title); setBrief(k.why); setProduct(k.productId ?? ""); setForm(true); }}>Start from this idea</button>} />); })}</List>
      </Section>}

      {cr.campaigns.length === 0 && <Section title="Your sets"><Empty icon="image" title="No sets yet" text="Pick an idea above, or start from your own message." /></Section>}
      {cr.campaigns.map((c) => { const mine = made.filter((m) => m.campaignId === c.id).sort((a, b) => (a.variant ?? 0) - (b.variant ?? 0)); return (
        <Section key={c.id} title={<span style={open === c.id ? { boxShadow: "inset 0 -2px 0 var(--acc)" } : undefined}>{c.title}</span>} action={c.making ? <span className="row tiny dim"><span className="spin" />{c.jobs ? `Making · ${c.jobs.length} left` : `Making ${c.variants ?? 4}`}</span> : <span className="tiny dim" title={c.brief}>{c.where.join(" · ")}</span>}>
          {(c.failed ?? 0) > 0 && <span className="tiny dim" style={{ display: "block", marginBottom: 8 }}>{c.failed} failed{c.error ? ` · ${c.error}` : ""}</span>}
          {!c.making && !mine.length && !c.creativeIds.length && <span className="tiny dim">Nothing was made · <button className="linkbtn tiny" onClick={() => { setTitle(c.title); setBrief(c.brief); setProduct(c.productId ?? ""); setWhere(c.where); setForm(true); }}>Make it again</button></span>}
          <div className="cgrid">
            {mine.map((m) => <MadeCard key={m.id} m={m} sub={`${String.fromCharCode(65 + (m.variant ?? 0))} · ${madeChannel(m.size)}`} />)}
            {c.creativeIds.map((id) => cr.items.find((x) => x.id === id)).filter(Boolean).map((x) => <Tile key={x!.id} c={x!} />)}
          </div>
        </Section>); })}

      {fromAgents.length > 0 && <Section title="For your posts"><div className="cgrid">{fromAgents.map((x) => <Tile key={x.id} c={x} />)}</div></Section>}

      {form && (
        <Modal wide onClose={() => setForm(false)}>
          <div className="spread"><h2>New creative set</h2><button className="btn ghost small" onClick={() => setForm(false)}>Cancel</button></div>
          <div className="nsgrid">
            <div className="col" style={{ gap: 16, minWidth: 0 }}>
              <label className="nsfield"><span>Message</span><input aria-label="Message" className="input" placeholder="No more surprise renewals" value={title} onChange={(e) => setTitle(e.target.value)} autoFocus /></label>
              <div className="row" style={{ gap: 12, alignItems: "flex-start" }}>
                <label className="nsfield grow"><span>Product</span><select aria-label="Product" className="input" value={product} onChange={(e) => setProduct(e.target.value)}><option value="">Any product</option>{cr.products.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></label>
              </div>
              <label className="nsfield"><span>Goal, offer, audience</span><textarea aria-label="Book demos from ops leads at 10–200 person companies" className="input" rows={2} placeholder="Write your goal" value={brief} onChange={(e) => setBrief(e.target.value)} /></label>
              <div className="nsfield"><span>Where it runs <i className="dim" style={{ fontStyle: "normal", fontWeight: 400 }}>· pick one or more</i></span>
                <div className="chcards">{WHERE.map((w) => { const on = where.includes(w); return (
                  <button key={w} type="button" role="checkbox" aria-checked={on} className={`chcard ${on ? "on" : ""}`} onClick={() => setWhere(on ? where.filter((x) => x !== w) : [...where, w])}>
                    <span className="gencheck" aria-hidden>{on ? "✓" : ""}</span>
                    <span className="row" style={{ gap: 8 }}><ToolLogo name={w} size={16} /><b>{w}</b></span>
                    <span className="tiny dim" title={CH[w]!.map((z) => `${SIZES[z].w}×${SIZES[z].h}`).join(" · ")}>{CH[w]!.map(sizeName).join(", ")}</span>
                  </button>); })}</div>
              </div>
              <div className="nsfield"><span title="Each variant leads with a different angle">Variants <i className="dim" style={{ fontStyle: "normal", fontWeight: 400 }}>· each leads with its own angle; edit any</i></span>
                <div className="row" style={{ gap: 8 }}>{[2, 3, 4, 5, 6].map((k) => <button key={k} type="button" className={`btn small ${n === k ? "on" : ""}`} onClick={() => setN(k)}>{k}</button>)}</div>
                <div className="nsangles">{Array.from({ length: n }, (_, i) => (
                  <label key={i} className="nsangle"><span className="nsletter">{String.fromCharCode(65 + i)}</span><input aria-label="Angle" className="input" value={angles[i] ?? ""} onChange={(e) => setAngles(angles.map((a, j) => (j === i ? e.target.value : a)))} /></label>))}</div>
              </div>
            </div>
            <aside className="nssum">
              <span className="small dim">You&apos;ll get</span>
              <div className="nstotal">{total || 0} <span>creatives</span></div>
              <span className="small">{n} variants × {sizes.length} size{sizes.length === 1 ? "" : "s"}</span>
              <div className="nstiles">{sizes.map((z) => { const d = SIZES[z]; const h = 44, w = Math.round((h * d.w) / d.h); return <span key={z} className="nstile" title={`${d.where} · ${d.label}`}><i style={{ width: Math.min(w, 84), height: h }} /><span className="tiny dim">{where.length > 1 ? `${CHANNEL_SHORT[SIZES[z].where] ?? ""} ` : ""}{sizeName(z)}</span></span>; })}</div>
              {!sizes.length && <span className="tiny" style={{ color: "var(--bad)" }}>Pick where it runs</span>}
              <PayWith value={payPick} onChange={setPayPick} credits={isLive() && each !== undefined && total ? `About ${cents(each * total)}${walletOn() ? " from your wallet" : " on your own account"}` : undefined} />
              {err && <ErrorLine>{err}</ErrorLine>}
              <button className="btn primary" disabled={busy || !title.trim() || !sizes.length} onClick={() => void make(title.trim(), brief, product, { variants: n, angles: angles.slice(0, n) })}>{busy ? "Starting…" : `Make ${total} creatives`}</button>
              <span className="tiny dim">{!title.trim() ? "Add a message to start" : !sizes.length ? "Pick where it runs" : "Drafts until you approve"}</span>
            </aside>
          </div>
        </Modal>
      )}
    </>
  );
}
