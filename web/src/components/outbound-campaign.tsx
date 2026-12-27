"use client";
// Review's two human reviews for full emails:
//  · the campaign plan per segment: the idea in one line, 2–4 variants (framework + offer + soft/hard ask), each repeated
//    part as spun versions with its checks, 5 sample emails for real people; Approve plan / Ask for changes
//  · each person's email: subject, email, follow-up, variant, words and failed checks; edits saved before the push
import { useEffect, useState } from "react";
import Link from "next/link";
import { post } from "@/components/outbound-agent";
import { Status } from "@/components/ui";

export type Check = { check: string; level: "flag" | "block"; text: string };
export type FullEmail = { variant: string; subject: string | null; body: string | null; followup: string | null; words: number | null; checks: Check[]; status: string; edited: boolean; facts?: string[] };
type Part = "subject" | "greeting" | "cta" | "signoff" | "ps" | "optout" | "followup";
type PlanVariant = { key: string; framework: number; framework_name: string; offer: string | null; cta: "soft" | "hard"; sets: Partial<Record<Part, string>>; status: "on" | "stopped"; counts: Record<Part, number>; problems: Partial<Record<Part, string[]>>; problem_count: number; must_fix_count?: number; cta_mismatch: number };
type Sample = { row_id: string; name: string; company: string; title: string; variant: string; subject: string; body: string; followup: string; words: number };
export type PlanView = { id: string; name: string; status: "writing" | "draft" | "approved" | "on_hold" | "failed"; thesis: string; note: string | null; error: string | null; variants: PlanVariant[]; samples: Sample[]; frameworks: { id: number; name: string; ps: boolean }[] };

const PARTS: [Part, string, string][] = [
  ["subject", "Subject", "1–3 words. No numbers, emoji, “free” or “guarantee”. 5+ versions"],
  ["greeting", "Greeting", "{{first_name}} is filled before Review"],
  ["cta", "Ask", "Soft: a low-commitment question. Hard: asks for a call. 5+ versions"],
  ["signoff", "Sign-off", "Your sending tool fills in the sender's first name for each mailbox"],
  ["ps", "PS", "The P.S. proof line. Vary the whole sentence. 5+ versions"],
  ["optout", "Opt-out line", "No link. Rotate the reply word (pass, no thanks, stop). 5+ versions"],
  ["followup", "Follow-up", "Same thread, 3 days later, under 40 words, one new point. 5+ versions"],
];
const CHECK_LABEL: Record<string, string> = { length: "Length", subject: "Subject", punctuation: "Dash", placeholders: "Placeholder", spam: "Spam words", cta: "Ask", optout: "Opt-out", followup: "Follow-up", names: "Client named", similar: "Too alike", repeat: "Repeated line", writer: "Writer", data: "Missing data" };
/** Shown in Review the way the sending tool will fill it. */
export const showSender = (t: string | null) => String(t ?? "").replace(/\{\{sendingAccountFirstName\}\}/g, "‹your name›");

/** The plan's state above a segment's people. */
export function PlanBar({ plan, tableId, hasOffer, onChange }: { plan: PlanView | null; tableId: string; hasOffer: boolean; onChange: () => void }) {
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  async function make() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/review", { action: "plan_make", table_id: tableId });
    setBusy(false); if (!ok) setErr(j.error); onChange();
  }
  if (!plan) return (
    <div className="ob-planbar">
      <span className="small" title="Your Claude plans 2–4 variants and writes each person's full email: subject, email and follow-up. You approve the plan, then each email">Full emails for this segment</span>
      {hasOffer
        ? <button className="btn small primary" disabled={busy} onClick={make}>{busy ? "Starting…" : "Plan campaign"}</button>
        : <Link className="btn small" href="/outbound/settings?tab=offer" title="The plan is built on your offer and proof">Set your offer</Link>}
      {err && <span className="small bad">{err}</span>}
    </div>
  );
  if (plan.status === "writing") return <div className="ob-planbar"><Status tone="acc">Writing</Status><span className="small dim">Your Claude is writing the campaign plan and 5 sample emails</span></div>;
  if (plan.status === "on_hold") return <div className="ob-planbar"><Status tone="warn">Waiting</Status><span className="small dim">{plan.error}</span><Link className="btn small" href="/outbound/connections">Connect Claude</Link></div>;
  if (plan.status === "failed") return <div className="ob-planbar"><Status tone="bad">Didn't finish</Status><span className="small dim" title={plan.error ?? ""}>{(plan.error ?? "").slice(0, 120)}</span><button className="btn small" disabled={busy} onClick={make}>Try again</button></div>;
  return null;
}

/** First review: the campaign plan. */
export function CampaignPlan({ plan, onChange }: { plan: PlanView; onChange: () => void }) {
  const [thesis, setThesis] = useState(plan.thesis);
  const [vs, setVs] = useState(plan.variants);
  const [at, setAt] = useState(plan.variants[0]?.key ?? "A");
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  const [asking, setAsking] = useState(false);
  const [note, setNote] = useState("");
  useEffect(() => { setThesis(plan.thesis); setVs(plan.variants); setDirty(false); }, [plan]);
  const v = vs.find((x) => x.key === at) ?? vs[0];
  const edit = (patch: Partial<PlanVariant>) => { setVs(vs.map((x) => (x.key === v!.key ? { ...x, ...patch } : x))); setDirty(true); setMsg(null); };
  const problems = plan.variants.filter((x) => x.status === "on").reduce((n, x) => n + (x.must_fix_count ?? 0), 0);
  async function save() {
    setBusy("save");
    const { ok, j } = await post("/api/outbound/review", { action: "plan_save", plan_id: plan.id, thesis, variants: vs.map((x) => ({ key: x.key, framework: x.framework, cta: x.cta, sets: x.sets, status: x.status })) });
    setBusy(null);
    if (!ok) { setMsg({ text: j.error, bad: true }); return; }
    setDirty(false); setMsg({ text: j.variants.some((x: PlanVariant) => x.must_fix_count) ? "Saved · some versions still need a fix" : "Saved" }); onChange();
  }
  async function approve() {
    setBusy("approve");
    const { ok, j } = await post("/api/outbound/review", { action: "plan_approve", plan_id: plan.id });
    setBusy(null);
    if (!ok) { setMsg({ text: j.error, bad: true }); return; }
    onChange();
  }
  async function changes() {
    setBusy("changes");
    await post("/api/outbound/review", { action: "plan_changes", plan_id: plan.id, note });
    setBusy(null); setAsking(false); setNote(""); onChange();
  }
  if (!v) return null;
  const fw = plan.frameworks.find((f) => f.id === v.framework);
  return (
    <div className="card col ob-plan" style={{ gap: 16 }}>
      <div className="spread">
        <strong title="First review: the plan. Nothing is written for everyone until you approve it">Campaign plan</strong>
        <span className="small dim">{plan.variants.length} variants · {plan.samples.length} samples</span>
      </div>
      <input className="input" aria-label="The idea" title="The campaign's idea in one line" value={thesis} onChange={(e) => { setThesis(e.target.value); setDirty(true); }} />

      <div className="chips" role="tablist" aria-label="Variants">
        {vs.map((x) => (
          <button key={x.key} role="tab" aria-selected={x.key === v.key} className={x.key === v.key ? "on" : ""} title={`${x.framework_name}${x.offer ? ` · ${x.offer}` : ""} · ${x.cta} ask`} onClick={() => setAt(x.key)}>
            {x.key} · {x.framework_name.split(" + ")[0]}{x.status === "stopped" ? " · off" : ""}{x.must_fix_count ? <span className="tag bad" style={{ marginLeft: 6 }}>{x.must_fix_count}</span> : null}
          </button>
        ))}
      </div>

      <div className="row" style={{ gap: 12, flexWrap: "wrap" }}>
        <select className="input ob-select" aria-label="Framework" style={{ width: "auto", minWidth: 300 }} value={v.framework} onChange={(e) => edit({ framework: Number(e.target.value) })}>
          {plan.frameworks.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
        </select>
        <div className="chips" role="radiogroup" aria-label="Ask">
          {(["soft", "hard"] as const).map((k) => <button key={k} role="radio" aria-checked={v.cta === k} className={v.cta === k ? "on" : ""} title={k === "soft" ? "A low-commitment question: “Worth a look?” Test this first" : "Asks for a call or meeting"} onClick={() => edit({ cta: k })}>{k === "soft" ? "Soft ask" : "Hard ask"}</button>)}
        </div>
        <label className="row small" style={{ gap: 6 }} title="Off: no new people get this variant"><input type="checkbox" checked={v.status === "on"} onChange={(e) => edit({ status: e.target.checked ? "on" : "stopped" })} />On</label>
        {v.offer && <span className="small dim" title="From Your offer">{v.offer}</span>}
      </div>

      <div className="col" style={{ gap: 12 }}>
        {PARTS.filter(([p]) => p !== "ps" || fw?.ps || (v.sets.ps ?? "").trim()).map(([p, label, hover]) => {
          const bad = v.problems?.[p] ?? [];
          return (
            <div key={p} className="ob-part">
              <span className="small" title={hover}>{label} <span className="dim">· {v.counts?.[p] ?? 0} version{v.counts?.[p] === 1 ? "" : "s"}</span></span>
              <textarea className="input mono" aria-label={label} rows={p === "followup" || p === "ps" ? 3 : 2} value={v.sets[p] ?? ""} onChange={(e) => edit({ sets: { ...v.sets, [p]: e.target.value } })} />
              {!dirty && bad.length > 0 && <span className="small bad" title={bad.join("\n")}>{bad[0]}{bad.length > 1 ? ` · ${bad.length - 1} more` : ""}</span>}
              {!dirty && p === "cta" && v.cta_mismatch > 0 && <span className="small" style={{ color: "var(--wn)" }}>{v.cta_mismatch} version{v.cta_mismatch > 1 ? "s read" : " reads"} {v.cta === "soft" ? "hard" : "soft"}</span>}
            </div>
          );
        })}
      </div>

      <div className="col" style={{ gap: 8 }}>
        <span className="small" title="Real people from this segment, written the way everyone will be">Samples</span>
        <div className="ob-samples">
          {plan.samples.map((s) => (
            <div key={s.row_id} className="ob-sample">
              <div className="row small" style={{ gap: 6 }}><span className="tag mute">{s.variant}</span><b>{s.name}</b><span className="dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{s.company}</span><span className="dim" style={{ marginLeft: "auto" }}>{s.words} words</span></div>
              <div className="small"><b>{s.subject}</b></div>
              <div className="ob-body small">{showSender(s.body)}</div>
              <div className="small dim" title="Follow-up, same thread, 3 days later">↳ {s.followup}</div>
            </div>
          ))}
        </div>
      </div>

      {asking && <textarea className="input" rows={2} autoFocus aria-label="What to change" placeholder="What should change?" value={note} onChange={(e) => setNote(e.target.value)} />}
      <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}>
        {msg && <span className={`small ${msg.bad ? "bad" : "dim"}`}>{msg.text}</span>}
        {dirty
          ? <button className="btn primary" disabled={busy === "save"} onClick={save}>{busy === "save" ? "Saving…" : "Save plan"}</button>
          : <>
              {asking
                ? <button className="btn" disabled={busy === "changes"} onClick={changes}>{busy === "changes" ? "Sending…" : "Send to your Claude"}</button>
                : <button className="btn" onClick={() => setAsking(true)} title="Your Claude rewrites the plan with your note">Ask for changes</button>}
              <button className="btn primary" disabled={!!problems || busy === "approve"} title={problems ? `Fix ${problems} problem${problems > 1 ? "s" : ""} in the versions first` : "Writes everyone's email from this plan, for your review"} onClick={approve}>{busy === "approve" ? "Approving…" : "Approve plan"}</button>
            </>}
      </div>
    </div>
  );
}

/** Second review: one person's email. Click to edit; the edit is saved and checked again. */
export function EmailCell({ rowId, e, onSaved }: { rowId: string; e: FullEmail; onSaved: (x: { subject: string; body: string; followup: string; checks: Check[] }) => void }) {
  const [open, setOpen] = useState(false);
  const [d, setD] = useState({ subject: e.subject ?? "", body: e.body ?? "", followup: e.followup ?? "" });
  const [busy, setBusy] = useState(false);
  useEffect(() => { setD({ subject: e.subject ?? "", body: e.body ?? "", followup: e.followup ?? "" }); }, [e.subject, e.body, e.followup]);
  if (e.status === "writing" || e.status === "on_hold") return <span className="small dim">{e.status === "writing" ? "Writing…" : "Waiting for your Claude"}</span>;
  if (e.status === "failed") return <span className="small bad" title={e.checks.map((c) => c.text).join("\n")}>Couldn't write this one</span>;
  async function save() {
    setBusy(true);
    const { ok, j } = await post("/api/outbound/review", { action: "email_save", row_id: rowId, email: d });
    setBusy(false);
    if (ok) { onSaved({ ...d, checks: j.checks ?? [] }); setOpen(false); }
  }
  const tags = (
    <span className="row tiny" style={{ gap: 6, flexWrap: "wrap" }}>
      <span className="tag mute" title="Variant">{e.variant}</span>
      <span className="dim">{e.words} words</span>
      {e.edited && <span className="dim">edited</span>}
      {e.checks.map((c, i) => <span key={i} className={`tag ${c.level === "block" ? "bad" : "warn"}`} title={c.level === "block" ? `${c.text}. Edit before approving` : c.text}>{CHECK_LABEL[c.check] ?? c.check}</span>)}
    </span>
  );
  if (open) return (
    <div className="col" style={{ gap: 6 }}>
      <input className="input" aria-label="Subject" value={d.subject} onChange={(x) => setD({ ...d, subject: x.target.value })} />
      <textarea className="input" aria-label="Email" rows={9} value={d.body} onChange={(x) => setD({ ...d, body: x.target.value })} />
      <textarea className="input" aria-label="Follow-up" rows={2} value={d.followup} onChange={(x) => setD({ ...d, followup: x.target.value })} />
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}><button className="btn ghost small" onClick={() => setOpen(false)}>Cancel</button><button className="btn small" disabled={busy} onClick={save}>{busy ? "Checking…" : "Save email"}</button></div>
    </div>
  );
  return (
    <button className="ob-linetext ob-email" title="Edit the email" onClick={() => setOpen(true)}>
      <b>{e.subject}</b>
      <span className="ob-body">{showSender(e.body)}</span>
      <span className="dim small">↳ {e.followup}</span>
      {tags}
    </button>
  );
}
