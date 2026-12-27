"use client";
import { everyVisible } from "@/lib/poll";
// Assets per account.
//   AccountAssets (account page › Assets): the page version this account sees (its own for tier 1, its industry's for
//     tier 2, its tier's for tier 3): "Personalize page for <account>" drafts it on the customer's own AI with a real
//     customer result from Brain (never written), approve → live through the tag on the same URL; the default and the
//     personalized hero side by side; visits by person on that version (tag + their visitor-ID provider); a link to Pages.
//     Then the one-pager and business case, drafted on their AI, approved, downloaded as PDF or Markdown: for the rep to send.
//   PageVersionsDialog (accounts selection bar): versions for the chosen accounts, per account for tier 1, shared per
//     industry or tier for the others.
//   VersionVisits: visits by person on one version (also on the Pages screen).
// Demo reads lib/abm.tsx; live reads /api/abm/pages and /api/abm/assets. No costs or suppliers on screen.
import Link from "next/link";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Modal } from "./shell";
import { Favicon } from "./datatable";
import { Empty, ErrorLine, List, Row, Section, Status } from "./ui";
import { Hero, DEFAULT_HERO } from "./abm-page-preview";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { abm, accOf, assetChecks, CUSTOMERS, daysAgo, fill, pageOf, pageScopeOf, personOf, ROLE_LABEL, useAbm, type AbmState, type Asset, type AssetKind, type PageVersion, type Role } from "@/lib/abm";
import { PLACEHOLDER } from "@/lib/search-kit";
import { blocksToHtml, blocksToMarkdown, esc, slugFor } from "@/lib/markdown";
import type { SlotAccount, SlotDialogProps } from "./account-slot-types";
import { UsedFacts } from "./used-facts";

// ---- shared shapes ---------------------------------------------------------------------------------------------------------
type Scope = "account" | "industry" | "tier";
type PageV = { id: string; scope: Scope; label: string; state: "writing" | "waiting" | "failed" | "review" | "approved" | "live" | "paused"; h1: string; sub: string; cta: string; logos: string[]; proof: string; red: string | null; views: number };
type Visits = { views: number; people: { id: string; name: string; role: string | null; account: string; accountHref: string; visits: number; last: string }[] };
const STATE: Record<PageV["state"], ["good" | "warn" | "acc" | "mute" | "bad", string]> = {
  writing: ["acc", "Your AI is writing"], waiting: ["mute", "Waits for your AI"], failed: ["bad", "Didn't draft · try again"], review: ["warn", "Needs you"], approved: ["acc", "Approved · waits for the tag"], live: ["good", "Live"], paused: ["mute", "Paused"],
};
const SCOPE_NOTE: Record<Scope, string> = { account: "Its own page", industry: "Shared by its industry in tier 2", tier: "Shared by its tier" };
const scopeOf = (a: { tier: number | null; industry: string | null }): Scope => (a.tier === 1 ? "account" : a.tier === 2 && a.industry ? "industry" : "tier");
const scopeLabel = (a: SlotAccount) => (a.tier === 1 ? a.name : a.tier === 2 && a.industry ? `${a.industry} · tier 2` : `All tier ${a.tier ?? 3}`);

async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw Object.assign(new Error(j?.error ?? "That didn't work. Try again."), { status: r.status });
  return j as T;
}

function demoPage(v: PageVersion, tagOn: boolean): PageV {
  const proof = fill(v.proof); const noProof = proof.includes(PLACEHOLDER);
  return { id: v.id, scope: v.scope, label: v.label, state: v.state === "waiting_claude" ? "waiting" : v.state, h1: v.h1, sub: v.sub, cta: v.cta, logos: v.logos, proof: noProof ? "" : proof,
    red: noProof ? "Needs a real customer result · add one in Brain" : !v.h1.trim() ? "Add a headline" : !tagOn ? "Install the tag first" : null, views: v.views };
}
function livePage(x: any): PageV {
  const s = x.swaps ?? {};
  return { id: x.id, scope: x.scope, label: x.label, state: x.drafting === "writing" ? "writing" : x.drafting === "waiting_ai" ? "waiting" : x.drafting === "failed" ? "failed" : x.status === "draft" ? "review" : x.status,
    h1: s.h1 ?? "", sub: s.sub ?? "", cta: s.cta?.text ?? "", logos: (s.logos ?? []).map((l: any) => l.name), proof: s.case?.quote ?? "", red: x.flags?.find((f: any) => f.level === "red")?.text ?? null, views: x.views ?? 0 };
}
/** Demo: committee people with visits to the version's audience, from the signals (their visitor-ID tool in the story). */
function demoVisits(p: AbmState, v: PageVersion): Visits {
  const inScope = (id: string) => { const a = accOf(p, id); return !!a && (v.scope === "account" ? a.id === v.key : v.scope === "industry" ? a.tier === 2 && a.industry === v.key : String(a.tier) === v.key); };
  const by = new Map<string, Visits["people"][number]>();
  for (const s of p.signals) {
    if (s.kind !== "visit" || !s.personId || !inScope(s.accountId) || daysAgo(s.at) > 30) continue;
    const who = personOf(p, s.personId); const a = accOf(p, s.accountId); if (!who || !a) continue;
    const cur = by.get(who.id) ?? { id: who.id, name: who.name, role: who.role ? ROLE_LABEL[who.role as Role] ?? who.role : null, account: a.name, accountHref: `/outbound/accounts/${a.id}?tab=assets`, visits: 0, last: s.at };
    cur.visits++; if (s.at > cur.last) cur.last = s.at; by.set(who.id, cur);
  }
  return { views: v.views, people: [...by.values()].sort((x, y) => y.last.localeCompare(x.last)) };
}

/** Visits by person on one version: their visitor-ID tool names people; the tag counts views (nobody named by us). */
export function VersionVisits({ id }: { id: string }) {
  const p = useAbm();
  const [lv, setLv] = useState<Visits | null>(null);
  useEffect(() => {
    if (!isLive()) return;
    api<any>(`/api/abm/pages/${id}`).then((j) => setLv({ views: j.views, people: j.people.map((x: any) => ({ id: x.person_id, name: x.name, role: x.role, account: x.account, accountHref: `/outbound/accounts/${x.entity_id ?? x.account_id}?tab=assets`, visits: x.visits, last: x.last })) })).catch(() => setLv({ views: 0, people: [] }));
  }, [id]);
  const pv = p.pages.find((x) => x.id === id);
  const v = isLive() ? lv : pv ? demoVisits(p, pv) : null;
  if (!v) return <div className="small dim">Loading…</div>;
  return (
    <div className="col" style={{ gap: 6 }}>
      <span className="small dim" title="Views counted by the tag; people named by your visitor-ID tool">{v.views} view{v.views === 1 ? "" : "s"} · {v.people.length} known {v.people.length === 1 ? "person" : "people"}</span>
      {v.people.length > 0 && <List>{v.people.slice(0, 8).map((x) => (
        <Row key={x.id} title={<span>{x.name}{x.role && <span className="dim small"> · {x.role}</span>}</span>} meta={<span><Link href={x.accountHref}>{x.account}</Link> · {x.visits} visit{x.visits === 1 ? "" : "s"} · {new Date(x.last).toLocaleDateString("en-US", { day: "numeric", month: "short" })}</span>} />))}</List>}
    </div>
  );
}

// ---- the account page's Assets tab --------------------------------------------------------------------------------------------
export function AccountAssets({ account }: { account: SlotAccount }) {
  const p = useAbm(); const s = useStore();
  const id = account.abmAccountId;
  const [live, setLive] = useState<{ versions: any[]; tagSeen: boolean; site: string } | null>(null);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState("");
  const load = useCallback(() => { if (isLive()) api<any>("/api/abm/pages").then((j) => setLive({ versions: j.versions, tagSeen: j.tagSeen, site: j.site })).catch((e) => setErr(e.message)); }, []);
  useEffect(load, [load]);
  const writing = live?.versions.some((x) => x.drafting === "writing");
  useEffect(() => { if (!writing) return; return everyVisible(load, 3000); }, [writing, load]);
  if (!id) return <Empty icon="file" title="Not an ABM target" text="Add it to ABM to personalize a page and draft assets for it." />;

  const scope = scopeOf(account);
  const tagOn = isLive() ? !!live?.tagSeen : !!p.tag.seenAt;
  const site = (isLive() ? live?.site : p.settings.pageUrl || p.tag.site || s.context?.site) || "your site";
  const demoV = !isLive() ? pageOf(p, { id, tier: (account.tier ?? 3) as 1 | 2 | 3, industry: account.industry ?? "", name: account.name }) : undefined;
  const liveV = isLive() ? live?.versions.find((x) => x.scope === scope && (scope === "account" ? x.value === id : scope === "industry" ? String(x.value).toLowerCase() === String(account.industry).toLowerCase() : x.value === String(account.tier ?? 3))) : undefined;
  const v = demoV ? demoPage(demoV, tagOn) : liveV ? livePage(liveV) : null;
  const may = can(s, "abm", "approve");

  const personalise = async () => {
    setBusy("make"); setErr("");
    try {
      if (!isLive()) { const a = accOf(p, id); if (a) { const [sc, key, label] = pageScopeOf(a); abm.newPage(sc, key, label); } }
      else { await api("/api/abm/pages", { scope, value: scope === "account" ? id : scope === "industry" ? account.industry : String(account.tier ?? 3), path: "*" }); load(); }
    } catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  const approve = async () => {
    if (!v) return; setBusy("approve"); setErr("");
    try { if (!isLive()) abm.approvePage(v.id); else { await api(`/api/abm/pages/${v.id}`, { action: "approve" }); load(); } }
    catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  return (
    <div className="col" style={{ gap: 20 }}>
      {err && <ErrorLine>{err}</ErrorLine>}
      <Section title="Page" action={<Link className="small" href={v ? `/outbound/pages?v=${v.id}` : "/outbound/pages"}>Pages</Link>}>
        {!v ? (
          <Empty icon="file" title="They see your page as it is"
            text={`${SCOPE_NOTE[scope]} · your AI drafts the headline, a real customer result from Brain goes under it`}
            action={<button className="btn" disabled={!!busy} onClick={personalise}>{busy === "make" ? "Starting…" : `Personalize page for ${scopeLabel(account)}`}</button>} />
        ) : (
          <div className="col" style={{ gap: 12 }}>
            <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
              <b>{v.label}</b><span className="small dim">{SCOPE_NOTE[v.scope]}</span><Status tone={STATE[v.state][0]}>{STATE[v.state][1]}</Status>
              <span className="grow" />
              {v.state === "review" && <button className="btn" disabled={!!v.red || !may || !!busy} title={v.red ?? (!may ? "Ask an owner or admin to approve" : "Shows to them on your page through the tag")} onClick={approve}>Approve page</button>}
              {v.state === "waiting" && <Link className="btn small" href="/settings#your-ai">Connect your AI</Link>}
            </div>
            {v.red && v.state === "review" && <div className="flag amber small"><span>{v.red}</span>{v.red.includes("Brain") ? <Link className="btn small" href="/company/brain">Add a result</Link> : v.red.includes("tag") ? <Link className="btn small" href="/connections/website">Install the tag</Link> : null}</div>}
            {v.state === "writing" ? <div className="working"><span className="spin" />Your AI is writing it</div> : v.h1 ? (
              <div className="abmprev">
                {/* Live: no made-up default hero or customer logos; the personalized version only. */}
                {!isLive() && <div><div className="small dim">Default · everyone else</div><Hero site={site} {...DEFAULT_HERO} logos={CUSTOMERS.slice(0, 3).map((c) => c.name)} proof="" /></div>}
                <div><div className="small dim">Personalized · {v.label}</div><Hero site={site} h1={v.h1} sub={v.sub} logos={v.logos} proof={v.proof} cta={v.cta} on /></div>
              </div>
            ) : null}
            {(v.state === "live" || v.views > 0) && <><b className="small">Visits by person</b><VersionVisits id={v.id} /></>}
          </div>
        )}
      </Section>
      <Section title={<span title="Drafted on your AI, approved by you, sent by the rep">For the rep to send</span>}>
        <div className="col" style={{ gap: 12 }}>
          {(["onepager", "business_case"] as const).map((k) => <AssetCard key={k} account={account} kind={k} />)}
        </div>
      </Section>
    </div>
  );
}

// ---- one-pager / business case ------------------------------------------------------------------------------------------------
type AssetV = { id: string; title: string; blocks: Asset["blocks"]; state: "writing" | "waiting" | "failed" | "review" | "approved"; red: string[]; amber: string[]; competitor: string | null; facts?: string[] };
const ASSET_LABEL: Record<AssetKind, string> = { onepager: "One-pager", business_case: "Business case" };

function AssetCard({ account, kind }: { account: SlotAccount; kind: AssetKind }) {
  const p = useAbm(); const s = useStore(); const id = account.abmAccountId!;
  const [lv, setLv] = useState<any | null | undefined>(undefined); const [err, setErr] = useState(""); const [edit, setEdit] = useState(false); const [busy, setBusy] = useState(false);
  const load = useCallback(() => { if (isLive()) api<{ assets: any[] }>(`/api/abm/assets?account=${id}`).then((j) => setLv(j.assets.find((x) => x.kind === kind) ?? null)).catch((e) => setErr(e.message)); }, [id, kind]);
  useEffect(load, [load]);
  useEffect(() => { if (!isLive() || lv?.drafting !== "writing") return; return everyVisible(load, 3000); }, [lv, load]);
  const v: AssetV | null = useMemo(() => {
    if (!isLive()) {
      const x = p.assets.find((y) => y.accountId === id && y.kind === kind); if (!x) return null;
      const ch = assetChecks(x);
      return { id: x.id, title: x.title, blocks: x.blocks, state: x.state === "waiting_claude" ? "waiting" : x.state, red: ch.filter((c) => c.level === "red").map((c) => c.text), amber: ch.filter((c) => c.level === "amber").map((c) => c.text), competitor: ch.find((c) => c.text.startsWith("Names "))?.text ?? null };
    }
    if (!lv) return null;
    const red = (lv.flags ?? []).filter((f: any) => f.level === "red").map((f: any) => f.text);
    return { id: lv.id, title: lv.title, blocks: lv.blocks, state: lv.drafting === "writing" ? "writing" : lv.drafting === "waiting_ai" ? "waiting" : lv.drafting === "failed" ? "failed" : lv.status === "approved" ? "approved" : "review",
      red, amber: (lv.flags ?? []).filter((f: any) => f.level === "amber").map((f: any) => f.text), competitor: red.find((t: string) => t.startsWith("Names ")) ?? null, facts: Array.isArray(lv.facts) ? lv.facts as string[] : undefined };
  }, [p, lv, id, kind]);
  const run = async (fn: () => Promise<unknown> | unknown) => { setBusy(true); setErr(""); try { await fn(); load(); } catch (e) { setErr((e as Error).message); } finally { setBusy(false); } };
  const start = () => run(() => (isLive() ? api("/api/abm/assets", { accountId: id, kind }) : abm.newAsset(id, kind)));
  const approve = () => run(() => (isLive() ? api(`/api/abm/assets/${v!.id}`, { action: "approve" }) : abm.approveAsset(v!.id)));
  const redraft = () => run(() => (isLive() ? api(`/api/abm/assets/${v!.id}`, { action: "redraft" }) : abm.redraftAsset(v!.id)));
  const nameOk = () => run(() => (isLive() ? api(`/api/abm/assets/${v!.id}`, { action: "edit", competitorOk: true }) : abm.nameCompetitorOk(v!.id)));
  const editBlock = (bid: string, text: string) => run(() => (isLive() ? api(`/api/abm/assets/${v!.id}`, { action: "edit", blocks: [{ id: bid, text }] }) : abm.editAsset(v!.id, bid, text)));
  const may = can(s, "abm", "approve");
  const label = ASSET_LABEL[kind];
  if (isLive() && lv === undefined) return <div className="card" style={{ padding: 16 }}><span className="small dim">Loading…</span></div>;
  return (
    <div className="card" style={{ padding: 16 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <b>{label}</b>
        {v && <Status tone={v.state === "approved" ? "good" : v.state === "review" ? "warn" : v.state === "failed" ? "bad" : v.state === "writing" ? "acc" : "mute"}>{v.state === "approved" ? "Approved · ready to send" : v.state === "review" ? "Needs you" : v.state === "writing" ? "Your AI is writing" : v.state === "failed" ? "Didn't draft" : "Waits for your AI"}</Status>}
        <span className="grow" />
        {!v && <button className="btn small" disabled={busy} onClick={start}>Draft {label.toLowerCase()}</button>}
        {v?.state === "review" && <><button className="btn ghost small" onClick={() => setEdit(!edit)}>{edit ? "Done editing" : "Edit"}</button><button className="btn small" disabled={busy || v.red.length > 0 || !may} title={v.red[0] ?? (!may ? "Ask an owner or admin to approve" : undefined)} onClick={approve}>Approve {label.toLowerCase()}</button></>}
        {(v?.state === "failed" || v?.state === "review") && <button className="btn ghost small" disabled={busy} onClick={redraft}>Draft again</button>}
        {v?.state === "waiting" && <Link className="btn small" href="/settings#your-ai">Connect your AI</Link>}
        {v?.state === "approved" && <><button className="btn small" onClick={() => downloadPdf(v, account)}>Download PDF</button><button className="btn ghost small" onClick={() => downloadMd(v, account)}>Download Markdown</button></>}
      </div>
      {!v && <div className="small dim" style={{ marginTop: 4 }}>{kind === "onepager" ? `Why ${account.name}, why now, what changes for them, one customer result` : `Where ${account.name} is today, what it costs, what changes, with blanks for their numbers`}</div>}
      {err && <ErrorLine>{err}</ErrorLine>}
      {v && v.state === "writing" && <div className="working" style={{ marginTop: 8 }}><span className="spin" />Your AI is writing it</div>}
      {v && (v.state === "review" || v.state === "approved") && (
        <div className="col" style={{ gap: 8, marginTop: 12 }}>
          {[...v.red.map((t) => ["red", t]), ...v.amber.map((t) => ["amber", t])].map(([lvl, t]) => <div key={t} className={`flag ${lvl} small`}><span>{t}</span>{t === v.competitor && <button className="btn small" onClick={nameOk}>Yes, name it</button>}{t!.includes("Brain") && lvl === "red" && <Link className="btn small" href="/company/brain">Add a result</Link>}</div>)}
          <div className="abmdoc">{v.blocks.map((b) => edit && !b.source
            ? <textarea key={b.id} className="input" aria-label={b.kind === "h1" ? "Title" : b.kind === "h2" ? "Heading" : "Text"} rows={b.kind === "p" || b.kind === "list" ? 3 : 1} defaultValue={b.text} onBlur={(e) => e.target.value !== b.text && editBlock(b.id, e.target.value)} />
            : b.kind === "h1" ? <h3 key={b.id}>{b.text}</h3> : b.kind === "h2" ? <h4 key={b.id}>{b.text}{b.source && <span className="tag mute" style={{ marginLeft: 6 }} title="From Brain, never written">Brain</span>}</h4>
            : b.kind === "list" ? <ul key={b.id}>{b.text.split("\n").filter(Boolean).map((l, i) => <li key={i}>{l.replace(/^[-*•]\s*/, "")}</li>)}</ul> : <p key={b.id}>{b.text}</p>)}</div>
          <UsedFacts ids={v.facts} />
        </div>
      )}
    </div>
  );
}

function save(data: string, type: string, name: string) { const u = URL.createObjectURL(new Blob([data], { type })); const a = document.createElement("a"); a.href = u; a.download = name; a.click(); URL.revokeObjectURL(u); }
const asBlocks = (v: AssetV) => v.blocks.map((b) => ({ id: b.id, kind: b.kind, text: b.text }));
function downloadMd(v: AssetV, a: SlotAccount) { save(blocksToMarkdown(asBlocks(v)), "text/markdown", `${slugFor(`${a.name} ${v.title}`)}.md`); }
/** PDF: the browser's print to PDF on a clean page (no app chrome). */
function downloadPdf(v: AssetV, a: SlotAccount) {
  const w = window.open("", "_blank"); if (!w) return;
  w.document.write(`<!doctype html><html><head><meta charset="utf-8"><title>${esc(`${a.name} · ${v.title}`)}</title><style>body{font:15px/1.55 system-ui,sans-serif;max-width:680px;margin:40px auto;padding:0 24px;color:#111}h1{font-size:26px;margin:0 0 16px}h2{font-size:17px;margin:24px 0 6px}ul{padding-left:20px}</style></head><body>${blocksToHtml(asBlocks(v), { clean: true })}</body></html>`);
  w.document.close();
  // Printed from here: the new tab shares the app's script policy, which blocks an inline script in it.
  setTimeout(() => w.print(), 200);
}

// ---- Make page versions (selection bar) ---------------------------------------------------------------------------------------
export function PageVersionsDialog({ accounts, onClose }: SlotDialogProps) {
  const p = useAbm();
  const [liveV, setLiveV] = useState<any[] | null>(null); const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [done, setDone] = useState<string | null>(null);
  useEffect(() => { if (isLive()) api<any>("/api/abm/pages").then((j) => setLiveV(j.versions)).catch(() => setLiveV([])); }, []);
  const tgt: SlotAccount[] = accounts.flatMap((a) => { if (isLive()) return a.abmAccountId && a.tier ? [a] : []; const x = accOf(p, a.entityId); return x?.tier ? [{ ...a, abmAccountId: x.id, tier: x.tier, industry: x.industry }] : []; });
  const groups = new Map<string, { scope: Scope; value: string; label: string; accounts: SlotAccount[]; existing: boolean }>();
  for (const a of tgt) {
    const scope = scopeOf(a); const value = scope === "account" ? a.abmAccountId ?? a.entityId : scope === "industry" ? a.industry! : String(a.tier ?? 3);
    const k = `${scope}|${String(value).toLowerCase()}`;
    const existing = isLive() ? !!liveV?.some((x) => x.scope === scope && String(x.value).toLowerCase() === String(value).toLowerCase()) : p.pages.some((x) => x.scope === scope && x.key === value);
    const g = groups.get(k) ?? { scope, value, label: scopeLabel(a), accounts: [], existing }; g.accounts.push(a); groups.set(k, g);
  }
  const list = [...groups.values()]; const todo = list.filter((g) => !g.existing);
  const go = async () => {
    setBusy(true); setErr("");
    try {
      if (!isLive()) { const r = abm.pagesFor(tgt.map((a) => a.entityId)); setDone(r.firstId ?? ""); }
      else { let first: string | null = null; for (const g of todo) { try { const v = await api<any>("/api/abm/pages", { scope: g.scope, value: g.value, path: "*" }); first ??= v.id; } catch (e) { if ((e as any).status !== 409) throw e; } } setDone(first ?? ""); }
    } catch (e) { setErr((e as Error).message); } finally { setBusy(false); }
  };
  return (
    <Modal onClose={onClose}>
      <div className="col" style={{ gap: 12 }}>
        <h3 style={{ margin: 0 }}>Page versions for {accounts.length === 1 ? accounts[0]!.name : `${accounts.length} accounts`}</h3>
        <span className="small dim" title="Same URL; only the marked slots change, through the tag">Tier 1 gets its own · tier 2 shares its industry&apos;s · tier 3 shares its tier&apos;s</span>
        {done !== null ? <>
          <span className="small">{todo.length ? `Your AI is drafting ${todo.length} version${todo.length === 1 ? "" : "s"}. Approve each in Pages before it shows.` : "They all have one already."}</span>
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Done</button><Link className="btn primary" href={done ? `/outbound/pages?v=${done}` : "/outbound/pages"}>Open Pages</Link></div>
        </> : <>
          {!list.length ? <Empty icon="file" title="None of these are ABM targets" text="Add them to ABM first." /> : (
            <List>{list.map((g) => (
              <Row key={`${g.scope}|${g.value}`} title={g.label} meta={<span className="row" style={{ gap: 8, flexWrap: "wrap" }}>{g.accounts.slice(0, 4).map((a) => <span key={a.entityId} className="row" style={{ gap: 4 }}><Favicon domain={a.domain} name={a.name} size={12} />{a.name}</span>)}{g.accounts.length > 4 && <span className="dim">+{g.accounts.length - 4}</span>}</span>}
                right={g.existing ? <Status tone="mute">Has one</Status> : <Status tone="acc">New</Status>} />))}</List>
          )}
          {tgt.length < accounts.length && <span className="small dim">{accounts.length - tgt.length} not in ABM left out</span>}
          {err && <ErrorLine>{err}</ErrorLine>}
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
            <button className="btn ghost" onClick={onClose}>Cancel</button>
            <button className="btn primary" disabled={busy || !todo.length} onClick={go}>{busy ? "Starting…" : `Draft ${todo.length} version${todo.length === 1 ? "" : "s"}`}</button>
          </div>
        </>}
      </div>
    </Modal>
  );
}
