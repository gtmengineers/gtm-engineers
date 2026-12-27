"use client";
import { competitorMarket } from "@/lib/site-read";
import { COUNTRY_NAMES } from "@/lib/countries";
// The setup panels, shared by setup (A) and Settings (J). Built from the page kit: lists of rows, one action each.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { suggestPrompts, type PromptSuggestion } from "@/lib/suggest";
import { demoSuggestInput } from "@/lib/demo-lazy";
import { act, useStore } from "@/lib/store";
import { ToolLogo } from "./tool-logo";
import { Icon } from "./icons";
import { Favicon } from "./datatable";
import { List, Row, Section, Status } from "./ui";
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { usePublishTarget, type PublishKind } from "@/lib/publish-detect";
import { GithubWhere } from "./github-where";
import { OnePick } from "./multi-pick";
import { DEFAULT_ARTICLE_FOLDER } from "@/lib/article";

/** A labeled form field; the hover carries any explanation. */
export const Field = ({ label, hint, group, children }: { label: string; hint?: string; group?: boolean; children: ReactNode }) => group
  ? <div className="fld" title={hint}><span>{label}</span>{children}</div>
  : <label className="fld" title={hint}><span>{label}</span>{children}</label>;

export function ConnectPanel() {
  const s = useStore(); const c = s.connections; const live = isLive();
  const on = (what: "searchConsole" | "claude") => <span className="row" style={{ gap: 12 }}><Status tone="good">Connected</Status><button className="btn ghost small" onClick={() => act.connect(what, false)}>Disconnect</button></span>;
  return (
    <div className="col">
      <List>
        <Row icon={<ToolLogo name="Claude" size={28} />} title="Claude" meta={<span title="Your own Claude account (Pro or Max) writes your pages, on your plan. Drafts wait until it's connected.">Writes your pages</span>}
          right={live ? <Link className={`btn small${c.claude ? " ghost" : " primary"}`} href="/settings/your-ai">{c.claude ? "Manage" : "Connect Claude"}</Link> : c.claude ? on("claude") : <button className="btn primary small" onClick={() => act.connect("claude", true)}>Connect Claude</button>} />
        <Row icon={<ToolLogo name="Search Console" size={28} />} title="Search Console" meta={<span title="Your real searches and positions. Without it we use public ranking data.">Optional · real searches and positions</span>}
          right={live ? (c.searchConsole ? <span className="row" style={{ gap: 12 }}><Status tone="good">Connected</Status><Link className="btn ghost small" href="/connections#search-console">Manage</Link></span> : <Link className="btn small" href="/connections#search-console">Connect Search Console</Link>)
            : c.searchConsole ? on("searchConsole") : <button className="btn small" onClick={() => act.connect("searchConsole", true)}>Connect Search Console</button>} />
      </List>
      <PublishPanel />
    </div>
  );
}

/** Search › Settings › Publishing (and ConnectPanel): where approved pages go. Live: GitHub repository/branch/folder or
 *  Webflow collection pickers, or Export only. Demo: plain fields. */
export function PublishPanel() {
  const s = useStore(); const c = s.connections; const live = isLive();
  const [repo, setRepo] = useState(c.publish?.repo ?? "fernway/site");
  const [merger, setMerger] = useState(c.publish?.merger ?? "");
  const [folder, setFolder] = useState(c.publish?.folder ?? DEFAULT_ARTICLE_FOLDER);
  const [site, setSite] = useState(c.publish?.site ?? "fernway.io");
  const gh = (p: Partial<{ repo: string; folder: string; merger: string }>) => act.setPublish({ kind: "github", repo, folder, branch: "main", merger, ...p });
  return (
    <>
      {live ? <LivePublish /> : <Section title={<span title="Where approved pages go. You always review here first.">Publish to</span>}>
        <div className="chips">
          <button className={c.publish?.kind === "github" ? "on" : ""} title="A pull request for each approved page" onClick={() => gh({})}>GitHub</button>
          <button className={c.publish?.kind === "webflow" ? "on" : ""} onClick={() => act.setPublish({ kind: "webflow", site, collection: "Blog" })}>Webflow</button>
          <button className={c.publish?.kind === "wordpress" ? "on" : ""} title="A draft post for each approved page; you publish it in WordPress" onClick={() => act.setPublish({ ...c.publish, kind: "wordpress" })}>WordPress</button>
          <button className={(c.publish?.kind ?? "export") === "export" ? "on" : ""} title="Download each approved page" onClick={() => act.setPublish({ kind: "export" })}>Export only</button>
        </div>
        {c.publish?.kind === "github" && <div className="fields">
          <div className="grid2">
            <Field label="Repo"><input className="input" value={repo} onChange={(e) => { setRepo(e.target.value); gh({ repo: e.target.value }); }} placeholder="owner/repo" /></Field>
            <Field label="Folder"><input className="input" value={folder} onChange={(e) => { setFolder(e.target.value); gh({ folder: e.target.value }); }} placeholder="content/guides" /></Field>
          </div>
          <Field label="Who merges" hint="We ask them to merge each pull request; the page goes live when they do."><input aria-label="dev@company.com (empty if it's you)" className="input" placeholder="dev@company.com (empty if it's you)" value={merger} onChange={(e) => { setMerger(e.target.value); gh({ merger: e.target.value }); }} /></Field>
        </div>}
        {c.publish?.kind === "wordpress" && <div className="fields"><WordPressPicks /></div>}
        {c.publish?.kind === "webflow" && <Field label="Webflow site"><input className="input" value={site} onChange={(e) => { setSite(e.target.value); act.setPublish({ kind: "webflow", site: e.target.value, collection: "Blog" }); }} placeholder="yoursite.com" /></Field>}
      </Section>}
    </>
  );
}

const NAME: Record<PublishKind, string> = { github: "GitHub", webflow: "Webflow" };

/** WordPress: the site, a username and an application password (Users › Profile › Application Passwords). Live: checked
 *  and kept sealed on the server; only the site, username and last four come back. Demo: nothing leaves the page. */
function WordPressPicks() {
  const s = useStore(); const pub = s.connections.publish; const live = isLive();
  const [st, setSt] = useState<{ site: string; user: string; last4: string } | null | undefined>(live ? undefined : pub?.wpSite ? { site: pub.wpSite, user: pub.wpUser ?? "", last4: "" } : null);
  const [site, setSite] = useState(pub?.wpSite ?? ""); const [user, setUser] = useState(pub?.wpUser ?? ""); const [pass, setPass] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  useEffect(() => { if (!live) return; let on = true; fetch("/api/search/wordpress", { cache: "no-store" }).then((r) => r.json()).then((j) => { if (on) setSt(j?.wordpress ?? null); }).catch(() => on && setSt(null)); return () => { on = false; }; }, [live]);
  const keep = (w: { site: string; user: string } | null) => act.setPublish({ ...(pub ?? {}), kind: "wordpress", wpSite: w?.site, wpUser: w?.user });
  const connect = async () => {
    setErr("");
    if (!live) { const w = { site: site.trim(), user: user.trim(), last4: pass.slice(-4) }; setSt(w); keep(w); setPass(""); return; }
    setBusy(true);
    try {
      const r = await fetch("/api/search/wordpress", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ site, user, password: pass }) });
      const j = await r.json().catch(() => ({}));
      if (!r.ok || !j?.wordpress) { setErr(String(j?.error ?? "Couldn't check WordPress right now")); return; }
      setSt(j.wordpress); keep(j.wordpress); setPass("");
    } finally { setBusy(false); }
  };
  const remove = async () => { if (live) await fetch("/api/search/wordpress", { method: "DELETE" }).catch(() => null); setSt(null); keep(null); };
  if (st === undefined) return <span className="row small dim" style={{ gap: 8 }}><span className="spin" />Checking</span>;
  if (st) return <div className="spread small"><span>Drafts go to <b>{st.site.replace(/^https:\/\//, "").replace(/\/$/, "")}</b> as <b>{st.user}</b>{st.last4 ? <span className="dim"> · password ending {st.last4}</span> : null}</span><button className="btn ghost small" onClick={() => void remove()}>Disconnect WordPress</button></div>;
  return <>
    <Field label="WordPress site"><input className="input" placeholder="https://yoursite.com" value={site} onChange={(e) => setSite(e.target.value)} /></Field>
    <div className="grid2">
      <Field label="Username"><input className="input" autoComplete="off" value={user} onChange={(e) => setUser(e.target.value)} /></Field>
      <Field label="Application password" hint="In WordPress: Users › Profile › Application Passwords › Add New. Not your login password."><input className="input" type="password" autoComplete="new-password" placeholder="xxxx xxxx xxxx xxxx xxxx xxxx" value={pass} onChange={(e) => setPass(e.target.value)} /></Field>
    </div>
    {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
    <button className="btn primary small" style={{ alignSelf: "flex-start" }} disabled={busy || !site.trim() || !user.trim() || pass.replace(/\s+/g, "").length < 16} onClick={() => void connect()}>{busy ? "Checking…" : "Connect WordPress"}</button>
  </>;
}

/** Live: we find the blog once GitHub or Webflow is connected. Searchable pickers for every repository, branch and
 *  folder (or Webflow site and collection); a pick is saved for the whole team, posts in the folder or not. */
function LivePublish() {
  const s = useStore(); const pub = s.connections.publish;
  const pt = usePublishTarget(); const { on, busy, error, find } = pt;
  const kind = pub?.kind ?? "export";
  const d = pub?.detected?.kind === kind ? pub.detected : undefined;
  const choose = (k: PublishKind | "export" | "wordpress") => {
    if (k === "export") return act.setPublish({ kind: "export" });
    if (k === "wordpress") return act.setPublish({ ...(pub ?? {}), kind: "wordpress" });
    act.setPublish({ ...(pub?.kind === k ? pub : {}), kind: k });
    if (on?.[k] && pub?.detected?.kind !== k) void find(k);
  };

  let body: ReactNode = null;
  if (kind === "github" || kind === "webflow") {
    if (!on) body = <span className="row small dim" style={{ gap: 8 }}><span className="spin" />Checking</span>;
    else if (!on[kind]) body = <Link className="btn primary small" style={{ alignSelf: "flex-start" }} href={`/connections#${kind}`}>Connect {NAME[kind]}</Link>;
    else body = kind === "github" ? <GithubWhere pt={pt} />
      : <WebflowPicks d={d?.kind === "webflow" ? d : undefined} busy={busy === "webflow"} find={(x) => void find("webflow", x)} />;
    if (error && !busy && kind !== "github") body = <div className="col" style={{ gap: 8 }}>{body}<span className="small" style={{ color: "var(--er)" }}>{error}</span></div>;
  }
  return (
    <Section title={<span title="Where approved pages go. You always review here first.">Publish to</span>}>
      <div className="chips">
        <button className={kind === "github" ? "on" : ""} title="A pull request for each approved page" onClick={() => choose("github")}>GitHub</button>
        <button className={kind === "webflow" ? "on" : ""} title="Each approved page goes live in your blog" onClick={() => choose("webflow")}>Webflow</button>
        <button className={kind === "wordpress" ? "on" : ""} title="A draft post for each approved page; you publish it in WordPress" onClick={() => choose("wordpress")}>WordPress</button>
        <button className={kind === "export" ? "on" : ""} title="Download each approved page" onClick={() => choose("export")}>Export only</button>
      </div>
      {body && <div className="fields">{body}</div>}
      {kind === "wordpress" && <div className="fields"><WordPressPicks /></div>}
    </Section>
  );
}

/** Webflow: Site (when there's more than one) and Collection. */
function WebflowPicks({ d, busy, find }: { d?: Extract<NonNullable<ReturnType<typeof useStore>["connections"]["publish"]>["detected"], { kind: "webflow" }>; busy: boolean; find: (x: { siteId?: string; collectionId?: string }) => void }) {
  const where = busy ? <span className="row" style={{ gap: 8 }}><span className="spin" />Finding your blog</span>
    : d?.found ? <span>Pages go to <b>{d.collectionName || "Blog"}</b> on <b>{d.siteName}</b></span>
    : d ? <span>{d.alternatives.length ? "Pick the collection for your posts" : "This site has no collections yet"}</span>
    : <button className="btn small" onClick={() => find({})}>Find your blog</button>;
  return (
    <div className="col" style={{ gap: 10 }}>
      <div className="spread small">{where}{d && !busy && <button className="btn ghost small" onClick={() => find({ siteId: d.siteId })}>Find it again</button>}</div>
      {d && <div className="grid2">
        <Field label="Site" group hint="Your Webflow sites">
          <OnePick label="Site" placeholder="Pick a site" value={d.siteId} disabled={busy || !(d.sites?.length)} options={(d.sites ?? [{ id: d.siteId, name: d.siteName }]).map((x) => ({ value: x.id, label: x.name }))} onChange={(v) => find({ siteId: v })} />
        </Field>
        <Field label="Collection" group hint="The CMS collection each page goes into">
          <OnePick label="Collection" placeholder="Pick a collection" value={d.found ? d.collectionId : ""} disabled={busy || !d.alternatives.length} options={d.alternatives.map((a) => ({ value: a.id, label: a.name }))} onChange={(v) => find({ siteId: d.siteId, collectionId: v })} />
        </Field>
      </div>}
    </div>
  );
}

export function CompetitorPanel() {
  const s = useStore(); const [d, setD] = useState(""); const [err, setErr] = useState("");
  // Live: find their accounts in the background, as Competitors › Add does (on us).
  const add = () => { const e = act.addCompetitor(d); setErr(e); if (!e) { if (isLive()) void fetch("/api/competitors/track", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ identify: d, step: "all" }) }).catch(() => {}); setD(""); } };
  return (
    <div className="col" style={{ gap: 12 }}>
      <List>{s.competitors.map((c) => (
        <Row key={c.domain} icon={<span className="favtile"><Favicon domain={c.domain} size={20} /></span>} title={c.domain} meta={<span className="clamp2" title={c.why}>{!c.on ? "Paused · not read" : c.mine ? "Added by you" : c.why}</span>}
          right={<span className="row" style={{ gap: 6 }}>
            <button className="btn ghost small" title={c.on ? "Stop reading it (Google, LinkedIn); its cost leaves your estimate" : "Read it again"} onClick={() => act.toggleCompetitor(c.domain)}>{c.on ? "Pause" : "Resume"}</button>
            <button className="btn ghost small" onClick={() => act.removeCompetitor(c.domain)}>Remove</button></span>} />
      ))}</List>
      {s.removedCompetitor && <div className="row small"><span className="dim">Removed {s.removedCompetitor.c.domain}</span><button className="linkbtn" onClick={() => act.undoRemoveCompetitor()}>Undo</button></div>}
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="addrow"><input aria-label="competitor.com" className="input" placeholder="competitor.com" value={d} onChange={(e) => { setD(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter") add(); }} /><button className="btn" onClick={add} disabled={!d.includes(".")}>Add</button></div>
    </div>
  );
}

/** Where the company sells. Competitor research reads each market; the main one is also where pages rank. */
export function MarketsPanel() {
  const s = useStore();
  const main = s.context?.country ?? "United States";
  const extra = s.context?.markets ?? [];
  const free = COUNTRY_NAMES.filter((c) => c !== main && !extra.includes(c));
  return (
    <div className="col" style={{ gap: 8 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <span className="chip pressed" title="Main market: where pages rank and positions are checked">{main}</span>
        {extra.map((m) => <span key={m} className="chip">{m}<button className="linkbtn" aria-label={`Remove ${m}`} title={`Remove ${m}`} onClick={() => act.setMarkets(extra.filter((x) => x !== m))}><Icon name="x" size={10} /></button></span>)}
        {extra.length < 4 && free.length > 0 && <select className="input" aria-label="Add a market" value="" onChange={(e) => e.target.value && act.setMarkets([...extra, e.target.value])} style={{ width: 180 }}>
          <option value="">Add a market</option>{free.map((c) => <option key={c} value={c}>{c}</option>)}
        </select>}
      </div>
      <label className="row small" style={{ gap: 8, marginTop: 4 }}><span className="dim">Competitors are read in</span>
        <select className="input" aria-label="Market competitors are read in" style={{ width: 180 }} value={competitorMarket(s.context) ?? ""} onChange={(e) => act.setCompetitorMarket(e.target.value)}>
          {!competitorMarket(s.context) && <option value="" disabled>Pick a country</option>}
          {COUNTRY_NAMES.map((c) => <option key={c} value={c}>{c}</option>)}</select>
        <span className="tiny dim" title="Other markets are used for keyword ideas and search volumes">one market, so nothing is read twice</span></label>
    </div>
  );
}

/** Prompts built from what we already know (what you sell, buyers, competitors, Search Console
 *  searches, plan topics), each saying where it came from. Instantly from fixed templates; live, "Write them with your
 *  AI" has the customer's own AI write them as buyers really ask, with the ai-prompts skill. */
const AI_KEY = "gtm-ai-prompts";
function SuggestedPrompts() {
  const s = useStore();
  const [live, setLive] = useState<PromptSuggestion[] | null>(null); const [err, setErr] = useState(""); const [more, setMore] = useState(false);
  const [ai, setAi] = useState<PromptSuggestion[] | null>(() => { try { const j = JSON.parse(localStorage.getItem(AI_KEY) ?? "null"); return Array.isArray(j) ? j : null; } catch { return null; } });
  const [writing, setWriting] = useState(false); const [aiErr, setAiErr] = useState("");
  useEffect(() => {
    if (!isLive()) return; let on = true;
    fetch("/api/search/suggest?for=prompts", { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!on) return; if (r.ok) setLive(j.prompts ?? []); else setErr(j.error ?? "Couldn't load suggestions"); }).catch(() => on && setErr("You're offline"));
    return () => { on = false; };
  }, []);
  const writeAi = async () => {
    setWriting(true); setAiErr("");
    try {
      const r = await fetch("/api/search/suggest", { method: "POST" }); const j = await r.json().catch(() => ({}));
      if (!r.ok) throw new Error(j.error || "Couldn't start");
      for (let i = 0; i < 120; i++) {
        await new Promise((res) => setTimeout(res, 2500));
        const g = await fetch(`/api/write?job=${encodeURIComponent(j.job)}`, { cache: "no-store" }).then((x) => x.json()).catch(() => null);
        if (g?.state === "failed") throw new Error(g.error || "Your AI couldn't write them");
        if (g?.state === "done") {
          const FAM: Record<string, string> = { discovery: "Finding tools", problem: "A problem", "best-for": "Best for", comparison: "Comparing", trust: "Trust", price: "Price and fit", switching: "Switching" };
          const out: PromptSuggestion[] = (g.out?.prompts ?? []).map((p: any) => ({ text: String(p.text ?? "").trim(), from: [FAM[String(p.family)] ?? "", String(p.from ?? "")].filter(Boolean).join(" · ") })).filter((p: PromptSuggestion) => p.text);
          setAi(out); try { localStorage.setItem(AI_KEY, JSON.stringify(out)); } catch { /* fine */ }
          setWriting(false); return;
        }
      }
      throw new Error("Your AI took too long. Try again.");
    } catch (e) { setAiErr((e as Error).message); setWriting(false); }
  };
  const demo = useMemo(() => (isLive() ? null : suggestPrompts(demoSuggestInput(s))), [s]);
  const have = new Set(s.prompts.map((p) => p.text.trim().toLowerCase()));
  const list = (ai ?? live ?? demo ?? []).filter((p) => !have.has(p.text.trim().toLowerCase()));
  const room = Math.max(0, PROMPT_CAP - s.prompts.length);
  if (isLive() && live === null && !err) return <div className="small dim">Finding prompts from your products, buyers and competitors…</div>;
  if (err) return <div className="small dim">{err}</div>;
  if (!list.length) return null;
  return (
    <div className="card col" style={{ gap: 8, padding: 12 }}>
      <div className="spread">
        <span style={{ fontWeight: 600 }} title="Built from what you sell, your buyers, competitors, Search Console searches and your plan">Suggested prompts <span className="dim" style={{ fontWeight: 400 }}>{list.length}{ai ? " · written by your AI" : ""}</span></span>
        <span className="row" style={{ gap: 8 }}>{isLive() && <button className={`btn small${ai ? "" : " primary"}`} disabled={writing} title="Your AI writes them the way your buyers ask an assistant: their role, size, tools and constraints; across finding tools, problems, best-for, comparisons, trust, price and switching" onClick={writeAi}>{writing ? <><span className="spin" />Your AI is writing…</> : ai ? "Write again" : "Write them with your AI"}</button>}
        <button className="btn small" disabled={!room} title={room ? `Adds ${Math.min(room, list.length)} · up to ${PROMPT_CAP} prompts are checked each Monday` : `${PROMPT_CAP} prompts is the most checked each week`} onClick={() => list.slice(0, room).forEach((p) => act.addPrompt(p.text, p.from))}>Add all</button></span>
      </div>
      {aiErr && <div className="tiny" role="alert" style={{ color: "var(--bad)" }}>{aiErr}</div>}
      <List>{(more ? list : list.slice(0, 6)).map((p) => (
        <Row key={p.text} title={p.text} meta={p.from} right={<button className="btn ghost small" disabled={!room} title={room ? undefined : `${PROMPT_CAP} prompts is the most checked each week`} onClick={() => act.addPrompt(p.text, p.from)}><Icon name="plus" size={12} />Add</button>} />
      ))}</List>
      {list.length > 6 && <button className="linkbtn small" style={{ alignSelf: "flex-start" }} aria-expanded={more} onClick={() => setMore(!more)}>{more ? "Show fewer" : `Show ${list.length - 6} more`}</button>}
    </div>
  );
}
const PROMPT_CAP = 25;

export function PromptPanel() {
  const s = useStore(); const [t, setT] = useState("");
  const add = () => { act.addPrompt(t); setT(""); };
  return (
    <div className="col" style={{ gap: 12 }}>
      <SuggestedPrompts />
      {s.prompts.length > 0 && <List>{s.prompts.map((p) => (
        <div key={p.id} className="hoverx"><Row title={<input className="inl" aria-label="Prompt" value={p.text} title="Click to edit" onChange={(e) => act.setPrompt(p.id, e.target.value)} />} meta={p.source ?? "Added by you"}
          right={<button className="btn ghost small rmx" aria-label="Remove this prompt" title="Remove this prompt" onClick={() => act.removePrompt(p.id)}><Icon name="x" size={12} /></button>} /></div>
      ))}</List>}
      <div className="addrow"><input className="input" aria-label="New prompt" placeholder="Add a prompt a buyer might ask" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); }} /><button className="btn" onClick={add}>Add</button></div>
    </div>
  );
}
