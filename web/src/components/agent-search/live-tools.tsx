"use client";
import { noAnswer } from "@/lib/no-answer";
import { t, msg, tx, tn } from "@/lib/i18n";

// Search's tool panels on a real company's own data, in the new look. Same server routes and logic as the
// old screens: AI site check = components/ai-readiness.tsx (GET/POST /api/search/readiness, free); Content audit and one
// page to optimize = app/audit/page.tsx (GET /api/search/audit, an "audit" job, the per-page changes kept in the store);
// Keyword research, SERP analysis and Page check = app/tools/keywords, components/audit-tools.tsx (background jobs saved
// per company through lib/tool-runs.ts, so leaving loses nothing and a saved run never pays twice). The demo keeps its
// own views (scenes/views-tools.tsx); these only show for a signed-in company.
import { RiDownload2Line, RiFileSearchLine, RiRobot2Line, RiSearchLine, RiToolsLine } from "@remixicon/react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { DataTable, EmptyState, Status, useFrame, type Column } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Group, LoadFailed, Row, Skeleton } from "@/components/agent-frame/ui";
import { downloadCsv } from "@/lib/csv";
import { everyVisible } from "@/lib/poll";
import { GROUP_ORDER, type FixKind, type Item, type Readiness } from "@/lib/readiness";
import { auditGain } from "@/lib/search-kit";
import { pollJobs, startJob } from "@/lib/search-live";
import { AUDIT_LIMIT, auditVerb, canRewrite, plannedFor, useStore } from "@/lib/store";
import { useSite } from "./site";
import { useToolRuns, whenRan, type ToolRun } from "@/lib/tool-runs";
import type { Candidate, PageCheck, SitePage } from "@/lib/types";
import type { LookupCluster } from "@/pipeline/search/keywords";
import type { SerpOverview } from "@/pipeline/search/serp";
import type { KeywordStarter } from "@/lib/suggest";
import { AddMoneyButton } from "./add-money";
import { flowPage } from "./flows";
import { SiteLogo } from "./logos";
import { BRIEF_HOVER, BRIEF_PRICE } from "./model";
import { AutoTextarea, CalmTabs, PanelTitle, Primary, Quiet, usePrice } from "./ui";
import { act } from "./workspace";
import { money as usdText } from "@/lib/money";

/* ================================================================ shared bits */

const n = (x: number) => Math.round(x).toLocaleString("en-US");
const OUT = /wallet|credit|not enough|add money/i;
const FAILED = msg("That didn't work this time. Try again in a few minutes.");
const enc = (x: string) => encodeURIComponent(x);
const day = (iso?: string) => (iso ? new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
const input = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";


/** The one loading look: grey bars; a long job adds its one status line above them. */
function Loading({ children, rows = 3 }: { children?: ReactNode; rows?: number }) {
  if (!children) return <Skeleton rows={rows} />;
  return <div className="flex flex-col gap-2"><p role="status" className="px-1 text-body-2-regular text-text-secondary">{children}</p><Skeleton rows={2} /></div>;
}

/** An error line; out of money adds the one Add money button. */
function Problem({ text, retry }: { text: string; retry?: () => void }) {
  if (!text) return null;
  return (
    <div role="alert" className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2.5">
      <Status size="sm" tone="amber">{t("Couldn't run")}</Status>
      <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{tx(text)}</span>
      {OUT.test(text) ? <AddMoneyButton variant="secondary" /> : retry ? <Primary label={t("Try again")} variant="ghost" onClick={retry} /> : null}
    </div>
  );
}

/** No site yet: Search's setup fills it. */
function NoSite({ icon }: { icon: typeof RiToolsLine }) {
  const { openArtifact } = useFrame();
  return <EmptyState icon={icon} title={t("Add your website first")} hint={t("Search set-up reads it")} action={<Primary label={t("Open set-up")} variant="secondary" onClick={() => openArtifact("setup")} />} />;
}

function ScoreOf({ v, target }: { v: number; target: number }) {
  return <span className={cx("inline-flex justify-end tabular-nums", v >= target ? "text-[color:var(--gtm-good-text)]" : v >= target - 10 ? "text-text-primary" : "text-[color:var(--gtm-amber-text)]")}>{v}<span className="text-text-tertiary">/{target}</span></span>;
}

/** A tool's saved runs, newest first: open one again without paying. */
function Recent({ title, runs, on, label, onOpen }: { title: string; runs: ToolRun[]; on?: string | null; label: (r: ToolRun) => ReactNode; onOpen: (r: ToolRun) => void }) {
  const list = runs.filter((r) => r.ref !== on).slice(0, 8);
  if (!list.length) return null;
  return (
    <Group title={title}>
      {list.map((r) => (
        <Row key={r.ref} label={label(r)} sub={r.status === "running" ? t("Running…") : r.status === "failed" && !r.doneId ? t("Didn't finish") : whenRan(r.doneAt ?? r.startedAt)}>
          {(r.status === "running" || r.doneId) && <Quiet onClick={() => onOpen(r)}>{r.status === "running" ? t("Watch") : t("Open")}</Quiet>}
        </Row>
      ))}
    </Group>
  );
}

/* ================================================================ AI site check */

type Draft = { kind: FixKind; text: string; by: "facts" | "your-ai" | "template"; note?: string; where: string };
const FIX_LABEL: Record<FixKind, string> = { robots: msg("Draft robots.txt lines"), llms: msg("Draft llms.txt"), jsonld: msg("Draft markup") };
const TONE: Record<Item["status"], "good" | "red" | "amber" | "neutral"> = { pass: "good", fix: "red", warn: "amber", info: "neutral", unknown: "neutral" };
const WORD: Record<Item["status"], string> = { pass: msg("Pass"), fix: msg("Fix"), warn: msg("Check"), info: msg("Info"), unknown: msg("Couldn't check") };
const BOT_NAMES: [RegExp, string][] = [[/OAI-SearchBot|ChatGPT-User/g, "ChatGPT"], [/PerplexityBot|Perplexity-User/g, "Perplexity"], [/Claude-SearchBot|Claude-User/g, "Claude"], [/GPTBot/g, msg("OpenAI training")], [/CCBot/g, "Common Crawl"], [/Google-Extended/g, msg("Google AI training")], [/ClaudeBot/g, msg("Anthropic training")], [/Applebot-Extended/g, msg("Apple AI training")]];
/** Plain words on screen; the technical detail stays in the hover (same wording as the old screen). */
function plainDetail(d: string): string {
  let textValue = d; for (const [re, name] of BOT_NAMES) textValue = textValue.replace(re, name);
  return textValue.replace(/ \((401|403|429|503)\)/g, "").replace(/check your CDN's AI bot setting/, t("ask whoever runs your website to let AI assistants in")).replace(/No robots\.txt file/g, t("No bot rules")).replace(/Couldn't load robots\.txt/g, t("Couldn't load your bot rules")).replace(/robots\.txt/g, t("your bot rules")).replace(/\bnoindex\b/g, "hidden from search").replace(/ without scripts/, t(" to AI"));
}
const when = (iso: string) => new Date(iso).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });

function CopyButton({ text, label = msg("Copy") }: { text: string; label?: string }) {
  const [done, setDone] = useState(false);
  return <Primary label={done ? t("Copied") : label} variant="secondary" onClick={() => { void navigator.clipboard?.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1600); }); }} />; // ui-timer: the Copied label resets
}

export function LiveAiSite() {
  const site = useSite(); const { openArtifact } = useFrame();
  const [r, setR] = useState<Readiness | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<string | null>(null); const [bots, setBots] = useState(false);
  const [drafts, setDrafts] = useState<Partial<Record<FixKind, Draft | "busy" | { error: string }>>>({});
  const load = useCallback((force = false) => {
    if (!site) return; setBusy(true); setErr("");
    fetch(`/api/search/readiness?domain=${enc(site)}${force ? "&force=1" : ""}`, { cache: "no-store" })
      .then(async (x) => { const j = await x.json().catch(() => ({})); if (x.ok && j.data) setR(j.data); else setErr(j.error ?? t("Couldn't read your site · try again")); })
      .catch(() => setErr(noAnswer())).finally(() => setBusy(false));
  }, [site]);
  useEffect(() => { load(); }, [load]);
  const makeDraft = async (kind: FixKind, id: string) => {
    setOpen(id);
    const had = drafts[kind];
    if (had && had !== "busy" && !("error" in had)) return;
    setDrafts((d) => ({ ...d, [kind]: "busy" }));
    const x = await fetch("/api/search/readiness", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ domain: site, fix: kind }) }).catch(() => null);
    const j = x ? await x.json().catch(() => ({})) : {};
    setDrafts((d) => ({ ...d, [kind]: x?.ok ? j.draft : { error: j.error ?? t("Couldn't make that draft · try again") } }));
  };
  if (!site) return <NoSite icon={RiRobot2Line} />;
  const again = <Primary busy={!!busy} label={busy ? t("Checking…") : t("Check again")} variant="secondary" disabled={busy} onClick={() => load(true)} />;
  if (!r) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Can AI search read {site}?", { site })} sub={err ? undefined : t("Reading your public files")} />
      {err ? <LoadFailed what="the check of your site" onRetry={() => load(true)} /> : <Loading>{t("Reading {site} like an AI crawler · up to a minute", { site })}</Loading>}
    </div>
  );
  const fixes = r.items.filter((i) => i.status === "fix").length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Can AI search read {value1}?", { value1: r.site })} sub={<span title={t("Read like an AI crawler would: robots.txt, llms.txt, your sitemap and a few key pages without JavaScript. Free; checked again daily when you open this.")}>{t("Checked {value1}", { value1: when(r.at) })}</span>} right={again} />
      <div className="flex items-center gap-3 rounded-2xl bg-background-secondary-default px-3 py-3">
        <span className="flex flex-1 flex-col"><span className="text-body-2-regular text-text-tertiary">{t("Checks passed")}</span><span className="text-title-3-semibold tabular-nums text-text-primary">{r.pass}<span className="text-text-tertiary"> {t("of {value1}", { value1: r.total })}</span></span></span>
        {fixes ? <Status tone="amber">{t("{fixes} to fix", { fixes })}</Status> : <Status tone="good">{t("Nothing to fix")}</Status>}
      </div>
      {err && <Problem text={tx(err)} />}
      {GROUP_ORDER.map((g) => {
        const items = r.items.filter((i) => i.group === g); if (!items.length) return null;
        return (
          <Group key={g} title={tx(g)} action={g === "AI crawlers" ? <Quiet onClick={() => setBots(!bots)}>{bots ? t("Hide bots") : t("See each bot")}</Quiet> : undefined}>
            {items.map((i) => {
              const d = i.fix ? drafts[i.fix] : undefined;
              return (
                <div key={i.id} className="border-b border-separator-border last:border-b-0">
                  <Row className="border-b-0" label={<span title={tx(i.why)}>{tx(i.label)}</span>} sub={<span title={tx(i.detail)}>{plainDetail(i.detail)}</span>}>
                    <Status size="sm" tone={TONE[i.status]}>{tx(WORD[i.status])}</Status>
                    {i.fix && <Primary label={open === i.id ? t("Hide") : FIX_LABEL[i.fix]} variant="secondary" onClick={() => (open === i.id ? setOpen(null) : void makeDraft(i.fix!, i.id))} />}
                  </Row>
                  {open === i.id && i.fix && (
                    <div className="mb-3 flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3 ring-1 ring-separator-border">
                      {d === "busy" || !d ? <Loading>{i.fix === "llms" ? t("Your AI is writing it…") : t("Making it…")}</Loading>
                        : "error" in d ? <Problem text={d.error} />
                        : <>
                          <div className="flex flex-wrap items-center gap-2"><span className="min-w-0 flex-1 text-body-2-regular text-text-tertiary">{d.where}{d.by === "your-ai" ? t(" · written by your AI") : ""}</span><CopyButton text={d.text} /></div>
                          {d.note && <p className="text-body-2-regular text-text-secondary">{tx(d.note)}{/Connect your AI/.test(d.note) && <> · <button type="button" className="cursor-pointer underline" onClick={() => openArtifact("ai-connect")}>{t("Connect your AI")}</button></>}</p>}
                          <pre className="max-h-80 overflow-auto rounded-xl bg-background-secondary-default p-3 text-body-2-regular whitespace-pre-wrap text-text-primary">{d.text}</pre>
                        </>}
                    </div>
                  )}
                  {i.id === "bots-search" && bots && (
                    <div className="mb-3 flex flex-col">
                      {r.bots.map((b) => (
                        <Row key={b.token} label={<span title={b.token}>{b.owner} · {b.token}</span>} sub={b.what}>
                          {b.allowed ? <Status size="sm" tone="good">{t("Allowed")}</Status> : <Status size="sm" tone={b.kind === "training" ? "neutral" : "amber"}>{t("Blocked")}</Status>}
                        </Row>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </Group>
        );
      })}
    </div>
  );
}

/* ================================================================ Content audit */

type AuditResult = { pages: SitePage[]; ranAt: string; skipped?: number };

/** The audit as the old screen ran it: the last result from the server, a running job polled, Audit my pages starts one. */
function useLiveAudit() {
  const s = useStore(); const site = useSite();
  const [res, setRes] = useState<AuditResult | null>(null);
  const [job, setJob] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [failed, setFailed] = useState(false);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const reload = useCallback(() => {
    setFailed(false); setLoaded(false);
    fetch("/api/search/audit", { cache: "no-store" }).then((r) => { if (!r.ok && r.status >= 500) throw new Error(); return r.json(); }).then((j) => {
      if (!alive.current) return;
      if (j.audit) setRes(j.audit);
      if (j.running) setJob(j.running.id); else if (j.error) setError(j.error);
    }).catch(() => { if (alive.current) setFailed(true); }).finally(() => { if (alive.current) setLoaded(true); });
  }, []);
  useEffect(() => { reload(); }, [reload]);
  useEffect(() => {
    if (!job) return;
    return everyVisible(async () => {
      const r = await pollJobs([job]); const j = r?.[0];
      if (!alive.current || !j) return;
      if (j.status === "done") { setRes(j.result); setError(null); setJob(null); }
      else if (j.status === "failed" || j.status === "waiting_ai") { setError(j.error ?? FAILED); setJob(null); }
    }, 4000);
  }, [job]);
  // The pages go into the workspace once per result, so Optimize and the rewrite brief start from the same facts.
  const ranAt = s.audit?.ranAt;
  useEffect(() => { if (res && res.ranAt !== ranAt) act.setAuditPages(res.pages, res.ranAt); }, [res, ranAt]);
  const run = useCallback(async (pages: number) => {
    if (!site) { setError(t("Add your website first")); return; }
    setError(null); setJob("");
    const r = await startJob("audit", "audit", { site, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" }, limit: pages });
    if ("id" in r) setJob(r.id); else { setJob(null); setError(r.error); }
  }, [site, s.context?.country, s.context?.language]);
  return { res, job, error, loaded, failed, reload, run, site };
}

type ARow = { id: string; p: SitePage; gain: number };
const onPage2 = (x?: number | null) => x != null && Math.round(x) >= 11 && Math.round(x) <= 20;

export function LiveAudit() {
  const s = useStore(); const { openArtifact } = useFrame();
  const a = useLiveAudit();
  const [want, setWant] = useState(String(AUDIT_LIMIT)); const ask = Math.max(1, Math.floor(Number(want)) || AUDIT_LIMIT);
  const price = usePrice("search.content_audit", ask);
  const [tab, setTab] = useState("optimize");
  const [q, setQ] = useState("");
  if (!a.site) return <NoSite icon={RiFileSearchLine} />;
  if (!a.loaded) return <Loading />;
  if (a.failed && !a.res) return <LoadFailed what="your audit" onRetry={a.reload} />;
  const auditBtn = (label: string, variant: "primary" | "secondary" = "primary") => (
    <span className="flex items-center gap-2">
      <label className="flex items-center gap-1.5 text-body-2-regular text-text-secondary"><input type="number" min={1} aria-label={t("Pages to audit")} className="h-9 w-20 rounded-lg bg-background-primary-default px-2.5 text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500" value={want} onChange={(e) => setWant(e.target.value)} />{t("pages")}</label>
      <Primary label={tx(label)} price={price} variant={variant} title={t("Scores your top {AUDIT_LIMIT} pages against today's top 10 for each one's keyword", { AUDIT_LIMIT: ask })} onClick={() => void a.run(ask)} />
    </span>
  );
  if (a.job !== null) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Content audit")} sub={t("Checking your pages")} />
      <Loading>{t("Scoring up to {AUDIT_LIMIT} pages against the top results · a few minutes · you can leave this", { AUDIT_LIMIT: ask })}</Loading>
    </div>
  );
  if (a.error && /connect search console|reconnect search console/i.test(a.error)) {
    const re = /reconnect/i.test(a.error);
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Content audit")} right={<div className="flex flex-wrap gap-2">{auditBtn(t("Audit my pages"), "secondary")}<Primary label={re ? t("Reconnect Search Console") : t("Connect Search Console")} onClick={() => window.location.assign("/agent?open=connections")} /></div>} />
        <EmptyState icon={RiFileSearchLine} title={re ? t("Reconnect Search Console") : t("Connect Search Console")} hint={t("The audit reads which pages get clicks")} />
      </div>
    );
  }
  if (!a.res) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Content audit")} right={<div className="flex flex-wrap gap-2"><Primary label={t("Check one page")} variant="ghost" onClick={() => openArtifact("tool:pagecheck")} />{auditBtn(t("Audit my pages"))}</div>} />
      <Problem text={a.error ?? ""} retry={() => void a.run(ask)} />
      <EmptyState icon={RiFileSearchLine} title={t("No audit yet")} hint={t("Score your top {AUDIT_LIMIT} pages against today's top 10", { AUDIT_LIMIT: ask })} />
    </div>
  );
  const pages = a.res.pages;
  const rows: ARow[] = pages.map((p) => ({ id: p.url, p, gain: auditGain(p) }));
  const skipped = (url: string) => !!s.auditChoices?.[url]?.skipped;
  const rec = rows.filter((r) => r.gain > 0 && !skipped(r.p.url));
  const near = rows.filter((r) => onPage2(r.p.position));
  const base = tab === "optimize" ? rec : tab === "page2" ? near : rows;
  const list = base.filter((r) => !q || `${r.p.title} ${r.p.url} ${r.p.keyword}`.toLowerCase().includes(q.toLowerCase()));
  const open = (url: string) => openArtifact(`optimize:${enc(url)}`);
  const cols: Column<ARow>[] = [
    { id: "p", label: t("Page"), cell: (r) => <button type="button" onClick={() => open(r.p.url)} className="flex cursor-pointer flex-col text-start"><span className="text-text-primary hover:underline">{r.p.title || r.p.url}</span><span className="text-text-tertiary">{r.p.url}{r.p.keyword ? t(" · {value1}", { value1: r.p.keyword }) : ""}</span></button>, sort: (r) => r.p.title },
    { id: "s", label: t("Score"), cell: (r) => (r.p.unscored ? <span className="text-text-tertiary" title={r.p.basis}>–</span> : <span title={r.p.basis}><ScoreOf v={r.p.score} target={r.p.topAvg} /></span>), sort: (r) => (r.p.unscored ? 999 : r.p.score - r.p.topAvg), num: true },
    { id: "c", label: t("Clicks (28 d)"), cell: (r) => n(r.p.clicks), sort: (r) => r.p.clicks, num: true },
    { id: "pos", label: t("Position"), cell: (r) => (r.p.position ? r.p.position.toFixed(1) : "–"), sort: (r) => r.p.position ?? 999, num: true },
    { id: "g", label: t("Could gain"), cell: (r) => (r.gain > 0 ? <span title={t("Extra visits a month if it reaches the top pages' score, roughly")}>+{n(r.gain)}</span> : "–"), sort: (r) => r.gain, num: true },
    { id: "a", label: "", cell: (r) => { const pl = plannedFor(s, r.p.url); return r.p.unscored ? null : pl ? <Quiet onClick={() => openArtifact(`page:${pl.id}`)}>{t("Open in plan")}</Quiet> : <Quiet onClick={() => open(r.p.url)}>{t("See changes")}</Quiet>; } },
  ];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Content audit")} sub={tn(pages.length, "{count} page scored against today's top 10 · {value2}{value3}", "{count} pages scored against today's top 10 · {value2}{value3}", { value2: day(a.res.ranAt), value3: a.res.skipped ? t(" · {value1} couldn't be read", { value1: a.res.skipped }) : "" })} right={auditBtn(t("Audit again"), "secondary")} />
      <Problem text={a.error ?? ""} retry={() => void a.run(ask)} />
      <div className="flex flex-wrap items-center gap-2">
        <CalmTabs items={[["optimize", t("To optimize · {value1}", { value1: rec.length })], ["page2", t("Page two · {value1}", { value1: near.length })], ["all", t("All · {value1}", { value1: rows.length })]]} value={tab} onChange={setTab} /> {/* not-a-count: counts the rows this panel shows */}
        <label className="focus-within:ring-2 focus-within:ring-border-focus-ring flex h-10 w-full min-w-0 items-center gap-2 rounded-xl bg-background-secondary-default px-3 sm:ms-auto sm:w-auto sm:max-w-[240px] sm:flex-1 max-lg:h-11">
          <RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden /><input aria-label={t("Search pages")} value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Search pages")} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
        </label>
        <Quiet title={t("Every page with its score, clicks and position")} onClick={() => downloadCsv("content-audit", [t("Title"), "URL", t("Main keyword"), t("Content Score"), t("Top pages"), t("Position"), t("Clicks"), t("Impressions"), "CTR"], pages.map((p) => [p.title, p.url, p.keyword, p.unscored ? "" : p.score, p.unscored ? "" : p.topAvg, p.position ?? "", p.clicks, p.impressions, p.impressions ? (p.clicks / p.impressions * 100).toFixed(1) + "%" : ""]))}><RiDownload2Line className="me-1 size-4" aria-hidden />CSV</Quiet>
      </div>
      <DataTable label={t("Content audit")} rows={list} columns={cols} minWidth="min-w-[720px]"
        empty={q ? t("No pages match") : tab === "optimize" ? t("Every page scores close to the top 10") : tab === "page2" ? t("None of your pages sits at 11 to 20 right now") : t("No pages")}
        mobileCard={(r) => <button type="button" onClick={() => open(r.p.url)} className="flex w-full cursor-pointer items-center gap-3 text-start"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.p.title || r.p.url}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} · {value2} clicks{value3}", { value1: r.p.url, value2: n(r.p.clicks), value3: r.p.position ? ` · #${r.p.position}` : "" })}</span></span>{!r.p.unscored && <ScoreOf v={r.p.score} target={r.p.topAvg} />}</button>} />
    </div>
  );
}

/* ================================================================ One page to optimize */

type Change = { id: string; group: string; text: string; plain: string; info?: boolean };
/** The changes for one audited page (same rules as the old Content audit's drawer). */
function changesFor(p: SitePage): Change[] {
  const out: Change[] = [];
  if (p.unscored) return out;
  const add = (have: number, [lo, hi]: [number, number], what: string) => { if (have < lo) out.push({ id: `s:${what}`, group: t("Structure"), text: t("Add {value1} {what} · {value3} now, top pages {value4}–{value5}", { value1: n(lo - have), what, value3: n(have), value4: n(lo), value5: n(hi) }), plain: t("Add {value1} more {what} (now {have}, top pages {lo}–{hi})", { value1: lo - have, what, have, lo, hi }) }); };
  add(p.words, p.wordRange, "words"); add(p.headings, p.headingRange, "headings"); add(p.images, p.imageRange, "images");
  p.missingTerms.forEach((textValue) => out.push({ id: `t:${textValue.term}`, group: t("Terms to add"), text: t("Use “{value1}” {value2}–{value3}× · {value4} now", { value1: textValue.term, value2: textValue.min, value3: textValue.max, value4: textValue.used }), plain: t("Use \"{value1}\" {value2}–{value3} times (now {value4})", { value1: textValue.term, value2: textValue.min, value3: textValue.max, value4: textValue.used }) }));
  p.linkIdeas.forEach((l) => out.push({ id: `l:${l.from}`, group: t("Internal links"), text: t("Link “{value1}” from {value2}: “{value3}”", { value1: l.anchor, value2: l.from, value3: l.sentence }), plain: t("On {value1}, link \"{value2}\": \"{value3}\"", { value1: l.from, value2: l.anchor, value3: l.sentence }) }));
  if (p.titleLength < 30 || p.titleLength > 60) out.push({ id: "m:title", group: t("On the page"), text: t("Rewrite the title tag · {value1} characters, aim for 30–60", { value1: p.titleLength }), plain: t("Rewrite the title tag to 30–60 characters (now {value1})", { value1: p.titleLength }) });
  if (!p.metaLength || p.metaLength < 120 || p.metaLength > 160) out.push({ id: "m:meta", group: t("On the page"), text: t("{value1} the meta description · {value2}, aim for 120–160", { value1: p.metaLength ? t("Rewrite") : t("Write"), value2: p.metaLength ? t("{value1} characters", { value1: p.metaLength }) : "missing" }), plain: t("{value1} the meta description, 120–160 characters", { value1: p.metaLength ? t("Rewrite") : t("Write") }) });
  out.push({ id: "m:fresh", group: t("On the page"), text: t("Refresh dates, facts and examples{value1}", { value1: p.updated ? t(" · last updated {value1}", { value1: p.updated }) : "" }), plain: t("Refresh dates, facts and examples{value1}", { value1: p.updated ? t(" (last updated {value1})", { value1: p.updated }) : "" }) });
  if (p.lcp > 2.5) out.push({ id: "i:lcp", group: t("On the page"), info: true, text: t("Load time {value1}s · Google wants under 2.5s; a site fix, not a content change", { value1: p.lcp.toFixed(1) }), plain: "" });
  return out;
}

/** One audited page: its changes (untick what you don't want), notes for your AI → Rewrite / Add to the plan / Skip. `id` = the page's address. */
export function LiveOptimize({ id }: { id?: string }) {
  const s = useStore(); const { openArtifact } = useFrame();
  const a = useLiveAudit();
  const pages = s.audit?.pages?.length ? s.audit.pages : a.res?.pages ?? [];
  const p = id ? pages.find((x) => x.url === id || x.url === id.replace(/^https?:\/\/[^/]+/, "")) : [...pages].filter((x) => !s.auditChoices?.[x.url]?.skipped).sort((x, y) => auditGain(y) - auditGain(x)).find((x) => auditGain(x) > 0);
  if (!a.site) return <NoSite icon={RiFileSearchLine} />;
  if (!p) {
    if (!a.loaded) return <Loading />;
    if (a.failed) return <LoadFailed what="your audit" onRetry={a.reload} />;
    return <EmptyState icon={RiFileSearchLine} title={pages.length ? (id ? t("This page isn't in your last audit") : t("Every page scores close to the top 10")) : t("No audit yet")} hint={pages.length ? undefined : t("The content audit lists the pages to optimize")} action={<Primary label={t("Open the content audit")} variant="secondary" onClick={() => openArtifact("content-audit")} />} />;
  }
  return <OptimizeBody key={p.url} p={p} />;
}

function OptimizeBody({ p }: { p: SitePage }) {
  const s = useStore(); const { openArtifact } = useFrame();
  const ch = s.auditChoices?.[p.url] ?? { off: [] as string[], notes: "", skipped: false };
  const [notes, setNotes] = useState(ch.notes);
  const all = changesFor(p); const real = all.filter((c) => !c.info);
  const on = real.filter((c) => !ch.off.includes(c.id));
  const plan = () => { if (notes !== ch.notes) act.setAuditChoice(p.url, { notes }); return { changes: on.map((c) => c.plain), notes }; };
  const planned = plannedFor(s, p.url);
  const rewrite = canRewrite(s, p.url);
  const groups = [...new Set(all.map((c) => c.group))];
  const start = (self = false) => { const id = act.improveFromAudit(p.url, false, plan(), self) as string | undefined; if (id) { flowPage("refresh", id); act.startPage(id); openArtifact(`page:${id}`); } };
  const addToPlan = () => { const id = act.improveFromAudit(p.url, false, plan()) as string | undefined; if (id) openArtifact(`page:${id}`); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={p.title || p.url} sub={t("{value1}{value2} · {value3} clicks in 28 days{value4}", { value1: p.url === "/" ? t("Home page") : p.url, value2: p.keyword ? ` · ${p.keyword}` : "", value3: n(p.clicks), value4: p.position ? t(" · position {value1}", { value1: p.position }) : "" })}
        right={planned ? <Primary label={t("Open it in your plan")} onClick={() => openArtifact(`page:${planned.id}`)} /> : p.unscored ? undefined : rewrite
          ? <Primary label={t("Rewrite with these {value1} changes", { value1: on.length })} price={BRIEF_PRICE} title={t("{BRIEF_HOVER} Keeps the page's address; you review the brief and the draft before it replaces the page.", { BRIEF_HOVER })} disabled={!on.length} onClick={() => start()} />
          : <span className="flex flex-wrap justify-end gap-2">
            <Primary label={t("Rewrite this page instead")} variant="secondary" price={BRIEF_PRICE} title={t("{BRIEF_HOVER} Keeps the page's address; you review the brief and the draft before it replaces the page.", { BRIEF_HOVER })} disabled={!on.length} onClick={() => start(true)} />
            <Primary label={auditVerb(s, p.url)} price={BRIEF_PRICE} title={t("{BRIEF_HOVER} A new article on the same search that links to this page; this page stays as it is.", { BRIEF_HOVER })} onClick={() => start()} /></span>} />
      {!p.unscored ? (
        <div className="flex items-center gap-3 rounded-2xl bg-background-secondary-default px-3 py-3" title={p.basis}>
          <span className="flex flex-1 flex-col"><span className="text-body-2-regular text-text-tertiary">{t("Content Score")}</span><span className="text-title-3-semibold tabular-nums text-text-primary"><ScoreOf v={p.score} target={p.topAvg} /></span></span>
          <span className="text-body-2-regular text-text-tertiary">{t("Target from today's top 10")}</span>
        </div>
      ) : <p className="px-1 text-body-2-regular text-text-tertiary">{p.basis || t("No search to score this page against")}</p>}
      {ch.skipped && <div className="flex items-center gap-2 px-1"><Status tone="neutral">{t("Skipped · hidden from To optimize")}</Status><Quiet onClick={() => act.setAuditChoice(p.url, { skipped: false })}>{t("Undo")}</Quiet></div>}
      {real.length > 0 && <p className="px-1 text-body-medium text-text-primary">{t("Changes to make · {value1} of {value2}", { value1: on.length, value2: real.length })}</p>}
      {real.length > 0 && groups.map((g) => (
        <Group key={g} title={tx(g)}>
          {all.filter((c) => c.group === g).map((c) => c.info
            ? <Row key={c.id} label={c.text} />
            : (
              <label key={c.id} className="flex min-h-12 cursor-pointer items-start gap-3 border-b border-separator-border py-3 pe-3 last:border-b-0">
                <Checkbox isSelected={!ch.off.includes(c.id)} onChange={() => act.setAuditChoice(p.url, { toggle: c.id })} aria-label={c.plain} className="mt-0.5" />
                <span className={cx("text-body-regular", ch.off.includes(c.id) ? "text-text-tertiary line-through" : "text-text-primary")}>{c.text}</span>
              </label>
            ))}
        </Group>
      ))}
      {!p.unscored && !planned && (
        <label className="flex flex-col gap-1.5 px-1">
          <span className="text-body-medium text-text-secondary">{t("Notes for your AI")}</span>
          <AutoTextarea value={notes} onChange={(e) => setNotes(e.target.value)} onBlur={() => notes !== ch.notes && act.setAuditChoice(p.url, { notes })} placeholder={t("What to keep, what to leave out")} rows={2} className="min-h-11 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />
        </label>
      )}
      <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">
        {!planned && !p.unscored && <Primary label={t("Add to the plan")} variant="secondary" title={t("Joins your plan; it starts on its date")} disabled={rewrite && !on.length} onClick={addToPlan} />}
        {p.keyword && <Primary label={t("Check in detail")} variant="ghost" title={t("Every section of this page against the top 10 for its keyword")} onClick={() => openArtifact(`tool:pagecheck:${enc(`${p.url}|${p.keyword}`)}`)} />}
        {!ch.skipped && !planned && <Primary label={t("Skip page")} variant="ghost" title={t("Hide it from To optimize; you can undo")} onClick={() => act.setAuditChoice(p.url, { skipped: true })} />}
      </div>
    </div>
  );
}

/* ================================================================ Keyword research */

type LiveCluster = LookupCluster & { candidate: Candidate };
type KRow = { id: string; k: string; main: boolean; cluster: LiveCluster; intent: string; vol: number; kd: number; cpc: number; features: string[] };
// No job-hunting or other-country searches unless asked (customers are US B2B), as the old screen.
const OFF_MARKET = /\b(jobs?|salary|salaries|careers?|hiring|internship|resume|uk|india|australia|canada|london|nz|ireland)\b/i;

function Starters({ go }: { go: (k: string) => void }) {
  const [list, setList] = useState<KeywordStarter[] | null>(null);
  useEffect(() => {
    let on = true;
    fetch("/api/search/suggest?for=keywords", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { starters: [] })).then((j) => on && setList(j.starters ?? [])).catch(() => on && setList([]));
    return () => { on = false; };
  }, []);
  if (!list?.length) return null;
  return (
    <div className="flex flex-wrap items-center gap-1.5 px-1">
      <span className="me-1 text-body-2-regular text-text-tertiary">{t("Start with")}</span>
      {list.slice(0, 10).map((x) => <button key={x.keyword} type="button" title={tx(x.why)} onClick={() => go(x.keyword)} className="flex min-h-9 cursor-pointer items-center rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover max-lg:min-h-11">{x.keyword}</button>)}
    </div>
  );
}

export function LiveKeywords() {
  const s = useStore(); const { openArtifact } = useFrame();
  const price = usePrice("search.keyword_research");
  const [seed, setSeed] = useState(""); const [run, setRun] = useState<string | null>(null); const [err, setErr] = useState("");
  const [view, setView] = useState("clusters"); const [every, setEvery] = useState(false);
  const tr = useToolRuns("keywords", true);
  const cur = tr.runFor(run);
  const loading = cur?.status === "running";
  const clusters = ((tr.resultFor(run) as { clusters?: LiveCluster[] } | undefined)?.clusters) ?? [];
  const has = !!(run && tr.resultFor(run));
  const picked = useRef(false);
  useEffect(() => { if (picked.current || !tr.loaded || !tr.runs.length) return; picked.current = true; const going = tr.pickUp(); if (going && !run) { setRun(going); setSeed(going); } }, [tr.loaded, tr.runs, run]); // eslint-disable-line react-hooks/exhaustive-deps
  const { open } = tr;
  useEffect(() => { if (run) void open(run); }, [run, cur?.doneId, open]);
  const failed = err || (cur?.status === "failed" ? cur.error ?? FAILED : "");
  const go = async (k: string, again = false) => {
    const kk = k.trim().toLowerCase(); if (!kk) return;
    setSeed(kk); setErr(""); setRun(kk);
    const had = tr.runFor(kk);
    if (!again && had && (had.status === "running" || had.doneId)) return;
    const e = await tr.start(kk, { seed: kk, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" } });
    if (e) setErr(e);
  };
  const planned = (k: string) => s.pages.find((p) => p.keyword === k && p.state !== "stopped");
  const write = (c: LiveCluster) => {
    const had = planned(c.keyword); if (had) { openArtifact(`page:${had.id}`); return; }
    const known = s.candidates.find((x) => x.keyword === c.keyword);
    if (!known) act.addCandidate(c.candidate);
    const ids = act.planKeywords([known?.id ?? c.candidate.id]) as string[] | undefined;
    if (ids?.[0]) openArtifact(`page:${ids[0]}`);
  };
  const row = (k: LookupCluster | LookupCluster["related"][number], c: LiveCluster, main: boolean): KRow => ({ id: `${c.id}:${k.keyword}`, k: k.keyword, main, cluster: c, intent: k.intent, vol: k.volume, kd: k.kd, cpc: k.cpc, features: k.features });
  const all: KRow[] = view === "clusters" ? clusters.map((c) => row(c, c, true))
    : clusters.flatMap((c) => [row(c, c, true), ...c.related.map((r) => row(r, c, false))]).filter((x, i, a) => a.findIndex((y) => y.k === x.k) === i);
  const hidden = all.filter((r) => OFF_MARKET.test(r.k)).length;
  const rows = every ? all : all.filter((r) => !OFF_MARKET.test(r.k));
  const kwCount = new Set(clusters.flatMap((c) => [c.keyword, ...c.related.map((r) => r.keyword)])).size;
  const cols: Column<KRow>[] = [
    { id: "k", label: view === "clusters" ? t("Main keyword") : t("Keyword"), cell: (r) => <span className="flex flex-col"><span className="flex items-center gap-2 text-text-primary">{r.k}{r.main && planned(r.k) && <Status size="sm">{t("In plan")}</Status>}</span>{view === "clusters" ? r.cluster.related.length > 0 && <span className="text-text-tertiary" title={r.cluster.related.map((x) => x.keyword).join(", ")}>{tn(r.cluster.related.length, "{count} sub-keyword", "{count} sub-keywords")}</span> : !r.main && <span className="text-text-tertiary">{t("in {value1}", { value1: r.cluster.keyword })}</span>}</span>, sort: (r) => r.k },
    { id: "sv", label: "SV", cell: (r) => n(r.vol), sort: (r) => r.vol, num: true },
    { id: "kd", label: "KD", cell: (r) => r.kd, sort: (r) => r.kd, num: true },
    { id: "cpc", label: "CPC", cell: (r) => usdText(r.cpc), sort: (r) => r.cpc, num: true },
    { id: "i", label: t("Intent"), cell: (r) => <span title={r.features.length ? t("SERP features: {value1}", { value1: r.features.join(", ") }) : undefined}>{r.intent}</span>, sort: (r) => r.intent },
    { id: "w", label: "", cell: (r) => <Quiet onClick={() => write(r.cluster)}>{planned(r.cluster.keyword) ? t("Open") : t("Write")}</Quiet> },
  ];
  const ready = run && has && !loading;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={run ? t("Keyword research · {run}", { run }) : t("Keyword research")} sub={[ready && `${tn(kwCount, "{count} keyword", "{count} keywords")} · ${tn(clusters.length, "{count} cluster", "{count} clusters")}`, [s.context?.country, s.context?.language].filter(Boolean).join(" · "), ready && cur?.doneAt && day(cur.doneAt)].filter(Boolean).join(" · ") || undefined}
        right={ready ? <Primary label={t("Search again")} price={price} variant="secondary" onClick={() => void go(run!, true)} /> : undefined} />
      <form className="flex flex-col gap-2 sm:flex-row sm:items-center" onSubmit={(e) => { e.preventDefault(); void go(seed); }}>
        <input aria-label={t("Topic")} placeholder={t("Topic")} value={seed} onChange={(e) => setSeed(e.target.value)} className={cx(input, "flex-1")} />
        <Primary label={t("Find keywords")} price={price} disabled={!seed.trim() || tr.runFor(seed.trim().toLowerCase())?.status === "running"} onClick={() => void go(seed)} />
      </form>
      <Problem text={failed && !loading ? failed : ""} retry={run ? () => void go(run, true) : undefined} />
      {!run ? <><Starters go={(k) => void go(k)} /><Recent title={t("Recent searches")} runs={tr.runs} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} /></>
        : loading || (!has && !failed) ? <Loading>{loading ? <>{t("Finding keywords for “{run}” · about 15 seconds · you can leave this", { run })}</> : null}</Loading>
        : has ? <>
          <div className="flex flex-wrap items-center gap-2">
            <CalmTabs items={[["clusters", t("Clusters · {value1}", { value1: clusters.length })], ["queries", t("Keywords · {kwCount}", { kwCount })]]} value={view} onChange={setView} />
            <span className="flex-1" />
            {hidden > 0 && <Quiet title={t("Job searches and other countries' searches")} onClick={() => setEvery(!every)}>{every ? t("Hide job and other-country searches") : t("Show {hidden} hidden", { hidden })}</Quiet>}
            <Quiet title={t("Every cluster with its numbers")} onClick={() => downloadCsv(`keyword-research-${run.replace(/\s+/g, "-")}`, [t("Main keyword"), t("Intent"), t("Sub-keywords"), "SV", "KD", "CPC"], clusters.map((c) => [c.keyword, c.intent, c.related.map((x) => x.keyword).join("; "), c.volume, c.kd, c.cpc]))}><RiDownload2Line className="me-1 size-4" aria-hidden />CSV</Quiet>
          </div>
          <DataTable key={view} label={t("Keyword research")} rows={rows} columns={cols} minWidth="min-w-[640px]" empty={t("No keywords for this topic")}
            mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.k}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} SV · KD {value2} · {value3}", { value1: n(r.vol), value2: r.kd, value3: r.intent })}</span></span><Quiet onClick={() => write(r.cluster)}>{planned(r.cluster.keyword) ? t("Open") : t("Write")}</Quiet></div>} />
          <Recent title={t("Recent searches")} runs={tr.runs} on={run} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} />
        </> : <Recent title={t("Recent searches")} runs={tr.runs} on={run} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} />}
    </div>
  );
}

/* ================================================================ SERP analysis */

export function LiveSerp() {
  const s = useStore();
  const price = usePrice("search.serp_analyze");
  const known = useMemo(() => [...new Set([...s.pages.map((p) => p.keyword), ...s.candidates.map((c) => c.keyword)])], [s.pages, s.candidates]);
  const [kw, setKw] = useState(""); const [run, setRun] = useState<string | null>(null); const [err, setErr] = useState("");
  const [tab, setTab] = useState("pages");
  const tr = useToolRuns("serp", true);
  const cur = tr.runFor(run);
  const loading = cur?.status === "running";
  const data = (tr.resultFor(run) as SerpOverview | undefined) ?? null;
  const picked = useRef(false);
  useEffect(() => { if (picked.current || !tr.loaded || !tr.runs.length) return; picked.current = true; const going = tr.pickUp(); if (going && !run) { setRun(going); setKw(going); } }, [tr.loaded, tr.runs, run]); // eslint-disable-line react-hooks/exhaustive-deps
  const { open } = tr;
  useEffect(() => { if (run) void open(run); }, [run, cur?.doneId, open]);
  const failed = err || (cur?.status === "failed" ? cur.error ?? FAILED : "");
  const go = async (k: string, again = false) => {
    const kk = k.trim().toLowerCase(); if (!kk) return;
    setKw(kk); setRun(kk); setErr("");
    const had = tr.runFor(kk);
    if (!again && had && (had.status === "running" || had.doneId)) return;
    const e = await tr.start(kk, { keyword: kk, site: s.context?.site ?? "", market: { country: s.context?.country ?? "", language: s.context?.language ?? "" } });
    if (e) setErr(e);
  };
  const r = data?.research;
  const readable = (data?.rows ?? []).filter((x) => x.readable && !x.mine);
  const avg = (f: (x: (typeof readable)[number]) => number) => (readable.length ? Math.round(readable.reduce((t, x) => t + f(x), 0) / readable.length) : 0);
  const mine = data?.top.find((x) => x.mine);
  type Top = SerpOverview["top"][number] & { id: string };
  const top: Top[] = (data?.top ?? []).map((x) => ({ ...x, id: x.url }));
  const cols: Column<Top>[] = [
    { id: "p", label: "#", cell: (x) => x.pos, sort: (x) => x.pos, num: true, className: "w-10" },
    { id: "t", label: t("Page"), cell: (x) => <span className="flex items-center gap-2"><SiteLogo domain={x.domain} size={16} /><span className="flex min-w-0 flex-col"><a href={`https://${x.url}`} target="_blank" rel="noreferrer" className="truncate text-text-primary hover:underline" title={x.title}>{x.title}</a><span className="truncate text-text-tertiary">{x.domain}{x.mine ? t(" · you") : ""}</span></span></span> },
    { id: "w", label: t("Words"), cell: (x) => (x.readable ? n(x.words) : <span className="text-text-tertiary" title={t("Couldn't be read (blocked or behind a login)")}>–</span>), sort: (x) => x.words, num: true },
    { id: "s", label: t("Score"), cell: (x) => (x.readable ? x.score : <span className="text-text-tertiary">–</span>), sort: (x) => x.score, num: true },
  ];
  type OnPage = SerpOverview["rows"][number] & { id: string };
  const onPage: OnPage[] = (data?.rows ?? []).map((x) => ({ ...x, id: x.url }));
  const pageCols: Column<OnPage>[] = [
    { id: "p", label: "#", cell: (x) => x.pos, sort: (x) => x.pos, num: true, className: "w-10" },
    { id: "d", label: t("Page"), cell: (x) => <span className="text-text-primary" title={x.url}>{(x.url.split("/")[2] ?? x.url).replace("www.", "")}{x.mine ? t(" · you") : ""}</span> },
    { id: "w", label: t("Words"), cell: (x) => (x.readable ? n(x.words) : "–"), sort: (x) => x.words, num: true },
    { id: "h2", label: "H2s", cell: (x) => (x.readable ? x.h2 : "–"), sort: (x) => x.h2, num: true },
    { id: "e", label: t("Exact"), cell: (x) => (x.readable ? x.exact : "–"), sort: (x) => x.exact, num: true },
    { id: "pa", label: t("Partial"), cell: (x) => (x.readable ? x.partial : "–"), sort: (x) => x.partial, num: true },
    { id: "i", label: t("Images"), cell: (x) => (x.readable ? x.images : "–"), sort: (x) => x.images, num: true },
    { id: "l", label: t("Links"), cell: (x) => (x.readable ? x.links : "–"), sort: (x) => x.links, num: true },
  ];
  const ready = run && data && !loading;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={run ? t("SERP analysis · {run}", { run }) : t("SERP analysis")} sub={ready ? t("{value1} · {value2} · {value3}", { value1: mine ? t("You're #{value1}", { value1: mine.pos }) : t("You're not in the top 10"), value2: s.context?.country ?? "", value3: day(cur?.doneAt) }) : s.context?.country || undefined}
        right={ready ? <Primary label={t("Analyze again")} price={price} variant="secondary" onClick={() => void go(run!, true)} /> : undefined} />
      <form className="flex flex-col gap-2 sm:flex-row sm:items-center" onSubmit={(e) => { e.preventDefault(); void go(kw); }}>
        <input aria-label={t("Keyword")} list="live-serp-kw" placeholder={t("Keyword")} value={kw} onChange={(e) => setKw(e.target.value)} className={cx(input, "flex-1")} />
        <datalist id="live-serp-kw">{known.map((k) => <option key={k} value={k} />)}</datalist>
        <Primary label={t("Analyze the top 10")} price={price} disabled={!kw.trim() || tr.runFor(kw.trim().toLowerCase())?.status === "running"} onClick={() => void go(kw)} />
      </form>
      <Problem text={failed && !loading ? failed : ""} retry={run ? () => void go(run, true) : undefined} />
      {!run ? <>
        {known.length > 0 && !tr.runs.length && <div className="flex flex-wrap items-center gap-1.5 px-1"><span className="me-1 text-body-2-regular text-text-tertiary">{t("Your keywords")}</span>{known.slice(0, 6).map((k) => <button key={k} type="button" onClick={() => void go(k)} className="flex min-h-9 cursor-pointer items-center rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover max-lg:min-h-11">{k}</button>)}</div>}
        <Recent title={t("Recent analyses")} runs={tr.runs} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} />
      </> : loading || (!data && !failed) ? <Loading>{loading ? <>{t("Analyzing “{run}” · about a minute · you can leave this", { run })}</> : null}</Loading>
        : data && r ? <>
          <div className="grid grid-cols-3 gap-2">
            {([[t("Typical length"), r.wordRange[1] ? t("{value1}–{value2} words", { value1: n(r.wordRange[0]), value2: n(r.wordRange[1]) }) : "–", t("Words on the top pages that could be read")], [t("Content Score to beat"), readable.length ? String(avg((x) => x.score)) : "–", t("Average Content Score of the top pages")], [t("Kind of page"), r.contentType || "–", t("What most of the top 10 are")]] as const).map(([l, v, textValue]) => <div key={l} title={textValue} className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default px-3 py-3"><span className="text-body-2-regular text-text-tertiary">{tx(l)}</span><span className="text-headline-medium tabular-nums text-text-primary">{v}</span></div>)}
          </div>
          <DataTable label={t("Top results")} rows={top} columns={cols} minWidth="min-w-[560px]" empty={t("No results")}
            mobileCard={(x) => <div className="flex items-center gap-3"><span className="w-5 text-body-medium tabular-nums text-text-tertiary">{x.pos}</span><span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{x.title}</span><span className="text-body-2-regular text-text-tertiary">{x.domain}{x.readable ? tn(x.words, " · {count} word", " · {count} words") : ""}</span></span>{x.readable && <span className="text-body-medium tabular-nums">{x.score}</span>}</div>} />
          <div className="flex flex-wrap items-center gap-2">
            <CalmTabs items={[["pages", t("On-page")], ["questions", t("Questions · {value1}", { value1: r.questions.length })], ["words", t("Common words · {value1}", { value1: r.terms.length })]]} value={tab} onChange={setTab} />
            <span className="flex-1" />
            <Quiet title={t("The top 10, page by page")} onClick={() => downloadCsv(`serp-${run.replace(/\s+/g, "-")}`, [t("Position"), "URL", t("Title"), t("Words"), "H2s", t("Exact"), t("Partial"), t("Images"), t("Links"), t("Content Score")], (data.rows ?? []).map((x) => [x.pos, x.url, x.title, x.readable ? x.words : "", x.readable ? x.h2 : "", x.readable ? x.exact : "", x.readable ? x.partial : "", x.readable ? x.images : "", x.readable ? x.links : "", x.readable ? x.score : ""]))}><RiDownload2Line className="me-1 size-4" aria-hidden />CSV</Quiet>
          </div>
          {tab === "pages" ? <DataTable label={t("On-page factors")} rows={onPage} columns={pageCols} minWidth="min-w-[640px]" />
            : tab === "questions" ? <Group>{r.questions.length ? r.questions.map((q) => <Row key={q} label={q} />) : <Row label={t("No questions found")} />}</Group>
            : <Group>{r.terms.length ? r.terms.map((t) => <Row key={t.term} label={t.term} value={`${t.min}–${t.max}×`} />) : <Row label={t("No common words found")} />}</Group>}
          <Recent title={t("Recent analyses")} runs={tr.runs} on={run} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} />
        </> : <Recent title={t("Recent analyses")} runs={tr.runs} on={run} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} />}
    </div>
  );
}

/* ================================================================ Page check */

const EMPTY_CHECK: Omit<PageCheck, "id" | "url" | "keyword" | "state"> = { score: 0, topAvg: 0, words: { body: 0, headings: 0, paragraphs: 0, bold: 0 }, wordRange: [0, 0], terms: [], exact: { title: 0, h1: 0, body: 0, range: [0, 0] }, partial: { body: 0, range: [0, 0] }, structure: { h1: 0, h2: 0, h2Range: [0, 0], images: 0, imageRange: [0, 0], missingAlt: 0 }, titleLength: 0, metaLength: 0, linkIdeas: [], ttfb: 0, load: 0 };
/** One saved check per web address and keyword (same ref as the old screen, so its saved checks open here). */
const checkRef = (url: string, keyword: string) => `check:${url.trim()}|${keyword.trim().toLowerCase()}`.slice(0, 200);
const looksLikeUrl = (u: string) => /^(https?:\/\/)?([a-z0-9-]+\.)+[a-z]{2,}(\/\S*)?$/i.test(u.trim()) || /^\/\S*$/.test(u.trim());
const inRange = (v: number, [lo, hi]: [number, number]) => v >= lo && v <= hi;

/** `ask` = "<url>|<keyword>" from an audited page's Check in detail: filled in, and its saved check opened (never a new paid run). */
export function LivePageCheck({ ask }: { ask?: string }) {
  const s = useStore(); const { openArtifact } = useFrame(); const site = useSite();
  const price = usePrice("search.page_audit");
  const tr = useToolRuns("page_check", true);
  const [askUrl = "", askKw = ""] = (ask ?? "").split("|");
  const [url, setUrl] = useState(askUrl); const [kw, setKw] = useState(askKw);
  const [err, setErr] = useState("");
  const [openId, setOpenId] = useState<string | null>(ask && askUrl && askKw ? checkRef(askUrl, askKw) : null);
  const checks: PageCheck[] = tr.runs.map((x) => {
    const res = tr.resultFor(x.ref) as { check?: Omit<PageCheck, "id" | "state"> } | undefined;
    const [u, k] = x.ref.slice(6).split("|");
    return { ...EMPTY_CHECK, ...(res?.check ?? {}), id: x.ref, url: String(x.input.url ?? u ?? ""), keyword: String(x.input.keyword ?? k ?? ""), state: x.status === "running" ? "running" : "done", score: res?.check?.score ?? x.score ?? 0, ranAt: whenRan(x.doneAt) };
  });
  const sel = checks.find((c) => c.id === openId);
  const selRun = tr.runFor(openId);
  const ready = !!(selRun?.doneId && tr.resultFor(openId));
  const { open } = tr;
  useEffect(() => { if (openId) void open(openId); }, [openId, selRun?.doneId, open]);
  const picked = useRef(false);
  useEffect(() => { if (picked.current || !tr.loaded || !tr.runs.length) return; picked.current = true; const going = tr.pickUp(); if (going && !openId) setOpenId(going); }, [tr.loaded, tr.runs, openId]); // eslint-disable-line react-hooks/exhaustive-deps
  const start = async (u: string, k: string, again = false) => {
    setErr("");
    const ref = checkRef(u, k); setOpenId(ref);
    const had = tr.runFor(ref);
    if (!again && had && (had.status === "running" || had.doneId)) return;
    const e = await tr.start(ref, { url: u.trim(), keyword: k.trim().toLowerCase(), site: s.context?.site ?? site, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" }, company: s.context?.company ?? "", offerings: s.context?.offerings ?? [] });
    if (e) setErr(e);
  };
  const failed = err || (selRun?.status === "failed" ? selRun.error ?? FAILED : "");
  const valid = looksLikeUrl(url) && !!kw.trim();
  const audited = sel ? s.audit?.pages.find((p) => p.url === sel.url || p.url === sel.url.replace(/^https?:\/\/[^/]+/, "")) : undefined;
  const shown = (c: PageCheck) => (c.url.startsWith("/") ? `${site}${c.url}` : c.url.replace(/^https?:\/\/(www\.)?/, ""));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={sel ? t("Page check · {value1}", { value1: shown(sel) }) : t("Page check")} sub={sel && ready ? t("{value1} · {value2}", { value1: sel.basis ?? t("Against today's top 10 for {value1}", { value1: sel.keyword }), value2: sel.ranAt ?? "" }) : t("One page against today's top 10 for one keyword")}
        right={sel && ready ? <Primary label={t("Check again")} price={price} variant="secondary" onClick={() => void start(sel.url, sel.keyword, true)} /> : undefined} />
      <form className="flex flex-col gap-2 sm:flex-row sm:items-center" onSubmit={(e) => { e.preventDefault(); if (valid) void start(url, kw); }}>
        <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Web address")} placeholder={t("{value1}/your-page", { value1: site || "yoursite.com" })} value={url} onChange={(e) => setUrl(e.target.value)} className={cx(input, "flex-1")} />
        <input aria-label={t("Keyword")} placeholder={t("Keyword")} value={kw} onChange={(e) => setKw(e.target.value)} className={cx(input, "flex-1")} />
        <Primary label={t("Check the page")} price={price} disabled={!valid || tr.runFor(checkRef(url, kw))?.status === "running"} onClick={() => void start(url, kw)} />
      </form>
      {url.trim() && !looksLikeUrl(url) && <p role="alert" className="px-1 text-body-2-regular text-text-secondary">{t("Type a web address, like yoursite.com/page")}</p>}
      <Problem text={failed} retry={sel ? () => void start(sel.url, sel.keyword, true) : undefined} />
      {sel && (sel.state === "running" ? <Loading>{t("Checking {value1} against the top 10 for “{value2}” · about a minute · you can leave this", { value1: shown(sel), value2: sel.keyword })}</Loading>
        : ready ? <>
          <div className="flex items-center gap-4 rounded-2xl bg-background-secondary-default px-4 py-4">
            <span className="flex size-16 shrink-0 items-center justify-center rounded-full text-title-3-semibold tabular-nums text-text-primary ring-4 ring-inset ring-separator-border">{sel.score}</span>
            <span className="flex flex-col gap-0.5"><span className="text-body-medium text-text-primary">{t("Content Score {value1} · top 10 average {value2}", { value1: sel.score, value2: sel.topAvg })}</span><span className="text-body-2-regular text-text-tertiary">“{sel.keyword}”{sel.wrongPage ? <> · <span title={sel.wrongPage}>{t("Google ranks another of your pages")}</span></> : null}</span></span>
          </div>
          <Group title={t("Terms to use")}>
            {sel.terms.length ? sel.terms.map((textValue) => <Row key={textValue.term} label={textValue.term} sub={t("{value1} now · top pages {value2}–{value3}×", { value1: textValue.used, value2: textValue.min, value3: textValue.max })}>{textValue.action === "keep" ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{textValue.action === "add" ? t("Add") : t("Cut")}</Status>}</Row>) : <Row label={t("No terms to compare")} />}
          </Group>
          <Group title={t("On the page")}>
            <Row label={t("Words")} sub={t("{value1} · top pages {value2}–{value3}", { value1: n(sel.words.body), value2: n(sel.wordRange[0]), value3: n(sel.wordRange[1]) })}>{inRange(sel.words.body, sel.wordRange) ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{sel.words.body < sel.wordRange[0] ? t("Add") : t("Cut")}</Status>}</Row>
            <Row label={t("Keyword in the title")} sub={t("“{value1}” word for word", { value1: sel.keyword })}>{sel.exact.title ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{t("Add")}</Status>}</Row>
            <Row label={t("Keyword in the H1")}>{sel.exact.h1 ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{t("Add")}</Status>}</Row>
            <Row label={t("Keyword in the body")} sub={t("{value1} · top pages {value2}–{value3}", { value1: sel.exact.body, value2: sel.exact.range[0], value3: sel.exact.range[1] })}>{inRange(sel.exact.body, sel.exact.range) ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{sel.exact.body < sel.exact.range[0] ? t("Add") : t("Cut")}</Status>}</Row>
            <Row label={"H1"} sub={t("{value1} · use exactly one", { value1: sel.structure.h1 })}>{sel.structure.h1 === 1 ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{t("Fix")}</Status>}</Row>
            <Row label={t("H2 headings")} sub={t("{value1} · top pages {value2}–{value3}", { value1: sel.structure.h2, value2: sel.structure.h2Range[0], value3: sel.structure.h2Range[1] })}>{inRange(sel.structure.h2, sel.structure.h2Range) ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{sel.structure.h2 < sel.structure.h2Range[0] ? t("Add") : t("Cut")}</Status>}</Row>
            <Row label={t("Images")} sub={t("{value1} · top pages {value2}–{value3}{value4}", { value1: sel.structure.images, value2: sel.structure.imageRange[0], value3: sel.structure.imageRange[1], value4: sel.structure.missingAlt ? t(" · {value1} missing alt text", { value1: sel.structure.missingAlt }) : "" })}>{inRange(sel.structure.images, sel.structure.imageRange) && !sel.structure.missingAlt ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{sel.structure.missingAlt ? t("Fix") : sel.structure.images < sel.structure.imageRange[0] ? t("Add") : t("Cut")}</Status>}</Row>
            <Row label={t("Title length")} sub={t("{value1} characters · aim for 30–60", { value1: sel.titleLength })}>{sel.titleLength >= 30 && sel.titleLength <= 60 ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{t("Fix")}</Status>}</Row>
            <Row label={t("Meta description")} sub={sel.metaLength ? t("{value1} characters · aim for 120–160", { value1: sel.metaLength }) : t("Missing")}>{sel.metaLength >= 120 && sel.metaLength <= 160 ? <Status size="sm" tone="good">{t("OK")}</Status> : <Status size="sm" tone="amber">{sel.metaLength ? t("Fix") : t("Add")}</Status>}</Row>
          </Group>
          {audited && !audited.unscored && <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
            {plannedFor(s, audited.url) ? <Primary label={t("Open it in your plan")} variant="secondary" onClick={() => openArtifact(`page:${plannedFor(s, audited.url)!.id}`)} />
              : <Primary label={auditVerb(s, audited.url) === "Optimize" ? t("Optimize this page") : auditVerb(s, audited.url)} variant="secondary" title={t("The changes from your content audit, then a rewrite you review")} onClick={() => openArtifact(`optimize:${enc(audited.url)}`)} />}
          </div>}
        </> : <Loading />)}
      {checks.length > 0 && (
        <Group title={t("Recent checks")}>
          {checks.filter((c) => c.id !== openId).slice(0, 8).map((c) => { const run = tr.runFor(c.id); const has = !!run?.doneId; return (
            <Row key={c.id} label={shown(c)} sub={t("{value1} · {value2}", { value1: c.keyword, value2: c.state === "running" ? t("Checking…") : has ? whenRan(run?.doneAt) : t("Didn't finish") })}>
              {has && c.state !== "running" && c.score > 0 && <Status size="sm" tone={c.score >= 70 ? "good" : "amber"}>{c.score}</Status>}
              {(c.state === "running" || has) && <Quiet onClick={() => { setOpenId(c.id); setUrl(c.url); setKw(c.keyword); setErr(""); }}>{c.state === "running" ? t("Watch") : t("Open")}</Quiet>}
            </Row>); })}
        </Group>
      )}
      {!checks.length && !sel && <EmptyState icon={RiToolsLine} title={t("No pages checked yet")} hint={t("Type a page and its keyword above, then Check the page")} />}
    </div>
  );
}
