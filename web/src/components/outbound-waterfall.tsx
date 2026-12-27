"use client";
// Outbound › Settings › Email finding. Automatic, or the customer's own order of named data providers: move up
// or down, switch on or off. Plus the verifier, the catch-all check, role and free-mail filters, re-check age and the most
// one contact may cost. Prices in credits per 100, found rates measured across all users.
import { useEffect, useState } from "react";
import { post } from "@/components/outbound-agent";
import { Icon } from "@/components/icons";
import { CentsInput, ProviderList, Checks, type Prefs as WPrefs, type Provs } from "@/components/outbound-columns";
import { cents } from "@/lib/money";

type Finder = { key: string; name: string; credits_per_100: number; found_rate: number; needs: "name" | "linkedin" | "either" };
type Verifier = { key: string; name: string; credits_per_100: number; note: string | null };
type Prefs = { mode: "automatic" | "custom"; finders: { key: string; on: boolean }[]; verifier: string; catch_all: boolean; drop_role: boolean; drop_free: boolean; recheck_days: number; cap_usd: number };
type Data = { prefs: Prefs; finders: Finder[]; verifiers: Verifier[]; catch_all: { name: string; credits_per_100: number }; cap_credits: number; as_of: string };

const NEEDS: Record<Finder["needs"], [string, string]> = {
  linkedin: ["LinkedIn link", "Only works when the contact has a LinkedIn link"],
  name: ["Name + domain", "Works from the contact's name and company domain"],
  either: ["Either", "Works from a LinkedIn link or a name + domain"],
};

export function EmailFinding({ agent = "outbound" }: { agent?: "outbound" | "abm" } = {}) {
  const [d, setD] = useState<Data | null>(null);
  const [p, setP] = useState<Prefs | null>(null);
  const [cap, setCap] = useState(0);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  useEffect(() => { fetch(`/api/outbound/waterfall?agent=${agent}`, { cache: "no-store" }).then((r) => r.json()).then((j: Data) => { setD(j); setP(j.prefs); setCap(j.cap_credits); }); }, [agent]);
  if (!d || !p) return <div className="small dim">Loading…</div>;
  const by = new Map(d.finders.map((f) => [f.key, f]));
  const set = (patch: Partial<Prefs>) => { setP({ ...p, ...patch }); setMsg(null); };
  const move = (i: number, dir: -1 | 1) => {
    const j = i + dir; if (j < 0 || j >= p.finders.length) return;
    const list = [...p.finders]; [list[i], list[j]] = [list[j]!, list[i]!]; set({ finders: list });
  };
  const toggle = (i: number) => set({ finders: p.finders.map((f, k) => (k === i ? { ...f, on: !f.on } : f)) });
  const onCount = p.finders.filter((f) => f.on).length;
  async function save() {
    setBusy(true);
    const { ok, j } = await post("/api/outbound/waterfall", { agent, prefs: p, cap_credits: cap });
    setBusy(false);
    if (!ok) { setMsg({ text: j.error ?? "Didn't save", bad: true }); return; }
    setP(j.prefs); setCap(j.cap_credits); setMsg({ text: "Saved. New searches use it; emails already found stay." });
  }
  const verifier = d.verifiers.find((v) => v.key === p.verifier);
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="card col" style={{ gap: 12 }}>
        <div className="spread">
          <strong>Order</strong>
          <div className="chips">
            <button className={p.mode === "automatic" ? "on" : ""} onClick={() => set({ mode: "automatic" })} title="We pick the order for every search: cheapest per email found first, across all the providers below">Automatic</button>
            <button className={p.mode === "custom" ? "on" : ""} onClick={() => set({ mode: "custom" })} title="Providers are tried in your order, top first, until one finds the email">My order</button>
          </div>
        </div>
        {p.mode === "automatic"
          ? <span className="small dim">Cheapest per email found first, across {d.finders.length} providers. Each email shows who found it.</span>
          : <div className="tcard"><table className="dt">
              <thead><tr><th style={{ width: 64 }} /><th>Provider</th><th title="What the provider needs from the contact">Needs</th><th style={{ textAlign: "right" }} title={`For 100 emails found. Searches that find nothing are free. Prices as of ${d.as_of}`}>Per 100 found</th><th style={{ textAlign: "right" }} title="Share of searches where this provider found an email, measured across all users">Found</th><th style={{ width: 70 }} /></tr></thead>
              <tbody>{p.finders.map((f, i) => { const x = by.get(f.key); if (!x) return null; return (
                <tr key={f.key} className={f.on ? undefined : "dim"}>
                  <td className="nowrap">
                    <button className="btn ghost small" aria-label={`Move ${x.name} up`} disabled={i === 0} onClick={() => move(i, -1)}><span style={{ display: "inline-flex", transform: "rotate(-90deg)" }}><Icon name="chevron" size={12} /></span></button>
                    <button className="btn ghost small" aria-label={`Move ${x.name} down`} disabled={i === p.finders.length - 1} onClick={() => move(i, 1)}><span style={{ display: "inline-flex", transform: "rotate(90deg)" }}><Icon name="chevron" size={12} /></span></button>
                  </td>
                  <td><span className="mono small dim" style={{ marginRight: 8 }}>{f.on ? p.finders.slice(0, i + 1).filter((y) => y.on).length : "–"}</span>{x.name}</td>
                  <td className="small dim" title={NEEDS[x.needs][1]}>{NEEDS[x.needs][0]}</td>
                  <td className="mono" style={{ textAlign: "right" }}>{cents(x.credits_per_100)}</td>
                  <td className="mono" style={{ textAlign: "right" }}>{Math.round(x.found_rate * 100)}%</td>
                  <td style={{ textAlign: "right" }}><label className="row small" style={{ gap: 6, justifyContent: "flex-end" }} title={f.on ? `Switch ${x.name} off` : `Switch ${x.name} on`}><input type="checkbox" checked={f.on} onChange={() => toggle(i)} />{f.on ? "On" : "Off"}</label></td>
                </tr>); })}</tbody>
            </table></div>}
        {p.mode === "custom" && <span className="small dim">{onCount} of {p.finders.length} on · tried top first until one finds the email</span>}
      </div>

      <div className="card col" style={{ gap: 12 }}>
        <strong>Checks</strong>
        <label className="spread" title="Every email found is checked before it can be sent">
          <span>Verify with</span>
          <select className="input ob-select" aria-label="Verifier" style={{ width: "auto", minWidth: 320 }} value={p.verifier} onChange={(e) => set({ verifier: e.target.value })}>
            {d.verifiers.map((v) => <option key={v.key} value={v.key}>{v.name} · {cents(v.credits_per_100)}/100{v.note ? ` · ${v.note}` : ""}</option>)}
          </select>
        </label>
        <label className="row" style={{ gap: 8 }} title={`Some companies accept mail for any address, so a normal check can't confirm the person. ${d.catch_all.name} checks those a second way; confirmed ones are kept, the rest left out.`}>
          <input type="checkbox" checked={p.catch_all} onChange={(e) => set({ catch_all: e.target.checked })} />Double-check unsure emails <span className="small dim">· {d.catch_all.name} · {cents(d.catch_all.credits_per_100)}/100</span>
        </label>
        <label className="row" style={{ gap: 8 }} title="info@, sales@, support@ and similar shared inboxes">
          <input type="checkbox" checked={p.drop_role} onChange={(e) => set({ drop_role: e.target.checked })} />Skip info@ and sales@
        </label>
        <label className="row" style={{ gap: 8 }} title="gmail.com, outlook.com and other free mail">
          <input type="checkbox" checked={p.drop_free} onChange={(e) => set({ drop_free: e.target.checked })} />Skip Gmail and Yahoo
        </label>
        <label className="spread" title="People change jobs. An email checked longer ago than this is checked again just before it's sent">
          <span>Check again before sending if older than</span>
          <span className="row" style={{ gap: 6 }}><input className="input" type="number" min={1} max={365} style={{ width: 72 }} aria-label="Days" value={p.recheck_days} onChange={(e) => set({ recheck_days: Number(e.target.value) })} /><span style={{ width: 48 }}>days</span></span>
        </label>
        <label className="spread" title="The most one contact's email search may use, finding and checks together. The search stops there">
          <span>Most per contact</span>
          <span className="row" style={{ gap: 6 }}><CentsInput cents={cap} onCents={(n) => { setCap(n); setMsg(null); }} label="Most per contact" /></span>
        </label>
        {verifier && <span className="small dim">Checked by {verifier.name}{p.catch_all ? `, unsure ones by ${d.catch_all.name}` : ""}</span>}
      </div>

      <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}>
        {msg && <span className={`small ${msg.bad ? "bad" : "dim"}`}>{msg.text}</span>}
        <button className="btn primary" disabled={busy} onClick={save}>{busy ? "Saving…" : "Save email finding"}</button>
      </div>
    </div>
  );
}

// ---- Settings › Data providers: the default order for every waterfall type ---------------------------------------
const TYPES: [string, string][] = [["email", "Work email"], ["phone", "Mobile phone"], ["personal_email", "Personal email"], ["linkedin", "LinkedIn URL"], ["domain", "Domain"], ["company", "Company details"]];

export function DataProviders({ agent = "outbound" }: { agent?: "outbound" | "abm" }) {
  const [t, setT] = useState("email");
  const [n, setN] = useState(0);   // remount after "Copy from Outbound"
  const [copied, setCopied] = useState<string | null>(null);
  async function copy() { const { ok, j } = await post("/api/outbound/waterfall", { agent: "abm", copy: "outbound" }); setCopied(ok ? "Copied Outbound's order for every type." : j.error ?? "Didn't copy"); setN(n + 1); }
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="spread" style={{ flexWrap: "wrap", gap: 8 }}>
        <div className="chips" role="tablist" aria-label="Waterfall type">{TYPES.map(([k, l]) => <button key={k} className={t === k ? "on" : ""} onClick={() => setT(k)}>{l}</button>)}</div>
        {agent === "abm" && <span className="row" style={{ gap: 8 }}>{copied && <span className="small" style={{ color: "var(--ok)" }}>{copied}</span>}<button className="btn small" onClick={copy} title="ABM keeps its own order; this copies Outbound's for every type">Copy from Outbound</button></span>}
      </div>
      <span className="small dim">{agent === "abm" ? "ABM's own order, separate from Outbound's. " : ""}New columns start from this order; any column can set its own.</span>
      {t === "email" ? <EmailFinding key={`e${n}`} agent={agent} /> : <TypedProviders key={`${t}${n}`} type={t} agent={agent} />}
    </div>
  );
}

function TypedProviders({ type, agent }: { type: string; agent: "outbound" | "abm" }) {
  const [d, setD] = useState<(Provs & { as_of: string }) | null>(null);
  const [p, setP] = useState<WPrefs | null>(null);
  const [cap, setCap] = useState(1);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  useEffect(() => { fetch(`/api/outbound/waterfall?type=${type}&agent=${agent}`, { cache: "no-store" }).then((r) => r.json()).then((j) => { setD(j); setP(j.workspace); setCap(j.cap_credits); }); }, [type, agent]);
  if (!d || !p) return <div className="small dim">Loading…</div>;
  async function save() {
    setBusy(true);
    const { ok, j } = await post("/api/outbound/waterfall", { type, agent, prefs: p, cap_credits: cap });
    setBusy(false);
    if (!ok) { setMsg({ text: j.error ?? "Didn't save", bad: true }); return; }
    setP(j.prefs); setCap(j.cap_credits); setMsg({ text: "Saved. New searches use it; values already found stay." });
  }
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="card col" style={{ gap: 12 }}>
        <ProviderList p={p} finders={d.finders} set={(x) => { setP({ ...p, ...x }); setMsg(null); }} />
        <span className="tiny dim">Price per 100 found; searches that find nothing are free unless marked. Found rates across all users, as of {d.as_of}.</span>
      </div>
      <div className="card col" style={{ gap: 12 }}>
        <strong>{d.checks?.length ? "Checks" : "Rules"}</strong>
        <Checks p={p} set={(x) => { setP({ ...p, ...x }); setMsg(null); }} prov={d} cap={cap} setCap={(n) => { setCap(n); setMsg(null); }} />
      </div>
      <div className="row" style={{ gap: 12 }}><button className="btn primary" disabled={busy} onClick={save}>{busy ? "Saving…" : "Save order"}</button>{msg && <span className="small" style={{ color: msg.bad ? "var(--bad)" : "var(--ok)" }}>{msg.text}</span>}</div>
    </div>
  );
}

