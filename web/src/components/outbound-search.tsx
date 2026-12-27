"use client";
// Find leads › People and Companies: filters down the left (each with Exclude and a line of help; Enter makes a chip),
// the count and the matches on the right, and "Import to table". Opened from a company table (?into= or ?at=), it finds
// people at that table's companies. The count is free; people cost their search, so they wait for "Show 25 matches".
import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import { post } from "@/components/outbound-agent";
import { Modal } from "@/components/shell";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { readSpreadsheet } from "@/lib/csv";
import "@/app/find.css";
import { cents } from "@/lib/money";
import { COUNTRIES, INDUSTRIES, SIZES, TITLES } from "@/lib/outbound-filters";

export type Kind = "people" | "companies";
type Chips = { inc: string[]; exc: string[] };
type MinMax = { min: string; max: string };
const E: Chips = { inc: [], exc: [] };
const MM: MinMax = { min: "", max: "" };
const SENIORITY = ["Founder", "C-level", "VP", "Head of", "Director", "Manager", "Senior", "Entry"];
const DEPTS = ["Operations", "Sales", "Marketing", "Finance", "Legal", "HR", "IT", "Engineering", "Product", "Customer success"];
const FUNDING = ["Bootstrapped", "Seed", "Series A", "Series B", "Series C+", "Public"];
const TYPES = ["Private", "Public", "Non-profit", "Government", "Education", "Partnership"];
const MONEY: [string, string][] = [["", "Any"], ["1000000", "$1M"], ["10000000", "$10M"], ["50000000", "$50M"], ["100000000", "$100M"], ["500000000", "$500M"], ["1000000000", "$1B"]];
const STARTED: [string, string][] = [["", "Any time"], ["30", "In the last 30 days"], ["60", "In the last 60 days"], ["90", "In the last 90 days"], ["180", "In the last 6 months"]];
const STATES = ["California", "New York", "Texas", "Florida", "Washington", "Massachusetts", "Illinois", "Colorado", "Georgia", "North Carolina", "Virginia", "New Jersey", "Pennsylvania", "Ohio", "Michigan", "Arizona",
  "Utah", "Oregon", "Minnesota", "Tennessee", "Missouri", "Maryland", "Wisconsin", "Indiana"];
const CITIES = ["New York", "San Francisco", "Los Angeles", "Chicago", "Boston", "Austin", "Seattle", "Denver", "Miami", "Atlanta", "Dallas", "Houston", "Phoenix", "Philadelphia",
  "San Diego", "San Jose", "Washington, DC", "Nashville", "Charlotte", "Minneapolis", "Portland", "Salt Lake City", "Raleigh", "Pittsburgh", "Detroit", "Columbus"];
const KEYWORDS = ["SaaS", "B2B", "fintech", "payments", "AI", "machine learning", "cybersecurity", "e-commerce", "marketplace", "healthtech", "edtech", "logistics", "HR tech", "martech", "devtools", "analytics",
  "cloud", "data infrastructure", "insurtech", "proptech", "climate", "biotech", "consulting", "agency"];
const TECH = ["HubSpot", "Salesforce", "Marketo", "Pardot", "Intercom", "Zendesk", "Drift", "Segment", "Google Analytics", "Google Tag Manager", "Mixpanel", "Amplitude", "Hotjar", "Shopify", "WordPress", "Webflow",
  "Stripe", "AWS", "Google Cloud", "Azure", "Snowflake", "Slack", "Microsoft 365", "Google Workspace", "Outreach", "Salesloft", "Gong", "Zoom", "Okta", "Atlassian"];
const idsIn = (rows: string[][]) => [...new Set(rows.flat().map((v) => String(v ?? "").trim().toLowerCase()).filter((v) => /@|linkedin\.com\/|^[a-z0-9-]+(\.[a-z0-9-]+)+(\/.*)?$/.test(v) || /^https?:\/\//.test(v)))].slice(0, 50000);
const nf = (n: number) => n.toLocaleString("en-US");
const isPerson = (v: string) => /linkedin\.com\/in\//i.test(v) || /@/.test(v);
const num = (s: string) => (s.trim() && Number.isFinite(Number(s)) ? Number(s) : undefined);

/** A filter: label with Exclude (or another link) at the right, a control, a line of help. */
function Filter({ label, help, exclude, onExclude, link, children }: { label: string; help?: string; exclude?: boolean; onExclude?: () => void; link?: ReactNode; children: ReactNode }) {
  return (
    <div className="lf-filter">
      <div className="lf-head"><span className="lf-label" title={help}>{label}{help && <Icon name="info" size={11} />}</span>{link}{onExclude && <button type="button" className={`lf-exc ${exclude ? "on" : ""}`} onClick={onExclude} title={exclude ? "Back to including" : "What you add next is left out"}>{exclude ? "Excluding" : "Exclude"}</button>}</div>
      {children}
    </div>
  );
}
/** Picked values as chips. Long lists show the first few and "+N more", which opens the whole list. */
const CHIPS_SHOWN = 6;
function ChipList({ value, onChange }: { value: Chips; onChange: (v: Chips) => void }) {
  const [all, setAll] = useState(false); const [t, setT] = useState("");
  if (!value.inc.length && !value.exc.length) return null;
  const items = [...value.inc.map((v) => ({ v, exc: false })), ...value.exc.map((v) => ({ v, exc: true }))];
  const drop = (x: { v: string; exc: boolean }) => onChange(x.exc ? { ...value, exc: value.exc.filter((y) => y !== x.v) } : { ...value, inc: value.inc.filter((y) => y !== x.v) });
  const chip = (x: { v: string; exc: boolean }) => <span key={(x.exc ? "e" : "i") + x.v} className={`lf-chip ${x.exc ? "exc" : ""}`}>{x.exc ? "Not " : ""}{x.v}<button type="button" aria-label={`Remove ${x.exc ? "not " : ""}${x.v}`} onClick={() => drop(x)}>×</button></span>;
  const rest = items.length - CHIPS_SHOWN;
  const found = items.filter((x) => x.v.toLowerCase().includes(t.trim().toLowerCase()));
  return (
    <div className="lf-chips">
      {items.slice(0, CHIPS_SHOWN).map(chip)}
      {rest > 0 && <button type="button" className="lf-chipmore" onClick={() => setAll(true)}>+{nf(rest)} more</button>}
      {all && <Modal onClose={() => { setAll(false); setT(""); }}>
        <div className="col" style={{ gap: 12 }}>
          <div className="spread"><b>{nf(items.length)} picked</b><button type="button" className="linkbtn small" onClick={() => { onChange({ inc: [], exc: [] }); setAll(false); }}>Remove all</button></div>
          <input className="input" autoFocus placeholder="Search the list" value={t} onChange={(e) => setT(e.target.value)} />
          <div className="lf-chips lf-chipsall">{found.map(chip)}{!found.length && <span className="small dim">No match</span>}</div>
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => { setAll(false); setT(""); }}>Done</button></div>
        </div>
      </Modal>}
    </div>
  );
}
/** Typed values become chips on Enter (or a comma); excluded ones read "Not …". */
function ChipInput({ value, onChange, placeholder, exclude, before, reject }: { value: Chips; onChange: (v: Chips) => void; placeholder: string; exclude?: boolean; before?: ReactNode; reject?: (v: string) => string | null }) {
  const [t, setT] = useState(""); const [why, setWhy] = useState<string | null>(null);
  const add = () => { const v = t.trim().replace(/,$/, ""); if (!v) return; const no = reject?.(v); if (no) { setWhy(no); return; } setWhy(null); const k = exclude ? "exc" : "inc"; if (!value[k].includes(v)) onChange({ ...value, [k]: [...value[k], v] }); setT(""); };
  const key = (e: KeyboardEvent<HTMLInputElement>) => { if (e.key === "Enter" || e.key === ",") { e.preventDefault(); add(); } else if (e.key === "Backspace" && !t) { const k = exclude ? "exc" : "inc"; onChange({ ...value, [k]: value[k].slice(0, -1) }); } };
  const input = <input className="input" placeholder={placeholder} value={t} onChange={(e) => { setT(e.target.value); setWhy(null); }} onKeyDown={key} onBlur={add} />;
  return (
    <div className="col" style={{ gap: 6 }}>
      {before ? <div className="fd-with">{before}{input}</div> : input}
      {why && <span className="lf-help" style={{ color: "var(--er)" }}>{why}</span>}
      <ChipList value={value} onChange={onChange} />
    </div>
  );
}
/** The industry picker: a search box over a checkbox list; Enter adds what you typed. */
function SearchPick({ options, value, onChange, exclude, placeholder, search, before }: { options: string[]; value: Chips; onChange: (v: Chips) => void; exclude?: boolean; placeholder: string; search?: string; before?: ReactNode }) {
  const [open, setOpen] = useState(false); const [t, setT] = useState("");
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { if (!open) return; const k = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; addEventListener("mousedown", k); return () => removeEventListener("mousedown", k); }, [open]);
  const k = exclude ? "exc" : "inc";
  const has = (o: string) => value.inc.includes(o) || value.exc.includes(o);
  const flip = (o: string) => value.inc.includes(o) ? onChange({ ...value, inc: value.inc.filter((x) => x !== o) }) : value.exc.includes(o) ? onChange({ ...value, exc: value.exc.filter((x) => x !== o) }) : onChange({ ...value, [k]: [...value[k], o] });
  const all = [...new Set([...options, ...value.inc, ...value.exc])];
  const shown = all.filter((o) => o.toLowerCase().includes(t.trim().toLowerCase()));
  const typed = t.trim() && !all.some((o) => o.toLowerCase() === t.trim().toLowerCase()) ? t.trim() : null;
  const n = value.inc.length + value.exc.length;
  return (
    <div className="col" style={{ gap: 6 }}>
      <div className={before ? "fd-with" : undefined}>{before}<div className="fd-pick" ref={ref}>
        <button type="button" className="input fd-pickbtn" aria-expanded={open} onClick={() => setOpen(!open)}><span>{n ? `${n} selected` : placeholder}</span><Icon name="down" size={14} /></button>
        {open && <div className="fd-menu">
          <input autoFocus className="input" placeholder={search ?? "Search or type…"} value={t} onChange={(e) => setT(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); const v = shown[0] ?? typed; if (v && !has(v)) flip(v); setT(""); } else if (e.key === "Escape") setOpen(false); }} />
          <div className="fd-opts" role="listbox" aria-multiselectable>
            {shown.map((o) => <label key={o} className="fd-opt"><input type="checkbox" checked={has(o)} onChange={() => flip(o)} /><span>{o}</span>{value.exc.includes(o) && <span className="tiny" style={{ color: "var(--er)" }}>Not</span>}</label>)}
            {typed && <button type="button" className="fd-opt" onClick={() => { flip(typed); setT(""); }}><Icon name="plus" size={13} />Add “{typed}”</button>}
            {!shown.length && !typed && <span className="tiny dim" style={{ padding: 8 }}>No match</span>}
          </div>
        </div>}
      </div></div>
      <ChipList value={value} onChange={onChange} />
    </div>
  );
}
function Range({ v, on, label }: { v: MinMax; on: (v: MinMax) => void; label: string }) {
  return (
    <div className="fd-range">
      <input className="input" type="number" placeholder="Min" aria-label={`${label} min`} value={v.min} onChange={(e) => on({ ...v, min: e.target.value })} />
      <span className="small dim">to</span>
      <input className="input" type="number" placeholder="Max" aria-label={`${label} max`} value={v.max} onChange={(e) => on({ ...v, max: e.target.value })} />
    </div>
  );
}

type Info = { id: string; name: string; companies: number; linked: boolean };
type Count = { about: number; plus?: boolean; description: string; estimate: Record<string, number>; preview?: Record<string, any>[]; cap?: number; companies?: number };


export function LeadSearch({ kind }: { kind: Kind }) {
  const router = useRouter();
  const params = typeof window !== "undefined" ? new URLSearchParams(location.search) : null;
  const into = params?.get("at") ?? params?.get("into") ?? null;
  const [info, setInfo] = useState<Info | null>(null);
  useEffect(() => { if (into) post("/api/outbound/search", { action: "table_info", table_id: into }).then(({ ok, j }) => { if (ok) setInfo(j); }); }, [into]);
  const intoName = info?.name ?? null;
  const linked = kind === "people" && !!info?.linked;       // find people at the companies of that table
  const [f, setF] = useState<Record<string, Chips>>({});
  const chips = (k: string) => f[k] ?? E;
  const set = (k: string) => (v: Chips) => setF((cur) => ({ ...cur, [k]: v }));
  const [exc, setExc] = useState<Record<string, boolean>>({});
  const toggle = (k: string) => () => setExc({ ...exc, [k]: !exc[k] });
  const [rg, setRg] = useState<Record<string, MinMax>>({});
  const range = (k: string) => rg[k] ?? MM;
  const setRange = (k: string) => (v: MinMax) => setRg((cur) => ({ ...cur, [k]: v }));
  const [rev, setRev] = useState(MM);
  const [titleMatch, setTitleMatch] = useState<"contains" | "exact">("contains");
  const [started, setStarted] = useState(() => params?.get("started") ?? ""); const [perCo, setPerCo] = useState("");
  const [describe, setDescribe] = useState("");
  // The chat box: words fill the filters.
  const [ask, setAsk] = useState(""); const [asked, setAsked] = useState<{ words: string; reply: string } | null>(null); const [thinking, setThinking] = useState(false);
  const [exList, setExList] = useState<{ from: string; ids: string[] } | null>(null);
  const [exOpen, setExOpen] = useState(false);
  const [tables, setTables] = useState<{ id: string; name: string }[]>([]);
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables((j.own ?? []).map((t: any) => ({ id: t.id, name: t.name })))).catch(() => {}); }, []);
  const [err, setErr] = useState<string | null>(null);
  // Starts from the ideal customer: its titles, industries, size and country, said once
  // above the results with a way to clear them. Not when opened from a table (that search is about the table).
  const [fromIcp, setFromIcp] = useState(false);
  useEffect(() => {
    // From a company's page: people at that company.
    const dom = params?.get("domain"); if (dom) { setF({ domains: { inc: [dom], exc: [] } }); return; }
    // From More tools: ?q= becomes a keyword filter.
    const kq = params?.get("q"); if (kq) { setF({ keywords: { inc: [kq], exc: [] } }); return; }
    if (into || params?.get("started")) return;
    fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => r.json()).then((j) => {
      const all = ((j?.icps ?? []) as any[]).filter((x) => !x.archived); setIcps(all.map((x) => ({ id: x.id, name: x.name, fields: x.fields ?? {} })));
      if (all[0]) { setIcpId(all[0].id); applyIcp(all[0].fields ?? {}, false); }
    }).catch(() => {});
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // Several ICPs: the one picked prefills the filters and is saved on the list; "No ICP" leaves them to you.
  const [icps, setIcps] = useState<{ id: string; name: string; fields: any }[]>([]);
  const [icpId, setIcpId] = useState<string>("none");
  function applyIcp(icp: any, replace: boolean) {
    {
      const next: Record<string, Chips> = {};
      const inList = (xs: unknown, opts: string[]) => (Array.isArray(xs) ? xs.map(String).filter((x) => opts.some((o) => o.toLowerCase() === x.toLowerCase())) : []);
      if (kind === "people" && Array.isArray(icp.titles) && icp.titles.length) next.titles = { inc: icp.titles.map(String), exc: [] };
      const ind = inList(icp.industries, INDUSTRIES); if (ind.length) next.industries = { inc: ind, exc: [] };
      const ctry = inList(icp.countries, COUNTRIES); if (ctry.length) next.countries = { inc: ctry, exc: [] };
      if (!Object.keys(next).length) return;
      setF((cur) => (Object.keys(cur).length && !replace ? cur : next));
      if (icp.employees_min || icp.employees_max) setRg((cur) => (cur.emp && !replace ? cur : { ...cur, emp: { min: icp.employees_min ? String(icp.employees_min) : "", max: icp.employees_max && icp.employees_max < 100000 ? String(icp.employees_max) : "" } }));
      setFromIcp(true);
    }
  }
  async function exFromFile(file?: File) { if (!file) return; try { setExList({ from: file.name, ids: idsIn(await readSpreadsheet(file)) }); setExOpen(false); } catch { setErr("Couldn't read that file"); } }
  async function exFromTable(id: string) { if (!id) return; const { ok, j } = await post("/api/outbound/search", { action: "list_from_table", table_id: id }); if (ok) { setExList({ from: tables.find((t) => t.id === id)?.name ?? "a table", ids: j.list }); setExOpen(false); } else setErr(j.error); }
  /** A list of companies into a filter: from a file (the first column) or one of your tables (its domains). */
  async function companiesFromFile(k: string, file?: File) {
    if (!file) return;
    try {
      const rows = await readSpreadsheet(file);
      const vals = rows.map((r) => String(r.find((x) => String(x ?? "").trim()) ?? "").trim()).filter((v, i) => v && !(i === 0 && /^(company|domain|website|name|account)/i.test(v)));
      const ok = vals.filter((v) => !isPerson(v)); const cur = chips(k);
      set(k)({ ...cur, inc: [...new Set([...cur.inc, ...ok])] });
      if (ok.length < vals.length) setErr(`${nf(vals.length - ok.length)} person URLs left out: this filter takes companies.`);
    } catch { setErr("Couldn't read that file"); }
  }
  async function companiesFromTable(k: string, id: string) {
    if (!id) return;
    const { ok, j } = await post("/api/outbound/search", { action: "list_from_table", table_id: id });
    if (!ok) return setErr(j.error);
    const ds = (j.list as string[]).filter((v) => !isPerson(v) && !/linkedin\.com/.test(v)).map((v) => v.replace(/^https?:\/\/(www\.)?/, "").replace(/\/.*$/, ""));
    const cur = chips(k); set(k)({ ...cur, inc: [...new Set([...cur.inc, ...ds])] });
  }
  const r = (k: string, lo: string, hi: string) => ({ ...(num(range(k).min) !== undefined ? { [lo]: num(range(k).min) } : {}), ...(num(range(k).max) !== undefined ? { [hi]: num(range(k).max) } : {}) });
  const filters = useMemo(() => ({
    kind, describe,
    titles: chips("titles").inc, not_titles: chips("titles").exc, ...(chips("titles").inc.length && titleMatch === "exact" ? { title_match: "exact" } : {}),
    seniority: chips("seniority").inc, not_seniority: chips("seniority").exc, departments: chips("departments").inc, not_departments: chips("departments").exc,
    locations: chips("countries").inc, states: chips("states").inc, cities: chips("cities").inc, not_locations: [...chips("countries").exc, ...chips("states").exc, ...chips("cities").exc],
    postal_codes: chips("postal").inc, not_postal_codes: chips("postal").exc,
    industries: chips("industries").inc, not_industries: chips("industries").exc, technologies: chips("tech").inc, not_technologies: chips("tech").exc, keywords: chips("keywords").inc, not_keywords: chips("keywords").exc,
    size_bands: chips("sizes").inc, not_size_bands: chips("sizes").exc,
    funding: chips("funding").inc, company_types: chips("types").inc, domains: linked ? [] : chips("domains").inc, exclude: chips("domains").exc, past_companies: chips("past").inc,
    ...r("emp", "size_min", "size_max"), ...r("founded", "founded_min", "founded_max"), ...r("raised", "raised_min", "raised_max"), ...r("rounds", "rounds_min", "rounds_max"),
    ...(rev.min ? { revenue_min: Number(rev.min) } : {}), ...(rev.max ? { revenue_max: Number(rev.max) } : {}),
    ...(started ? { started_within: Number(started) } : {}), ...(kind === "people" && Number(perCo) > 0 ? { per_company: Math.min(100, Number(perCo)) } : {}),
    ...(exList?.ids.length ? { exclude_list: exList.ids } : {}), ...(linked && into ? { at_table: into } : {}),
  }), [kind, f, rg, rev, titleMatch, started, perCo, describe, exList, linked, into]); // eslint-disable-line react-hooks/exhaustive-deps
  const key = JSON.stringify(filters);
  const filled = Object.values(f).some((c) => c.inc.length || c.exc.length) || Object.values(rg).some((v) => v.min || v.max) || !!(rev.min || rev.max || started || describe.trim() || exList || Number(perCo) > 0);
  const any = filled || linked;
  // : filters change nothing until Search; the count, the first 25 and Save use the
  // filters that were searched. Describing in the box counts as Search.
  const appliedRef = useRef<typeof filters | null>(null);
  const [applied, setApplied] = useState<string | null>(null);
  const [runNext, setRunNext] = useState(false);
  const search = () => { appliedRef.current = filters; setApplied(key); };
  useEffect(() => { if (runNext) { setRunNext(false); search(); } }, [key, runNext]);   // eslint-disable-line react-hooks/exhaustive-deps
  const dirty = any && applied !== key;
  const [c, setC] = useState<Count | null>(null);
  const [floor, setFloor] = useState<number | null>(null);    // "50+ people" while the full count runs
  const [counting, setCounting] = useState(false);
  const [rows, setRows] = useState<{ rows: any[]; cut: number; cut_companies: number } | null>(null); const [loadingRows, setLoadingRows] = useState(false);
  useEffect(() => { setRows(null); }, [applied]);
  useEffect(() => {
    setErr(null); const af = appliedRef.current; if (!applied || !af) { setC(null); setFloor(null); setCounting(false); return; }
    let gone = false;
    const t = setTimeout(async () => {
      setCounting(true); setFloor(null);
      post("/api/outbound/search", { action: "count", quick: true, filters: af }).then(({ ok, j }) => { if (!gone && ok && j.about > 0) setFloor(j.about); });
      const { ok, j } = await post("/api/outbound/search", { action: "count", filters: af });
      if (gone) return;
      setCounting(false); setFloor(null);
      if (ok) setC(j); else { setC(null); setErr(j.error); }
    }, 0);
    return () => { gone = true; clearTimeout(t); };
  }, [applied]); // eslint-disable-line react-hooks/exhaustive-deps
  async function showRows() { setLoadingRows(true); const { ok, j } = await post("/api/outbound/search", { action: "preview", filters: appliedRef.current ?? filters, n: 25 }); setLoadingRows(false); if (ok) { setRows(j);
    // A source with no total answers a count of 1: the rows shown are the floor.
    const n = j.rows?.length ?? 0; setC((c0) => (c0 && n > c0.about ? { ...c0, about: n } : c0)); } else setErr(j.error); }
  // Once the count is in and the filters rest for a moment, the first 25 show on their own; the same filters never load twice.
  const shownFor = useRef<string | null>(null);
  useEffect(() => {
    if (counting || !c || c.about <= 0 || rows || loadingRows || !applied || shownFor.current === applied) return;
    if (kind === "companies" && (c.preview?.length ?? 0) > 0) return;   // companies we already have show free
    shownFor.current = applied; void showRows();
  }, [c, counting, applied, rows, loadingRows]); // eslint-disable-line react-hooks/exhaustive-deps
  const shown = kind === "companies" && !rows ? c?.preview ?? null : rows?.rows ?? null;
  const [importing, setImporting] = useState(false);
  /** One click: the table is made, named from the filters, and opens filling. Into a table when the page was opened
   *  from one. */
  async function addNow(n: number) {
    if (!c) return;
    setImporting(true); setErr(null);
    const picked = [...chips("titles").inc, ...chips("industries").inc, ...chips("cities").inc, ...chips("states").inc, ...chips("seniority").inc].slice(0, 3);
    const name = (linked && info ? `${info.name} · People` : `${kind === "people" ? "People" : "Companies"} · ${picked.length ? picked.join(" · ") : c.description}`).slice(0, 80);
    const target = linked ? null : into;
    const { ok, j } = await post("/api/outbound/search", { action: "import", filters: appliedRef.current ?? filters, limit: n, name, ...(target ? { table_id: target } : { icp_id: icpId }) });
    if (!ok) { setImporting(false); setErr(j.error); return; }
    router.push(`/outbound/t/${j.table_id}?imported=${Number(j.added ?? 0)}${linked && info ? `&linked=${encodeURIComponent(info.name)}` : ""}`);
  }
  function clear() { setF({}); setExc({}); setRg({}); setRev(MM); setTitleMatch("contains"); setStarted(""); setPerCo(""); setDescribe(""); setExList(null); setAsked(null); }
  const LISTS: Record<string, string[]> = { titles: TITLES, seniority: SENIORITY, departments: DEPTS, countries: COUNTRIES, states: STATES, cities: CITIES, industries: INDUSTRIES, sizes: SIZES, keywords: KEYWORDS, tech: TECH, funding: FUNDING };
  const NAMES: Record<string, string> = { titles: "titles", seniority: "seniority", departments: "department", countries: "country", states: "state", cities: "city", industries: "industry", sizes: "size", keywords: "keywords", tech: "technology", funding: "funding" };
  async function send(words: string) {
    words = words.trim(); if (!words || thinking) return;
    setThinking(true); setErr(null);
    const { ok, j } = await post("/api/outbound/search", { action: "to_filters", words, kind, seniority: SENIORITY.join(", "), departments: DEPTS.join(", "), sizes: SIZES.join(", "), funding: FUNDING.join(", ") });
    setThinking(false);
    let got: Record<string, any> | null = ok ? j.filters : null;
    if (!got) { // No Claude connected: pick out the known words ourselves.
      const low = ` ${words.toLowerCase()} `; got = {};
      for (const [k, opts] of Object.entries(LISTS)) { const hit = opts.filter((o) => low.includes(` ${o.toLowerCase()}`)); if (hit.length) got[k] = hit; }
    }
    const next: Record<string, Chips> = {}; const said: string[] = [];
    for (const k of Object.keys(LISTS)) { const v = (got?.[k] ?? []).map(String).filter(Boolean); if (v.length && (kind === "people" || !["titles", "seniority", "departments"].includes(k))) { next[k] = { inc: [...new Set(v)] as string[], exc: [] }; said.push(`${NAMES[k]}: ${v.join(", ")}`); } }
    const emp = { min: got?.emp_min ? String(got.emp_min) : "", max: got?.emp_max ? String(got.emp_max) : "" };
    if (emp.min || emp.max) said.push(`employees ${emp.min || "any"}–${emp.max || "any"}`);
    clear();
    if (!said.length) { setDescribe(words); setAsked({ words, reply: "Searching on your words as written. Add filters on the left to narrow it." }); }
    else { setF(next); if (emp.min || emp.max) setRg({ emp }); setAsked({ words, reply: got?.reply && ok && j.filters ? String(got.reply) : `Set ${said.join(" · ")}. Change any of them on the left.` }); }
    setAsk(""); setRunNext(true);
  }
  const examples = kind === "people" ? ["Heads of Operations at US software companies, 10–200 people", "General Counsel at professional services firms in Texas", "COOs at staffing companies in Chicago"] : ["Software companies in the US with 10–200 employees", "Law firms in New York with 50–500 people", "Staffing companies in Texas that are hiring"];
  const chatBox = (big: boolean) => (
    <div className={`fd-ask ${big ? "big" : ""}`}>
      <div className="fd-askbox"><textarea className="input" rows={big ? 3 : 1} autoFocus={big} placeholder={kind === "people" ? "Describe the people you want" : "Describe the companies you want"} value={ask} onChange={(e) => setAsk(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(ask); } }} />
        <button type="button" className={`lp-send ${ask.trim() ? "on" : ""}`} aria-label="Find them" title="Find them" disabled={thinking || !ask.trim()} onClick={() => send(ask)}>{thinking ? <span className="pl-spin" /> : <Icon name="arrow" size={16} />}</button></div>
      {big && <div className="fd-askex">{examples.map((x) => <button key={x} type="button" disabled={thinking} onClick={() => send(x)}>{x}</button>)}</div>}
    </div>
  );
  const noun = kind === "people" ? "people" : "companies";
  const per = kind === "people" && Number(perCo) > 0 ? Math.min(100, Number(perCo)) : 0;
  const cap = c?.cap ?? 5000;
  const chipF = (k: string, label: string, ph: string, help?: string, reject?: (v: string) => string | null) => <Filter label={label} help={help} exclude={exc[k]} onExclude={toggle(k)}><ChipInput value={chips(k)} onChange={set(k)} placeholder={ph} exclude={exc[k]} reject={reject} /></Filter>;
  const pickF = (k: string, label: string, options: string[], ph: string, help?: string) => <Filter label={label} help={help} exclude={exc[k]} onExclude={toggle(k)}><SearchPick options={options} value={chips(k)} onChange={set(k)} placeholder={ph} exclude={exc[k]} /></Filter>;
  const listLinks = (k: string) => (
    <span className="fd-links small">
      <label className="linkbtn">Import CSV<input type="file" accept=".csv,.xlsx,.txt" hidden onChange={(e) => { companiesFromFile(k, e.target.files?.[0]); e.target.value = ""; }} /></label>
      <span className="dim">·</span>
      <span className="fd-uselist"><span className="linkbtn">Use a list</span><select aria-label="Use a list" value="" onChange={(e) => companiesFromTable(k, e.target.value)}><option value="">Use a list</option>{tables.filter((t) => t.id !== into).map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select></span>
    </span>
  );
  const listF = (k: string, label: string, help: string) => (
    <Filter label={label} help={help} exclude={exc[k]} onExclude={toggle(k)}>
      <ChipInput value={chips(k)} onChange={set(k)} placeholder="acme.com, Globex..." exclude={exc[k]} reject={(v) => (isPerson(v) ? "Person URLs are rejected." : null)} />
      {listLinks(k)}
    </Filter>
  );
  const headCount = !any || !applied ? `All ${noun}` : counting ? (floor ? `${floor >= 50 ? "50+" : `${nf(floor)}+`} ${noun}` : "Searching...") : c ? `${nf(c.about)}${c.plus ? "+" : ""} ${noun}` : `All ${noun}`;
  return (
    <div className="pl-full lf-page">
      <aside className="lf-side">
        <div className="lf-sidehead"><div className="chips lf-kind" role="tablist" aria-label="Find">{([["people", "People", "users"], ["companies", "Companies", "building"]] as const).map(([k, l, ic]) => <Link key={k} role="tab" aria-selected={kind === k} className={kind === k ? "on" : ""} href={`/outbound/find/${k}`}><Icon name={ic} size={13} />{l}</Link>)}</div>{filled && <button type="button" className="linkbtn small" onClick={clear}>Clear all</button>}</div>
        <div className="lf-scroll">
          {kind === "people" && <>
            <Filter label="Job title" help={titleMatch === "exact" ? "Only that exact title matches." : "Matched as a phrase in the current title."} exclude={exc.titles} onExclude={toggle("titles")}>
              <SearchPick options={TITLES} value={chips("titles")} onChange={set("titles")} placeholder="Any title" search="Search or type a title…" exclude={exc.titles}
                before={<select className="input ob-select fd-match" aria-label="Match" value={titleMatch} onChange={(e) => setTitleMatch(e.target.value as "contains" | "exact")}><option value="contains">Contains</option><option value="exact">Exact</option></select>} />
            </Filter>
            {pickF("seniority", "Seniority", SENIORITY, "Any seniority", "Excluding keeps people with no seniority recorded.")}
            {pickF("departments", "Department", DEPTS, "Any department")}
            <Filter label="Started in this role" help="New decision makers"><select className="input ob-select" value={started} onChange={(e) => setStarted(e.target.value)}>{STARTED.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></Filter>
          </>}
          {pickF("countries", "Country", COUNTRIES, "Any country")}
          {pickF("states", "State or province", STATES, "Any state or province")}
          {pickF("cities", "City", CITIES, "Any city")}
          {chipF("postal", "Postal code", "94105, 10001...", "Exact match. Add a country to keep it to one country.")}
          {kind === "people" && <div className="lf-group">Company</div>}
          <Filter label="Industry" exclude={exc.industries} onExclude={toggle("industries")} >
            <SearchPick options={INDUSTRIES} value={chips("industries")} onChange={set("industries")} exclude={exc.industries} placeholder="Any industry" search="Search or type industry..." />
          </Filter>
          <Filter label="Employees" help="Leave a side blank for no limit"><Range v={range("emp")} on={setRange("emp")} label="Employees" /></Filter>
          {pickF("sizes", "Company size", SIZES, "Any size", "Companies with no size recorded are left out")}
          <Filter label="Revenue" help="Estimated annual revenue"><div className="fd-two">
            <select className="input ob-select" aria-label="Revenue from" value={rev.min} onChange={(e) => setRev({ ...rev, min: e.target.value })}>{MONEY.map(([v, l]) => <option key={v} value={v}>{v ? `From ${l}` : "Any revenue"}</option>)}</select>
            <select className="input ob-select" aria-label="Revenue to" value={rev.max} onChange={(e) => setRev({ ...rev, max: e.target.value })}>{MONEY.map(([v, l]) => <option key={v} value={v}>{v ? `To ${l}` : "To any"}</option>)}</select></div></Filter>
          {pickF("types", "Company type", TYPES, "Any type")}
          {pickF("keywords", "Keywords", KEYWORDS, "Any keyword", "Words in what the company does")}
          {pickF("tech", "Technologies they use", TECH, "Any technology", "Found on their website")}
          {pickF("funding", "Funding stage", FUNDING, "Any stage")}
          {kind === "people" ? <>
            {!linked && listF("domains", "At specific companies", "Press Enter after each company or domain")}
            {listF("past", "Past employers", "Press Enter after each company or domain")}
            <Filter label="Company founded" help="Companies with none recorded never match"><Range v={range("founded")} on={setRange("founded")} label="Company founded" /></Filter>
            <Filter label="Company total funding (USD)" help="Companies with none recorded never match"><Range v={range("raised")} on={setRange("raised")} label="Company total funding" /></Filter>
            <Filter label="Company funding rounds" help="Companies with none recorded never match"><Range v={range("rounds")} on={setRange("rounds")} label="Company funding rounds" /></Filter>
          </> : <>
            <Filter label="Founded" help="Companies with none recorded never match"><Range v={range("founded")} on={setRange("founded")} label="Founded" /></Filter>
            <Filter label="Total funding (USD)" help="Companies with none recorded never match"><Range v={range("raised")} on={setRange("raised")} label="Total funding" /></Filter>
            <Filter label="Funding rounds" help="Companies with none recorded never match"><Range v={range("rounds")} on={setRange("rounds")} label="Funding rounds" /></Filter>
            {chipF("domains", "Domains", "acme.com, globex.com...", "Press Enter after each domain")}
          </>}
          <Filter label="Exclusions" link={<button type="button" className="lf-exc fd-exlink" aria-expanded={exOpen} onClick={() => setExOpen(!exOpen)}>Exclude a list</button>}
            help={kind === "people" ? "Leave out people you already have" : "Leave out companies you already have"}>
            {exOpen && <div className="fd-exbox">
              <label className="btn small ghost">Upload a file<input type="file" accept=".csv,.xlsx,.txt" hidden onChange={(e) => { exFromFile(e.target.files?.[0]); e.target.value = ""; }} /></label>
              <select className="input ob-select" aria-label="From a table" value="" onChange={(e) => exFromTable(e.target.value)}><option value="">One of your tables…</option>{tables.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select>
            </div>}
            {exList && <span className="lf-chips"><span className="lf-chip exc">{nf(exList.ids.length)} from {exList.from}<button type="button" aria-label="Stop leaving them out" onClick={() => setExList(null)}>×</button></span></span>}
          </Filter>
          {kind === "people" && <Filter label="Limit per company" help="Most senior first, up to 100">
            <input className="input" type="number" min={1} max={100} placeholder="No limit" value={perCo} onChange={(e) => setPerCo(e.target.value)} /></Filter>}
        </div>
        <div className="lf-go"><button className="btn primary" disabled={!any || !dirty || counting} onClick={search}>{counting ? "Searching…" : applied ? "Search again" : "Search"}</button></div>
      </aside>
      <section className="lf-main">
        <div className="lf-mainhead">
          <span className="row" style={{ gap: 8 }}><b>{headCount}</b>{counting && <span className="pl-spin" />}</span>
          <span className="grow" />
          {!into && icps.length > 0 && <select className="input" style={{ width: "auto", height: 30, fontSize: 13 }} aria-label="Who this list is for" value={icpId}
            onChange={(e) => { const id = e.target.value; setIcpId(id); const x = icps.find((i) => i.id === id); if (x) applyIcp(x.fields, true); else { clear(); setFromIcp(false); } }}>
            {icps.map((x) => <option key={x.id} value={x.id}>For: {x.name}</option>)}
            <option value="none">No ICP: just this search</option>
          </select>}
          {fromIcp && <span className="small dim fd-fromicp">From the ICP · <button type="button" className="linkbtn small" onClick={() => { clear(); setFromIcp(false); }}>Clear</button></span>}
          {dirty && applied && <span className="small" style={{ color: "var(--wn)" }}>Filters changed · Search to update</span>}
          {c && c.about > 0 && applied && <AddToTable kind={kind} c={c} cap={cap} busy={importing} target={into && !linked ? intoName ?? "the table" : null} disabled={counting || importing || dirty} onAdd={addNow} />}
        </div>
        {linked && info && <div className="fd-banner"><Icon name="info" size={15} /><span>Finding people at the companies in “{info.name}”. The people table you import stays linked: that table gets a People search column, and while its Auto-run is on, the people at companies added to it are added to the people table automatically.</span></div>}
        {err && <div className="pl-act err">{err}</div>}
        {any && <div className="fd-chatline">{asked && <div className="fd-said"><span className="fd-you">{asked.words}</span><span className="small"><Icon name="sparkles" size={13} /> {asked.reply}</span></div>}{chatBox(false)}</div>}
        {importing ? <Skeleton kind={kind} />
          : !any ? <div className="fd-start"><b className="fd-hello">{kind === "people" ? "Who are you looking for?" : "Which companies are you looking for?"}</b>{chatBox(true)}<span className="small dim">Or use the filters on the left.</span></div>
          : !applied ? <div className="lf-empty"><Icon name="search" size={22} /><b>Your filters are set</b><span className="small dim">Press Search to see who matches. Nothing is saved until you save the list.</span></div>
          : shown && shown.length ? <div className="tcard lf-results"><table className="dt"><thead><tr><th>#</th>{kind === "people" ? <><th>Name</th><th>Experiences</th><th>Location</th><th><span className="row" style={{ gap: 4 }}><Icon name="link" size={12} />LinkedIn URL</span></th></> : <><th>Company</th><th>Domain</th><th>Industry</th><th className="num">Employees</th><th>Country</th></>}</tr></thead>
            <tbody>{shown.map((r, i) => <tr key={i}><td className="dim">{i + 1}</td>{kind === "people" ? <><td><b>{r.full_name ?? r.name}</b></td><td>{r.title ?? ""}{r.company ? <span className="dim"> · {r.company}</span> : null}</td><td className="dim">{r.location ?? r.country ?? ""}</td><td>{r.linkedin ? <a href={r.linkedin} target="_blank" rel="noreferrer">{String(r.linkedin).replace(/^https?:\/\/(www\.)?linkedin\.com\/in\//, "in/").replace(/\/$/, "")}</a> : ""}</td></>
              : <><td><b>{r.company}</b></td><td className="dim">{r.domain}</td><td>{r.industry ?? ""}</td><td className="num">{r.employees ?? ""}</td><td>{r.country ?? ""}</td></>}</tr>)}</tbody></table>
            <div className="fd-under">
              {per > 0 && rows && rows.cut > 0 && <span className="tiny dim">The limit of {per} per company took {nf(rows.cut)} off this page, across {nf(rows.cut_companies)} {rows.cut_companies === 1 ? "company" : "companies"}. The count above is before the limit.</span>}
              {c && <span className="tiny dim">Showing the first {nf(shown.length)} of {nf(c.about)}{c.plus ? "+" : ""} matches. Add them to a table to get the rest.</span>}
            </div>
            {kind === "companies" && !rows && <div className="lf-more"><span className="tiny dim">Companies we already have (free).</span><span className="row" style={{ gap: 8 }}><span className="tiny dim">about {cents(c?.estimate["25"] ?? 0)}</span><button className="btn small" disabled={loadingRows} onClick={showRows}>{loadingRows ? "Looking..." : "Show 25 matches"}</button></span></div>}</div>
          : c && c.about > 0 ? <div className="lf-empty"><span className="pl-spin" /><b>{nf(c.about)}{c.plus ? "+" : ""} {noun} match</b><span className="small dim lf-desc" title={c.description}>{c.description}</span><span className="tiny dim">Loading the first 25…</span></div>
          : <div className="lf-empty">{counting ? <span className="pl-spin" /> : <Icon name="search" size={22} />}<b>{counting ? `Searching ${noun}...` : "No matches"}</b><span className="small dim">{counting ? "" : "Loosen a filter."}</span></div>}
      </section>
    </div>
  );
}

/** Rows that stand in while the new table loads. */
function Skeleton({ kind }: { kind: Kind }) {
  const w = kind === "people" ? [140, 220, 120, 160] : [160, 120, 140, 60, 80];
  return (
    <div className="tcard lf-results" aria-busy="true" aria-label="Importing">
      <table className="dt"><tbody>{Array.from({ length: 8 }, (_, i) => <tr key={i}><td className="dim">{i + 1}</td>{w.map((x, j) => <td key={j}><span className="skelb fd-skel" style={{ width: x - ((i * 17 + j * 23) % 40) }} /></td>)}</tr>)}</tbody></table>
    </div>
  );
}

/** "Save 100 to a new list" with how many in its menu (25, 100, 500, all); one click makes the table and opens it.
 *  Starts at 100, not every match; anything over about $5 asks for a yes with the dollar cost first. */
const CONFIRM_OVER = 500;   // cents
function AddToTable({ kind, c, cap, busy, disabled, target, onAdd }: { kind: Kind; c: Count; cap: number; busy: boolean; disabled: boolean; target: string | null; onAdd: (n: number) => void }) {
  const [open, setOpen] = useState(false);
  const all = Math.min(c.about, cap);
  const [n, setN] = useState(0);
  const pick = n > 0 ? Math.min(n, all) : Math.min(100, all);
  const [ask, setAsk] = useState(false);
  useEffect(() => { if (!open) return; const off = () => setOpen(false); addEventListener("click", off); return () => removeEventListener("click", off); }, [open]);
  useEffect(() => { setAsk(false); }, [pick, c.about]);
  const perRow = (c.estimate?.["5000"] ?? 0) / 5000;
  const credits = (k: number) => perRow * k;
  const opts = [...new Set([25, 100, 500, all].filter((k) => k <= all))];
  const label = target ? `Add ${nf(pick)} to ${target}` : `Save ${nf(pick)} to a new list`;
  const cost = credits(pick);
  const go = () => { if (cost > CONFIRM_OVER && !ask) return setAsk(true); setAsk(false); onAdd(pick); };
  return (
    <span className="fd-add" onClick={(e) => e.stopPropagation()}>
      {ask ? <span className="row fd-addask" role="alertdialog" aria-label="Confirm cost" style={{ gap: 8 }}><span className="tiny dim">{nf(pick)} {kind === "people" ? "people" : "companies"} cost about {cents(cost)}</span><button className="btn small ghost" onClick={() => setAsk(false)}>Cancel</button><button className="btn primary" disabled={disabled} onClick={go}>{`Spend ${cents(cost)}`}</button></span> : <>
      {cost > 0 && <span className="tiny dim" style={{ alignSelf: "center", marginRight: 8 }}>about {cents(cost)}</span>}
      <button className="btn primary fd-addgo" disabled={disabled} title={`${kind === "people" ? "People" : "Companies"} land in ${target ?? "a new table"}, which opens and fills as they come in`} onClick={go}>{busy ? "Adding…" : label}</button>
      <button className="btn primary fd-addmore" aria-label="How many" aria-expanded={open} disabled={disabled} onClick={() => setOpen(!open)}><Icon name="down" size={13} /></button>
      </>}
      {open && <div className="pl-menu fd-addmenu" role="menu">
        {opts.map((k) => <button key={k} role="menuitemradio" aria-checked={k === pick} onClick={() => { setN(k); setOpen(false); }}><span className="grow">{k === all ? `All ${nf(all)}` : nf(k)}</span><span className="tiny dim">{cents(credits(k))}</span>{k === pick && <Icon name="check2" size={13} />}</button>)}
        {c.about > cap && <span className="tiny dim" style={{ padding: "4px 8px" }}>Up to {nf(cap)} at a time</span>}
      </div>}
    </span>
  );
}
