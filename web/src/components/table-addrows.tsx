"use client";
// Add rows: every way in, listed once: find people or companies (their own search page, importing into this table),
// plan a list, a file or a pasted list, the web and your own tools, webhook and API. "+ New table" on Tables opens a
// blank table with one of these ready.
import { useEffect, useState } from "react";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { useRouter } from "next/navigation";
import { SourcesPanel } from "@/components/outbound-rowsio";
import { ImportCsv } from "@/components/outbound-table";
import { PlanView } from "@/components/outbound-plan";

export const ROW_SOURCES: { group: string; items: [string, string, string, string][] }[] = [
  // The common three first (Find people, Find companies, Import a file), signals after.
  { group: "Find", items: [["people", "Find people", "By title, seniority, company and place", "users"], ["companies", "Find companies", "By industry, size, place, tech and funding", "building"], ["file", "Import a file", "CSV or Excel", "file"], ["plan", "Plan a list", "The directories and member lists your buyers are in", "radar"]] },
  { group: "Bring your own", items: [["paste", "Paste a list", "Domains or LinkedIn links, one per line", "list"], ["webhook", "From another tool", "When a form is filled or a meeting is booked", "plug"]] },
  { group: "By signal", items: [["meta_ads", "Companies running a lot of ads", "From the ads library, by words or advertiser", "megaphone"], ["jobs", "Companies hiring for a role", "Name the role", "users"], ["post", "People who engaged with a post", "Commenters and reactors on a LinkedIn or X post", "chat"], ["page", "Conference exhibitors and sponsors", "Paste the exhibitor, sponsor or member page", "calendar"], ["google", "Companies that name a competitor", "Google results for \"works with…\" or \"…alternative\"", "search"], ["/outbound/find/companies", "Companies using a tool", "Find companies › Technologies", "package"], ["/outbound/find/people?started=60", "New decision makers", "Find people › Started in this role", "user"], ["plan", "Members of a niche directory", "Plan a list finds the directories", "radar"], ["visitors", "Your website visitors", "Companies your website tag recognized", "eye"]] },
  { group: "From the web", items: [["maps", "Google Maps places", "Local businesses with phone and rating", "radar"], ["google", "Google search results", "Pages that match your words", "search"], ["jobs", "Companies hiring", "For a role you name", "users"], ["post", "People who engaged with a post", "Commenters and reactors", "chat"], ["instagram", "Instagram accounts", "By words in name or bio", "image"], ["meta_ads", "Meta ads", "Advertisers or ads from the ads library", "megaphone"]] },
  { group: "From your tools", items: [["crm", "A CRM list", "HubSpot or Salesforce", "list"], ["linkedin", "LinkedIn automation", "HeyReach, Gojiberry, Expandi, Waalaxy and more", "send"], ["luma", "A Luma event's guests", "Who registered", "calendar"], ["apify", "An Apify scraper", "Any actor's results", "zap"]] },
];
/** LinkedIn automation tools: one way in, then the tool. HeyReach pulls a list live on your key; the
 *  others have no public lead export, so their CSV export comes in through the file import. */
export const LI_TOOLS: [string, string, string][] = [["heyreach", "HeyReach", "Pick a lead list · live on your account"], ["gojiberry", "Gojiberry", "Upload its CSV export"], ["expandi", "Expandi", "Upload its CSV export"], ["waalaxy", "Waalaxy", "Upload its CSV export"], ["dripify", "Dripify", "Upload its CSV export"], ["lemlist", "lemlist", "Upload its CSV export"]];
const LABEL: Record<string, string> = { ...Object.fromEntries(ROW_SOURCES.flatMap((g) => g.items.map(([k, l]) => [k, l])).reverse()), heyreach: "HeyReach", ...Object.fromEntries(LI_TOOLS.map(([k, l]) => [`li:${k}`, l])) };

export function AddRowsPanel({ tableId, cols, preset, planId, onClose, onChanged, closeLabel }: { tableId: string; cols: { key: string; name: string }[]; preset?: string; planId?: string | null; onClose: () => void; onChanged: () => void; closeLabel: string }) {
  const router = useRouter();
  const [kind, setKind] = useState<string | null>(preset ?? null);
  // Find people / companies is its own page (filters on the left, the matches as a table); it imports back into this table.
  const pick = (k: string) => { if (k.startsWith("/")) return router.push(`${k}${k.includes("?") ? "&" : "?"}into=${tableId}`); if (k === "people" || k === "companies") return router.push(`/outbound/find/${k}?into=${tableId}`); setKind(k); setNote(null); };
  useEffect(() => { if (preset) pick(preset); }, [preset]); // eslint-disable-line react-hooks/exhaustive-deps
  const [note, setNote] = useState<string | null>(null);
  const back = <button className="btn ghost small" aria-label="All ways to add rows" onClick={() => { setKind(null); setNote(null); }}><Icon name="back" size={13} /></button>;
  // The web and your tools, and webhook/API, are the sources panel (saved sources, schedules, the table's URL).
  if (kind && !["people", "companies", "plan", "file", "paste", "linkedin"].includes(kind) && !kind.startsWith("li:")) {
    return <SourcesPanel preset={kind === "webhook" ? undefined : kind} tableId={tableId} cols={cols} closeLabel={closeLabel} onClose={onClose} onChanged={onChanged} onBack={() => setKind(null)} />;
  }
  return (
    <>
      <header><span className="row" style={{ gap: 6 }}>{kind && back}{kind ? LABEL[kind] : "Add rows"}</span><button className="btn ghost small" onClick={onClose}>{closeLabel}</button></header>
      <div className="pl-feed">
        {note && <div className="pl-report small">{note}</div>}
        {!kind ? <div className="col" style={{ gap: 14 }}>
          {ROW_SOURCES.map((g) => <div key={g.group} className="col" style={{ gap: 2 }}>
            <div className="tb-sec"><span>{g.group}</span></div>
            {g.items.map(([k, l, sub, icon]) => <button key={k} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => pick(k)}>
              <span className="ob-pi t-n"><Icon name={icon as any} size={15} /></span><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{l}</span><span className="tiny dim ob-ellip">{sub}</span></span></button>)}
          </div>)}
        </div>
        : kind === "people" || kind === "companies" ? <div className="small dim">Opening the search…</div>
        : kind === "linkedin" ? <div className="col" style={{ gap: 2 }}>{LI_TOOLS.map(([k, l, sub]) => <button key={k} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => setKind(k === "heyreach" ? k : `li:${k}`)}>
            <span className="ob-pi t-n"><Icon name="send" size={15} /></span><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{l}</span><span className="tiny dim ob-ellip">{sub}</span></span></button>)}</div>
        : kind.startsWith("li:") ? <div className="col" style={{ gap: 8 }}><span className="small dim">Export your leads from {LABEL[kind]} as a CSV, then drop it here.</span><ImportCsv into={tableId} onDone={(n) => { setNote(`${n.toLocaleString("en-US")} rows added.`); onChanged(); }} /></div>
        : kind === "plan" ? <PlanHere tableId={tableId} planId={planId ?? null} onChanged={onChanged} />
        : kind === "file" ? <div className="col" style={{ gap: 8 }}><span className="small dim">Its headers match this table&apos;s columns by name; new ones become columns.</span><ImportCsv into={tableId} onDone={(n) => { setNote(`${n.toLocaleString("en-US")} rows added.`); onChanged(); }} /></div>
        : <PasteList tableId={tableId} onDone={(n) => { setNote(`${n.toLocaleString("en-US")} rows added. Add columns to find the company, the right person and their email.`); onChanged(); }} />}
      </div>
    </>
  );
}

/** Paste domains or LinkedIn links, one per line: each becomes a row. */
function PasteList({ tableId, onDone }: { tableId: string; onDone: (n: number) => void }) {
  const [text, setText] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const lines = [...new Set(text.split(/[\n,;]+/).map((x) => x.trim()).filter(Boolean))].slice(0, 5000);
  async function go() {
    setBusy(true); setErr(null);
    const rows = lines.map((x) => (/linkedin\.com\//i.test(x) ? { linkedin_url: x } : /@/.test(x) ? { email: x } : { domain: x.replace(/^https?:\/\/(www\.)?/i, "").replace(/\/.*$/, "").toLowerCase() }));
    const { ok, j } = await post("/api/outbound/tableops", { action: "add_rows", table_id: tableId, rows });
    setBusy(false); if (!ok) return setErr(j.error);
    setText(""); onDone(j.added ?? rows.length);
  }
  return (
    <div className="col" style={{ gap: 8 }}>
      <textarea className="input" rows={10} aria-label="Domains, LinkedIn links or emails" placeholder="Domains, LinkedIn links or emails, one per line" value={text} onChange={(e) => setText(e.target.value)} />
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <button className="btn primary" style={{ alignSelf: "flex-start" }} disabled={busy || !lines.length} onClick={go}>{busy ? "Adding…" : `Add ${lines.length.toLocaleString("en-US")} ${lines.length === 1 ? "row" : "rows"}`}</button>
    </div>
  );
}

/** Plan a list, in the table: what you sell (or an ICP) → the plan → its sources fill this table. */
function PlanHere({ tableId, planId, onChanged }: { tableId: string; planId: string | null; onChanged: () => void }) {
  const [id, setId] = useState<string | null>(planId);
  useEffect(() => { if (planId && !id) setId(planId); }, [planId]); // eslint-disable-line react-hooks/exhaustive-deps
  const [icps, setIcps] = useState<{ id: string; name: string; offer: string }[] | null>(null);
  const [icp, setIcp] = useState(""); const [offer, setOffer] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { if (id) return; fetch("/api/outbound/plan", { cache: "no-store" }).then((r) => r.json()).then((j) => { setIcps(j.icps ?? []); if (j.icps?.[0]) { setIcp(j.icps[0].id); setOffer(j.icps[0].offer ?? ""); } }).catch(() => setErr("Couldn't reach the server")); }, [id]);
  async function make() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/plan", { action: "create", offer, icp_id: icp || null, table_id: tableId });
    setBusy(false); if (!ok) return setErr(j.error);
    setId(j.plan.id); onChanged();
  }
  if (id) return <PlanView id={id} embed onPulled={onChanged} />;
  return (
    <div className="col" style={{ gap: 12 }}>
      <span className="small dim">Start from what you sell. We find where your buyers are listed; you pull the ones you want into this table.</span>
      {icps?.length ? <label className="col small" style={{ gap: 4 }}><span className="dim">ICP</span>
        <select className="input ob-select" value={icp} onChange={(e) => { setIcp(e.target.value); setOffer(icps.find((i) => i.id === e.target.value)?.offer ?? ""); }}>{icps.map((i) => <option key={i.id} value={i.id}>{i.name}</option>)}<option value="">None: just what you sell</option></select></label> : null}
      <label className="col small" style={{ gap: 4 }}><span className="dim">What you sell, in a line</span>
        <input className="input" placeholder="What you sell" value={offer} onChange={(e) => setOffer(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && offer.trim() && !busy) make(); }} /></label>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <button className="btn primary" style={{ alignSelf: "flex-start" }} disabled={busy || (!offer.trim() && !icp)} onClick={make}>{busy ? "Planning…" : "Make the plan"}</button>
      {busy && <span className="small dim">Your Claude is reading the market. About a minute.</span>}
    </div>
  );
}
