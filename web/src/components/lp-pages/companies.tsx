"use client";
// Company pages: every company's own page as a picture, rendered from the page model (resolve() + the shared renderer)
// as cards scroll in. Filters by version and state, grid or list; pick several to approve, copy their links or send them
// to the CRM. "Add companies" writes pages for target accounts.
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { useMemo, useRef, useState, useEffect } from "react";
import { Icon } from "@/components/icons";
import { Empty, ErrorLine, Stat } from "@/components/ui";
import { BASE_CHIP, companyRows, filterRows, lastSeen, renderInput, resolveFor, statsOf, type CompanyRow, type PageModel, type StatusKey } from "@/lib/lp-gallery";
import { LpCanvas } from "./paint";
import { companyParts, personalises } from "@/lib/lp-designs";
import { api, copy, Crumb, Letter, Logo, Pill, useModel, VDot } from "./common";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

type Status = StatusKey | "viewed" | "";
const STATUS_CHIPS: [Status, string][] = [["live", "Live"], ["approved", "Approved"], ["approve", "To approve"], ["look", "Needs a look"], ["viewed", "Viewed"]];

export function CompanyPages({ id }: { id: string }) {
  const { v, err, reload } = useModel(id);
  if (err && !v) return <div className="lpx"><ErrorLine onRetry={reload}>{err}</ErrorLine></div>;
  if (!v) return <div className="lpx"><div className="cgrid">{[0, 1, 2, 3].map((i) => <div key={i} className="ccard"><div className="thumbw"><div className="skel" /></div><div className="meta"><b>&nbsp;</b></div></div>)}</div></div>;
  return <Screen m={v} reload={reload} />;
}

function Screen({ m, reload }: { m: PageModel; reload: () => void }) {
  const sp = useSearchParams();
  const rows = useMemo(() => companyRows(m), [m]);
  const [ver, setVer] = useState(""); const [st, setSt] = useState<Status>(""); const [q, setQ] = useState(sp.get("q") ?? "");
  const [mode, setMode] = useState<"grid" | "list">("grid");
  // Opened from New page › From ABM accounts: those accounts arrive picked (?pick=<domains>).
  const [sel, setSel] = useState<Set<string>>(() => { const p = (sp.get("pick") ?? "").split(",").filter(Boolean); return new Set(p.length ? rows.filter((r) => p.includes((r.account as { domain?: string }).domain ?? "")).map((r) => r.account.id) : []); });
  const [busy, setBusy] = useState(""); const [msg, setMsg] = useState(""); const [err, setErr] = useState("");
  const shown = useMemo(() => filterRows(rows, { version: ver, status: st, q }), [rows, ver, st, q]);
  const s = statsOf(rows, !!m.stats?.meetings?.crm);
  const versions = [BASE_CHIP, ...(m.page.versions ?? []).map((x) => ({ id: x.id, name: x.name, letter: x.letter, color: x.color }))].filter((c) => rows.some((r) => r.version.id === c.id));
  const sentLinks = rows.filter((r) => (r.status === "live" || r.status === "approved") && r.link);
  const without = m.accounts.filter((a) => !m.versions.some((x) => x.accountId === a.id)).length;
  const writing = rows.filter((r) => r.status === "writing").length;
  const toggle = (id: string) => setSel((cur) => { const n = new Set(cur); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const picked = rows.filter((r) => sel.has(r.account.id));

  const run = async (key: string, fn: () => Promise<string | void>) => {
    setBusy(key); setErr(""); setMsg("");
    try { const t = await fn(); if (t) setMsg(t); } catch (e) { setErr((e as Error).message); }
    setBusy("");
  };
  const approve = (ids?: string[]) => run(ids ? "approveSel" : "approveAll", async () => {
    if (!sameOk()) return;
    const r = await api<{ approved: number }>(`/api/abm/lp/pages/${m.page.id}/approve-all`, ids ? { accountIds: ids } : {});
    setSel(new Set()); reload();
    return r.approved ? `${r.approved} ${r.approved === 1 ? "page" : "pages"} approved` : "Nothing to approve: only written pages can be approved";
  });
  const copyLinks = (list: CompanyRow[]) => { const t = list.filter((r) => r.link).map((r) => `${r.account.name}\t${r.link}`).join("\n"); copy(t); setMsg(`${list.length} ${list.length === 1 ? "link" : "links"} copied`); };
  const toCrm = (ids: string[]) => run("crm", async () => {
    const r = await api<{ sent: number; skipped: number }>(`/api/abm/lp/pages/${m.page.id}/crm`, { accountIds: ids });
    return r.sent ? `${r.sent} ${r.sent === 1 ? "link" : "links"} sent to HubSpot (ABM page link)${r.skipped ? ` · ${r.skipped} not in HubSpot yet` : ""}` : "None of these companies are in HubSpot yet. The ABM sync matches them by domain.";
  });
  // A page with nothing written per company makes copies of the base page. Say so before writing or approving.
  const same = !m.page.site && !personalises(m.page);
  const sameOk = () => !same || confirm("Same as the base page: nothing on this page changes per company. Continue anyway?");
  const addParts = () => run("parts", async () => {
    await api(`/api/abm/lp/pages/${m.page.id}`, { parts: { ...m.page.parts, ...companyParts(m.page.sections) }, rev: m.page.rev }, "PATCH");
    reload(); return "Your Claude now writes the headline and the line under it for each company";
  });
  const write = (body: object) => run("write", async () => {
    if (!sameOk()) return;
    const r = await api<{ started: number }>(`/api/abm/lp/pages/${m.page.id}/write`, body);
    reload();
    return r.started ? `Your Claude is writing ${r.started} ${r.started === 1 ? "page" : "pages"}. Check again in a minute.` : "Every company already has a page";
  });

  return (
    <div className="lpx">
      <Crumb m={m} here="companies" />
      <div className="ph2">
        <div><h1>Company pages</h1><div className="sub">Each starts from its industry version, adds research, its logo and the person you’re talking to</div></div>
        <span className="acts">
          <AddCompanies without={without} busy={busy === "write"} onWrite={write} />
          <button className="btn" disabled={!sentLinks.length} onClick={() => copyLinks(sentLinks)} title="Approved pages only, one per line: company, link"><Icon name="link" size={14} />Copy {sentLinks.length || ""} {sentLinks.length === 1 ? "link" : "links"}</button>
          <button className="btn primary" disabled={!s.toApprove || !!busy} onClick={() => approve()} title="Written pages with nothing flagged">{busy === "approveAll" ? "Approving…" : `Approve ${s.toApprove || ""} ready`}</button>
        </span>
      </div>
      <div className="stats4">
        <Stat label="Pages" value={s.pages} note={without ? `${without} more target ${without === 1 ? "account" : "accounts"}` : undefined} />
        <Stat label="Viewed" value={s.viewed} note={s.viewedOf ? `${s.viewedOf}% of sent` : undefined} tone="good" />
        {s.meetingsReal
          ? <Stat label="Meetings booked" value={s.met} note={<span title={`Counted once per company, after its first page view${Object.keys(s.metBy).length ? `: ${Object.entries(s.metBy).map(([k, v]) => `${k} ${v}`).join(" · ")}` : ""}`}>{s.booked} filled the form</span>} />
          : <Stat label="Form fills" value={s.booked} note={<span title="Companies whose people filled the form. Connect your CRM to count meetings.">companies · no CRM yet</span>} />}
        <Stat label="Need a look" value={s.look} tone={s.look ? "bad" : undefined} />
      </div>
      {same && <div className="flag amber small"><span><b>Same as the base page</b> · nothing on this page is written per company</span><button className="btn small" disabled={!!busy} onClick={addParts}>Write the headline per company</button></div>}
      <LiveStatus className="sr-only">{msg}</LiveStatus>
      {(msg || err || writing > 0) && <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        {msg && <span className="pill good"><i />{msg}</span>}
        {writing > 0 && <span className="pill acc"><i />Writing {writing} {writing === 1 ? "page" : "pages"}<button className="btn ghost small" style={{ padding: "0 6px" }} onClick={reload}>Check again</button></span>}
        {err && <ErrorLine>{err}</ErrorLine>}
      </div>}
      {!rows.length ? <Empty icon="users" title="No company pages yet" text={without ? `Your Claude writes one for each target account, from its research.` : "Add target accounts in ABM first."}
        action={without ? <button className="btn primary" disabled={busy === "write"} onClick={() => write({ sample: true })}>{busy === "write" ? "Starting…" : `Write pages for ${Math.min(5, without)} accounts`}</button> : <Link className="btn primary" href="/abm/accounts">Pick accounts in ABM</Link>} />
      : <>
        <div className="tchips">
          <button className={`tchip ${!ver && !st ? "on" : ""}`} onClick={() => { setVer(""); setSt(""); }}>All <span className="n">{rows.length}</span></button>
          {versions.map((c) => <button key={c.id} className={`tchip ${ver === c.id ? "on" : ""}`} onClick={() => setVer(ver === c.id ? "" : c.id)}><Letter c={c} small />{c.name}</button>)}
          <span style={{ width: 1, height: 20, background: "var(--line)" }} />
          {STATUS_CHIPS.map(([k, l]) => <button key={k} className={`tchip ${st === k ? "on" : ""}`} onClick={() => setSt(st === k ? "" : k)}>{l}</button>)}
          <span style={{ flex: 1 }} />
          <input className="input" style={{ width: 180, height: 32 }} placeholder="Find a company" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Find a company" />
          <span className="seg" role="tablist" aria-label="View"><button className={mode === "grid" ? "on" : ""} onClick={() => setMode("grid")} aria-label="Grid" title="Grid"><Icon name="grid" size={14} /></button><button className={mode === "list" ? "on" : ""} onClick={() => setMode("list")} aria-label="List" title="List"><Icon name="list" size={14} /></button></span>
        </div>
        {!shown.length && <Empty icon="filter" title="No company pages match" action={<button className="btn" onClick={() => { setVer(""); setSt(""); setQ(""); }}>Show all</button>} />}
        {mode === "grid"
          ? <div className="cgrid">{shown.map((r) => <Card key={r.account.id} m={m} r={r} picked={sel.has(r.account.id)} onPick={() => toggle(r.account.id)} onCopy={() => { if (r.link) { copy(r.link); setMsg(`Link for ${r.account.name} copied`); } }} />)}</div>
          : <Table m={m} rows={shown} sel={sel} onPick={toggle} onAll={(on) => setSel(on ? new Set(shown.map((r) => r.account.id)) : new Set())} onCopy={(r) => { if (r.link) { copy(r.link); setMsg(`Link for ${r.account.name} copied`); } }} />}
      </>}
      {picked.length > 0 && <div className="bulk" role="toolbar" aria-label="Selected companies">
        <b className="small">{picked.length} selected</b>
        <button className="btn small" disabled={!!busy} onClick={() => approve(picked.map((r) => r.account.id))}><Icon name="check" size={13} />{busy === "approveSel" ? "Approving…" : "Approve selected"}</button>
        <button className="btn small" onClick={() => copyLinks(picked)}><Icon name="link" size={13} />Copy links</button>
        <button className="btn small" disabled={!!busy} onClick={() => toCrm(picked.map((r) => r.account.id))}><Icon name="send" size={13} />{busy === "crm" ? "Sending…" : "Send to CRM"}</button>
        <button className="btn ghost small" style={{ color: "inherit" }} onClick={() => setSel(new Set())} aria-label="Clear selection"><Icon name="x" size={13} /></button>
      </div>}
    </div>
  );
}

/** A company's page as a picture: its logo, state, version, views; hover to open it as them or copy the link. */
function Card({ m, r, picked, onPick, onCopy }: { m: PageModel; r: CompanyRow; picked: boolean; onPick: () => void; onCopy: () => void }) {
  const input = useMemo(() => renderInput(m, resolveFor(m, { kind: "company", id: r.account.id })), [m, r.account.id]);
  const open = `/pages/${m.page.id}/preview?as=${encodeURIComponent(`c:${r.account.id}`)}`;
  return (
    <div className={`ccard${picked ? " sel" : ""}`}>
      <div className="thumbw">
        <LpCanvas className="cv" input={input} lazy label={`${r.account.name}’s page`} />
        <span className="lg"><Logo name={r.account.name} src={r.account.tags?.["company.logo"]} /></span>
        <input type="checkbox" className="pick" checked={picked} onChange={onPick} aria-label={`Select ${r.account.name}`} />
        <span className="st"><Pill s={r.status} float /></span>
        <div className="hov"><Link className="btn small" href={open}><Icon name="eye" size={13} />Open as {r.account.name.split(" ")[0]}</Link>
          <button className="btn small" disabled={!r.link} onClick={onCopy}><Icon name="link" size={13} />Copy link</button></div>
      </div>
      <div className="meta">
        <b style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{r.account.name}</b>
        <div className="r"><span>{r.account.domain}</span><span className="row" style={{ gap: 4 }} title="Views"><Icon name="eye" size={12} />{r.views || "–"}</span></div>
        <div className="r"><VDot c={r.version} />{r.reason ? <span className="why" title={r.reason}>{r.reason}</span> : <span>{r.status === "approve" ? "Not approved" : lastSeen(r.last)}</span>}</div>
      </div>
    </div>
  );
}

/** List mode: one row per company page, with a small picture of each. */
function Table({ m, rows, sel, onPick, onAll, onCopy }: { m: PageModel; rows: CompanyRow[]; sel: Set<string>; onPick: (id: string) => void; onAll: (on: boolean) => void; onCopy: (r: CompanyRow) => void }) {
  const all = rows.length > 0 && rows.every((r) => sel.has(r.account.id));
  return (
    <div className="tbl"><table>
      <thead><tr><th style={{ width: 28 }}><input type="checkbox" checked={all} onChange={(e) => onAll(e.target.checked)} aria-label="Select all" /></th><th>Page</th><th>Company</th><th>Version</th><th>Status</th><th className="num">Views</th><th>Last viewed</th><th>Link</th><th /></tr></thead>
      <tbody>{rows.map((r) => <Line key={r.account.id} m={m} r={r} on={sel.has(r.account.id)} onPick={() => onPick(r.account.id)} onCopy={() => onCopy(r)} />)}</tbody>
    </table></div>
  );
}
function Line({ m, r, on, onPick, onCopy }: { m: PageModel; r: CompanyRow; on: boolean; onPick: () => void; onCopy: () => void }) {
  const input = useMemo(() => renderInput(m, resolveFor(m, { kind: "company", id: r.account.id })), [m, r.account.id]);
  return (
    <tr>
      <td><input type="checkbox" checked={on} onChange={onPick} aria-label={`Select ${r.account.name}`} /></td>
      <td><div className="mini"><LpCanvas className="cv" input={input} lazy label={`${r.account.name}’s page`} /></div></td>
      <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo name={r.account.name} src={r.account.tags?.["company.logo"]} small /><span><b>{r.account.name}</b><br /><span className="small dim">{r.account.domain}</span></span></span></td>
      <td><VDot c={r.version} /></td>
      <td><Pill s={r.status} />{r.reason && <div className="tiny" style={{ color: "var(--wn)", marginTop: 2 }}>{r.reason}</div>}</td>
      <td className="num">{r.views || "–"}</td>
      <td className="small dim">{r.last ? lastSeen(r.last).replace("Viewed ", "") : "–"}</td>
      <td>{r.link ? <button className="btn ghost small" onClick={onCopy} title={r.link}><Icon name="link" size={13} />Copy</button> : <span className="dim">–</span>}</td>
      <td><Link className="btn small" href={`/pages/${m.page.id}/preview?as=${encodeURIComponent(`c:${r.account.id}`)}`}><Icon name="eye" size={13} />Preview</Link></td>
    </tr>
  );
}

/** Add companies: write pages for target accounts (ABM's list, with its research), or pick more in ABM. */
function AddCompanies({ without, busy, onWrite }: { without: number; busy: boolean; onWrite: (b: object) => void }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!open) return; const h = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", h); return () => document.removeEventListener("mousedown", h); }, [open]);
  return (
    <span ref={ref} style={{ position: "relative" }}>
      <button className="btn" onClick={() => setOpen(!open)} aria-expanded={open}><Icon name="plus" size={14} />Add companies</button>
      {open && <div className="addpop">
        <b className="small">Add companies</b>
        {without > 0 ? <>
          <span className="small dim">{without} target {without === 1 ? "account has" : "accounts have"} no page yet. Your Claude writes each from its research.</span>
          <button className="btn primary small" disabled={busy} onClick={() => { onWrite({ sample: true }); setOpen(false); }}>Write pages for {Math.min(5, without)} {Math.min(5, without) === 1 ? "account" : "accounts"}</button>
          {without > 5 && <button className="btn small" disabled={busy} onClick={() => { onWrite({ rest: true }); setOpen(false); }}>Write pages for all {without}</button>}
        </> : <span className="small dim">Every target account has a page.</span>}
        <Link className="btn ghost small" href="/abm/accounts"><Icon name="users" size={13} />Pick more accounts in ABM</Link>
      </div>}
    </span>
  );
}
