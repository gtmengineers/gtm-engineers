"use client";
// Company › Brand: read from the site, every part editable. One brand for every agent: Search and Social write in
// its tone, Creatives and the Newsletter use its look. Products is a section here.
import { useEffect, useState } from "react";
import { AgentPage, Scene } from "@/components/gtm-ui";
import { CompanyHead } from "@/components/company-head";
import { Empty, List, Row, Section, Skel, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { gtm, useGtm } from "@/lib/gtm";
import { act, useStore } from "@/lib/store";
import { readBrandStyle, rereadSite } from "@/lib/site-read-client";
import { isLive } from "@/lib/mode";
import { safeHttpUrl } from "@/lib/site-read";
import { CreditTag, charge } from "@/components/credits";
import { ScheduleAsk } from "@/components/schedule-ask";
import { BrandLogo } from "@/components/brand-logo";
import { BrandColours } from "@/components/brand-colors";
import { FontPicker, FontSample } from "@/components/brand-fonts";
import { ProofLibrary } from "@/components/proof-library";
import Link from "next/link";
import { brandLookId } from "@/lib/ig-looks";

export default function BrandPage() {
  const g = useGtm(); const st = useStore(); const c = st.context; const b = g.creatives.brand; const [d, setD] = useState(""); const [n, setN] = useState("");
  // Brands saved before fonts and dark logos were read: read them once from the home page.
  const styleSite = b && !b.styleReadAt && isLive() ? b.site : "";
  useEffect(() => { if (styleSite) void readBrandStyle(styleSite); }, [styleSite]);
  if (!b) return <AgentPage><div className="pgnarrow"><CompanyHead at="brand" sub="Reading your site…" /><div className="col" style={{ gap: 16 }}><Skel h={150} r={12} /><Skel h={104} w={440} r={8} /><Skel h={180} r={12} /></div></div></AgentPage>;
  const rules = (title: string, list: string[], key: "dos" | "donts", val: string, set: (v: string) => void) => (
    <div className="col" style={{ gap: 8 }}>
      <span className="small dim">{title}</span>
      <List>
        {list.map((x) => <Row key={x} icon={<Icon name={key === "dos" ? "check" : "x"} size={14} />} title={<span style={{ fontWeight: 400 }}>{x}</span>} right={<button className="btn ghost small" title="Remove" onClick={() => gtm.editBrand({ [key]: list.filter((y) => y !== x) })}><Icon name="x" size={12} /></button>} />)}
        <div className="lrow"><input aria-label="Add one" className="input grow" placeholder="Add one" value={val} onChange={(e) => set(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && val.trim()) { gtm.editBrand({ [key]: [...list, val.trim()] }); set(""); } }} /><button className="btn small" disabled={!val.trim()} onClick={() => { gtm.editBrand({ [key]: [...list, val.trim()] }); set(""); }}>Add</button></div>
      </List>
    </div>
  );
  return (
    <AgentPage>
      <div className="pgnarrow">
        <CompanyHead at="brand" sub={<span title="Every agent writes in this tone and uses this look">From {b.site} · used by every agent</span>} actions={<><Reread site={c?.site ?? b.site} />{b.confirmed ? <Status tone="good">Saved</Status> : <button className="btn primary" onClick={() => gtm.confirmBrand()}>Confirm brand</button>}</>} />
        <ScheduleAsk keys={["workspace.site_reread"]} title="Keep your brand up to date?" />
        <Section title="Identity">
          <div className="formbox">
            <div className="sxrow bsrow"><span>Logo</span><BrandLogo b={b} onChange={(p) => gtm.editBrand(p)} /></div>
            <div className="sxrow bsrow"><span>Colors</span><BrandColours colors={b.colors} onChange={(colors) => gtm.editBrand({ colors })} /></div>
            <div className="sxrow bsrow"><span>Fonts</span><div className="bfcol"><div className="bfpair"><FontPicker label="Headings" value={b.fonts.head} site={b.siteFonts?.head} from={b.siteFontsFrom?.head} onPick={(f) => gtm.editBrand({ fonts: { ...b.fonts, head: f } })} /><FontPicker label="Body" value={b.fonts.body} site={b.siteFonts?.body} from={b.siteFontsFrom?.body} onPick={(f) => gtm.editBrand({ fonts: { ...b.fonts, body: f } })} /></div><FontSample head={b.fonts.head} body={b.fonts.body} ink={b.colors[0]} accent={b.colors[1]} /></div></div>
            <div className="sxrow"><span>Tone</span><textarea aria-label="How you sound" className="input" rows={2} value={b.tone} onChange={(e) => { gtm.editBrand({ tone: e.target.value }); if (c) act.editContext({ voice: e.target.value }); }} /></div>
            <div className="sxrow"><span>Look</span><input aria-label="Look" className="input" value={b.style} onChange={(e) => gtm.editBrand({ style: e.target.value })} /></div>
          </div>
        </Section>
        <Styles />
        {c && <Section title="Messaging">
          <div className="formbox">
            <div className="sxrow"><span title="Every agent writes for these people">Target audience</span><textarea aria-label="Target audience" className="input" rows={2} value={c.buyers} onChange={(e) => act.editContext({ buyers: e.target.value })} /></div>
            <div className="sxrow"><span title="One per line. Claude stays inside these; a wrong claim or an unsourced number is flagged before you see the draft.">Facts Claude may use</span><textarea aria-label="Facts Claude may use" className="input" rows={5} value={c.productFacts.join("\n")} onChange={(e) => act.editContext({ productFacts: e.target.value.split("\n") })} /></div>
          </div>
        </Section>}
        <div id="proof" className="brprod"><ProofLibrary /></div>
        <div id="products" className="brprod"><Products /></div>
        <Section title="Images" action={<span className="tag mute" title="Adding your own photos comes soon">Add photos · soon</span>}>
          <div className="row" style={{ flexWrap: "wrap" }} title="New pictures start from these">{b.images.map((i) => <svg key={i} viewBox="0 0 100 100" width={104} height={104} style={{ borderRadius: 8, boxShadow: "var(--ring)" }}><Scene n={i} w={100} h={100} brand={b} /></svg>)}</div>
        </Section>
        <Section title="Rules">
          <div className="gcols">{rules("Always", b.dos, "dos", d, setD)}{rules("Never", b.donts, "donts", n, setN)}</div>
        </Section>
      </div>
    </AgentPage>
  );
}

/** "Re-read now": re-reads the site, compares each page with last time and updates the Brain from the pages that
 * changed. The worker also does this every week. */
function Reread({ site }: { site: string }) {
  const s = useStore(); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState("");
  const last = s.siteRead?.lastRereadAt;
  const go = async () => {
    if (!(await charge("brain.reread", { ref: "manual" })).ok) return;
    setBusy(true); setMsg("");
    const [r] = await Promise.all([rereadSite(site), isLive() ? readBrandStyle(site) : Promise.resolve()]);
    setBusy(false);
    setMsg(r.error ?? (r.change ? `${r.change.pages.length} page${r.change.pages.length === 1 ? "" : "s"} changed · Brain updated` : "Nothing changed since the last read"));
  };
  return (
    <span className="row" style={{ gap: 8 }}>
      {msg ? <span className="small dim" role="status">{msg}</span> : last ? <span className="small dim" title="Re-read every week">Re-read {new Date(last).toLocaleDateString("en-US", { day: "numeric", month: "short" })}</span> : null}
      <button className="linkbtn small" disabled={busy} title="Re-read your site now; only pages that changed update the Brain" onClick={go}>{busy ? <><span className="spin" />Re-reading…</> : <>Re-read now<CreditTag action="brain.reread" /></>}</button>
    </span>
  );
}

/** Products and services, each read from its page, with a photo. Posts and pages name the right one, Outbound
 * pitches it, Creative sets and Photoshoot start from its photo, and the one-line list seeds Search's keywords. */
function Products() {
  const g = useGtm(); const c = useStore().context; const b = g.creatives.brand; const [url, setUrl] = useState(""); const [name, setName] = useState("");
  const list = g.creatives.products;
  const add = () => { gtm.addProduct(name.trim(), url.trim()); setName(""); setUrl(""); };
  // The cards are the list; Search's one-line list follows them.
  const names = list.map((p) => p.name).join("\n");
  // Never the demo's products (ids p1–p4) into a live company: that copy fed a customer's keyword plan contract-software
  // keywords.
  const demoSet = isLive() && list.filter((p) => /^p[1-4]$/.test(p.id)).length >= 3;
  useEffect(() => { if (c && list.length && !demoSet && names !== c.offerings.join("\n")) act.editContext({ offerings: list.map((p) => p.name) }); }, [names]);  // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <Section title={<span title="Posts, pages, emails and images name the right one">Products <span className="dim">{list.length}</span></span>}>
      <div className="col" style={{ gap: 12 }}>
        {g.creatives.brandReading ? <div className="cgrid">{[0, 1, 2].map((i) => <div key={i} className="ccard"><Skel h={110} r={8} /><Skel w="60%" /><Skel w="80%" h={10} /></div>)}</div>
          : list.length === 0 ? <Empty icon="package" title="No products yet" text="Add each product or service with its page; we read the rest." />
          : <div className="cgrid">{list.map((p) => (
            <div key={p.id} className="ccard" title={p.url}>
              {safeHttpUrl(p.image) ? <img className="prodimg" src={safeHttpUrl(p.image)} alt="" referrerPolicy="no-referrer" loading="lazy" /> : b && <svg viewBox="0 0 100 70"><Scene n={p.photo} w={100} h={70} brand={b} /></svg>}
              <div className="spread" style={{ alignItems: "flex-start" }}><div className="col" style={{ gap: 2, minWidth: 0 }}><span className="kc-title">{p.name}</span><span className="tiny dim">{p.line}</span></div><button className="btn ghost small" title="Remove" onClick={() => gtm.removeProduct(p.id)}><Icon name="x" size={12} /></button></div>
            </div>))}</div>}
        <div className="formbox addsell"><input aria-label="Product or service" className="input" placeholder="Product or service" value={name} onChange={(e) => setName(e.target.value)} /><input aria-label="Its page URL" className="input" placeholder="Its page URL" value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && name.trim()) add(); }} /><button className="btn small" disabled={!name.trim()} onClick={add}>Add product</button></div>
        {c && list.length > 0 && <span className="tiny dim" title="Search's keyword ideas and briefs start from these">Search starts from: {list.map((p) => p.name).join(", ")}</span>}
      </div>
    </Section>
  );
}

/** Knowledge sources. Files are checked in the browser (type and 25 MB) and kept as metadata plus, for text files, a
 * short excerpt; nothing is ever rendered as HTML. Drive links: https Google Drive / OneDrive / SharePoint only,
 * connected through the customer's own account. Each source's facts go into the Brain, used by every agent. */

/** The brand's saved infographic and carousel styles.
 *  The main one is picked already on every new infographic and carousel, and used for blog pictures and Repurpose. */
function Styles() {
  const g = useGtm(); const ls = g.social.igLooks ?? [];
  const pic = (k: string) => `/api/infographics/file?k=${encodeURIComponent(k)}`;
  return (
    <Section title={<span title="Infographics and carousels start in the main style; pick another one any time">Style</span>}
      action={<Link className="btn small ghost" href="/social/infographics?new">{ls.length ? "Make one" : "Make one and save it"}</Link>}>
      {ls.length === 0 ? <span className="small dim">No style saved yet. Make an infographic or carousel you like, then Save as our style.</span>
        : <div className="brstyles">
          {ls.map((l, i) => (
            <div key={l.id} className="brstyle">
              <img src={pic(l.exampleKey)} alt={l.name} loading="lazy" />
              <div className="row" style={{ gap: 6, justifyContent: "space-between" }}>
                <b className="small">{l.name}</b>{i === 0 ? <span className="tag good" title="Picked already on every new infographic and carousel">Main style</span> : null}</div>
              <div className="row" style={{ gap: 4 }}>
                {i > 0 && <button className="btn small ghost" onClick={() => gtm.makeMainLook(l.id)}>Make main</button>}
                <Link className="btn small ghost" href={`/social/infographics?new&with=${encodeURIComponent(brandLookId(l.id))}`}>Use</Link>
                <button className="btn small ghost" title="Remove this style" onClick={() => gtm.removeBrandLook(l.id)}><Icon name="x" size={12} /></button>
              </div>
            </div>))}
        </div>}
    </Section>
  );
}
