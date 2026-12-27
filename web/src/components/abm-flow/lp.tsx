"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
import { everyVisible } from "@/lib/poll";
// Personalized pages: the list, "New page" (a proven template, a page you like, or a brief), and one page with three tabs:
// Page (edit sections; click a part to set how it changes per company), Companies (5 samples, then the rest; each
// company's version, what changed and why, edit, revert, approve) and Publish (address, the subdomain, live).
// Hosted on the customer's subdomain; served by pipeline/abm-lp.
import Link from "next/link";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Empty, ErrorLine, PageHeader, Section, Status } from "@/components/ui";
import { FIELDS, KIND_LABEL, MARK_KIND, computed, partId, partLabel, type How, type Kind, type LpAccount, type LpPage, type LpVersion, type PartRule } from "@/lib/lp";
import { GROUPS, GROUP_TINT, TAG, TAGS, fillTags, hasTags, tagGaps, tagsIn, type Gap } from "@/lib/abm-lp-tags";
import { Hover, TagInput, TagStyles, type TagData } from "@/components/tag-input";
import { renderPage, type Brand } from "@/pipeline/abm-lp/render";
import { STAGES, STAGE_LABEL } from "@/lib/abm-flow";
import { DesignStrip } from "@/components/lp-pages/design-strip";
import { StagePill } from "./ui";
import { Status as Say } from "@/components/agent-frame/ui";
import { PROXY_HOSTS, proxySnippet, sitemapUrl, type ProxyHost } from "@/lib/lp-seo";

async function api<T>(path: string, body?: unknown, method = "POST"): Promise<T> {
  const r = await fetch(path, body === undefined && method === "POST" ? { cache: "no-store" } : { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}
function useLoad<T>(path: string): [T | null, string, () => void] {
  const [v, setV] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => { api<T>(path).then((x) => { setV(x); setErr(""); }).catch((e) => setErr(e.message)); }, [path]);
  useEffect(load, [load]);
  return [v, err, load];
}
const copy = (itemText: string) => { void navigator.clipboard?.writeText(itemText); };
const HOW: { k: How; label: string; hint: string }[] = [
  { k: "same", label: msg("Same for everyone"), hint: "" }, { k: "field", label: msg("Changes per company"), hint: "tags" },
  { k: "claude", label: "AI-personalized", hint: msg("from research") }, { k: "rule", label: msg("Rule by industry"), hint: "" }, { k: "stage", label: msg("By funnel stage"), hint: "" },
];
const HOW_TINT: Record<How, string> = { same: "var(--n300)", field: "#7c3aed", claude: "var(--acc)", rule: "#d98a0b", stage: "#0891b2" };

// ---- the list ----------------------------------------------------------------------------------------------------------
type ListItem = LpPage & { versions: Record<string, number> };
export function HostedPages() {
  const [v, err, load] = useLoad<{ pages: ListItem[] }>("/api/abm/lp/pages");
  if (err && !v) return <ErrorLine onRetry={load}>{tx(err)}</ErrorLine>;
  if (!v) return <div className="small dim">{t("Loading pages…")}</div>;
  return (
    <Section title={<>{t("Pages made here")} <span className="dim" style={{ fontWeight: 400 }}>{t("hosted on your subdomain · a version per company")}</span></>} action={<Link className="btn primary small" href="/pages/new?from=abm">{t("New page")}</Link>}>
      {!v.pages.length ? <DesignStrip title={t("Start from a design")} sub={t("A version for each target company · click one to start")} then="companies" /> : (
        <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Page")}</th><th>{t("Address")}</th><th className="num">{t("Approved")}</th><th className="num">{t("To review")}</th><th>{t("Status")}</th></tr></thead>
          <tbody>{v.pages.map((p) => <tr key={p.id}><td><Link className="lnk" href={`/pages/${p.id}`}>{p.name}</Link></td><td className="small dim">/{p.slug}</td>
            <td className="num">{p.versions.approved ?? 0}</td><td className="num">{(p.versions.draft ?? 0) + (p.versions.failed ?? 0) || <span className="sub">—</span>}</td>
            <td>{p.status === "live" ? <Status tone="good">{t("Live")}</Status> : <Status tone="mute">{t("Draft")}</Status>}</td></tr>)}</tbody></table></div>)}
    </Section>
  );
}

// ---- new page: a gallery of real pages, each a template ------------------------------------------------------------------
// ABM › New page is the one gallery at /pages/new.

type Acc = Omit<LpAccount, "facts"> & { facts: number };
type View = { page: LpPage; versions: LpVersion[]; accounts: Acc[]; brand: Brand; url: string; links: Record<string, string>; domain: { host: string; path?: string; proxy?: string; status: string; cert: string; error: string | null; target: string } | null; forms: number; tag?: { seen: boolean; personalize: boolean; allowed: boolean } };

export function HostedPage({ id }: { id: string }) {
  const [v, err, load] = useLoad<View>(`/api/abm/lp/pages/${id}`);
  // Pages made here edit on the canvas editor (/pages/<id>); this screen keeps Companies and Publish (?tab=).
  const [tab, setTab] = useState<"page" | "companies" | "publish">(() => { const itemText = typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get("tab"); return itemText === "companies" || itemText === "publish" ? itemText : "page"; });
  useEffect(() => { if (v && !v.page.site && tab === "page") setTab("companies"); }, [v, tab]);
  const writing = v?.versions.some((x) => x.status === "writing");
  useEffect(() => { if (!writing) return; return everyVisible(load, 3000); }, [writing, load]);
  if (err && !v) return <ErrorLine onRetry={load}>{tx(err)}</ErrorLine>;
  if (!v) return <div className="small dim">{t("Loading…")}</div>;
  const approved = v.versions.filter((x) => x.status === "approved").length;
  // A page built on the canvas is edited and published in the /pages editor. Here it only keeps its domain
  // (the editor's "Your domain") and, for old links, its companies; the page itself goes to the editor.
  if (!v.page.site && tab === "page") { if (typeof window !== "undefined") window.location.replace(`/pages/${id}`); return <div className="small dim">{t("Opening the page editor…")}</div>; }
  if (!v.page.site && tab === "publish") return (
    <div className="col" style={{ gap: 20 }}>
      <PageHeader back={[`/pages/${id}`, v.page.name]} title={t("Your domain")} sub={<>{v.page.status === "live" ? <Status tone="good">{t("Live")}</Status> : <Status tone="mute">{t("Draft")}</Status>} · {v.url.replace(/^https:\/\//, "")}</>} />
      <DomainOnly v={v} reload={load} />
    </div>
  );
  return (
    <div className="col" style={{ gap: 20 }}>
      <TagStyles />
      <PageHeader back={["/abm/pages", t("Pages")]} title={v.page.name} sub={<>{v.page.status === "live" ? <Status tone="good">{t("Live")}</Status> : <Status tone="mute">{t("Draft")}</Status>} {t("· {value} · {approved} of {length} companies approved", { value: v.url.replace(/^https:\/\//, ""), approved, length: v.accounts.length })}</>}
        actions={v.page.site ? <a className="btn" href={v.page.site.url} target="_blank" rel="noreferrer">{t("Open your page")}</a> : <a className="btn" href={`/api/abm/lp/pages/${id}/preview`} target="_blank" rel="noreferrer">{t("Open preview in a tab")}</a>} />
      <div className="chips">
        {v.page.site ? <button className={tab === "page" ? "on" : ""} onClick={() => setTab("page")}>{t("Page")}</button> : <Link href={`/pages/${id}`} className="lnk" style={{ padding: "4px 8px", fontSize: "var(--t-md)" }}>{t("Page editor")}</Link>}
        <button className={tab === "companies" ? "on" : ""} onClick={() => setTab("companies")}>{t("Companies")} <span className="dim">{v.versions.length}/{v.accounts.length}</span></button>
        <button className={tab === "publish" ? "on" : ""} onClick={() => setTab("publish")}>{t("Publish")}</button>
      </div>
      {tab === "page" && (v.page.site ? <SiteEditor key={v.page.updatedAt} page={v.page} onSaved={load} accounts={v.accounts} industries={[...new Set(v.accounts.map((a) => a.industry).filter((x): x is string => !!x))]} /> : <PageEditor key={v.page.updatedAt} v={v} onSaved={load} />)}
      {tab === "companies" && <Companies v={v} reload={load} />}
      {tab === "publish" && <Publish v={v} reload={load} />}
    </div>
  );
}

const HOW_TIP: Record<How, string> = {
  same: msg("Every account sees these exact words."),
  field: msg("Tags in the words fill with each account’s data (name, city, their pain…). No value: the tag’s fallback shows."),
  claude: msg("Your Claude writes it for each account from its research, within your instruction and length. You review each one."),
  rule: msg("Different words per industry. Other industries see the words in the field."),
  stage: msg("Different words per funnel stage. Changes as the account moves."),
};
/** Every text field of the page, with its label, for checks. */
const textFields = (p: LpPage) => p.sections.flatMap((s) => FIELDS[s.kind].filter((f) => !f.link || f.key === "image").map((f) => ({ id: partId(s.id, f.key), label: partLabel(p, partId(s.id, f.key)), text: [s.f[f.key] ?? "", p.parts[partId(s.id, f.key)]?.fallback ?? "", ...(p.parts[partId(s.id, f.key)]?.rules ?? []).map((x) => x.then), ...Object.values(p.parts[partId(s.id, f.key)]?.byStage ?? {})].join("\n") })));
const usedTags = (p: LpPage) => [...new Set(textFields(p).flatMap((f) => tagsIn(f.text).map((itemText) => itemText.key)))];
const missingFor = (p: LpPage, a?: Acc) => (a ? usedTags(p).filter((k) => !a.tags?.[k]) : []);
const best = (accs: Acc[]) => [...accs].sort((x, y) => Object.keys(y.tags ?? {}).length - Object.keys(x.tags ?? {}).length)[0]?.id ?? "";

function PageEditor({ v, onSaved }: { v: View; onSaved: () => void }) {
  const page = v.page;
  const [p, setP] = useState<LpPage>(page); const [sel, setSel] = useState<string>(partId(page.sections[0]?.id ?? "", "headline"));
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [add, setAdd] = useState<Kind>("benefits");
  const [mode, setMode] = useState<"edit" | "preview">("edit"); const [accId, setAccId] = useState(() => best(v.accounts));
  const dirty = JSON.stringify(p) !== JSON.stringify(page);
  const upd = (fn: (x: LpPage) => void) => setP((cur) => { const x = structuredClone(cur); fn(x); return x; });
  const save = async () => { setBusy(true); setErr(""); try { await api(`/api/abm/lp/pages/${p.id}`, { name: p.name, slug: p.slug, sections: p.sections, parts: p.parts, seo: p.seo }, "PUT"); onSaved(); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  const move = (i: number, d: number) => upd((x) => { const j = i + d; if (j < 0 || j >= x.sections.length) return; [x.sections[i], x.sections[j]] = [x.sections[j]!, x.sections[i]!]; });
  const [secId, key] = sel.split("."); const selSec = p.sections.find((s) => s.id === secId); const selText = selSec?.f[key!] ?? "";
  const rule: PartRule = p.parts[sel] ?? { how: hasTags(selText) ? "field" : "same" };
  const setRule = (r: PartRule | null) => upd((x) => {
    const s = x.sections.find((y) => y.id === secId);
    if (!r || r.how === "same") { delete x.parts[sel]; if (s && hasTags(s.f[key!])) s.f[key!] = fillTags(s.f[key!] ?? "", null).text; }
    else x.parts[sel] = r;
  });
  const setText = (i: number, k: string, link: boolean, itemText: string) => upd((x) => {
    x.sections[i]!.f[k] = itemText; if (link) return;
    const id = partId(x.sections[i]!.id, k), r = x.parts[id];
    if (hasTags(itemText) && !r) x.parts[id] = { how: "field" };
    if (!hasTags(itemText) && r?.how === "field" && !r.fallback) delete x.parts[id];
  });
  const acc = v.accounts.find((a) => a.id === accId);
  const have = useMemo(() => { const h: Record<string, number> = {}; for (const a of v.accounts) for (const k of Object.keys(a.tags ?? {})) h[k] = (h[k] ?? 0) + 1; return h; }, [v.accounts]);
  const data: TagData = { values: acc?.tags, have, total: v.accounts.length };
  const changing = p.sections.reduce((n, s) => n + FIELDS[s.kind].filter((f) => !f.link && (p.parts[partId(s.id, f.key)] || hasTags(s.f[f.key]))).length, 0);
  const industries = [...new Set(v.accounts.map((a) => a.industry).filter((x): x is string => !!x))];
  const missing = missingFor(p, acc);
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <input className="input" style={{ width: 260 }} value={p.name} onChange={(e) => upd((x) => { x.name = e.target.value; })} aria-label={t("Page name")} />
        <span className="small dim">/</span><input className="input" style={{ width: 200 }} value={p.slug} onChange={(e) => upd((x) => { x.slug = e.target.value; })} aria-label={t("Address")} />
        <div className="chips" style={{ marginLeft: 4 }}><button className={mode === "edit" ? "on" : ""} onClick={() => setMode("edit")}>{t("Edit")}</button><button className={mode === "preview" ? "on" : ""} onClick={() => setMode("preview")}>{t("Preview")}</button></div>
        <span className="grow" />
        {v.accounts.length > 0 && <AccountPicker accounts={v.accounts} value={accId} onChange={setAccId} page={p} label={t("Preview as")} />}
        <Say assertive className="small warnt">{tx(err)}</Say>
        <button className="btn primary" disabled={!dirty || busy} onClick={save}>{busy ? t("Saving…") : dirty ? t("Save changes") : t("Saved")}</button>
      </div>
      {mode === "preview" ? <PreviewAs v={v} p={p} acc={acc} /> : (
      <div className="row" style={{ gap: 16, alignItems: "flex-start", flexWrap: "wrap" }}>
        <div className="col" style={{ gap: 10, flex: "999 1 560px", minWidth: 0 }}>
          <div className="row tiny dim" style={{ gap: 12, flexWrap: "wrap" }}>
            <span>{tn(changing, "{count} part change per company", "{count} parts change per company")}</span>
            <span>{t("Type")} <code style={{ background: "var(--n100)", padding: "0 4px", borderRadius: 4 }}>{"{"}</code> {t("in a field to add a tag")}</span>
          </div>
          {p.sections.map((s, i) => (
            <div key={s.id} className="card col" style={{ gap: 12, padding: 16 }}>
              <div className="spread"><b className="small">{tx(KIND_LABEL[s.kind])}</b><span className="row" style={{ gap: 4 }}>
                <button className="btn ghost small" disabled={!i} onClick={() => move(i, -1)} aria-label={t("Move up")}>↑</button><button className="btn ghost small" disabled={i === p.sections.length - 1} onClick={() => move(i, 1)} aria-label={t("Move down")}>↓</button>
                <button className="btn ghost small" onClick={() => upd((x) => { x.sections.splice(i, 1); for (const k of Object.keys(x.parts)) if (k.startsWith(`${s.id}.`)) delete x.parts[k]; })}>{t("Remove section")}</button></span></div>
              {FIELDS[s.kind].map((f) => {
                const pid = partId(s.id, f.key); const text = s.f[f.key] ?? ""; const r = p.parts[pid]; const how: How = r?.how ?? (hasTags(text) ? "field" : "same"); const on = sel === pid;
                const img = f.key === "image"; const plainLink = f.link && !img;
                const filled = acc && (hasTags(text) || r) ? fillPreview(p, pid, text, acc, v.versions) : null;
                return (
                  <div key={f.key} className="col" style={{ gap: 4 }} onFocusCapture={() => !plainLink && setSel(pid)}>
                    <span className="row tiny" style={{ gap: 6 }}><span className="dim">{tx(f.label)}</span>
                      {!plainLink && (how !== "same" || on) && <Hover tip={tx(HOW_TIP[how])}><button type="button" className="btn ghost small" style={{ padding: "0 6px", height: 20, color: how === "same" ? "var(--dim)" : HOW_TINT[how] }} onClick={() => setSel(pid)}>{how === "same" ? t("Same for everyone") : `● ${tx(HOW.find((h) => h.k === how)!.label)}`}</button></Hover>}</span>
                    {plainLink ? <input className="input" value={text} onChange={(e) => setText(i, f.key, true, e.target.value)} placeholder="https://… or #form" aria-label={tx(f.label)} />
                      : <TagInput label={`${KIND_LABEL[s.kind]} · ${f.label}`} value={text} onChange={(itemText) => setText(i, f.key, !!f.link, itemText)} multiline={f.long || f.list} imageOnly={img} active={on} data={data} onFocus={() => setSel(pid)} placeholder={img ? t("https://… or { } for their logo") : undefined} />}
                    {filled && <span className="tiny" style={{ color: filled.missing ? "var(--wn)" : "var(--n500)", paddingLeft: 2 }}>{t("{name} sees:", { name: acc!.name })} {filled.text || <i>{t("nothing")}</i>}{filled.note ? <span className="dim"> · {tx(filled.note)}</span> : null}</span>}
                  </div>); })}
            </div>))}
          <div className="row" style={{ gap: 8 }}><select className="input" style={{ width: "auto" }} value={add} onChange={(e) => setAdd(e.target.value as Kind)} aria-label={t("Section")}>{(Object.keys(FIELDS) as Kind[]).map((k) => <option key={k} value={k}>{tx(KIND_LABEL[k])}</option>)}</select>
            <button className="btn small" onClick={() => upd((x) => { x.sections.push({ id: `s${Date.now().toString(36)}`, kind: add, f: Object.fromEntries(FIELDS[add].map((f) => [f.key, ""])) }); })}>{t("Add section")}</button></div>
        </div>
        <div className="col" style={{ gap: 12, flex: "1 1 320px", maxWidth: 380, position: "sticky", top: 16 }}>
          <RulePanel title={partLabel(p, sel)} rule={rule} setRule={setRule} industries={industries}
            tags={tagsIn(selText).map((itemText) => ({ ...itemText, have: have[itemText.key] ?? 0 }))} total={v.accounts.length} />
          {acc && <AccountData acc={acc} used={usedTags(p)} missing={missing} total={v.accounts.length} have={have} />}
        </div>
      </div>)}
    </div>
  );
}

/** One field as an account sees it: AI parts show their written words or "written when published". */
function fillPreview(p: LpPage, pid: string, text: string, acc: Acc, versions: LpVersion[]): { text: string; missing: boolean; note?: string } {
  const r = p.parts[pid]; const ver = versions.find((x) => x.accountId === acc.id);
  if (r?.how === "claude") return ver?.values[pid] ? { text: ver.values[pid]!, missing: false, note: t("written by your Claude") } : { text: fillTags(text, acc.tags).text, missing: false, note: t("AI writes it when published") };
  const live = computed({ ...p, parts: r ? { [pid]: r } : {} }, { ...acc, facts: [] }, acc.tags?.["you.name"] ?? "").values[pid];
  const f = fillTags(text, acc.tags);
  if (live !== undefined) return { text: live, missing: !!f.missing.length && !r?.fallback, note: f.fallbacks.length ? t("fallback for {value1}", { value1: f.fallbacks.map((k) => TAG[k]?.label ?? k).join(", ") }) : undefined };
  return { text: f.missing.length && r?.fallback ? fillTags(r.fallback, acc.tags).text : f.text, missing: !!f.missing.length && !r?.fallback, note: f.missing.length ? t("no {value1}", { value1: f.missing.map((k) => TAG[k]?.label ?? k).join(", ") }) : f.fallbacks.length ? t("fallback for {value1}", { value1: f.fallbacks.map((k) => TAG[k]?.label ?? k).join(", ") }) : undefined };
}

/** Pick the account the editor previews as: search, logo, industry, how many tags it's missing. */
function AccountPicker({ accounts, value, onChange, page, label }: { accounts: Acc[]; value: string; onChange: (id: string) => void; page: LpPage; label: string }) {
  const [open, setOpen] = useState(false); const [q, setQ] = useState(""); const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { if (!open) return; const f = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, [open]);
  const a = accounts.find((x) => x.id === value);
  const list = accounts.filter((x) => !q || `${x.name} ${x.industry ?? ""}`.toLowerCase().includes(q.toLowerCase()));
  return (
    <div ref={ref} style={{ position: "relative" }}>
      <button type="button" className="btn" onClick={() => setOpen(!open)} style={{ gap: 8 }} aria-haspopup="listbox">
        <span className="tiny dim">{tx(label)}</span>{a && <Logo name={a.name} />}<b className="small">{a?.name ?? t("Pick an account")}</b><span className="dim">▾</span></button>
      {open && <div className="tgm" style={{ left: "auto", right: 0, width: 340, maxWidth: 340 }}>
        <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Search {length} accounts", { length: accounts.length })} aria-label={t("Search accounts")} />
        <div className="tgm-l" role="listbox">{list.map((x) => { const m = missingFor(page, x).length; return (
          <button type="button" key={x.id} role="option" aria-selected={x.id === value} className={`tgm-i${x.id === value ? " on" : ""}`} onClick={() => { onChange(x.id); setOpen(false); }}>
            <Logo name={x.name} /><b>{x.name}</b><u className={m ? "lo" : ""}>{m ? t("{m} missing", { m }) : t("all tags")}</u><em>{[x.industry, x.tags?.["company.city"], x.stage ? STAGE_LABEL[x.stage] : ""].filter(Boolean).join(" · ")}</em></button>); })}</div>
      </div>}
    </div>
  );
}
// Initials, not a favicon fetched from a third party (UI audit: no outside call from the desktop app).
const Logo = ({ name, size = 16 }: { name?: string; size?: number }) => name ? <span aria-hidden style={{ width: size, height: size, borderRadius: 4, flex: "none", display: "inline-flex", alignItems: "center", justifyContent: "center", background: "var(--n100)", color: "var(--n600, currentColor)", fontSize: Math.round(size * 0.6), fontWeight: 600, lineHeight: 1 }}>{name.trim().charAt(0).toUpperCase()}</span> : null;

/** What we know about the preview account: every tag's value, grouped, the ones this page uses first. */
function AccountData({ acc, used, missing, total, have }: { acc: Acc; used: string[]; missing: string[]; total: number; have: Record<string, number> }) {
  const [all, setAll] = useState(false);
  const shown = TAGS.filter((itemText) => all || used.includes(itemText.key) || !!acc.tags?.[itemText.key]);
  return (
    <div className="card col" style={{ gap: 10, padding: 14 }}>
      <div className="spread"><span className="row" style={{ gap: 8 }}><Logo name={acc.name} size={20} /><b className="small">{acc.name}</b></span>
        <Hover right tip={t("From the account list, enrichment, the buying group and the latest research. Tags fill from here.")}><span className="tiny dim">{t("What we know ⓘ")}</span></Hover></div>
      {missing.length > 0 && <div className="tiny" style={{ background: "var(--wn-bg)", color: "var(--wn)", padding: "6px 8px", borderRadius: 8 }}>{t("No")} {missing.map((k) => TAG[k]?.label.toLowerCase() ?? k).join(", ")} {t("· fallback used")}</div>}
      <div className="col" style={{ gap: 2 }}>
        {GROUPS.map((g) => { const rows = shown.filter((itemText) => itemText.group === g); if (!rows.length) return null; return (
          <div key={g} className="col" style={{ gap: 2 }}>
            <span className="tiny" style={{ color: GROUP_TINT[g], fontWeight: 600, marginTop: 6 }}>{tx(g)}</span>
            {rows.map((itemText) => { const val = acc.tags?.[itemText.key]; return (
              <div key={itemText.key} className="row tiny" style={{ gap: 8, alignItems: "baseline", padding: "3px 0", borderBottom: "1px solid var(--line)" }}>
                <Hover tip={t("{hint} · {value2} of {total} accounts have it", { hint: itemText.hint, value2: have[itemText.key] ?? 0, total: total })}><span className="dim" style={{ width: 112, flex: "none" }}>{tx(itemText.label)}{used.includes(itemText.key) ? " •" : ""}</span></Hover>
                <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", color: val ? "var(--ink)" : "var(--wn)" }} title={val}>{val ? (itemText.image ? <img src={val} alt="" width={16} height={16} style={{ verticalAlign: -3 }} /> : val) : t("Missing")}</span>
              </div>); })}
          </div>); })}
      </div>
      <button type="button" className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => setAll(!all)}>{all ? t("Show what this page uses") : t("Show every tag")}</button>
    </div>
  );
}

/** The page as one account sees it: every tag filled (purple), fallbacks (amber), AI parts (dashed) marked. */
function PreviewAs({ v, p, acc }: { v: View; p: LpPage; acc?: Acc }) {
  const ver = acc ? v.versions.find((x) => x.accountId === acc.id) : undefined;
  const html = useMemo(() => {
    if (!acc) return "";
    const live = computed(p, { ...acc, facts: [] }, acc.tags?.["you.name"] ?? "").values;
    // Tagged fields are filled by the renderer itself (so their tags show highlighted); rules and stages come from here.
    const values: Record<string, string> = Object.fromEntries(Object.entries(live).filter(([id]) => p.parts[id]?.how !== "field"));
    const ai: string[] = [];
    for (const [id, r] of Object.entries(p.parts)) if (r.how === "claude") { if (ver?.values[id]) values[id] = ver.values[id]!; else ai.push(id); }
    for (const id of ver?.edited ?? []) if (ver?.values[id]) values[id] = ver.values[id]!;
    return renderPage(p, v.brand, { values, tags: acc.tags ?? {}, formAction: "#", highlight: true, ai });
  }, [p, v.brand, acc, ver]);
  const gaps = useMemo(() => tagGaps(textFields(p), v.accounts), [p, v.accounts]);
  if (!acc) return <Empty icon="file" title={t("No target accounts yet")} text={t("Add accounts in Setup to preview the page as one of them.")} />;
  const mine = gaps.filter((g) => g.missing.includes(acc.name));
  const aiParts = Object.entries(p.parts).filter(([, r]) => r.how === "claude").map(([id]) => id);
  return (
    <div className="row" style={{ gap: 16, alignItems: "flex-start", flexWrap: "wrap" }}>
      <div className="col" style={{ gap: 8, flex: "999 1 640px", minWidth: 0 }}>
        <div className="row tiny" style={{ gap: 14, flexWrap: "wrap" }}>
          <span className="row" style={{ gap: 6 }}><i style={{ width: 12, height: 12, borderRadius: 3, background: "rgba(124,58,237,.12)", boxShadow: "0 0 0 1px rgba(124,58,237,.4)" }} />{t("From {name}’s data", { name: acc.name })}</span>
          <span className="row" style={{ gap: 6 }}><i style={{ width: 12, height: 12, borderRadius: 3, background: "#fef3c7", boxShadow: "0 0 0 1px #f59e0b" }} />{t("Fallback")}</span>
          {aiParts.length > 0 && <span className="row" style={{ gap: 6 }}><i style={{ width: 12, height: 12, borderRadius: 3, outline: "1.5px dashed #0b7d55" }} />{t("AI writes it when published")}</span>}
          <span className="grow" /><span className="dim">{t("Unsaved edits show here too")}</span>
        </div>
        <iframe title={t("The page as {name} sees it", { name: acc.name })} srcDoc={html} sandbox="" style={{ width: "100%", height: "calc(100vh - 230px)", minHeight: 560, border: 0, borderRadius: 12, boxShadow: "var(--ring)", background: "#fff" }} />
      </div>
      <aside className="col" style={{ gap: 12, flex: "1 1 300px", maxWidth: 360 }}>
        <div className="card col" style={{ gap: 8, padding: 14 }}>
          <b className="small">{t("For {name}", { name: acc.name })}</b>
          {!mine.length ? <span className="small" style={{ color: "var(--ok)" }}>{t("✓ Has every detail this page uses")}</span> : mine.map((g) => (
            <span key={`${g.field}-${g.key}`} className="small" style={{ color: "var(--wn)" }}>{t("No {value} · {label}", { value: g.tag.toLowerCase(), label: tx(g.label) })}{g.fallback ? <span className="dim"> {t("· shows “{fallback}”", { fallback: g.fallback })}</span> : <span className="dim"> · {p.parts[g.field]?.fallback ? t("line’s fallback shows") : t("left out")}</span>}</span>))}
          {aiParts.length > 0 && <span className="small dim">{aiParts.filter((id) => ver?.values[id]).length} {tn(aiParts.length, "of {count} AI part written{value2}", "of {count} AI parts written{value2}", { value2: ver ? "" : t(" · write them on Companies") })}</span>}
        </div>
        <MissingSummary gaps={gaps} total={v.accounts.length} parts={p.parts} />
      </aside>
    </div>
  );
}

/** Fields whose tags have no value for some accounts, with counts and who; the check before publishing. */
function MissingSummary({ gaps, total, parts, title = t("Missing company details") }: { gaps: Gap[]; total: number; parts: LpPage["parts"]; title?: string }) {
  const [open, setOpen] = useState<string>("");
  return (
    <div className="card col" style={{ gap: 8, padding: 14 }}>
      <div className="spread"><b className="small">{tx(title)}</b><span className="tiny dim">{tn(total, "{count} account", "{count} accounts")}</span></div>
      {!gaps.length ? <span className="small" style={{ color: "var(--ok)" }}>{t("✓ Every company has the details this page uses")}</span> : gaps.map((g) => { const k = `${g.field}-${g.key}`; const short = !g.fallback && !parts[g.field]?.fallback; return (
        <div key={k} className="col" style={{ gap: 2 }}>
          <button type="button" className="row small" style={{ gap: 8, border: 0, background: "transparent", padding: 0, font: "inherit", color: "inherit", textAlign: "left", cursor: "pointer" }} onClick={() => setOpen(open === k ? "" : k)}>
            <span style={{ color: short ? "var(--er)" : "var(--wn)", fontWeight: 600, minWidth: 44 }}>{g.missing.length}/{total}</span>
            <span style={{ flex: 1 }}>{t("No {value}", { value: g.tag.toLowerCase() })} <span className="dim">· {tx(g.label)}</span></span><span className="dim">{open === k ? "▴" : "▾"}</span></button>
          <span className="tiny dim" style={{ paddingLeft: 52 }}>{g.fallback ? t("They see “{fallback}”", { fallback: g.fallback }) : parts[g.field]?.fallback ? t("They see the line’s fallback: “{value1}”", { value1: stripTags(parts[g.field]!.fallback!) }) : t("No fallback: the tag is left out for them")}</span>
          {open === k && <span className="tiny" style={{ paddingLeft: 52 }}>{g.missing.join(", ")}</span>}
        </div>); })}
    </div>
  );
}
const stripTags = (s: string) => fillTags(s, null).text;


/** A page on the customer's own site: its marked parts (from clicking on the real page) and how each changes. */
function SiteEditor({ page, onSaved, industries, accounts = [] }: { page: LpPage; onSaved: () => void; industries: string[]; accounts?: View["accounts"] }) {
  const [p, setP] = useState<LpPage>(page); const site = p.site!;
  const [sel, setSel] = useState<string>(site.marks[0] ? `${site.marks[0].id}.v` : "");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const dirty = JSON.stringify(p) !== JSON.stringify(page);
  const upd = (fn: (x: LpPage) => void) => setP((cur) => { const x = structuredClone(cur); fn(x); return x; });
  const save = async () => { setBusy(true); setErr(""); try { await api(`/api/abm/lp/pages/${p.id}`, { name: p.name, parts: p.parts, site: { ipMatch: site.ipMatch, marks: site.marks.map((m) => ({ id: m.id, label: m.label })) } }, "PUT"); onSaved(); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  const mark = async () => { setErr(""); try { const r = await api<{ url: string }>(`/api/abm/lp/pages/${p.id}/mark`); window.open(r.url, "_blank", "noopener"); } catch (e) { setErr((e as Error).message); } };
  useEffect(() => { const f = () => { if (document.visibilityState === "visible" && !dirty) onSaved(); }; document.addEventListener("visibilitychange", f); return () => document.removeEventListener("visibilitychange", f); }, [dirty, onSaved]);
  const rule = p.parts[sel] ?? { how: "same" as How };
  const m = site.marks.find((x) => `${x.id}.v` === sel);
  // "Changes per company" on a marked part starts from its words on the page, and takes {{tag|fallback}}.
  const setRule = (r: PartRule | null) => upd((x) => { if (!r || r.how === "same") delete x.parts[sel]; else x.parts[sel] = r.how === "field" && r.text === undefined && m ? { ...r, text: m.fp } : r; });
  const have = useMemo(() => { const h: Record<string, number> = {}; for (const a of accounts) for (const k of Object.keys(a.tags ?? {})) h[k] = (h[k] ?? 0) + 1; return h; }, [accounts]);
  const acc = accounts[0];
  const data: TagData = { values: acc?.tags, have, total: accounts.length };
  const tagsUsed = rule.how === "field" ? tagsIn(rule.text ?? "").map((itemText) => ({ key: itemText.key, fb: itemText.fb, have: have[itemText.key] ?? 0 })) : undefined;
  const sees = rule.how === "field" && acc && m ? fillTags(rule.text ?? m.fp, acc.tags) : null;
  const words = rule.how === "field" && m && m.kind !== "block" ? <div className="col small" style={{ gap: 4 }}>{t("Words for each company")} <TagInput label={m.label} value={rule.text ?? m.fp} onChange={(itemText) => setRule({ ...rule, text: itemText })} multiline={m.kind === "text" && m.fp.length > 60} imageOnly={m.kind === "image"} data={data} placeholder={m.kind === "image" ? t("https://… or { } for their logo") : undefined} />
    {sees && <span className="tiny" style={{ color: sees.missing.length ? "var(--wn)" : "var(--n500)" }}>{t("{name} sees:", { name: acc!.name })} {sees.text || <i>{t("your page’s words")}</i>}</span>}</div> : undefined;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <input className="input" style={{ width: 280 }} value={p.name} onChange={(e) => upd((x) => { x.name = e.target.value; })} aria-label={t("Page name")} />
        <span className="small dim">{site.url}</span><span className="grow" />
        <Say assertive className="small warnt">{tx(err)}</Say>
        <button className="btn" onClick={mark}>{t("Mark parts on your page")}</button>
        <button className="btn primary" disabled={!dirty || busy} onClick={save}>{busy ? t("Saving…") : dirty ? t("Save changes") : t("Saved")}</button>
      </div>
      {!site.marks.length ? <Empty icon="file" title={t("No parts marked yet")} text={t("Mark parts on your page: it opens your real page; click the headline, a button or a picture and name it. Come back here to set how each one changes.")} action={<button className="btn primary" onClick={mark}>{t("Mark parts on your page")}</button>} /> : (
        <div className="row" style={{ gap: 16, alignItems: "flex-start", flexWrap: "wrap" }}>
          <div className="tcard" style={{ flex: "999 1 560px", minWidth: 0 }}><table className="dt ah"><thead><tr><th>{t("Part")}</th><th>{t("Type")}</th><th>{t("On your page now")}</th><th>{t("Changes")}</th></tr></thead>
            <tbody>{site.marks.map((x) => { const r = p.parts[`${x.id}.v`]; return (
              <tr key={x.id} className={`click ${sel === `${x.id}.v` ? "sel" : ""}`} onClick={() => setSel(`${x.id}.v`)}>
                <td><input className="input" style={{ height: 30 }} value={x.label} onClick={(e) => e.stopPropagation()} onChange={(e) => upd((y) => { y.site!.marks.find((z) => z.id === x.id)!.label = e.target.value; })} aria-label={t("Part name")} />
                  {x.missAt && <div className="tiny warnt" style={{ marginTop: 4 }}>{t("Not found on your page since {value}: mark it again", { value: new Date(x.missAt).toLocaleDateString("en-US", { day: "numeric", month: "short" }) })}</div>}</td>
                <td className="small">{tx(MARK_KIND[x.kind])}</td><td className="small dim" style={{ maxWidth: 260 }}>{x.fp || "—"}</td>
                <td className="small" style={{ color: r ? HOW_TINT[r.how] : "var(--dim)" }}><button type="button" className="cursor-pointer text-start" aria-pressed={sel === `${x.id}.v`} aria-label={t("Set how {label} changes: {value2}", { label: tx(x.label), value2: r ? HOW.find((h) => h.k === r.how)!.label : "Same for everyone" })} onClick={(e) => { e.stopPropagation(); setSel(`${x.id}.v`); }}>{r ? `● ${HOW.find((h) => h.k === r.how)!.label}` : t("Same for everyone")}</button></td></tr>); })}</tbody></table>
            <div className="small dim" style={{ padding: "10px 14px" }}>{t("{value} A part that moves or changes on your page is left alone, never guessed.", { value: m?.kind === "image" ? t("Pictures change to an image link (https://…).") : m?.kind === "link" ? t("Links change where they go (https://…, /path or #anchor).") : m?.kind === "block" ? t("Sections are shown or hidden: the value “hide” hides it.") : t("Text changes as text, never code.") })}</div></div>
          {sel && m && <div style={{ flex: "1 1 320px", maxWidth: 400, position: "sticky", top: 16 }}><RulePanel title={m.label} rule={rule} setRule={setRule} industries={industries} words={words} tags={tagsUsed} total={accounts.length} /></div>}
        </div>)}
    </div>
  );
}

/** How one part changes per company: same, tags, your Claude, rules by industry, or by stage. Each explained on hover. */
function RulePanel({ title, rule, setRule, industries, tags, total, words }: { title: string; rule: PartRule; setRule: (r: PartRule | null) => void; industries: string[]; tags?: { key: string; fb: string; have: number }[]; total?: number; words?: ReactNode }) {
  return (
        <aside className="card col" style={{ gap: 12 }}>
          <b className="small">{tx(title)}</b>
          <div className="col" style={{ gap: 2 }}>{HOW.map((h) => (
            <label key={h.k} className="row small" style={{ gap: 8, padding: "6px 8px", borderRadius: 8, cursor: "pointer", background: rule.how === h.k ? "var(--acc-bg)" : undefined }}>
              <input type="radio" name="how" checked={rule.how === h.k} onChange={() => setRule(h.k === "same" ? null : { how: h.k, ...(h.k === "claude" ? { instruction: "", max: 90 } : {}), ...(h.k === "rule" ? { rules: [{ if: "", then: "" }] } : {}), ...(h.k === "stage" ? { byStage: {} } : {}) })} />
              <i style={{ width: 7, height: 7, borderRadius: 9, background: h.k === "same" ? "var(--n300)" : HOW_TINT[h.k], flex: "none" }} />
              <span className="grow">{tx(h.label)}{h.hint && <span className="dim"> · {tx(h.hint)}</span>}</span>
              <Hover right tip={tx(HOW_TIP[h.k])}><span className="dim" aria-label={tx(HOW_TIP[h.k])}>ⓘ</span></Hover></label>))}</div>
          {rule.how === "field" && <>
            {words}
            {tags !== undefined && (tags.length ? <div className="col" style={{ gap: 4 }}>
              {tags.map((itemText) => <span key={itemText.key} className="row tiny" style={{ gap: 6 }}><i style={{ width: 7, height: 7, borderRadius: 9, background: GROUP_TINT[TAG[itemText.key]?.group ?? "Company"] }} /><b style={{ fontWeight: 550 }}>{TAG[itemText.key]?.label ?? itemText.key}</b>
                <span className={itemText.have < (total ?? 0) ? "warnt" : "dim"}>{t("{have}/{total} have it", { have: itemText.have, total })}</span><span className="grow" /><span className="dim">{itemText.fb ? t("else “{fb}”", { fb: itemText.fb }) : t("no fallback")}</span></span>)}</div>
              : <span className="small dim">{t("Type { in the field, or click { }, to add a tag.")}</span>)}
            {rule.text && !words && <label className="col small" style={{ gap: 4 }}>{t("Text")} <span className="tiny dim">{"{company} {industry} {size} {you}"}</span><input className="input" value={rule.text ?? ""} onChange={(e) => setRule({ ...rule, text: e.target.value })} /></label>}
            <label className="col small" style={{ gap: 4 }}><Hover tip={t("Used when a tag with no fallback of its own has no value for an account.")}><span>{t("If a tag is missing, show instead ⓘ")}</span></Hover><input className="input" value={rule.fallback ?? ""} onChange={(e) => setRule({ ...rule, fallback: e.target.value })} placeholder={t("Leave empty to drop the missing tag")} /></label></>}
          {rule.how === "claude" && <>
            <label className="col small" style={{ gap: 4 }}>{t("AI instruction")}<textarea className="input" rows={4} value={rule.instruction ?? ""} onChange={(e) => setRule({ ...rule, instruction: e.target.value })} placeholder={t("Write your instruction")} /></label>
            <label className="row small" style={{ gap: 6 }}>{t("At most")} <input className="input" type="number" style={{ width: 80 }} value={rule.max ?? 90} onChange={(e) => setRule({ ...rule, max: +e.target.value })} /> {t("characters")}</label>
            <label className="col small" style={{ gap: 4 }}>{t("If there’s nothing to go on")}<input className="input" value={rule.fallback ?? ""} onChange={(e) => setRule({ ...rule, fallback: e.target.value })} placeholder={t("Leave empty to keep the page’s words")} /></label>
            <span className="tiny dim">{t("Uses the account’s research and its tag values. Unsourced numbers are flagged.")}</span></>}
          {rule.how === "rule" && <div className="col" style={{ gap: 6 }}>
            {(rule.rules ?? []).map((x, i) => <span key={i} className="row small" style={{ gap: 6 }}>{t("If industry is")}<select className="input" style={{ width: 150 }} value={x.if} onChange={(e) => setRule({ ...rule, rules: rule.rules!.map((y, j) => (j === i ? { ...y, if: e.target.value } : y)) })} aria-label={t("Industry")}><option value="">{t("Pick an industry")}</option>{[...new Set([...industries, ...(x.if ? [x.if] : [])])].map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select>{t("show")}<input className="input" style={{ flex: 1 }} value={x.then} onChange={(e) => setRule({ ...rule, rules: rule.rules!.map((y, j) => (j === i ? { ...y, then: e.target.value } : y)) })} /></span>)}
            <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => setRule({ ...rule, rules: [...(rule.rules ?? []), { if: "", then: "" }] })}>{t("Add a rule")}</button>
            <span className="tiny dim">{t("Tags work here too, like {{company.name|your team}}.")}</span></div>}
          {rule.how === "stage" && <div className="col" style={{ gap: 6 }}>{STAGES.filter((x) => x !== "won").map((st) => <label key={st} className="row small" style={{ gap: 6 }}><span style={{ width: 96 }}>{tx(STAGE_LABEL[st])}</span><input className="input" style={{ flex: 1 }} value={rule.byStage?.[st] ?? ""} onChange={(e) => setRule({ ...rule, byStage: { ...rule.byStage, [st]: e.target.value } })} placeholder={t("the field’s words")} /></label>)}</div>}
        </aside>
  );
}

function Companies({ v, reload }: { v: View; reload: () => void }) {
  const [sel, setSel] = useState<string>(v.versions[0]?.accountId ?? ""); const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const [edit, setEdit] = useState<{ id: string; text: string } | null>(null); const [frame, setFrame] = useState(0);
  const by = useMemo(() => new Map(v.versions.map((x) => [x.accountId, x])), [v.versions]);
  const left = v.accounts.filter((a) => !by.has(a.id)).length;
  const run = async (key: string, path: string, body: object = {}, method = "POST") => { setBusy(key); setErr(""); try { await api(path, body, method); reload(); setFrame((n) => n + 1); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  const cur = by.get(sel); const acc = v.accounts.find((a) => a.id === sel);
  const tone = (s: LpVersion["status"]) => (s === "approved" ? "good" : s === "failed" ? "bad" : s === "writing" ? "acc" : "warn") as "good" | "bad" | "acc" | "warn";
  const word: Record<LpVersion["status"], string> = { approved: t("Approved"), draft: t("To review"), writing: t("Writing…"), waiting: t("Waiting for your Claude"), failed: t("Couldn’t write") };
  if (!Object.keys(v.page.parts).length) return <Empty icon="file" title={t("Nothing changes per company yet")} text={v.page.site ? t("On the Page tab, mark the parts of your page that change.") : t("On the Page tab, click a part (the headline, say) and pick how it changes.")} />;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <span className="small dim">{t("{length} written · {left} to go ·", { length: v.versions.length, left })} {v.versions.filter((x) => x.status === "approved").length} {t("approved")}</span><span className="grow" />
        <Say assertive className="small warnt">{tx(err)}</Say>
        {!v.versions.length ? <button className="btn primary" disabled={!!busy || !v.accounts.length} onClick={() => run("s", `/api/abm/lp/pages/${v.page.id}/write`, { sample: true })}>{t("Write 5 samples")}</button>
          : <>{left > 0 && <button className="btn" disabled={!!busy} onClick={() => run("r", `/api/abm/lp/pages/${v.page.id}/write`, { rest: true })}>{t("Write the other {left}", { left })}</button>}
            <button className="btn primary" disabled={!!busy} onClick={() => run("a", `/api/abm/lp/pages/${v.page.id}/approve-all`)}>{t("Approve all without flags")}</button></>}
      </div>
      {!v.accounts.length && <Empty icon="file" title={t("No target companies yet")} text={t("Add accounts in Setup, then come back.")} />}
      <div className="row" style={{ gap: 16, alignItems: "flex-start", flexWrap: "wrap" }}>
        <div className="tcard" style={{ flex: "1 1 420px", minWidth: 0 }}><table className="dt ah"><thead><tr><th>{t("Company")}</th><th>{t("Changed")}</th><th>{t("Checks")}</th><th>{t("Status")}</th></tr></thead>
          <tbody>{v.accounts.map((a) => { const x = by.get(a.id); return (
            <tr key={a.id} className={`click ${sel === a.id ? "sel" : ""}`} onClick={() => setSel(a.id)}>
              <td><button type="button" className="cursor-pointer text-start" aria-pressed={sel === a.id} onClick={(e) => { e.stopPropagation(); setSel(a.id); }}><b>{a.name}</b></button><div className="tiny dim">{a.industry ?? ""}{a.stage ? ` · ${STAGE_LABEL[a.stage]}` : ""}{!a.facts ? t(" · no research yet") : ""}</div></td>
              <td className="small">{x ? t("{length} parts{value2}", { length: Object.keys(x.values).length, value2: x.edited.length ? t(" · {length} edited", { length: x.edited.length }) : "" }) : <span className="sub">—</span>}</td>
              <td className="small">{!x ? <span className="sub">—</span> : x.flags.length ? <span className="warnt">✕ {tx(x.flags[0])}</span> : <span style={{ color: "var(--ok)" }}>{t("✓ OK")}</span>}</td>
              <td>{x ? <Status tone={tone(x.status)}>{tx(word[x.status])}</Status> : <span className="sub">{t("Not written · sees your normal page")}</span>}</td></tr>); })}</tbody></table></div>
        {acc && <div className="col" style={{ gap: 12, flex: "999 1 560px", minWidth: 0 }}>
          <div className="card row" style={{ gap: 8, flexWrap: "wrap", padding: 14 }}>
            <b>{acc.name}</b>{acc.stage && <StagePill s={acc.stage} />}
            <code className="small" style={{ background: "var(--n100)", padding: "3px 8px", borderRadius: 6, maxWidth: 360, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{v.links[acc.id]}</code>
            <button className="btn ghost small" onClick={() => copy(v.links[acc.id] ?? "")}>{t("Copy link")}</button><span className="grow" />
            <button className="btn small" disabled={!!busy} onClick={() => run("w", `/api/abm/lp/pages/${v.page.id}/write`, { accountIds: [acc.id] })}>{cur ? t("Rewrite") : t("Write it")}</button>
            {cur && cur.status !== "approved" && cur.status !== "writing" && cur.status !== "waiting" && <button className="btn primary small" disabled={!!busy} onClick={() => run("ap", `/api/abm/lp/pages/${v.page.id}/versions/${acc.id}`, { approve: true }, "PUT")}>{t("Approve")}</button>}
          </div>
          {cur?.error && <div className="small warnt">{tx(cur.error)}{cur.status === "waiting" ? t(" · connect it in Settings › Your AI") : ""}</div>}
          {v.page.site ? <div className="card small" style={{ padding: 14 }}>{t("On your own site, the tag swaps the parts when {name} visits with its link.", { name: acc.name })} {cur?.status === "approved" ? <a className="lnk" href={v.links[acc.id]} target="_blank" rel="noreferrer">{t("Open your page as {name} ↗", { name: acc.name })}</a> : <span className="dim">{t("Approve it, and turn the page on in Publish, to see it there.")}</span>}</div> : <iframe key={`${sel}-${frame}`} title={t("{name}’s version", { name: acc.name })} src={`/api/abm/lp/pages/${v.page.id}/preview?account=${encodeURIComponent(acc.id)}`} style={{ width: "100%", height: 460, border: 0, borderRadius: 12, boxShadow: "var(--ring)", background: "#fff" }} sandbox="" />}
          {cur && <div className="card" style={{ padding: 16 }}><b className="small">{t("What changed, and why")}</b>
            <table className="dt" style={{ marginTop: 8 }}><thead><tr><th>{t("Part")}</th><th>{t("{name} sees", { name: acc.name })}</th><th>{t("Because")}</th><th /></tr></thead>
              <tbody>{Object.keys(v.page.parts).map((pid) => { const val = cur.values[pid]; return (
                <tr key={pid}><td className="small">{partLabel(v.page, pid)}</td>
                  <td className="small">{edit?.id === pid ? <span className="row" style={{ gap: 6 }}><input className="input" value={edit.text} onChange={(e) => setEdit({ id: pid, text: e.target.value })} aria-label={t("What {name} sees in {value2}", { name: acc.name, value2: partLabel(v.page, pid) })} /><button className="btn primary small" onClick={() => { void run("e", `/api/abm/lp/pages/${v.page.id}/versions/${acc.id}`, { values: { [pid]: edit.text } }, "PUT"); setEdit(null); }}>{t("Save")}</button></span> : val ?? <span className="sub">{t("the page’s words")}</span>}</td>
                  <td className="small dim">{cur.why[pid] ?? "—"}</td>
                  <td className="small" style={{ whiteSpace: "nowrap" }}><button className="btn ghost small" onClick={() => setEdit({ id: pid, text: val ?? "" })}>{t("Edit")}</button>{cur.edited.includes(pid) && <button className="btn ghost small" onClick={() => run("rv", `/api/abm/lp/pages/${v.page.id}/versions/${acc.id}`, { revert: pid }, "PUT")}>{t("Revert")}</button>}</td></tr>); })}</tbody></table>
            {cur.flags.length > 0 && <div className="small warnt" style={{ marginTop: 8 }}>{cur.flags.join(" · ")}</div>}
            <div className="tiny dim" style={{ marginTop: 8 }}>{t("Written by your Claude from {name}’s research · checked: blanks, unsourced numbers, competitor names, length", { name: acc.name })}</div></div>}
        </div>}
      </div>
    </div>
  );
}

function SitePublish({ v, reload }: { v: View; reload: () => void }) {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const run = async (key: string, path: string, body: object, method = "POST") => { setBusy(key); setErr(""); try { await api(path, body, method); reload(); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  const live = v.page.status === "live"; const itemText = v.tag; const site = v.page.site!;
  return (
    <div className="col" style={{ gap: 16, maxWidth: 820 }}>
      {err && <ErrorLine>{tx(err)}</ErrorLine>}
      <div className="card col" style={{ gap: 10 }}>
        <div className="spread"><b>{t("On your site")}</b>{live ? <Status tone="good">{t("On")}</Status> : <Status tone="mute">{t("Off")}</Status>}</div>
        <div className="row small" style={{ gap: 8 }}><code>{site.url}</code><a className="btn ghost small" href={site.url} target="_blank" rel="noreferrer">{t("Open")}</a></div>
        <span className="small dim">{t("When it’s on, the website tag swaps the marked parts for a target company that comes with its link. Everyone else, and search engines, see your page as it is.")}</span>
        {itemText && !itemText.seen && <span className="small warnt">{t("The website tag hasn’t been seen on your site yet, so nothing will change.")} <Link className="lnk" href="/connections/website">{t("Install the tag")}</Link></span>}
        {itemText && !itemText.allowed && <span className="small warnt">{t("This site isn’t on your tag’s allowed sites.")} <Link className="lnk" href="/connections/website">{t("Add it")}</Link></span>}
        {itemText && !itemText.personalize && <span className="small warnt">{t("Personalized pages are switched off on your tag.")} <Link className="lnk" href="/connections/website">{t("Switch them on")}</Link></span>}
        <div className="row" style={{ gap: 8 }}>{live ? <button className="btn" disabled={!!busy} onClick={() => run("u", `/api/abm/lp/pages/${v.page.id}/publish`, { live: false })}>{t("Turn off")}</button>
          : <button className="btn primary" disabled={!!busy || !site.marks.length} title={site.marks.length ? undefined : t("Mark at least one part first")} onClick={() => run("p", `/api/abm/lp/pages/${v.page.id}/publish`, { live: true })}>{t("Turn on")}</button>}</div>
      </div>
      <div className="card col" style={{ gap: 8 }}>
        <label className="row" style={{ gap: 10, alignItems: "flex-start" }}><input type="checkbox" checked={!!site.ipMatch} disabled={!!busy} onChange={(e) => run("ip", `/api/abm/lp/pages/${v.page.id}`, { site: { ipMatch: e.target.checked, marks: site.marks.map((m) => ({ id: m.id, label: m.label })) } }, "PUT")} />
          <span className="col" style={{ gap: 2 }}><b className="small">{t("Also match visitors without a link")}</b><span className="small dim">{t("We look up the company behind a visitor’s network. Only an exact match to a target company counts; anyone else sees your page as it is. Many visitors won’t match (home and mobile networks).")}</span></span></label>
      </div>
    </div>
  );
}

/** The domain card on its own, with the plain-words checks. Publish and unpublish are in the editor. */
function DomainOnly({ v, reload }: { v: View; reload: () => void }) {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const run = async (key: string, path: string, body: object) => { setBusy(key); setErr(""); try { await api(path, body); reload(); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  return <div className="col" style={{ gap: 16, maxWidth: 820 }}>{err && <ErrorLine>{tx(err)}</ErrorLine>}<PublishCheck v={v} reload={reload} /><DomainCard d={v.domain} slug={v.page.slug} busy={busy} run={run} /></div>;
}

function Publish({ v, reload }: { v: View; reload: () => void }) {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  if (v.page.site) return <SitePublish v={v} reload={reload} />;
  const run = async (key: string, path: string, body: object) => { setBusy(key); setErr(""); try { await api(path, body); reload(); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  const d = v.domain; const live = v.page.status === "live";
  return (
    <div className="col" style={{ gap: 16, maxWidth: 820 }}>
      {err && <ErrorLine>{tx(err)}</ErrorLine>}
      <PublishCheck v={v} reload={reload} />
      <div className="card col" style={{ gap: 10 }}>
        <div className="spread"><b>{t("Address")}</b>{live ? <Status tone="good">{t("Live")}</Status> : <Status tone="mute">{t("Not live")}</Status>}</div>
        <div className="row small" style={{ gap: 8, flexWrap: "wrap" }}><code>{v.url}</code><button className="btn ghost small" onClick={() => copy(v.url)}>{t("Copy")}</button>{live && <a className="btn ghost small" href={v.url} target="_blank" rel="noreferrer">{t("Open")}</a>}</div>
        <span className="small dim">{t("Each company’s link adds")} <code>{t("?a=…")}</code> {t("(on the Companies tab). Everyone else, and search engines, see your normal page.")}</span>
        <div className="row" style={{ gap: 8 }}>{live ? <button className="btn" disabled={!!busy} onClick={() => run("u", `/api/abm/lp/pages/${v.page.id}/publish`, { live: false })}>{t("Unpublish")}</button>
          : <button className="btn primary" disabled={!!busy} onClick={() => run("p", `/api/abm/lp/pages/${v.page.id}/publish`, { live: true })}>{t("Publish page")}</button>}
          <span className="small dim">{v.forms ? tn(v.forms, "{count} form fill · sent to HubSpot", "{count} form fills · sent to HubSpot") : t("No form fills yet")}</span></div>
      </div>
      <Recognize v={v} reload={reload} />
      <DomainCard d={d} slug={v.page.slug} busy={busy} run={run} />
    </div>
  );
}

/** LinkedIn ad pages: recognise a visitor's company a few seconds in and show their version, without a
 *  link. Off by default; not for Google Ads pages (people leave those within seconds, so we make one per keyword group). */
function Recognize({ v, reload }: { v: View; reload: () => void }) {
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const after = v.page.recognize?.after ?? 0;
  const save = async (n: number) => { setBusy(true); setErr(""); try { await api(`/api/abm/lp/pages/${v.page.id}`, { recognize: n ? { after: n } : null }, "PUT"); reload(); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  const companies = v.accounts?.length ?? 0;
  return (
    <div className="card col" style={{ gap: 8 }}>
      {err && <ErrorLine>{tx(err)}</ErrorLine>}
      <label className="row" style={{ gap: 10, alignItems: "flex-start" }}><input type="checkbox" checked={after > 0} disabled={busy} onChange={(e) => void save(e.target.checked ? 4 : 0)} />
        <span className="col" style={{ gap: 2 }}><b className="small">{t("Recognize visitors who come without a link (for LinkedIn ads)")}</b>
          <span className="small dim">{t("A few seconds in, we look up the company behind the visitor’s network. If it’s one of your target companies with its own version, the page switches to their version in place. Anyone else sees your page as it is. Many visitors won’t match (home and mobile networks). Leave it off for Google Ads pages: people decide in seconds there.")}</span></span></label>
      {after > 0 && <label className="row small" style={{ gap: 8, paddingLeft: 26 }}>{t("Look up after")} <select className="input" style={{ width: "auto" }} value={after} disabled={busy} onChange={(e) => void save(Number(e.target.value))}>{[3, 4, 6, 10].map((n) => <option key={n} value={n}>{tn(n, "{count} second", "{count} seconds")}</option>)}</select>
        <span className="dim">{companies ? tn(companies, "{count} target company on this page", "{count} target companies on this page") : t("Add companies with their own version first")}</span></label>}
    </div>
  );
}


/** Where pages live: a subdomain (one DNS record) or a path on the customer's own site (their site sends that path to
 *  us; the exact rule for their host, copy buttons, Check again). */
function DomainCard({ d, slug, busy, run }: { d: View["domain"]; slug: string; busy: string; run: (key: string, path: string, body: object) => Promise<void> }) {
  const [mode, setMode] = useState<"sub" | "path">(d?.path ? "path" : "sub");
  const [host, setHost] = useState(""); const [kind, setKind] = useState<ProxyHost>("vercel");
  const isPath = !!d?.path; const site = d ? { host: d.host, prefix: d.path ?? "" } : null;
  const Copy = ({ t: itemText }: { t: string }) => <button type="button" className="btn ghost small" onClick={() => copy(itemText)}>{t("Copy")}</button>;
  return (
    <div className="card col" style={{ gap: 10 }}>
      <div className="spread"><b>{t("Your domain")}</b>{d ? <Status tone={d.status === "active" ? "good" : "warn"}>{d.status === "active" ? t("Connected") : isPath ? t("Waiting for your site") : t("Waiting for the DNS record")}</Status> : <Status tone="mute">{t("Not set up")}</Status>}</div>
      {!d ? <>
        <div className="seg" role="tablist" style={{ alignSelf: "flex-start" }}>
          <button type="button" role="tab" aria-selected={mode === "sub"} className={mode === "sub" ? "on" : ""} onClick={() => setMode("sub")}>{t("Subdomain")}</button>
          <button type="button" role="tab" aria-selected={mode === "path"} className={mode === "path" ? "on" : ""} onClick={() => setMode("path")}>{t("Path on your site")}</button>
        </div>
        <span className="small dim">{mode === "sub" ? <>{t("Pages show at")} <b>{`go.yoursite.com/${slug}`}</b>{t(". Until then they’re on ours.")}</> : <>{t("Pages show at")} <b>{`yoursite.com/resources/${slug}`}</b>{t(", inside your website.")}</>}</span>
        <form className="row" style={{ gap: 8 }} onSubmit={(e) => { e.preventDefault(); void run("d", "/api/abm/lp/domain", { host, ...(mode === "path" ? { mode: "path" } : {}) }); }}>
          <input className="input" style={{ maxWidth: 320 }} placeholder={mode === "sub" ? "go.yoursite.com" : "yoursite.com/resources"} value={host} onChange={(e) => setHost(e.target.value)} aria-label={mode === "sub" ? t("Subdomain") : t("Your site and path")} />
          <button className="btn" disabled={!host.trim() || !!busy}>{t("Connect")}</button></form></> : <>
        {d.status !== "active" && !isPath && <>
          <span className="small">{t("Add this record where your domain’s DNS is managed:")}</span>
          <div className="tcard"><table className="dt"><thead><tr><th>{t("Type")}</th><th>{t("Name")}</th><th>{t("Points to")}</th></tr></thead><tbody><tr><td>CNAME</td><td><code>{d.host.split(".")[0]}</code> <Copy t={d.host.split(".")[0]!} /></td><td><code>{d.target}</code> <Copy t={d.target} /></td></tr></tbody></table></div></>}
        {isPath && site && <>
          {d.status !== "active" && <span className="small">{t("Send")} <b>{d.host}{d.path}</b> {t("to us. Pick where your site runs:")}</span>}
          {d.status === "active" && <span className="small">{t("Pages live at")} <b>{d.host}{d.path}/{slug}</b>{t(". Keep this rule on your site:")}</span>}
          <div className="seg" role="tablist" style={{ alignSelf: "flex-start", flexWrap: "wrap" }}>
            {PROXY_HOSTS.map((x) => <button key={x.key} type="button" role="tab" aria-selected={kind === x.key} className={kind === x.key ? "on" : ""} onClick={() => setKind(x.key)} title={x.file}>{tx(x.label)}</button>)}
          </div>
          <div className="col" style={{ gap: 6 }}>
            <span className="tiny dim">{PROXY_HOSTS.find((x) => x.key === kind)!.file}</span>
            <pre className="lp-snip" style={{ margin: 0, padding: 12, background: "var(--n50)", border: "1px solid var(--line)", borderRadius: 8, fontSize: 12, overflowX: "auto", whiteSpace: "pre" }}>{proxySnippet(kind, site, d.target)}</pre>
            <span className="row" style={{ gap: 8 }}><Copy t={proxySnippet(kind, site, d.target)} /><span className="tiny dim" style={{ overflowWrap: "anywhere" }}>{t("Other hosts: send")} <code>{d.path}/*</code> {t("to")} <code>{d.proxy}/*</code></span></span>
          </div>
          <span className="small row" style={{ gap: 8, flexWrap: "wrap" }}><span title={t("Lets Google find these pages")}>{t("Add to your robots.txt:")}</span><code style={{ overflowWrap: "anywhere" }}>{`Sitemap: ${sitemapUrl(site)}`}</code><Copy t={`Sitemap: ${sitemapUrl(site)}`} /></span></>}
        {d.error && d.status !== "active" && <span className="small warnt">{tx(d.error)}</span>}
        {d.status === "active" && !isPath && <span className="small">{t("{host} points to us{value}.", { host: d.host, value: d.cert === "issued" ? t(" · secure (HTTPS) and live") : d.cert === "pending" ? t(" · the secure certificate is on its way, usually a few minutes · Check again") : d.cert === "manual" ? t(" · the secure certificate is being set up by our team") : "" })}</span>}
        <div className="row" style={{ gap: 8 }}><button className="btn small" disabled={!!busy} onClick={() => run("c", "/api/abm/lp/domain", { check: true })}>{busy === "c" ? t("Checking…") : t("Check again")}</button>
          <button className="btn ghost small" disabled={!!busy} onClick={() => run("x", "/api/abm/lp/domain", { remove: true })}>{t("Use another address")}</button></div></>}
    </div>
  );
}

/** Before publishing: fields whose tags have no value for some accounts (who, and what they see), and AI parts not written. */
function PublishCheck({ v, reload }: { v: View; reload?: () => void }) {
  const [writing, setWriting] = useState(false);
  const gaps = useMemo(() => tagGaps(textFields(v.page), v.accounts), [v.page, v.accounts]);
  const ai = Object.entries(v.page.parts).filter(([, r]) => r.how === "claude").map(([id]) => id);
  const notWritten = v.accounts.filter((a) => { const x = v.versions.find((y) => y.accountId === a.id); return ai.some((id) => !x?.values[id]); }).length;
  const notApproved = v.accounts.length - v.versions.filter((x) => x.status === "approved").length;
  if (!v.accounts.length) return null;
  return (
    <div className="col" style={{ gap: 8 }}>
      <MissingSummary gaps={gaps} total={v.accounts.length} parts={v.page.parts} title={t("Before you publish")} />
      {(notWritten > 0 || notApproved > 0) && <div className="card col small" style={{ gap: 4, padding: 14 }}>
        {ai.length > 0 && notWritten > 0 && <span className="spread"><span><b style={{ color: "var(--wn)" }}>{tn(notWritten, "{count} company", "{count} companies")}</b> {t("still need their text")}</span>
          <button className="btn small" disabled={writing} onClick={async () => { setWriting(true); try { await api(`/api/abm/lp/pages/${v.page.id}/write`, { rest: true }); reload?.(); } finally { setWriting(false); } }}>{writing ? t("Writing…") : t("Write them")}</button></span>}
        {notApproved > 0 && <Hover tip={t("Until you approve a company’s page, its link shows your normal words.")}><span><b style={{ color: "var(--wn)" }}>{tn(notApproved, "{count} company", "{count} companies")}</b> {t("not approved yet · they see your normal words ⓘ")}</span></Hover>}
      </div>}
    </div>
  );
}
