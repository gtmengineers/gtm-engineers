"use client";
// Website tag: one Google Tag Manager Community Template, consent-aware. It counts page visits and shows the
// personalized pages. Consent: required in the EU and UK, on by default elsewhere. Visitor identification is the
// customer's own provider, connected with an API key or MCP; the companies it identifies show here, company level only,
// with its confidence.
import Link from "next/link";
import { useState } from "react";
import { AbmPage, TierTag } from "@/components/abm-ui";
import { Favicon } from "@/components/datatable";
import { Modal, Shell } from "@/components/shell";
import { isLive } from "@/lib/mode";
import { TagLive } from "./live";
import { ToolLogo } from "@/components/tool-logo";
import { Empty, PageHeader, Section, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { abm, agoLabel, useAbm } from "@/lib/abm";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { TAG_RULES } from "@/lib/abm-flow";

// Live: the real tag, key and install check in ./live.tsx.
export default function Tag() { return isLive() ? <Shell><TagLive /></Shell> : <AbmPage title="Website tag"><Body /></AbmPage>; }

const PROVIDERS: [string, string][] = [
  ["Snitcher", "API key"], ["Dealfront (Leadfeeder)", "API key"], ["RB2B", "API key"], ["Warmly", "API key"], ["HubSpot Breeze Intelligence", "Your HubSpot"], ["Other (API or MCP)", "API or MCP"],
];

function Body() {
  const p = useAbm();
  const [copied, setCopied] = useState(""); const [conn, setConn] = useState<string | null>(null);
  const copy = (k: string, t: string) => { navigator.clipboard?.writeText(t); setCopied(k); setTimeout(() => setCopied(""), 1500); };
  const pv = p.tag.provider;
  const known = (domain: string) => p.accounts.find((a) => a.domain === domain);
  const steps: [string, React.ReactNode][] = [
    ["Add the template", <span key="1">In Google Tag Manager: Templates › Search Gallery › <b>GTM Engineers ABM</b> › Add to workspace</span>],
    ["Paste your site key", <span key="2" className="row" style={{ gap: 8 }}><code className="abmcode">{p.tag.siteKey}</code><button className="btn small" onClick={() => copy("key", p.tag.siteKey)}>{copied === "key" ? "Copied" : "Copy key"}</button></span>],
    ["Fire on All Pages", <span key="3" title="Consent: analytics_storage, set by the template">Trigger: All Pages</span>],
    ["Publish", <span key="4">Submit › Publish in Tag Manager, then check below</span>],
  ];
  return (
    <div className="pgnarrow">
      <PageHeader back={["/connections", "Connections"]} title="Website tag" sub={p.tag.seenAt ? `Seen on ${p.tag.site} ${agoLabel(p.tag.seenAt).toLowerCase()}` : "Not installed yet"}
        actions={<button className={`btn${p.tag.seenAt ? "" : " primary"}`} disabled={p.tag.checking} onClick={() => abm.checkTag()}>{p.tag.checking ? "Checking" : "Check install"}</button>} />

      <Section title="Install with Google Tag Manager" action={p.tag.seenAt ? <Status tone="good">Installed</Status> : <Status tone="warn">Not seen yet</Status>}>
        <ol className="abmsteplist">{steps.map(([t, d], i) => <li key={t}><span className="abmnum">{i + 1}</span><span className="col" style={{ gap: 2, minWidth: 0 }}><b className="small">{t}</b><span className="small dim">{d}</span></span></li>)}</ol>
        <div className="small dim" style={{ marginTop: 8 }} title="One small script, one beacon per page view, no cookies. Personalized slots wait up to 400 ms, then show your page as it is.">About 3 KB · no cookies · search engines see your page as it is</div>
      </Section>

      {/* Consent detail sits behind Advanced; the page itself is install and status. */}
      <details className="wtadv"><summary className="small">Advanced: consent</summary>
        <div className="formbox">
          <div className="sxrow"><span>EU and UK</span><span className="row" style={{ gap: 8 }}><Status tone="acc">Waits for consent</Status><span className="small dim" title="Required there; can't be turned off">Required</span></span></div>
          <div className="sxrow"><span>Elsewhere</span><div className="chips">{([["on", "On by default"], ["ask", "Wait for consent"]] as const).map(([k, l]) => <button key={k} className={p.settings.consentElsewhere === k ? "on" : ""} onClick={() => abm.editSettings({ consentElsewhere: k })}>{l}</button>)}</div></div>
        </div>
      </details>

      <Section title={<span id="visitors">Visitor identification</span>} action={pv ? <span className="row" style={{ gap: 8 }}><Status tone="good">{pv.name} · {pv.via === "mcp" ? "MCP" : "API key"}</Status><button className="btn ghost small" onClick={() => abm.disconnectProvider()}>Disconnect</button></span> : undefined}>
        {!pv ? <>
          <div className="small dim" style={{ marginBottom: 8 }}>Connect your provider</div>
          <div className="abmprov">{PROVIDERS.map(([n, via]) => (
            <button key={n} className="abmprovt" onClick={() => setConn(n)}><ToolLogo name={n} size={28} /><span className="col" style={{ gap: 0, minWidth: 0, textAlign: "left" }}><b className="small">{n}</b><span className="tiny dim">{via}</span></span></button>))}</div>
        </> : <>
          {p.visitors.length ? <details className="wtadv"><summary className="small">{p.visitors.length} compan{p.visitors.length === 1 ? "y" : "ies"} identified · show them</summary><div className="tcard"><table className="dt ah">
            <thead><tr><th>Company</th><th className="num" title={`${pv.name}'s match confidence`}>Confidence</th><th>Pages</th><th className="num">Visits</th><th>Last seen</th><th /></tr></thead>
            <tbody>{p.visitors.map((v) => { const a = known(v.domain); return (
              <tr key={v.id}>
                <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={v.domain} size={16} /><b>{v.name}</b><span className="dim small">{v.industry} · {v.employees}</span></span></td>
                <td className="num"><Status tone={v.confidence >= 80 ? "good" : v.confidence >= 60 ? "warn" : "mute"}>{v.confidence}%</Status></td>
                <td className="small" style={{ maxWidth: 220 }}>{v.pages.map((x) => <span key={x} className={`tag ${x === "/pricing" || x === "/demo" ? "acc" : "mute"}`}>{x}</span>)}</td>
                <td className="num">{v.visits}</td>
                <td className="dim">{agoLabel(v.lastSeen)}</td>
                <td>{a?.tier ? <Link href={`/outbound/accounts/${a.id}`}><TierTag tier={a.tier} /></Link> : <button className="btn small" onClick={() => abm.addVisitor(v.id)}>Add to targets</button>}</td>
              </tr>); })}</tbody>
          </table></div></details> : <Empty icon="globe" title="No companies identified yet" />}
          <div className="small dim" style={{ marginTop: 8 }}>Company level only · visits from your target accounts count in their score</div>
        </>}
      </Section>
      <WhatCounts site={p.tag.site} />
      {conn && <ConnectProvider name={conn} onClose={() => setConn(null)} />}
    </div>
  );
}

function ConnectProvider({ name, onClose }: { name: string; onClose: () => void }) {
  const other = name.startsWith("Other"); const hub = name.startsWith("HubSpot");
  const [via, setVia] = useState<"api" | "mcp">("api"); const [key, setKey] = useState(""); const [label, setLabel] = useState("");
  const ok = hub || (key.trim().length >= 8 && (!other || label.trim()));
  return (
    <Modal onClose={onClose}>
      <h2 className="row" style={{ margin: 0, gap: 8 }}><ToolLogo name={name} size={24} />Connect {other ? "your provider" : name}</h2>
      {hub ? <div className="small">Uses your HubSpot connection; turn on Breeze Intelligence in HubSpot first.</div> : <>
        {other && <label className="prfield"><span>Provider</span><input className="input" aria-label="Provider" placeholder="Tool name" value={label} onChange={(e) => setLabel(e.target.value)} /></label>}
        <div className="chips" role="group" aria-label="How">{([["api", "API key"], ["mcp", "MCP server"]] as const).map(([k, l]) => <button key={k} className={via === k ? "on" : ""} onClick={() => setVia(k)}>{l}</button>)}</div>
        <label className="prfield"><span>{via === "api" ? "API key" : "MCP server URL"}</span><input className="input" type={via === "api" ? "password" : "url"} autoComplete="off" aria-label={via === "api" ? "API key" : "MCP server URL"} placeholder={via === "api" ? "Paste the key from your account settings" : "https://…"} value={key} onChange={(e) => setKey(e.target.value)} /></label>
        <div className="small dim row" style={{ gap: 6 }}><Icon name="key" size={12} />Stored encrypted; used only to read the companies it identifies</div>
      </>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!ok} onClick={() => { abm.connectProvider(other ? label.trim() : name, via); onClose(); }}>Connect {other ? "provider" : name.split(" (")[0]}</button></div>
    </Modal>
  );
}

// What counts towards an account: pages to ignore, your own staff, and how sure the match must be. The threshold is
// the stage rules' "Unsure visitors" setting, so changing it here makes a new rules version (undo in Journey stages).
function WhatCounts({ site }: { site: string }) {
  const f = useAbmFlow(); const t = { ...TAG_RULES, ...f.setup.tag }; const min = Math.round((f.rules?.matchMin ?? 0.7) * 100);
  const [add, setAdd] = useState("");
  const addPage = () => { const v = add.trim(); if (!v) return; const pth = v.startsWith("/") ? v : `/${v}`; if (!t.ignore.includes(pth)) flow.setTagRules({ ignore: [...t.ignore, pth] }); setAdd(""); };
  return (
    <Section title="What counts" action={<Link className="small" href="/abm/settings?tab=stages">Stage rules</Link>}>
      <div className="formbox">
        <div className="sxrow"><span title="Visits to these pages don't count towards an account">Pages to ignore</span>
          <span className="row" style={{ gap: 6, flexWrap: "wrap", justifyContent: "flex-end" }}>
            {t.ignore.map((x) => <span key={x} className="tag mute">{x} <button style={{ border: 0, background: "none", padding: 0, marginLeft: 4, cursor: "pointer", color: "inherit" }} title="Count it again" aria-label={`Count ${x} again`} onClick={() => flow.setTagRules({ ignore: t.ignore.filter((y) => y !== x) })}>✕</button></span>)}
            <input className="input" style={{ width: 120, height: 28 }} aria-label="Add a page to ignore" placeholder="/jobs" value={add} onChange={(e) => setAdd(e.target.value)} onKeyDown={(e) => e.key === "Enter" && addPage()} />
            <button className="btn small" disabled={!add.trim()} onClick={addPage}>Ignore page</button>
          </span></div>
        <div className="sxrow"><span>Your own team</span><label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={t.staff} onChange={(e) => flow.setTagRules({ staff: e.target.checked })} />Leave out visits from {site || "your company"}</label></div>
        <div className="sxrow"><span title="How sure your provider must be that a visitor is from that company">How sure before it counts</span>
          <span className="row" style={{ gap: 8 }}><div className="chips">{[60, 70, 80, 90].map((v) => <button key={v} className={min === v ? "on" : ""} onClick={() => min !== v && flow.setMatchMin(v / 100)}>{v}%</button>)}</div><span className="small dim">Under it, ABM asks you on Home</span></span></div>
      </div>
    </Section>
  );
}
