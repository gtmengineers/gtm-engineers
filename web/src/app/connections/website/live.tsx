"use client";
// Website tag, live: the company's tag key, the GTM template steps, the plain-script fallback, slot markup,
// allowed domains, consent, install check and last beacon, account links, and the way to the customer's own visitor-ID
// provider (ABM settings). The demo screen is page.tsx.
import { LiveProviders } from "@/components/abm-live";
import { useCallback, useEffect, useState } from "react";
import { ErrorLine, PageHeader, Section, Skel, SkelTable, Status } from "@/components/ui";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { agoLabel } from "@/lib/abm";

type CheckResult = "loader" | "gtm_with_key" | "gtm" | "not_found" | "couldnt_read";
type Tag = { key: string; domains: string[]; consent: "eu_uk" | "everywhere"; personalize: boolean; installedAt: string | null; lastSeenAt: string | null; lastSeenUrl: string | null; check: { at: string; url: string; result: CheckResult } | null };
type View = { tag: Tag; stats: { views7d: number; accountViews7d: number; visitors7d: number }; loaderUrl: string; snippet: string };
type Target = { id: string; name: string; domain: string; tier: number };

const CHECK: Record<CheckResult, ["good" | "warn" | "mute", string]> = {
  loader: ["good", "Tag found on the page"], gtm_with_key: ["good", "Tag found in your Tag Manager container"],
  gtm: ["warn", "Tag Manager found, but not the tag · publish the container"], not_found: ["warn", "No tag on this page"],
  couldnt_read: ["mute", "Couldn't read the page · the first visit will tell"],
};
const SLOTS = `<h1 data-gtme-slot="h1">…</h1>\n<p data-gtme-slot="sub">…</p>\n<div data-gtme-slot="logos">…</div>\n<div data-gtme-slot="case">…</div>\n<a data-gtme-slot="cta" href="/demo">…</a>`;

async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? "That didn't work. Try again.");
  return j as T;
}

function CopyBtn({ text, label = "Copy" }: { text: string; label?: string }) {
  const [done, setDone] = useState(false);
  return <button className="btn small" onClick={() => { navigator.clipboard?.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1500); }).catch(() => {}); }}>{done ? "Copied" : label}</button>;
}

export function TagLive() {
  const s = useStore(); const edit = can(s, "abm", "edit");
  const [v, setV] = useState<View | null>(null); const [targets, setTargets] = useState<Target[]>([]);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(""); const [url, setUrl] = useState(""); const [dom, setDom] = useState("");
  const [checked, setChecked] = useState<{ result: CheckResult; container?: string } | null>(null);
  const [acc, setAcc] = useState(""); const [link, setLink] = useState(""); const [how, setHow] = useState<"gtm" | "code">("gtm");
  const load = useCallback(() => {
    setErr("");
    api<View>("/api/abm/tag").then((x) => { setV(x); setUrl((u) => u || (x.tag.domains[0] ? `https://${x.tag.domains[0]}/` : "")); }).catch((e) => setErr(e.message));
    api<{ targets: Target[] }>("/api/abm/pages").then((x) => setTargets(x.targets ?? [])).catch(() => {});
  }, []);
  useEffect(load, [load]);
  const save = async (patch: Partial<{ domains: string[]; consent: Tag["consent"]; personalize: boolean }>) => {
    setBusy("save"); setErr("");
    try { setV(await api<View>("/api/abm/tag", patch)); } catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  const check = async () => {
    setBusy("check"); setErr("");
    try { const r = await api<{ result: CheckResult; container?: string; tag: Tag }>("/api/abm/tag/check", { url }); setChecked(r); setV((x) => x && { ...x, tag: r.tag }); }
    catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  const makeLink = async (revoke = false) => {
    if (!acc) return; setErr("");
    try {
      if (revoke) { await api("/api/abm/tag/links", { accountId: acc, revoke: true }); setLink(""); return; }
      const r = await api<{ token: string; link: string }>("/api/abm/tag/links", { accountId: acc, url: v?.tag.domains[0] ? `https://${v.tag.domains[0]}/` : "" });
      setLink(r.link || `?a=${r.token}`);
    } catch (e) { setErr((e as Error).message); }
  };

  if (err && !v) return <div className="pgnarrow"><PageHeader back={["/connections", "Connections"]} title="Website tag" /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!v) return <div className="pgnarrow col" style={{ gap: 16 }}><Skel w={240} h={28} /><SkelTable rows={4} cols={2} /></div>;
  const t = v.tag; const seen = !!t.lastSeenAt;
  const res = checked?.result ?? t.check?.result;
  const steps: [string, React.ReactNode][] = [
    ["Add the template", <span key="1" className="row" style={{ gap: 8, flexWrap: "wrap" }}><a className="btn small" href="/api/abm/tag/template" download>Download template</a><span>then in Tag Manager: Templates › Tag Templates › New › the ⋮ menu › Import</span></span>],
    ["Paste your tag key", <span key="2" className="row" style={{ gap: 8 }}><code className="abmcode">{t.key}</code><CopyBtn text={t.key} label="Copy key" /></span>],
    ["Fire on All Pages", <span key="3">Keep <b>Require consent in the EU and UK</b> ticked</span>],
    ["Publish", <span key="4">Submit › Publish, then Check install</span>],
  ];
  return (
    <div className="pgnarrow">
      <PageHeader back={["/connections", "Connections"]} title="Website tag" sub="Shows which companies visit your site, and which pages · about 2.5 KB, no cookies, search engines see your page as it is" />
      {err && <ErrorLine>{err}</ErrorLine>}

      {/* One status, next to the check that changes it. */}
      <div className="card col" style={{ gap: 10, padding: 16 }}>
        <div className="row" style={{ gap: 8 }}>
          <Status tone={seen ? "good" : res ? CHECK[res][0] : "warn"}>{seen ? "Installed" : res ? CHECK[res][1] : "Not seen yet"}</Status>
          {seen && <span className="small dim">Last visit {agoLabel(t.lastSeenAt!).toLowerCase()}{t.lastSeenUrl ? ` on ${t.lastSeenUrl.replace(/^https?:\/\//, "")}` : ""}</span>}
        </div>
        <label className="row" style={{ gap: 8 }}>
          <span className="small" style={{ whiteSpace: "nowrap" }}>Page to check</span>
          <input className="input" aria-label="Page to check" style={{ flex: 1, minWidth: 0, maxWidth: 420 }} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://yoursite.com/" />
          <button className={`btn${seen ? "" : " primary"}`} disabled={!!busy || !edit || !url} title="Reads your page once" onClick={(e) => { e.preventDefault(); void check(); }}>{busy === "check" ? "Checking" : "Check install"}</button>
        </label>
      </div>

      <Section title="Install">
        <div className="chips" role="tablist" style={{ marginBottom: 12 }}>
          {([["gtm", "Google Tag Manager"], ["code", "Paste the code"]] as const).map(([k, l]) => <button key={k} role="tab" aria-selected={how === k} className={how === k ? "on" : ""} onClick={() => setHow(k)}>{l}</button>)}
        </div>
        {how === "gtm"
          ? <ol className="abmsteplist">{steps.map(([title, d], i) => <li key={title}><span className="abmnum">{i + 1}</span><span className="col" style={{ gap: 4, minWidth: 0 }}><b className="small">{title}</b><span className="small dim">{d}</span></span></li>)}</ol>
          : <div className="col" style={{ gap: 8 }}>
              <div className="spread"><span className="small">Paste before <code>&lt;/head&gt;</code> on every page</span><CopyBtn text={v.snippet} label="Copy code" /></div>
              <pre className="abmcode" style={{ whiteSpace: "pre-wrap", wordBreak: "break-all", margin: 0 }}>{v.snippet}</pre>
              <span className="tiny dim">Also works as a Custom HTML tag in Tag Manager · then Check install</span>
            </div>}
      </Section>

      <Section title="Sites">
        <div className="formbox">
          <div className="chips">{t.domains.map((d) => <button key={d} className="on" disabled={!edit || !!busy} title="Remove" onClick={() => save({ domains: t.domains.filter((x) => x !== d) })}>{d} ×</button>)}</div>
          <div className="row" style={{ gap: 8 }}>
            <input className="input" aria-label="Add a domain" placeholder="yoursite.com" value={dom} onChange={(e) => setDom(e.target.value)} style={{ flex: 1, minWidth: 0 }} />
            <button className="btn small" disabled={!edit || !dom.trim() || !!busy} onClick={() => { save({ domains: [...t.domains, dom.trim()] }); setDom(""); }}>Add domain</button>
          </div>
          <span className="tiny dim">Visits from any other site are refused · subdomains count</span>
        </div>
      </Section>

      <Section title="Consent">
        <div className="formbox">
          <div className="sxrow"><span>EU and UK</span><span className="row" style={{ gap: 8 }}><Status tone="acc">Waits for consent</Status><span className="small dim" title="Required there; can't be turned off">Required</span></span></div>
          <div className="sxrow"><span>Elsewhere</span><div className="chips">{([["eu_uk", "On by default"], ["everywhere", "Wait for consent"]] as const).map(([k, l]) => <button key={k} disabled={!edit || !!busy} className={t.consent === k ? "on" : ""} onClick={() => save({ consent: k })}>{l}</button>)}</div></div>
          <div className="sxrow"><span>Personalized pages</span><div className="chips">{([[true, "On"], [false, "Off"]] as const).map(([k, l]) => <button key={l} disabled={!edit || !!busy} className={t.personalize === k ? "on" : ""} onClick={() => save({ personalize: k })}>{l}</button>)}</div></div>
        </div>
      </Section>

      <Section title="Last 7 days">
        <div className="formbox">
          <div className="sxrow"><span>Page views</span><b>{v.stats.views7d}</b></div>
          <div className="sxrow"><span title="Visits that came with an account link">From target accounts</span><b>{v.stats.accountViews7d}</b></div>
          <div className="sxrow"><span title="Counted without cookies; the same visitor on two days counts twice">Visitors</span><b>{v.stats.visitors7d}</b></div>
        </div>
      </Section>

      <Section title="Personalized pages · optional" action={<CopyBtn text={SLOTS} />}>
        <div className="small dim" style={{ marginBottom: 8 }}>Only for pages that change per account. Mark the parts that may change; unmarked parts are never touched.</div>
        <pre className="abmcode" style={{ whiteSpace: "pre-wrap", margin: 0 }}>{SLOTS}</pre>
      </Section>

      <Section title="Account links">
        <div className="formbox">
          <div className="row" style={{ gap: 8 }}>
            <select className="input" aria-label="Account" value={acc} onChange={(e) => { setAcc(e.target.value); setLink(""); }} style={{ flex: 1, minWidth: 0 }}>
              <option value="">Pick an account</option>
              {targets.map((a) => <option key={a.id} value={a.id}>{a.name} · T{a.tier}</option>)}
            </select>
            <button className="btn small" disabled={!acc || !edit} onClick={() => makeLink()}>Get link</button>
          </div>
          {link && <div className="row" style={{ gap: 8 }}><code className="abmcode" style={{ flex: 1, minWidth: 0, wordBreak: "break-all" }}>{link}</code><CopyBtn text={link} /><button className="btn ghost small" title="Old links stop working" onClick={() => makeLink(true)}>Revoke link</button></div>}
          <span className="tiny dim">Use in emails and ads · that visitor sees the account&apos;s page</span>
        </div>
      </Section>

      <LiveProviders />
    </div>
  );
}
