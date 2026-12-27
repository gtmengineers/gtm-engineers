"use client";
import { everyVisible } from "@/lib/poll";
// Personalized pages, live: versions by scope (tier 1 accounts, industries, tiers), the draft from the customer's own
// AI, the case study from Brain (never written), the logo strip from their customers, a side-by-side preview (your
// page vs this audience's), approve → live through the tag. The demo screen is page.tsx.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { Empty, ErrorLine, List, PageHeader, Row, Section, Skel, SkelTable, Status, Working } from "@/components/ui";
import { Modal } from "@/components/shell";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { agoLabel } from "@/lib/abm";
import { VersionVisits } from "@/components/account-assets-slot";
import { UsedFacts } from "@/components/used-facts";

type Scope = "tier" | "industry" | "account";
type Swaps = { h1?: string; sub?: string; logos?: { name: string }[]; case?: { title: string; quote: string; link?: string } | null; cta?: { text: string; href?: string } };
type Flag = { level: "red" | "amber"; text: string };
type Version = { id: string; scope: Scope; value: string; path: string; label: string; swaps: Swaps; proofId: string | null; status: "draft" | "approved" | "live" | "paused"; drafting: "writing" | "waiting_ai" | "failed" | null; draftError: string | null; competitorOk: boolean; flags: Flag[]; views: number; updatedAt: string; facts?: string[] };
type List_ = { versions: Version[]; entityOf?: Record<string, string>; choices: { accounts: { id: string; name: string; industry: string }[]; industries: string[] }; proof: { id: string; fact: string; type: string }[]; tagSeen: boolean; site: string; hasProof: boolean };

const SCOPE: Record<Scope, string> = { account: "Tier 1 · per account", industry: "By industry", tier: "By tier" };
const STATE: Record<Version["status"], ["good" | "warn" | "acc" | "mute", string]> = { live: ["good", "Live"], approved: ["acc", "Approved · waits for the tag"], draft: ["warn", "Needs you"], paused: ["mute", "Paused"] };

async function api<T>(path: string, body?: unknown, method = "POST"): Promise<T> {
  const r = await fetch(path, body === undefined && method === "POST" ? { cache: "no-store" } : { method, headers: { "content-type": "application/json" }, body: body === undefined ? undefined : JSON.stringify(body) });
  const j = r.status === 204 ? {} : await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? "That didn't work. Try again.");
  return j as T;
}

export function PagesLive() {
  const qs = useSearchParams(); const router = useRouter();
  const [d, setD] = useState<List_ | null>(null); const [err, setErr] = useState(""); const [adding, setAdding] = useState(false);
  const load = useCallback(() => { api<List_>("/api/abm/pages").then((x) => { setD(x); setErr(""); }).catch((e) => setErr(e.message)); }, []);
  useEffect(load, [load]);
  const writing = d?.versions.some((x) => x.drafting === "writing");
  useEffect(() => { if (!writing) return; return everyVisible(load, 3000); }, [writing, load]);
  if (err && !d) return <div><PageHeader title="Pages" /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!d) return <div className="col" style={{ gap: 16 }}><Skel w={240} h={28} /><SkelTable rows={4} cols={3} /></div>;
  const v = d.versions.find((x) => x.id === qs.get("v")) ?? d.versions.find((x) => x.status === "draft" && !x.drafting) ?? d.versions[0];
  const site = d.site || "your site";
  const put = (x: Version) => setD({ ...d, versions: d.versions.map((y) => (y.id === x.id ? x : y)) });
  return (
    <div>
      <PageHeader title="Pages" sub={`${d.versions.filter((x) => x.status === "live").length} live on ${site} via the tag · same URL, default for everyone else`}
        actions={<button className="btn" onClick={() => setAdding(true)}>New version</button>} />
      {err && <ErrorLine>{err}</ErrorLine>}
      {!d.tagSeen && <div className="flag amber small" style={{ marginBottom: 12 }}><span>The tag isn&apos;t on {site} yet, so approved pages wait.</span><Link className="btn small" href="/connections/website">Install the tag</Link></div>}
      {!d.hasProof && <div className="flag amber small" style={{ marginBottom: 12 }}><span>No customer results in Brain yet, so pages can&apos;t be approved.</span><Link className="btn small" href="/company/brain">Add a result</Link></div>}
      {!v ? <Empty icon="file" title="No versions yet" text="One per tier or industry, and one per tier 1 account." action={<button className="btn primary" onClick={() => setAdding(true)}>New version</button>} /> : (
        <div className="abmpg">
          <div className="col" style={{ gap: 0, minWidth: 0 }}>
            {(["account", "industry", "tier"] as const).map((sc) => { const list = d.versions.filter((x) => x.scope === sc); return list.length ? (
              <Section key={sc} title={SCOPE[sc]}>
                <List>{list.map((x) => { const [tone, label] = x.drafting === "writing" ? ["acc", "Your AI is writing"] as const : x.drafting === "waiting_ai" ? ["mute", "Waits for your AI"] as const : STATE[x.status]; return (
                  <div key={x.id} className={`abmsel${x.id === v.id ? " on" : ""}`}><Row onClick={() => router.replace(`/outbound/pages?v=${x.id}`)} title={x.label}
                    meta={<span><Status tone={tone}>{label}</Status><span className="dim"> · {x.path === "*" ? "every page" : x.path}{x.views ? ` · ${x.views} views` : ""}</span></span>} /></div>); })}</List>
              </Section>) : null; })}
          </div>
          <Editor key={v.id} v={v} d={d} site={site} onChange={put} onError={setErr} onGone={() => { router.replace("/outbound/pages"); load(); }} />
        </div>
      )}
      {adding && <NewVersion d={d} onClose={() => setAdding(false)} onMade={(x) => { setAdding(false); setD({ ...d, versions: [...d.versions, x] }); router.replace(`/outbound/pages?v=${x.id}`); }} />}
    </div>
  );
}

function Editor({ v, d, site, onChange, onError, onGone }: { v: Version; d: List_; site: string; onChange: (v: Version) => void; onError: (e: string) => void; onGone: () => void }) {
  const s = useStore(); const mayEdit = can(s, "abm", "edit"); const mayApprove = can(s, "abm", "approve");
  const [h1, setH1] = useState(v.swaps.h1 ?? ""); const [sub, setSub] = useState(v.swaps.sub ?? ""); const [cta, setCta] = useState(v.swaps.cta?.text ?? "");
  const [href, setHref] = useState(v.swaps.cta?.href ?? ""); const [link, setLink] = useState(v.swaps.case?.link ?? ""); const [path, setPath] = useState(v.path);
  const [busy, setBusy] = useState("");
  useEffect(() => { setH1(v.swaps.h1 ?? ""); setSub(v.swaps.sub ?? ""); setCta(v.swaps.cta?.text ?? ""); setHref(v.swaps.cta?.href ?? ""); setLink(v.swaps.case?.link ?? ""); setPath(v.path); }, [v]);
  const act = async (action: string, extra: Record<string, unknown> = {}) => {
    setBusy(action); onError("");
    try { onChange(await api<Version>(`/api/abm/pages/${v.id}`, { action, ...extra })); } catch (e) { onError((e as Error).message); } finally { setBusy(""); }
  };
  const edit = (patch: Record<string, unknown>) => act("edit", patch);
  const del = async () => { try { await api(`/api/abm/pages/${v.id}`, undefined, "DELETE"); onGone(); } catch (e) { onError((e as Error).message); } };
  const red = v.flags.filter((f) => f.level === "red"); const amber = v.flags.filter((f) => f.level === "amber");
  const competitor = red.find((f) => /needs your yes/.test(f.text));
  const busyAi = v.drafting === "writing";
  return (
    <div className="col" style={{ gap: 16, minWidth: 0 }}>
      <div className="card" style={{ padding: 16 }}>
        <div className="spread" style={{ marginBottom: 12 }}>
          <span className="row" style={{ gap: 8 }}><b>{v.label}</b><span className="small dim">· {agoLabel(v.updatedAt)}</span>{v.scope === "account" && d.entityOf?.[v.value] && <Link className="small" href={`/outbound/accounts/${d.entityOf[v.value]}?tab=assets`}>Open account</Link>}</span>
          <span className="row" style={{ gap: 8 }}>
            {(v.status === "live" || v.status === "approved" || v.status === "paused") && <button className="btn ghost small" disabled={!mayEdit || !!busy} onClick={() => act(v.status === "paused" ? "resume" : "pause")}>{v.status === "paused" ? "Turn on page" : "Pause page"}</button>}
            {v.status === "draft" && !v.drafting && <button className="btn primary" disabled={!mayApprove || red.length > 0 || !!busy}
              title={!mayApprove ? "You can edit here but not approve. Ask an owner or admin." : red[0]?.text ?? (d.tagSeen ? "Shows to this audience on your page" : "Goes live once the tag is seen")} onClick={() => act("approve")}>Approve page</button>}
            {v.status === "live" && <Status tone="good">Live on {site} via the tag</Status>}
          </span>
        </div>
        {busyAi ? <Working>Your AI is writing it</Working> : v.drafting === "waiting_ai" ? (
          <div className="row" style={{ gap: 8 }}><span className="small dim">{v.draftError}</span><Link className="btn small" href="/settings#your-ai">Connect your AI</Link><button className="btn small" disabled={!mayEdit} onClick={() => act("redraft")}>Draft again</button></div>
        ) : (
          <div className="col" style={{ gap: 12 }}>
            {v.drafting === "failed" && <div className="row" style={{ gap: 8 }}><span className="small dim">{v.draftError}</span><button className="btn small" disabled={!mayEdit} onClick={() => act("redraft")}>Draft again</button></div>}
            <label className="prfield"><span>Headline (h1)</span><input className="input" aria-label="Headline" disabled={!mayEdit} value={h1} onChange={(e) => setH1(e.target.value)} onBlur={() => h1 !== (v.swaps.h1 ?? "") && edit({ h1 })} /></label>
            <UsedFacts ids={v.facts} down />
            <label className="prfield"><span>Line under it (sub)</span><input className="input" aria-label="Line under it" disabled={!mayEdit} value={sub} onChange={(e) => setSub(e.target.value)} onBlur={() => sub !== (v.swaps.sub ?? "") && edit({ sub })} /></label>
            <div className="prfield"><span title="Your customers in the same industry">Logo strip (logos)</span><div className="row" style={{ gap: 6 }}>{v.swaps.logos?.length ? v.swaps.logos.map((l) => <span key={l.name} className="tag mute">{l.name}</span>) : <span className="small dim">No customers marked in your records yet</span>}</div></div>
            <div className="prfield"><span>Case study (case) <Link href="/company/brain" className="small">From Brain</Link></span>
              {d.proof.length ? <select className="input" aria-label="Customer result" disabled={!mayEdit} value={v.proofId ?? ""} onChange={(e) => edit({ proofId: e.target.value })}>
                {!v.proofId && <option value="">Pick a customer result</option>}
                {d.proof.map((p) => <option key={p.id} value={p.id}>{p.fact.slice(0, 110)}</option>)}
              </select> : <div className="flag red small"><span>Needs a real customer result · add one in Brain</span></div>}
              <input className="input" aria-label="Case study link" disabled={!mayEdit || !v.swaps.case} placeholder="Link to the story (optional)" value={link} onChange={(e) => setLink(e.target.value)} onBlur={() => link !== (v.swaps.case?.link ?? "") && edit({ caseLink: link })} />
            </div>
            <div className="row" style={{ gap: 8 }}>
              <label className="prfield" style={{ flex: 1 }}><span>Button (cta)</span><input className="input" aria-label="Button" disabled={!mayEdit} value={cta} onChange={(e) => setCta(e.target.value)} onBlur={() => cta !== (v.swaps.cta?.text ?? "") && edit({ ctaText: cta })} /></label>
              <label className="prfield" style={{ flex: 1 }}><span>Button link</span><input className="input" aria-label="Button link" disabled={!mayEdit} placeholder="Keep your page's link" value={href} onChange={(e) => setHref(e.target.value)} onBlur={() => href !== (v.swaps.cta?.href ?? "") && edit({ ctaHref: href })} /></label>
            </div>
            <label className="prfield"><span title="* = every page that has the marked slots">Page</span><input className="input" aria-label="Page" disabled={!mayEdit} value={path} onChange={(e) => setPath(e.target.value)} onBlur={() => path !== v.path && edit({ path })} /></label>
            {(red.length > 0 || amber.length > 0) && <div className="col" style={{ gap: 4 }}>
              {red.map((f) => <div key={f.text} className="flag red small"><span>{f.text}</span>{competitor === f && mayApprove && <button className="btn small" onClick={() => edit({ competitorOk: true })}>Yes, name it</button>}</div>)}
              {amber.map((f) => <div key={f.text} className="flag amber small"><span>{f.text}</span></div>)}
            </div>}
            <div className="row" style={{ justifyContent: "space-between" }}>
              <button className="btn ghost small" disabled={!mayEdit || !!busy} onClick={() => act("redraft")}>Draft again</button>
              <button className="btn ghost small danger" disabled={!mayEdit} onClick={del}>Delete version</button>
            </div>
          </div>
        )}
      </div>
      <div className="abmprev">
        <div><div className="small dim">Your page · everyone else</div><Hero site={site} /></div>
        <div><div className="small dim">Personalized · {v.label}</div><Hero site={site} s={v.swaps} /></div>
      </div>
      {v.status === "live" && <Section title="Visits by person"><VersionVisits id={v.id} /></Section>}
    </div>
  );
}

function Hero({ site, s }: { site: string; s?: Swaps }) {
  const on = !!s; const dflt = (k: string) => <span className="dim">your {k}</span>;
  return (
    <div className={`abmhero${on ? " on" : ""}`} aria-label="Preview">
      <div className="abmbar"><i /><i /><i /><span>{site}</span></div>
      <div className="abmbody">
        <h3 className={on && s?.h1 ? "abmslot" : ""}>{s?.h1 || dflt("headline")}</h3>
        <p className={on && s?.sub ? "abmslot" : ""}>{s?.sub || dflt("line under it")}</p>
        <span className={`abmcta${on && s?.cta?.text ? " abmslot" : ""}`}>{s?.cta?.text || "Your button"}</span>
        <div className={`abmlogos${on && s?.logos?.length ? " abmslot" : ""}`}>{s?.logos?.length ? s.logos.map((l) => <span key={l.name}>{l.name}</span>) : dflt("logos")}</div>
        {s?.case ? <div className="abmcase abmslot"><b>{s.case.title}</b> {s.case.quote}</div> : <div className="abmcase">{dflt("case study")}</div>}
      </div>
    </div>
  );
}

function NewVersion({ d, onClose, onMade }: { d: List_; onClose: () => void; onMade: (v: Version) => void }) {
  const has = (sc: Scope, val: string) => d.versions.some((x) => x.scope === sc && x.value.toLowerCase() === val.toLowerCase() && x.path === "*");
  const opts: [Scope, string, string][] = [
    ...d.choices.accounts.filter((a) => !has("account", a.id)).map((a) => ["account", a.id, a.name] as [Scope, string, string]),
    ...d.choices.industries.filter((i) => !has("industry", i)).map((i) => ["industry", i, i] as [Scope, string, string]),
    ...(["1", "2", "3"] as const).filter((t) => !has("tier", t)).map((t) => ["tier", t, `All tier ${t}`] as [Scope, string, string]),
  ];
  const [pick, setPick] = useState(opts[0] ? `${opts[0][0]}|${opts[0][1]}` : ""); const [path, setPath] = useState("*");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const o = opts.find((x) => `${x[0]}|${x[1]}` === pick);
  const go = async () => {
    if (!o) return; setBusy(true); setErr("");
    try { onMade(await api<Version>("/api/abm/pages", { scope: o[0], value: o[1], path })); } catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>New version</h2>
      {opts.length ? <>
        <label className="prfield"><span>For</span><select className="input" aria-label="For" value={pick} onChange={(e) => setPick(e.target.value)}>
          {(["account", "industry", "tier"] as const).map((sc) => { const l = opts.filter((x) => x[0] === sc); return l.length ? <optgroup key={sc} label={SCOPE[sc]}>{l.map((x) => <option key={x[1]} value={`${x[0]}|${x[1]}`}>{x[2]}</option>)}</optgroup> : null; })}
        </select></label>
        <label className="prfield"><span title="* = every page with the marked slots">Page</span><input className="input" aria-label="Page" value={path} onChange={(e) => setPath(e.target.value)} placeholder="* or /pricing" /></label>
        {err && <ErrorLine>{err}</ErrorLine>}
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!o || busy} onClick={go}>{busy ? "Starting" : "Draft page"}</button></div>
      </> : <Empty icon="file" title="Every tier 1 account, industry and tier has a version" />}
    </Modal>
  );
}
