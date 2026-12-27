"use client";
import { t, tn, msg, tx } from "@/lib/i18n";
// Plan a list, in the new look, for a real company (the old app/outbound/plan + components/outbound-plan*.tsx, notes
// 114/120–124): start from what you sell or an ICP; your AI breaks the offer down, the market is counted, and the places
// these buyers are listed come back, each with its count and price before anything is pulled. Pulls land in one list
// (deduped on the domain); then fit (criteria → a 1% sample → the rest), facts, and people on two paths. Same route as
// the old screens: GET/POST /api/outbound/plan. Cells run on the worker's run_cell task (createRun).
// Ids: "plan" = the plans and Make a plan; "plan:<id>" = one plan. Only for a signed-in company (live-resolve.tsx).
import { useEffect, useState } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { cents } from "@/lib/money";
import { area, day, input, Loading, Note, nf, plural, Problem, send, useGet } from "./live-bits";
import { tidyPrice } from "@/lib/job-price";

type Src = {
  id: string; kind: "directory" | "maps" | "database"; name: string; url?: string; places?: string[]; why: string; uniq: "few" | "some" | "most";
  unit: "page" | "search" | "row"; unit_credits: number; est: number | null; est_note?: string; status: "new" | "previewed" | "pulled" | "error";
  preview?: { company: string; domain: string; city?: string | null }[]; pulled?: number; credits_used?: number; note?: string; categories?: { name: string; url: string }[];
  shared?: { pcpl: number | null; tip: string; pcpl_tip: string | null };
};
type Plan = {
  id: string; offer: string; table_id: string | null;
  breakdown: { who: string; niche: string; pain: string; why_now: string; words: string[]; too_broad: string | null; local: boolean };
  market: { about: number; mode: "wide" | "focused" | "few"; why: string; signals: boolean; per_day: number; segment: string };
  sources: Src[]; shared?: { market: string; suggested: { url: string; name: string; pcpl: number | null; tip: string }[] };
};
type Ex = { name: string; reason: string; p: number };
type Steps = {
  fit: null | { criteria: string[]; agreed: boolean; key: string | null; sample: { size: number; credits: number; ran: boolean; done?: number; running?: number; keep?: number; unsure?: number; drop?: number; stale?: boolean; examples?: Record<"keep" | "unsure" | "drop", Ex[]> }; rest: null | { total: number; left: number; credits: number; done: number; running: number; keep: number; unsure: number; drop: number } };
  facts: null | { id: string; name: string; kind: string; question: string; key: string | null; rows: number; credits: number; filled?: number; running?: number; done?: number }[];
  people: null | { rows: number; linkedin: number; site: number; no_domain: number; off_pct: number; generic: boolean; generic_default: boolean; local: boolean; credits: number; ran: boolean; from_linkedin?: number; from_site?: number; generic_found?: number; running?: number; none?: number };
};
type One = { plan: Plan; missing_domains: number; steps: Steps | null };
type Index = { plans: { id: string; offer: string; niche: string | null; mode: string | null; about: number | null; table_id: string | null; created_at: string; rows: number }[]; icps: { id: string; name: string; offer: string }[] };

const MODE = { wide: msg("Large market"), focused: msg("Mid-size market"), few: msg("Small market") } as const;
const ACRONYM: Record<string, string> = { it: "IT", hr: "HR", saas: "SaaS", usa: "USA", us: "US", ai: "AI", msp: "MSP", msps: "MSPs", cpa: "CPA", cpas: "CPAs", b2b: "B2B", llc: "LLC", rv: "RV", hvac: "HVAC" };
/** "It Guild" → "IT Guild": names made from a web address read like names. */
const tidy = (x: string) => String(x ?? "").split(/(\s+)/).map((w) => ACRONYM[w.toLowerCase()] ?? w).join("");
const running = (s: Steps | null) => !!s && (!!s.fit?.sample?.running || !!s.fit?.rest?.running || !!s.facts?.some((f) => f.running) || !!s.people?.running);
/** The route's "connect your Claude" error: the customer's own AI writes these steps. */
const noAi = (e: string) => /connect your claude|connect your ai|not connected|not signed in/i.test(e);

/** A problem line; when it's the AI connection, the button that fixes it. */
function Trouble({ text }: { text: string }) {
  const { openSettings } = useFrame();
  if (!text) return null;
  if (noAi(text)) return <Warn><span className="flex flex-wrap items-center gap-2"><span className="min-w-0 flex-1">{t("Your AI writes this step · it isn't connected yet.")}</span><Primary label={t("Connect your AI")} variant="secondary" compact onClick={() => openSettings("ai")} /></span></Warn>;
  return <Problem text={text} />;
}

/* ================================================================ plans + make one */

export function LivePlans() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<Index>("/api/outbound/plan");
  const [icp, setIcp] = useState<string | null>(null); const [offer, setOffer] = useState("");
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  useEffect(() => { if (d && icp === null) { const first = d.icps[0]; setIcp(first?.id ?? ""); setOffer(first?.offer ?? ""); } }, [d, icp]);
  if (!d) return err ? <LoadFailed what={t("your plans")} onRetry={() => void load()} /> : <Loading />;
  const make = async () => {
    setBusy(true); setProblem("");
    const r = await send("/api/outbound/plan", { action: "create", offer, icp_id: icp || null });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    openArtifact(`plan:${r.j.plan.id}`);
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("List plans")} sub={t("From what you sell to where your buyers are listed")} right={<Primary busy={!!busy} label={busy ? t("Planning…") : t("Make the plan")} price="up to 1¢" title={t("Your AI reads the market; a few web searches find where they're listed. About a minute.")} disabled={busy || (!offer.trim() && !icp)} onClick={() => void make()} />} />
      <Trouble text={problem} />
      <Group title={t("New plan")}>
        {d.icps.length > 0 && (
          <Row label="ICP">
            <select aria-label="ICP" className={`${input} min-w-[12rem]`} value={icp ?? ""} onChange={(e) => { setIcp(e.target.value); setOffer(d.icps.find((i) => i.id === e.target.value)?.offer ?? ""); }}>
              {d.icps.map((i) => <option key={i.id} value={i.id}>{i.name}</option>)}<option value="">{t("None: just what you sell")}</option>
            </select>
          </Row>
        )}
        <Row label={t("What you sell")}><input aria-label={t("What you sell")} className={`${input} min-w-[14rem] flex-1`} placeholder={t("In a line")} value={offer} onChange={(e) => setOffer(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && offer.trim() && !busy) void make(); }} /></Row>
      </Group>
      {d.plans.length > 0 ? (
        <Group title={t("Your plans")}>
          {d.plans.map((p) => <Row key={p.id} onClick={() => openArtifact(`plan:${p.id}`)} label={tidy(p.niche ?? p.offer)} sub={<span className="tabular-nums">{[p.about ? t("{value1} companies, roughly", { value1: nf(p.about) }) : "", p.table_id ? tn(p.rows, "{count} row", "{count} rows") : t("nothing pulled"), day(p.created_at)].filter(Boolean).join(" · ")}</span>} />)}
        </Group>
      ) : <Note>{t("No plans yet.")}</Note>}
    </div>
  );
}

/* ================================================================ one plan */

export function LivePlan({ id }: { id: string }) {
  const { openArtifact } = useFrame();
  const [poll, setPoll] = useState(0);
  const { d, err, load } = useGet<One>(`/api/outbound/plan?id=${id}`, poll);
  const [plan, setPlan] = useState<Plan | null>(null); const [steps, setSteps] = useState<Steps | null>(null); const [missing, setMissing] = useState(0);
  useEffect(() => { if (d) { setPlan(d.plan); setSteps(d.steps); setMissing(d.missing_domains ?? 0); } }, [d]);
  const live = running(steps);
  useEffect(() => setPoll(live ? 2500 : 0), [live]);
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState(""); const [note, setNote] = useState("");
  const [url, setUrl] = useState(""); const [dbN, setDbN] = useState(100);
  const act = async (key: string, body: Record<string, unknown>) => {
    setBusy(key); setProblem(""); setNote("");
    const r = await send("/api/outbound/plan", { id, ...body });
    setBusy(null);
    if (!r.ok) { setProblem(r.error); return false; }
    const j = r.j;
    if (j.plan) setPlan(j.plan);
    if (j.steps) setSteps(j.steps);
    if (j.missing_domains !== undefined) setMissing(j.missing_domains);
    if (body.action === "pull") setNote(j.added ? t("Added {value}{value2}", { value: tn(j.added, "{count} company", "{count} companies"), value2: j.found > j.added ? t(" · {value1} already there", { value1: nf(j.found - j.added) }) : "" }) : j.found ? t("All of these were already in the list") : t("Nothing came back from this source"));
    if (body.action === "domains") { setNote(j.ran ? t("Finding websites for {value}", { value: tn(j.ran, "{count} row", "{count} rows") }) : t("Every row has a website")); setMissing(0); }
    if (body.action === "pull" || body.action === "domains") await load();
    return true;
  };
  if (!plan) return err ? <LoadFailed what={t("this plan")} onRetry={() => void load()} /> : <Loading />;
  const b = plan.breakdown, m = plan.market;
  const rows = plan.sources.reduce((a, s) => a + (s.pulled ?? 0), 0);
  const next = plan.sources.find((s) => s.status === "previewed") ?? plan.sources.find((s) => s.status === "new" && s.kind !== "directory") ?? plan.sources.find((s) => s.status === "new") ?? null;
  const addPage = async (u: string, name?: string) => { if (await act("add", { action: "add_source", url: u, name })) setUrl(""); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={tidy(b.niche)} sub={plan.offer} right={plan.table_id ? <Primary label={t("Open list")} variant="secondary" onClick={() => openArtifact(`list:${plan.table_id}`)} /> : <Primary label={t("All plans")} variant="ghost" onClick={() => openArtifact("plan")} />} />
      <Group title={t("Who")}>
        <Row label={b.who} />
        <Row label={t("Pain")} sub={b.pain} />
        <Row label={t("Why now")} sub={b.why_now} />
        {b.words.length > 0 && <Row label={t("Their words")} sub={b.words.join(" · ")} />}
        {b.too_broad && <Row label={<span className="text-text-secondary">{b.too_broad}</span>} />}
      </Group>
      <Group title={t("Market")}>
        <Row label={<span className="tabular-nums">{tn(m.about, "About {count} company", "About {count} companies")}</span>} sub={m.why} value={<Status size="sm" tone={m.mode === "few" ? "amber" : "blue"}>{tx(MODE[m.mode])}</Status>} />
        <Row label={<span className="text-text-tertiary tabular-nums">{t("{value1} · up to {value2} emails a day · segments of {value3}", { value1: m.signals ? t("Signals on") : t("Signals off"), value2: nf(m.per_day), value3: m.segment })}</span>} />
      </Group>

      <Group title={<span className="tabular-nums">{t("Where they're listed · {value1}", { value1: plan.sources.length })}</span>}>
        {plan.sources.map((s) => {
          const price = s.unit === "page" ? cents(s.unit_credits * (s.status === "new" ? 1 : 10)) : s.unit === "search" ? t("up to {value1}", { value1: cents(s.unit_credits * (s.places?.length ?? 1)) }) : t("up to {value1}", { value1: cents(s.unit_credits * dbN) });
          const count = s.status === "pulled" ? t("{value1} added{value2}", { value1: nf(s.pulled ?? 0), value2: s.credits_used ? t(" · {value1} spent", { value1: cents(s.credits_used) }) : "" }) : s.est !== null && s.est !== undefined ? t("{value1}, roughly", { value1: nf(s.est) }) : s.kind === "directory" ? t("Count after the preview") : s.est_note ?? "";
          const variant = next?.id === s.id ? "secondary" : "ghost";
          const btn = (label: string, body: Record<string, unknown>, key = s.id, p = price) => <Primary busy={busy === key} label={busy === key ? t("Working…") : label} price={p} variant={variant} compact disabled={!!busy} onClick={() => void act(key, body)} />;
          let action = null;
          if (s.categories?.length) action = <select aria-label={t("Add a category page")} className={`${input} min-w-[12rem]`} value="" disabled={!!busy} onChange={(e) => { if (e.target.value) void addPage(e.target.value); }}><option value="">{t("Add a category")}</option>{s.categories.map((c) => <option key={c.url} value={c.url}>{c.name}</option>)}</select>;
          else if (s.kind === "directory") action = s.status === "new" ? btn(t("Preview page 1"), { action: "preview", source: s.id }, `${s.id}p`, cents(s.unit_credits)) : btn(s.status === "pulled" ? t("Pull 10 more pages") : t("Pull 10 pages"), { action: "pull", source: s.id, pages: 10 }, s.id, t("up to {value1}", { value1: cents(s.unit_credits * 10) }));
          else if (s.kind === "maps") action = s.status !== "pulled" ? btn(t("Pull {value1}", { value1: tn(s.places?.length ?? 0, "{count} city", "{count} cities") }), { action: "pull", source: s.id }) : null;
          else action = (
            <span className="flex items-center gap-1.5">
              <input type="number" min={1} max={1000} step={1} aria-label={t("How many")} title={t("1 to 1,000 at a time")} className={`${input} w-24`} value={dbN || ""} onChange={(e) => setDbN(Math.min(1000, Math.max(0, Math.round(Number(e.target.value) || 0))))} />
              {btn(t("Pull {value1}", { value1: nf(dbN || 100) }), { action: "pull", source: s.id, limit: dbN || 100 }, s.id, t("up to {value1}", { value1: cents(s.unit_credits * (dbN || 100)) }))}
            </span>
          );
          const tag = s.shared?.pcpl ? t("Others: 1 lead per {value1}", { value1: nf(s.shared.pcpl) }) : s.uniq === "few" ? t("Few use it") : s.uniq === "most" ? t("Widely used") : t("Some use it");
          return (
            <div key={s.id} className="flex flex-col gap-1.5 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span className="flex min-w-[12rem] flex-1 flex-col">
                  <span className="text-body-regular text-text-primary">{s.url ? <a className="hover:underline" href={s.url} target="_blank" rel="noreferrer">{tidy(s.name)}</a> : tidy(s.name)}</span>
                  <span className="text-body-2-regular text-text-tertiary" title={tx(s.shared?.pcpl_tip ?? s.shared?.tip ?? "")}>{tag} · {tx(s.why)}</span>
                </span>
                <span className="text-body-2-regular whitespace-nowrap text-text-secondary tabular-nums">{count}</span>
                {action}
              </div>
              {s.preview?.length ? <span className="text-body-2-regular text-text-tertiary">{s.preview.map((x) => x.company).join(" · ")}</span> : null}
              {s.note && <span className={`text-body-2-regular ${s.status === "error" ? "text-text-secondary" : "text-text-tertiary"}`}>{tx(s.note)}</span>}
            </div>
          );
        })}
        {plan.shared?.suggested?.map((g) => (
          <Row key={g.url} label={<a className="hover:underline" href={g.url} target="_blank" rel="noreferrer">{tidy(g.name)}</a>} sub={<span title={tx(g.tip)}>{t("Others in this market use it{value1}", { value1: g.pcpl ? t(" · 1 lead per {value1}", { value1: nf(g.pcpl) }) : "" })}</span>}>
            <Primary label={t("Add page")} variant="ghost" disabled={!!busy} onClick={() => void addPage(g.url, g.name)} />
          </Row>
        ))}
        <Row label={<input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("A directory or member list link")} className={`${input} w-full`} placeholder={t("Paste a directory or member list link")} value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && url.trim()) void addPage(url); }} />}>
          <Primary busy={busy === "add"} label={busy === "add" ? t("Adding…") : t("Add page")} variant="ghost" disabled={!url.trim() || !!busy} onClick={() => void addPage(url)} />
        </Row>
      </Group>
      <Trouble text={problem} />
      {note && <Note>{tx(note)}</Note>}
      {plan.table_id && rows > 0 && (
        <Group>
          <Row label={<span className="tabular-nums">{t("{value1} in the list{value2}", { value1: tn(rows, "{count} company", "{count} companies"), value2: missing > 0 ? t(" · {value1} without a website", { value1: nf(missing) }) : "" })}</span>}>
            {missing > 0 && <Primary busy={busy === "dom"} label={busy === "dom" ? t("Starting…") : t("Find {value}", { value: tn(missing, "{count} website", "{count} websites") })} title={t("The domain lookup on those rows only · misses are usually free · the list shows each cell's cost")} variant="secondary" compact disabled={!!busy} onClick={() => void act("dom", { action: "domains" })} />}
          </Row>
        </Group>
      )}
      {plan.table_id && rows > 0 && steps && <PlanSteps tableId={plan.table_id} steps={steps} busy={busy} act={act} />}
    </div>
  );
}

/* ================================================================ after the pull: fit, facts, segments, people */

function PlanSteps({ tableId, steps, busy, act }: { tableId: string; steps: Steps; busy: string | null; act: (key: string, body: Record<string, unknown>) => Promise<boolean> }) {
  const { openArtifact } = useFrame();
  const fit = steps.fit; const sm = fit?.sample; const rest = fit?.rest; const p = steps.people;
  const [text, setText] = useState(fit?.criteria.join("\n") ?? "");
  const joined = fit?.criteria.join("\n") ?? "";
  useEffect(() => { setText(joined); }, [joined]);
  const [generic, setGeneric] = useState<boolean>(p?.generic ?? p?.generic_default ?? false);
  const edited = !!fit && text.split("\n").map((s) => s.trim()).filter(Boolean).join("\n") !== fit.criteria.join("\n");
  // A changed or not-yet-agreed list of criteria is saved first, then the sample is scored (the old screen's order).
  const sample = async () => {
    if (!fit?.agreed || edited) { if (!(await act("sample", { action: "save_criteria", criteria: text.split("\n") }))) return; }
    await act("sample", { action: "sample" });
  };
  return (
    <>
      <Group title={t("Fit")} action={rest && !rest.left && !rest.running ? <Status size="sm" tone="good">{t("Done")}</Status> : undefined}>
        {!fit ? (
          <Row label={t("Fit criteria")} sub={t("Your AI writes them; you edit them, then a 1% sample is scored first")}>
            <Primary busy={busy === "crit"} label={busy === "crit" ? t("Writing…") : t("Write fit criteria")} title={t("Your AI writes them · free here")} variant="secondary" compact disabled={!!busy} onClick={() => void act("crit", { action: "criteria" })} />
          </Row>
        ) : (
          <>
            <div className="flex flex-col gap-2 py-2.5 pe-3">
              <span className="text-body-2-medium text-text-secondary" title={t("A row is kept only if it meets all of them")}>{t("Criteria · one a line")}</span>
              <textarea aria-label={t("Fit criteria")} className={area} rows={Math.min(8, Math.max(3, text.split("\n").length))} value={text} onChange={(e) => setText(e.target.value)} />
              <span className="flex flex-wrap items-center gap-2">
                {(!sm?.ran || sm.stale || edited) && <Primary busy={busy === "sample"} label={busy === "sample" ? t("Starting…") : t("Score {value}-row sample", { value: nf(sm?.size ?? 20) })} price={tidyPrice(cents(sm?.credits ?? 1))} title={t("1% of the list, 20 to 100 rows, scored against these criteria")} variant="secondary" compact disabled={!!busy || !text.trim()} onClick={() => void sample()} />}
                {sm?.stale && !edited && <span className="text-body-2-regular text-text-tertiary">{t("Criteria changed · score the sample again")}</span>}
                {sm?.ran && !!sm.running && <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("Scoring the sample… {value1} of {value2}", { value1: nf(sm.done ?? 0), value2: nf(sm.size) })}</span>}
              </span>
            </div>
            {sm?.ran && !sm.running && !!sm.done && (["keep", "unsure", "drop"] as const).map((v) => (
              <Row key={v} label={<span className="tabular-nums">{v === "keep" ? t("Keep") : v === "drop" ? t("Drop") : t("Unsure")} · {nf(sm[v] ?? 0)} ({Math.round(((sm[v] ?? 0) / (sm.done || 1)) * 100)}%)</span>}
                sub={(sm.examples?.[v] ?? []).map((e) => e.name).join(" · ") || undefined} />
            ))}
            {sm?.ran && !sm.running && !sm.stale && !!sm.done && rest && (
              rest.running ? <Row label={<span className="text-text-tertiary tabular-nums">{t("Scoring the rest… {value1} of {value2}", { value1: nf(rest.done), value2: nf(rest.total) })}</span>} />
                : rest.left ? (
                  <Row label={(sm.keep ?? 0) / (sm.done || 1) < 0.4 ? t("Under 40% kept") : t("Looks right?")} sub={(sm.keep ?? 0) / (sm.done || 1) < 0.4 ? t("Tighten the criteria or the source before scoring the rest") : undefined}>
                    <Primary busy={busy === "rest"} label={busy === "rest" ? t("Starting…") : t("Score the rest · {value}", { value: tn(rest.left, "{count} row", "{count} rows") })} price={tidyPrice(cents(rest.credits))} variant="secondary" compact disabled={!!busy || edited} onClick={() => void act("rest", { action: "rest" })} />
                  </Row>
                ) : <Row label={<span className="tabular-nums">{t("All {value1} scored · {value2} keep · {value3} unsure · {value4} drop", { value1: nf(rest.total), value2: nf(rest.keep), value3: nf(rest.unsure), value4: nf(rest.drop) })}</span>} />
            )}
          </>
        )}
      </Group>

      <Group title={t("Facts")} action={steps.facts ? <Primary busy={busy === "ideas"} label={busy === "ideas" ? t("Thinking…") : t("Suggest others")} title={t("Your AI suggests them · free here")} variant="ghost" disabled={!!busy} onClick={() => void act("ideas", { action: "suggest_facts" })} /> : undefined}>
        {!steps.facts ? (
          <Row label={t("Facts from their site or listing")} sub={t("They make each segment's email specific")}>
            <Primary busy={busy === "ideas"} label={busy === "ideas" ? t("Thinking…") : t("Suggest facts")} title={t("Your AI suggests them · free here")} variant="secondary" compact disabled={!!busy} onClick={() => void act("ideas", { action: "suggest_facts" })} />
          </Row>
        ) : steps.facts.map((f) => (
          <Row key={f.id} label={<span title={tx(f.question)}>{f.name}</span>} sub={f.kind === "yesno" ? t("Yes / No") : f.kind === "band" ? "1 · 2–5 · 6+" : t("Latest job post")}>
            {f.key ? <span className="text-body-2-regular text-text-tertiary tabular-nums">{f.running ? t("Adding… {value} of {value2}", { value: nf(f.done ?? 0), value2: nf(f.rows) }) : f.kind === "hiring" ? t("{value} hiring", { value: nf(f.filled ?? 0) }) : t("{value} answered", { value: nf(f.filled ?? 0) })}</span>
              : <Primary busy={busy === f.id} label={busy === f.id ? t("Adding…") : t("Add to {value}", { value: tn(f.rows, "{count} row", "{count} rows") })} price={tidyPrice(cents(f.credits))} title={fit?.rest?.drop ? t("Dropped rows left out") : undefined} variant="secondary" compact disabled={!!busy || !f.rows} onClick={() => void act(f.id, { action: "add_fact", fact: f.id })} />}
          </Row>
        ))}
      </Group>

      <Group title={t("Segments")}>
        <Row label={t("Slices of 2–10k")} sub={t("By where they're listed and the facts above, each with its own angle")}>
          <Primary label={t("Edit segments")} variant="secondary" compact onClick={() => openArtifact(`segments:${tableId}`)} />
        </Row>
      </Group>

      {p && (
        <Group title={t("People")} action={p.ran && !p.running ? <Status size="sm" tone="good">{t("Done")}</Status> : undefined}>
          {p.site > 0 && <Row label={<span className="text-text-secondary">{t("{value1}% aren't on LinkedIn · built from their sites", { value1: Math.round(p.off_pct * 100) })}</span>} />}
          <Row label={<span className="tabular-nums" title={t("Decision maker, then the work email lookup")}>{t("{value1} via LinkedIn", { value1: nf(p.linkedin) })}</span>} sub={<span className="tabular-nums" title={t("Names from their own team page, an address built from the name, then checked")}>{t("{value1} from their site{value2}", { value1: nf(p.site), value2: p.no_domain > 0 ? t(" · {value1} without a website", { value1: nf(p.no_domain) }) : "" })}</span>} />
          <Row label={t("info@ when no name")} sub={p.generic_default ? t("On for local businesses · those rows get the no-greeting email") : t("Those rows get the no-greeting email")}>
            <input type="checkbox" aria-label={t("info@ when no name")} className="size-5 cursor-pointer" checked={generic} onChange={(e) => setGeneric(e.target.checked)} />
          </Row>
          {(!p.ran || generic !== p.generic) && (
            <Row label={<span className="tabular-nums">{tn(p.rows, "{count} row", "{count} rows")}</span>}>
              <Primary busy={busy === "people"} label={busy === "people" ? t("Starting…") : t("Find the people")} price={tidyPrice(t("up to {value1}", { value1: cents(p.credits) }))} title={t("Misses are usually free")} variant="secondary" compact disabled={!!busy || !p.rows} onClick={() => void act("people", { action: "people", generic })} />
            </Row>
          )}
          {p.ran && <Row label={<span className="tabular-nums">{t("{value1}{value2} via LinkedIn · {value3} from their sites · {value4} info@{value5}", { value1: p.running ? t("Finding people… ") : "", value2: nf(p.from_linkedin ?? 0), value3: nf(p.from_site ?? 0), value4: nf(p.generic_found ?? 0), value5: !p.running ? t(" · {value1} none", { value1: nf(p.none ?? 0) }) : "" })}</span>} />}
        </Group>
      )}
    </>
  );
}

