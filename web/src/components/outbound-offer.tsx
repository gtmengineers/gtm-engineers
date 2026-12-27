"use client";
// Your offer: the cold offer and the proof library, set once, used by every campaign plan. Setup step 2 and Settings › Your offer.
import { useEffect, useState } from "react";
import { post } from "@/components/outbound-agent";
import { Icon } from "@/components/icons";

type OfferType = "asset" | "front_end" | "free_sample";
type Answers = { saturation?: "low" | "some" | "high"; demand?: "capture" | "generation"; different?: "clearly" | "somewhat" | "same"; guarantee?: boolean };
type Offer = { id?: string; icp_id?: string | null; type: OfferType; promise: string; asset_url: string | null; answers: Answers; offer_score?: number | null; market_score?: number | null; bracket?: string | null };
type Proof = { id?: string; client: string; kind: string | null; result: string; timeframe: string | null; ok_to_name: boolean };

// Offer types, each with its meaning on screen.
const TYPES: [OfferType, string, string][] = [
  ["front_end", "A free first step", "A free pilot, a free first campaign, or a small paid trial"],
  ["free_sample", "A sample of your work", "Do a small piece of the work for them and send the result"],
  ["asset", "Something to look at", "A case study, playbook or short demo video"],
];
const Q: { key: "saturation" | "demand" | "different"; label: string; opts: [string, string, string][] }[] = [
  { key: "saturation", label: "How many sales emails do your buyers already get?", opts: [["low", "Hardly any", "Few sellers reach out to them"], ["some", "A few a week", "They get pitched now and then"], ["high", "Many every day", "Their inbox is full of pitches"]] },
  { key: "demand", label: "When do they buy something like this?", opts: [["generation", "Any time", "Everyone wants more of it, like more leads or saved time"], ["capture", "Only when they need it", "Like security or hiring: they must have the problem now"]] },
  { key: "different", label: "How does your offer compare with others they see?", opts: [["clearly", "Nobody else offers this", "It stands out on its own"], ["somewhat", "Better than most", "A better version of something they know"], ["same", "Much the same", "Hard to tell apart from the rest"]] },
];

function score(type: OfferType, a: Answers) {
  if (!a.saturation || !a.demand || !a.different) return null;
  const market = { low: 8, some: 5, high: 2 }[a.saturation];
  const offer = Math.min(10, { free_sample: 3, front_end: 3, asset: 2 }[type] + { generation: 3, capture: 1 }[a.demand] + { clearly: 4, somewhat: 2, same: 0 }[a.different] + (a.guarantee ? 1 : 0));
  const t = offer + market;
  return { offer, market, bracket: t >= 15 ? "better than 1 per 750" : t >= 11 ? "1 per 750–1,500" : t >= 7 ? "1 per 1,500–3,000" : "1 per 3,000+" };
}
/** What to expect, in words, and the one change that would help most. */
function expectLine(type: OfferType, a: Answers, s: NonNullable<ReturnType<typeof score>>) {
  const per = s.bracket.startsWith("better") ? "750" : s.bracket.replace("1 per ", "");
  const tip = !a.guarantee ? "Offering money back if it doesn't work would raise this."
    : a.different !== "clearly" ? "Making the offer stand out more would raise this."
    : type === "asset" ? "A free first step usually does better than something to look at." : "";
  return { text: s.bracket.startsWith("better") ? "Expect about 1 interested reply for every 750 people or fewer you email." : `Expect about 1 interested reply for every ${per} people you email.`, tip };
}

/** Options as cards with their meaning on screen, not in a hover. */
const Choice = ({ label, value, opts, set }: { label: string; value?: string; opts: [string, string, string][]; set: (v: string) => void }) => (
  <div className="of-choices" role="radiogroup" aria-label={label}>{opts.map(([k, l, h]) => <button key={k} type="button" role="radio" aria-checked={value === k} className={`of-choice ${value === k ? "on" : ""}`} onClick={() => set(k)}><b>{l}</b><span>{h}</span></button>)}</div>
);
const Step = ({ n, label, hint, children }: { n: number; label: string; hint?: string; children: React.ReactNode }) => (
  <div className="of-step" role="group" aria-label={label}><div className="of-q"><span className="of-n">{n}</span><span className="col" style={{ gap: 2 }}><b>{label}</b>{hint && <span className="small dim">{hint}</span>}</span></div><div className="of-a">{children}</div></div>
);
const Field = ({ label, title, children }: { label: string; title?: string; children: React.ReactNode }) => <div className="ob-field" role="group" aria-label={label}><span title={title}>{label}</span>{children}</div>;

const blank: Offer = { type: "front_end", promise: "", asset_url: null, answers: {} };

export function YourOffer({ onSaved, saveLabel = "Save offer" }: { onSaved?: () => void; saveLabel?: string }) {
  const [offers, setOffers] = useState<Offer[] | null>(null);
  const [proof, setProof] = useState<Proof[]>([]);
  const [v, setV] = useState<Offer>(blank);
  const [ideas, setIdeas] = useState<string[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  const [icps, setIcps] = useState<{ id: string; name: string; archived: boolean }[]>([]);
  useEffect(() => { fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => setIcps((j?.icps ?? []).filter((x: any) => !x.archived))).catch(() => {}); }, []);
  const load = async () => {
    const j = await fetch("/api/outbound/offer", { cache: "no-store" }).then((r) => r.json());
    setOffers(j.offers ?? []); setProof(j.proof ?? []);
    return j;
  };
  useEffect(() => { load().then((j) => { if (j.offers?.[0]) setV(j.offers[0]); }); }, []);
  if (!offers) return <div className="small dim">Loading…</div>;
  const s = score(v.type, v.answers);
  const set = (patch: Partial<Offer>) => { setV({ ...v, ...patch }); setMsg(null); };
  const ans = (patch: Partial<Answers>) => set({ answers: { ...v.answers, ...patch } });
  async function suggest() {
    setBusy("suggest");
    const { ok, j } = await post("/api/outbound/offer", { action: "suggest", type: v.type });
    setBusy(null);
    if (ok) setIdeas(j.promises ?? []); else setMsg({ text: j.error, bad: true });
  }
  async function save() {
    setBusy("save");
    const { ok, j } = await post("/api/outbound/offer", { action: "save_offer", offer: v });
    setBusy(null);
    if (!ok) { setMsg({ text: j.error, bad: true }); return; }
    setV(j.offer); await load(); setMsg({ text: "Saved" }); onSaved?.();
  }
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="card col" style={{ gap: 18 }}>
        {offers.length > 0 && (
          <div className="spread">
            <div className="chips" role="radiogroup" aria-label="Offers">
              {offers.map((o, i) => <button key={o.id} type="button" role="radio" aria-checked={v.id === o.id} className={v.id === o.id ? "on" : ""} title={o.promise} onClick={() => { setV(o); setIdeas([]); setMsg(null); }}>Offer {i + 1}</button>)}
              <button type="button" className={!v.id ? "on" : ""} onClick={() => { setV(blank); setIdeas([]); setMsg(null); }} title="Test a second offer against the first">+ New</button>
            </div>
          </div>
        )}
        {icps.length > 1 && <Field label="Who this offer is for" title="Which ICP this offer is for"><select className="input ob-select" aria-label="ICP" value={v.icp_id ?? ""} onChange={(e) => set({ icp_id: e.target.value || null })}><option value="">Any ICP</option>{icps.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></Field>}
        <div className="col" style={{ gap: 2 }}><b style={{ fontSize: "var(--t-lg)" }}>What will you offer the people you email?</b><span className="small dim">The first thing they can say yes to. Every email leads to it.</span></div>
        <Step n={1} label="What kind of offer?">
          <Choice label="Kind of offer" value={v.type} opts={TYPES} set={(t) => set({ type: t as OfferType })} />
        </Step>
        <Step n={2} label="Say it in one line" hint="What they get, in their words. Your Claude can write it from what you sell.">
          <div className="col" style={{ gap: 8 }}>
            <button className="btn" style={{ alignSelf: "flex-start" }} disabled={busy === "suggest"} onClick={suggest}><Icon name="sparkles" size={13} />{busy === "suggest" ? "Writing…" : ideas.length ? "Write 3 more" : "Write 3 for me"}</button>
            {ideas.length > 0 && <div className="col" style={{ gap: 6 }}>{ideas.map((x) => <button key={x} type="button" className={`of-idea ${v.promise === x ? "on" : ""}`} aria-pressed={v.promise === x} onClick={() => set({ promise: x })}><span>{x}</span><span className="small">{v.promise === x ? "Chosen" : "Use this"}</span></button>)}</div>}
            <input className="input" aria-label="Your offer in one line" placeholder="Or write your own, e.g. “A free first campaign to 200 of your buyers”" value={v.promise} onChange={(e) => set({ promise: e.target.value })} />
            {(v.type === "asset" || v.asset_url) && <input className="input" aria-label="Link to it" placeholder="Link to the case study, playbook or video (https://…)" value={v.asset_url ?? ""} onChange={(e) => set({ asset_url: e.target.value })} />}
          </div>
        </Step>
        {Q.map((x, k) => <Step key={x.key} n={3 + k} label={x.label}><Choice label={x.label} value={v.answers[x.key]} opts={x.opts} set={(c) => ans({ [x.key]: c } as Partial<Answers>)} /></Step>)}
        <Step n={6} label="Will you give their money back if it doesn't work?">
          <Choice label="Money back" value={v.answers.guarantee ? "yes" : v.answers.guarantee === false ? "no" : undefined} opts={[["yes", "Yes", "They only pay if it works"], ["no", "No", "No guarantee"]]} set={(c) => ans({ guarantee: c === "yes" })} />
        </Step>
        <div className="of-foot">
          {s ? (() => { const e = expectLine(v.type, v.answers, s); return <div className="col" style={{ gap: 2 }}><b className="small">{e.text}</b>{e.tip && <span className="small dim">{e.tip}</span>}</div>; })()
            : <span className="small dim">Answer the questions to see how many replies to expect.</span>}
          <span className="row" style={{ gap: 12 }}>
            {msg && <span className={`small ${msg.bad ? "bad" : "dim"}`}>{msg.text}</span>}
            {!msg && !v.promise.trim() && <span className="small dim">Add your offer in step 2 first</span>}
            <button className="btn primary" disabled={busy === "save" || !v.promise.trim()} onClick={save}>{busy === "save" ? "Saving…" : saveLabel}</button>
          </span>
        </div>
      </div>
      <ProofLibrary proof={proof} reload={load} />
    </div>
  );
}

function ProofLibrary({ proof, reload }: { proof: Proof[]; reload: () => Promise<any> }) {
  const [n, setN] = useState<Proof>({ client: "", kind: "", result: "", timeframe: "", ok_to_name: false });
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  async function add() {
    setBusy(true);
    const { ok, j } = await post("/api/outbound/offer", { action: "save_proof", proof: n });
    setBusy(false);
    if (!ok) { setErr(j.error); return; }
    setN({ client: "", kind: "", result: "", timeframe: "", ok_to_name: false }); setErr(null); reload();
  }
  async function toggle(p: Proof) { await post("/api/outbound/offer", { action: "save_proof", proof: { ...p, ok_to_name: !p.ok_to_name } }).then(({ ok, j }) => !ok && setErr(j.error)); reload(); }
  async function remove(p: Proof) { await post("/api/outbound/offer", { action: "delete_proof", id: p.id }); reload(); }
  const can = !!n.client.trim() && !!n.result.trim();
  return (
    <div className="card col" style={{ gap: 14 }}>
      <div className="col" style={{ gap: 2 }}><b style={{ fontSize: "var(--t-lg)" }}>Results you can mention <span className="small dim" style={{ fontWeight: 400 }}>optional</span></b><span className="small dim">Past wins your emails can quote, like “helped a 40-person agency book 18 calls in 6 weeks”.</span></div>
      {proof.length > 0 && <div className="col" style={{ gap: 6 }}>{proof.map((p) => (
        <div key={p.id} className="of-proof">
          <span className="col" style={{ gap: 2, flex: 1, minWidth: 0 }}><b className="small">{p.client}{p.kind ? <span className="dim" style={{ fontWeight: 400 }}> · {p.kind}</span> : null}</b><span className="small">{p.result}{p.timeframe ? <span className="dim"> in {p.timeframe}</span> : null}</span></span>
          <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={p.ok_to_name} onChange={() => toggle(p)} />Use their name</label>
          <button className="btn ghost small" aria-label={`Remove ${p.client}`} onClick={() => remove(p)}><Icon name="x" size={12} /></button>
        </div>))}</div>}
      <div className="of-proofform">
        <Field label="Customer"><input className="input" placeholder="e.g. Acme" value={n.client} onChange={(e) => setN({ ...n, client: e.target.value })} /></Field>
        <Field label="What kind of company" title="Used instead of the name when you can't name them"><input className="input" placeholder="e.g. a 40-person agency" value={n.kind ?? ""} onChange={(e) => setN({ ...n, kind: e.target.value })} /></Field>
        <Field label="The result"><input className="input" placeholder="e.g. booked 18 sales calls" value={n.result} onChange={(e) => setN({ ...n, result: e.target.value })} /></Field>
        <Field label="How long it took"><input className="input" placeholder="e.g. 6 weeks" value={n.timeframe ?? ""} onChange={(e) => setN({ ...n, timeframe: e.target.value })} /></Field>
      </div>
      <div className="spread"><label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={n.ok_to_name} onChange={(e) => setN({ ...n, ok_to_name: e.target.checked })} />We can use their name in emails</label><button className="btn" disabled={busy || !can} onClick={add}>{busy ? "Adding…" : "Add result"}</button></div>
      {err && <span className="small bad">{err}</span>}
    </div>
  );
}
