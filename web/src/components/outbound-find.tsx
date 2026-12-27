"use client";
import { whenVisible } from "@/lib/poll";
// Find contacts: one box or a list in; the right person and a verified work email out. Each contact shows its search
// ("4 sources tried · verified · 3.1s"); the trace names each data provider and how sure we are of the email.
// A preview runs first and masks emails; "Save N to People" runs it for real.
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { post } from "./outbound-agent";
import { CheckChips, Empty, List, PageHeader, Row, Section, Status } from "./ui";
import { Icon } from "./icons";
import { parseCsv } from "@/lib/csv";

type R = { id: string; company: string | null; domain: string | null; name: string | null; title: string | null; linkedin: string | null; email: string | null; status: string; sources: number; ms: number; steps: { n: number; outcome: string; verify: boolean; provider?: string | null }[] };
type Res = { table_id: string; preview: boolean; done: boolean; rows: R[] };
const ROLES = ["Founder or CEO", "Head of Growth", "CMO", "VP Sales"];
const STATUS: Record<string, [string, "good" | "warn" | "bad" | "mute" | "acc"]> = { verified: ["Verified", "good"], found: ["Found, not verified", "acc"], risky: ["Risky: accepts all mail", "warn"], not_found: ["No email found", "bad"], no_person: ["No one in that role", "mute"], searching: ["Searching", "mute"] };
const mask = (e: string) => { const [u, d] = e.split("@"); return `${u![0]}${"•".repeat(Math.max(2, u!.length - 1))}@${d![0]}${"•".repeat(Math.max(3, d!.length - 5))}${d!.slice(d!.lastIndexOf("."))}`; };
const secs = (ms: number) => (ms >= 100 ? `${(ms / 1000).toFixed(1)}s` : "");
const initials = (n: string) => n.split(/\s+/).map((x) => x[0]).slice(0, 2).join("").toUpperCase();

export function FindContacts({ embedded = false }: { embedded?: boolean }) {
  // An account page's "Find people" opens here with its domain filled in (?q=).
  const [text, setText] = useState(() => (typeof window !== "undefined" ? new URLSearchParams(window.location.search).get("q") ?? "" : "")); const [roles, setRoles] = useState<string[]>(["Founder or CEO"]);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [res, setRes] = useState<Res | null>(null);
  const [table, setTable] = useState<string | null>(null); const [view, setView] = useState<"cards" | "table">("cards"); const [open, setOpen] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const lines = text.split(/\n|;/).map((l) => l.trim()).filter(Boolean).length;

  useEffect(() => {
    if (!table) return;
    let stop = false;
    const load = async () => { const r: Res = await fetch(`/api/outbound/find?table=${table}`, { cache: "no-store" }).then((x) => x.json()); if (stop) return; setRes(r); if (!r.done) setTimeout(() => { if (!stop) whenVisible(() => { if (!stop) void load(); }); }, 1500); };
    load(); return () => { stop = true; };
  }, [table]);

  async function run(save: boolean) {
    setBusy(true); setErr("");
    const { ok, j } = await post("/api/outbound/find", { text, personas: roles, save });
    setBusy(false);
    if (!ok) return setErr(j.error);
    setRes(null); setTable(j.table_id);
  }
  async function importFile(f: File) {
    const [h, ...rows] = parseCsv(await f.text()).filter((r) => r.some((x) => x.trim()));
    const i = Math.max(0, (h ?? []).findIndex((x) => /website|domain|url|company/i.test(x)));
    setText([h, ...rows].filter(Boolean).map((r) => r![i] ?? "").filter((x) => x && !/website|domain|url/i.test(x)).join("\n"));
  }

  const rows = res?.rows ?? [];
  const found = rows.filter((r) => r.email).length, verified = rows.filter((r) => r.status === "verified").length;
  const ms = rows.reduce((n, r) => n + r.ms, 0);
  return (
    <div>
      {!embedded && <PageHeader title="Find contacts" sub={<span title="The right person and a verified work email, for one company or a whole list">One company or a whole list</span>} />}

      <div className="fc-box">
        <textarea className="fc-in" aria-label="Companies or people to find" rows={lines > 1 ? Math.min(8, lines + 1) : 2} placeholder={"A website, a domain or a LinkedIn link. One per line for a list.\nnovapartners.com"} value={text} onChange={(e) => setText(e.target.value)} />
        <div className="fc-bar">
          <div className="row" style={{ gap: 8 }}><span className="small dim">Find</span><CheckChips label="Who to find" value={roles} onChange={setRoles} options={ROLES.map((r) => ({ value: r, label: r }))} /></div>
          <span className="grow" />
          <input ref={file} type="file" accept=".csv,.txt" hidden onChange={(e) => e.target.files?.[0] && importFile(e.target.files[0])} />
          <button className="btn" onClick={() => file.current?.click()} title="A CSV with a website or domain column, up to 1,000 rows"><Icon name="file" size={14} />Import a list</button>
          <button className="btn primary" disabled={busy || !lines || !roles.length} onClick={() => run(false)} title="Finds them without saving anything; emails are masked until you save">{busy ? "Starting…" : lines > 1 ? `Find ${lines} contacts` : "Find contact"}</button>
        </div>
      </div>
      {err && <div className="small" style={{ color: "var(--er)", marginTop: 8 }}>{err}</div>}


      {table && <Section title={res ? <>{res.preview ? "Preview" : "Saved to People"} <span className="dim" style={{ fontWeight: 400 }}>{found} of {rows.length} found · {verified} verified{secs(ms) ? ` · ${secs(ms)}` : ""}</span></> : "Searching…"}
        action={<div className="row" style={{ gap: 8 }}>
          {rows.length > 0 && <div className="chips">{(["cards", "table"] as const).map((v) => <button key={v} className={view === v ? "on" : ""} onClick={() => setView(v)}>{v === "cards" ? "Cards" : "Table"}</button>)}</div>}
          {res?.preview && res.done && found > 0 && <button className="btn primary small" onClick={() => run(true)} title="Runs it for real and saves each person to People">Save {found} to People</button>}
          {res && !res.preview && <Link className="btn small" href="/outbound/people">Open People</Link>}
        </div>}>
        {!res ? <Empty icon="clock" title="Searching" /> : view === "cards" && rows.length <= 60 ? (
          <div className="fc-cards">{rows.map((r) => <Card key={r.id} r={r} masked={res.preview} open={open === r.id} onToggle={() => setOpen(open === r.id ? null : r.id)} />)}</div>
        ) : (
          <List>{rows.map((r) => { const [l, t] = STATUS[r.status] ?? [r.status, "mute"]; return <Row key={r.id} icon={<span className="ob-av">{r.name ? initials(r.name) : "?"}</span>} title={r.name ?? r.company ?? r.domain} meta={[r.title, r.company ?? r.domain].filter(Boolean).join(" · ")}
            right={<><span className="mono small" style={{ minWidth: 220 }}>{r.email ? (res.preview ? mask(r.email) : r.email) : "–"}</span><span style={{ width: 170 }}><Status tone={t}>{l}</Status></span><span className="small dim" style={{ width: 150 }} title="Sources are tried one after another until one finds the email">{r.sources} source{r.sources === 1 ? "" : "s"}{secs(r.ms) ? ` · ${secs(r.ms)}` : ""}</span></>} />; })}</List>
        )}
        {res?.preview && res.done && <div className="small dim" style={{ marginTop: 12 }}>Preview: nothing is saved and emails stay masked until you save.</div>}
      </Section>}
    </div>
  );
}

function Card({ r, masked, open, onToggle }: { r: R; masked: boolean; open: boolean; onToggle: () => void }) {
  const [l, t] = STATUS[r.status] ?? [r.status, "mute"];
  return (
    <div className="fc-card">
      <div className="row" style={{ gap: 12, flexWrap: "nowrap" }}>
        <span className="ob-av big">{r.name ? initials(r.name) : r.status === "searching" ? <span className="spin" /> : "?"}</span>
        <div style={{ minWidth: 0 }}><b className="ltitle">{r.name ?? (r.status === "searching" ? "Searching…" : "No one found")}</b><div className="lmeta">{[r.title, r.company ?? r.domain].filter(Boolean).join(" · ")}</div></div>
      </div>
      <div className="fc-email"><Icon name="mail" size={14} /><span className="mono">{r.email ? (masked ? mask(r.email) : r.email) : "–"}</span></div>
      <div className="spread"><Status tone={t}>{l}</Status><button className="linkbtn small" onClick={onToggle} title="How we found it">{r.sources} source{r.sources === 1 ? "" : "s"} tried{secs(r.ms) ? ` · ${secs(r.ms)}` : ""}</button></div>
      {open && <div className="fc-trace">{r.steps.length ? r.steps.map((s) => <div key={`${s.n}-${s.verify}`} className="spread small"><span>{s.provider ? `${s.provider}${s.verify ? " (verify)" : ""}` : s.verify ? "Verification" : `Source ${s.n}`}</span><span className={s.outcome === "hit" || s.outcome === "valid" ? "good" : "dim"}>{({ hit: "found", miss: "not found", error: "no answer", cached: "found", valid: "valid", catch_all: "accepts all mail, tried next", accept_all: "accepts all mail, tried next", invalid: "bounces, tried next" } as Record<string, string>)[s.outcome] ?? s.outcome}</span></div>) : <span className="small dim">Found on the first source</span>}</div>}
    </div>
  );
}
