"use client";
import { t, tx, msg, tn } from "@/lib/i18n";

// Competitors, the Ahrefs-style deep dive (questions/search.md Q15 A, Q2 B): the Competitor report as a Large view,
// the change feed with before/after, the tracking grid, and the Competitors panel's running / failed / wallet states.
import { RiArrowRightUpLine, RiCheckLine, RiLoader4Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { DataTable, Status, useFrame, type Column } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Row } from "@/components/agent-frame/ui";
import { SiteLogo } from "../logos";
import { CalmTabs, PanelTitle, Primary, Quiet } from "../ui";
import { SCardView, ToolsLine } from "./chat";
import { CHANGES, COMPETITORS, IRONCLAD_KEYWORDS, IRONCLAD_LINKS, IRONCLAD_PAGES, IRONCLAD_STRUCTURE, TOP10_TOOLS, YOU, type Change, type CompKeyword } from "./fixtures";

const n = (x: number) => x.toLocaleString("en-US");
/** Write the brief on a demo row: the button turns into "Writing the brief" with Undo. */
function useBriefs(): (key: string, label?: string) => ReactNode {
  const [on, setOn] = useState<Set<string>>(new Set());
  return (key, label = t("Write the brief")) => on.has(key)
    ? <span className="flex items-center gap-1"><Status size="sm">{t("Writing the brief")}</Status><Quiet onClick={() => setOn(new Set([...on].filter((x) => x !== key)))}>{t("Undo")}</Quiet></span>
    : <Primary label={tx(label)} price="$0.04" variant="secondary" onClick={() => setOn(new Set([...on, key]))} />;
}
const k = (x: number) => (x >= 1000 ? `${(x / 1000).toFixed(x >= 10000 ? 0 : 1)}K` : String(x));

/** Large · Competitor report for one site: Overview · Keywords · Top pages · Links · Structure · Changes · Compare · Tracking. */
export function CompetitorReport({ site = "ironclad.com", tab: start = "overview" }: { site?: string; tab?: string }) {
  const known = COMPETITORS.find((x) => x.domain === site);
  const c = known ?? { ...COMPETITORS[0]!, domain: site, name: site.replace(/^www\./, "").split(".")[0]!.replace(/^./, (x) => x.toUpperCase()) };
  const [tab, setTab] = useState(start);
  const { openArtifact } = useFrame();
  const brief = useBriefs();
  const [rereading, setRereading] = useState(false);
  const [added, setAdded] = useState(false);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={<span className="flex items-center gap-2"><SiteLogo domain={c.domain} size={24} className="rounded-lg" />{c.name}</span>} sub={t("{value1} · read {value2} · next read Jan 4 · United States", { value1: c.domain, value2: c.read })}
        right={rereading ? <span className="flex items-center gap-1"><Status size="sm"><RiLoader4Line className="size-3.5 motion-safe:animate-spin" aria-hidden />{t("Reading again")}</Status><Quiet onClick={() => setRereading(false)}>{t("Stop")}</Quiet></span> : <Primary label={t("Read it again")} price="$0.22" variant="secondary" onClick={() => setRereading(true)} />} />
      <CalmTabs items={[["overview", t("Overview")], ["keywords", t("Keywords")], ["pages", t("Top pages")], ["links", t("Links")], ["structure", t("Structure")], ["changes", t("Changes")], ["compare", t("Compare")], ["tracking", t("Tracking")]]} value={tab} onChange={setTab} />
      {tab === "overview" && <>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          {([[t("Domain rating"), c.dr, YOU.dr], [t("Monthly search traffic"), k(c.traffic), k(YOU.traffic)], [t("Keywords in top 100"), n(c.keywords), n(YOU.keywords)], [t("Linking sites"), k(c.links), k(YOU.links)]] as const).map(([l, v, y]) => (
            <div key={l} className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default px-3 py-3">
              <span className="text-body-2-regular text-text-tertiary">{tx(l)}</span>
              <span className="text-title-3-semibold text-text-primary tabular-nums">{v}</span>
              <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("You: {y}", { y })}</span>
            </div>
          ))}
        </div>
        <Group title={t("{value1} gaps: they rank, you don't", { value1: c.gaps })} action={added ? <Done onUndo={() => setAdded(false)}>{t("Added {value1} to the plan", { value1: c.gaps })}</Done> : <Primary label={t("Add {value1} to the plan", { value1: c.gaps })} variant="secondary" onClick={() => setAdded(true)} />}>
          {IRONCLAD_KEYWORDS.filter((x) => !x.you).slice(0, 4).map((x) => <Row key={x.id} label={x.keyword} sub={t("{value1} SV · KD {value2} · they're #{value3} with {value4}", { value1: n(x.sv), value2: x.kd, value3: x.them, value4: x.url })}>{brief(x.id)}</Row>)}
        </Group>
        <Group title={t("What changed this month")} action={<button type="button" onClick={() => setTab("changes")} className="min-h-11 cursor-pointer text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("All changes")}</button>}>
          {CHANGES.filter((x) => x.site === c.domain).map((x) => <Row key={x.id} label={x.title} sub={t("{value1} · {value2}", { value1: x.when, value2: x.what })} />)}
        </Group>
        <p className="px-1 text-body-2-regular text-text-tertiary">{t("Ads they run:")} <button type="button" className="cursor-pointer text-accent-600 hover:underline" onClick={() => openArtifact("flows")}>{t("Creatives › Ad library")}</button> {t("· paid keywords: Ads agent · their people's posts: LinkedIn agent")}</p>
        <ToolsLine c={{ k: "tools", label: t("This read"), total: "$0.22", steps: [{ step: t("Keywords and pages"), tool: "Ahrefs", outcome: "ok", cost: "$0.14" }, { step: t("Linking sites"), tool: "Ahrefs", outcome: "ok", cost: "$0.06" }, { step: t("Read changed pages"), tool: "Crawl4AI", outcome: "ok", cost: "$0.02" }] }} />
      </>}
      {tab === "keywords" && <KeywordsTab />}
      {tab === "pages" && (
        <DataTable label={t("Top pages")} rows={IRONCLAD_PAGES} minWidth="min-w-[640px]"
          columns={[{ id: "u", label: t("Page"), cell: (r) => <span className="flex flex-col"><span className="text-text-primary">{r.title}</span><span className="text-text-tertiary">{r.url}</span></span> }, { id: "t", label: t("Traffic"), cell: (r) => n(r.traffic), sort: (r) => r.traffic, num: true }, { id: "k", label: t("Keywords"), cell: (r) => n(r.keywords), sort: (r) => r.keywords, num: true }, { id: "top", label: t("Top keyword"), cell: (r) => r.top }]}
          mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.title}</span><span className="text-body-2-regular text-text-tertiary">{r.url}</span></span><span className="text-body-medium tabular-nums text-text-primary">{n(r.traffic)}</span></div>} />
      )}
      {tab === "links" && (
        <DataTable label={t("New linking sites")} rows={IRONCLAD_LINKS} minWidth="min-w-[640px]"
          columns={[{ id: "f", label: t("Linking site"), cell: (r) => r.from }, { id: "dr", label: "DR", cell: (r) => r.dr, sort: (r) => r.dr, num: true }, { id: "a", label: t("Anchor"), cell: (r) => r.anchor }, { id: "to", label: t("To"), cell: (r) => r.to }, { id: "w", label: t("First seen"), cell: (r) => r.first }]}
          mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.from}</span><span className="text-body-2-regular text-text-tertiary">“{r.anchor}” → {r.to}</span></span><span className="text-body-2-regular tabular-nums text-text-tertiary">{t("DR {value1}", { value1: r.dr })}</span></div>} />
      )}
      {tab === "structure" && (
        <Group title={t("Where their traffic is")}>
          {IRONCLAD_STRUCTURE.map((s) => (
            <div key={s.folder} className="flex min-h-12 items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
              <span className="w-28 text-body-regular text-text-primary">{s.folder}</span>
              <span className="flex-1"><span className="block h-1.5 rounded-full bg-accent-500" style={{ width: `${Math.round((s.traffic / 18600) * 100)}%` }} /></span>
              <span className="w-20 text-end text-body-2-regular text-text-tertiary tabular-nums">{tn(s.pages, "{count} page", "{count} pages")}</span>
              <span className="w-16 text-end text-body-medium text-text-primary tabular-nums">{k(s.traffic)}</span>
            </div>
          ))}
        </Group>
      )}
      {tab === "changes" && <ChangeFeed site={c.domain} />}
      {tab === "compare" && <Compare />}
      {tab === "tracking" && <Tracking />}
    </div>
  );
}

function KeywordsTab() {
  const cols: Column<CompKeyword>[] = [
    { id: "kw", label: t("Keyword"), cell: (r) => r.keyword, sort: (r) => r.keyword },
    { id: "sv", label: "SV", cell: (r) => n(r.sv), sort: (r) => r.sv, num: true },
    { id: "kd", label: "KD", cell: (r) => r.kd, sort: (r) => r.kd, num: true },
    { id: "them", label: t("Them"), cell: (r) => `#${r.them}`, sort: (r) => r.them, num: true },
    { id: "you", label: t("You"), cell: (r) => (r.you ? `#${r.you}` : "–"), sort: (r) => r.you ?? 999, num: true },
    { id: "i", label: t("Buying stage"), cell: (r) => r.intent },
  ];
  return <DataTable label={t("Keywords they rank for")} rows={IRONCLAD_KEYWORDS} columns={cols} selectable bulkPrimary={(s) => t("Add {value1} to the plan", { value1: s.length })} minWidth="min-w-[680px]"
    mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.keyword}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} SV · KD {value2}", { value1: n(r.sv), value2: r.kd })}</span></span><span className="text-body-2-regular tabular-nums text-text-secondary">{t("#{value1} · you {value2}", { value1: r.them, value2: r.you ? `#${r.you}` : "–" })}</span></div>} />;
}

/** Compare up to 4 sites side by side (Ahrefs' "Compare"). */
function Compare() {
  const sites = [YOU, ...COMPETITORS.slice(0, 3)];
  const rows: [string, (s: typeof YOU) => string][] = [[msg("Domain rating"), (s) => String(s.dr)], [msg("Search traffic"), (s) => k(s.traffic)], [msg("Keywords"), (s) => n(s.keywords)], [msg("Pages"), (s) => n(s.pages)], [msg("Linking sites"), (s) => k(s.links)]];
  return (
    <div className="overflow-x-auto rounded-2xl bg-background-secondary-default">
      <table className="w-full min-w-[560px] text-body-regular">
        <thead><tr className="text-body-2-medium text-text-tertiary"><th className="px-3 py-3 text-start font-medium" />{sites.map((s) => <th key={s.domain} className="px-3 py-3 text-end font-medium"><span className="inline-flex items-center gap-1.5"><SiteLogo domain={s.domain} size={16} />{tx(s.name)}</span></th>)}</tr></thead>
        <tbody>{rows.map(([l, f]) => <tr key={l} className="border-t border-separator-border"><td className="px-3 py-2.5 text-text-secondary">{tx(l)}</td>{sites.map((s, i) => <td key={s.domain} className={cx("px-3 py-2.5 text-end tabular-nums", i === 0 ? "text-body-medium text-text-primary" : "text-text-primary")}>{f(s)}</td>)}</tr>)}</tbody>
      </table>
    </div>
  );
}

/** Tracking grid: what we watch on each competitor, on/off per row (G82). */
function Tracking() {
  const what = [t("New and changed pages"), t("Rankings for your keywords"), t("New linking sites"), t("Pricing page")];
  const [on, setOn] = useState<Record<string, boolean>>({});
  return (
    <div className="overflow-x-auto rounded-2xl bg-background-secondary-default">
      <table className="w-full min-w-[620px] text-body-regular">
        <thead><tr className="text-body-2-medium text-text-tertiary"><th className="px-3 py-3 text-start font-medium">{t("Watched each month")}</th>{COMPETITORS.map((c) => <th key={c.domain} className="px-3 py-3 text-center font-medium"><span className="inline-flex items-center gap-1.5"><SiteLogo domain={c.domain} size={16} />{c.name}</span></th>)}</tr></thead>
        <tbody>{what.map((w, wi) => (
          <tr key={w} className="border-t border-separator-border">
            <td className="px-3 py-2 text-text-primary">{w}</td>
            {COMPETITORS.map((c, ci) => { const key = `${wi}-${ci}`; const v = on[key] ?? (c.watch && wi < 3); return (
              <td key={c.domain} className="px-3 py-2 text-center">
                <button type="button" role="checkbox" aria-checked={v} aria-label={t("{w} for {value2}", { w, value2: c.name })} onClick={() => setOn({ ...on, [key]: !v })}
                  className={cx("inline-flex size-11 cursor-pointer items-center justify-center rounded-lg lg:size-8", v ? "text-accent-600" : "text-text-tertiary hover:bg-background-secondary-hover")}>
                  {v ? <RiCheckLine className="size-5" aria-hidden /> : <span className="size-4 rounded border border-border-button-default" />}
                </button>
              </td>
            ); })}
          </tr>
        ))}</tbody>
      </table>
      <p className="border-t border-separator-border px-3 py-2.5 text-body-2-regular text-text-tertiary">{t("Reads run monthly · $1.96 a run for 7 sites · Work › Scheduled")}</p>
    </div>
  );
}

/** Competitor changes: the feed (G80) with before/after on each (G81), Dismiss + Undo, Write the brief. */
export function ChangeFeed({ site, open: openId }: { site?: string; open?: string }) {
  const list = CHANGES.filter((c) => !site || c.site === site);
  const [open, setOpen] = useState<string | null>(openId ?? null);
  const [gone, setGone] = useState<Set<string>>(new Set());
  const brief = useBriefs();
  return (
    <div className="flex flex-col gap-3">
      {!site && <PanelTitle title={t("Competitor changes")} sub={t("This week · 4 sites watched · read Dec 4")} />}
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {list.map((c) => gone.has(c.id) ? (
          <div key={c.id} className="flex min-h-12 items-center gap-2 border-b border-separator-border py-2 pe-3 text-body-2-regular text-text-tertiary last:border-b-0">{t("Dismissed “{value1}”", { value1: c.title })}<Quiet onClick={() => setGone(new Set([...gone].filter((x) => x !== c.id)))}>{t("Undo")}</Quiet></div>
        ) : (
          <div key={c.id} className="flex flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0">
            <div className="flex flex-wrap items-start gap-x-3 gap-y-1">
              <SiteLogo domain={c.site} size={20} className="mt-0.5 rounded" />
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{c.title}</span><span className="text-body-2-regular text-text-tertiary">{c.site}{c.url} · {c.when}</span></span>
              <Status size="sm" tone={c.kind === "new" ? "neutral" : c.kind === "removed" ? "amber" : "neutral"} className="w-20 justify-center">{c.kind === "new" ? t("New") : c.kind === "removed" ? t("Removed") : t("Changed")}</Status>
            </div>
            <p className="ps-8 text-body-regular text-text-secondary">{c.what}</p>
            {open === c.id && c.before && <Diff c={c} />}
            <div className="flex flex-col gap-2 ps-8 sm:flex-row sm:flex-wrap sm:items-center">
              {c.site !== "juro.com" && brief(c.id, c.kind === "removed" ? t("Write the brief for it") : t("Write the brief"))}
              {c.before && <Quiet onClick={() => setOpen(open === c.id ? null : c.id)}>{open === c.id ? t("Hide before and after") : t("Before and after")}</Quiet>}
              <Quiet onClick={() => setGone(new Set([...gone, c.id]))}>{t("Dismiss")}</Quiet>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function Diff({ c }: { c: Change }) {
  return (
    <div className="ms-8 grid gap-2 sm:grid-cols-2">
      {([[t("Before"), c.before!], [t("After"), c.after!]] as const).map(([l, xs]) => (
        <div key={l} className="flex flex-col gap-1.5 rounded-xl bg-background-primary-default px-3 py-2.5">
          <span className="text-body-2-medium text-text-tertiary">{tx(l)}</span>
          {xs.map((x) => <span key={x} className={cx("text-body-regular", l === "After" ? "text-text-primary" : "text-text-secondary line-through decoration-text-tertiary/40")}>{x}</span>)}
        </div>
      ))}
      <a href={`https://${c.site}${c.url}`} target="_blank" rel="noreferrer" className="inline-flex min-h-11 items-center gap-1 text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Open the page")}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a>
    </div>
  );
}

/** Competitors panel states: reading (G32), one site failed (G34), wallet empty before queueing (G33), markets. */
export function CompetitorsState({ variant }: { variant: string }) {
  const { openArtifact } = useFrame();
  const [retry, setRetry] = useState<Set<string>>(new Set());
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Competitors")} sub={variant === "reading" ? t("Reading 4 sites · started 1 min ago · $0.44 so far") : t("4 watched · read monthly · United States")} right={<Primary label={t("Open the report")} variant="secondary" onClick={() => openArtifact("report:ironclad.com", { expand: true })} />} />
      {variant === "wallet" && <SCardView c={{ k: "wallet", need: "$0.88", have: "$0.12", what: t("reading 4 competitors") }} />}
      {variant === "markets" && (
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-medium text-text-primary">{t("Markets")}</p>
          <div className="flex flex-wrap gap-2">{[t("United States"), t("Canada"), t("United Kingdom")].map((m, i) => <Status key={m} tone={i < 2 ? "neutral" : "neutral"}>{m}</Status>)}</div>
          <p className="text-body-2-regular text-text-secondary">{t("Adding Canada makes each read $0.44 a site · $0.88 → $1.76 for 4 sites a month.")}</p>
        </div>
      )}
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {COMPETITORS.map((c, i) => {
          const reading = variant === "reading" && i >= 2;
          const failed = variant === "failed" && c.failed;
          return (
            <div key={c.domain} className="flex min-h-[60px] flex-wrap items-center gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
              <SiteLogo domain={c.domain} size={28} className="rounded-lg" />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-body-medium text-text-primary">{c.name}</span>
                <span className={cx("text-body-2-regular", failed ? "text-text-secondary" : "text-text-tertiary")}>
                  {reading ? t("Reading…")
                    : failed ? t("Couldn't be read: the site refused our reader. Nothing was charged.")
                    : variant === "reading" ? t("Read just now · {value1} gaps", { value1: c.gaps }) : t("Read {value1} · {value2} gaps", { value1: c.read, value2: c.gaps })}
                </span>
              </span>
              {failed ? (retry.has(c.domain) ? <Status size="sm"><RiLoader4Line className="size-3.5 motion-safe:animate-spin" aria-hidden />{t("Reading again")}</Status> : <Primary label={t("Try again")} price="$0.22" variant="secondary" onClick={() => setRetry(new Set([...retry, c.domain]))} />) : !reading && <Quiet onClick={() => openArtifact(`report:${c.domain}`, { expand: true })}>{t("Open")}</Quiet>}
            </div>
          );
        })}
      </div>
      {variant === "reading" && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Reading them now. The gaps show up in the chat when it's done.")}</p>}
      {variant !== "wallet" && variant !== "reading" && <ToolsLine c={{ k: "tools", label: t("The Dec 4 read"), total: "$0.66", steps: [{ step: t("Ironclad, Juro, SpotDraft"), tool: "Ahrefs", outcome: "ok", cost: "$0.66" }, { step: t("ContractWorks"), tool: "Ahrefs", outcome: "failed", cost: "$0.00", note: t("Refused") }] }} />}
      {variant === "data-tools" && <ToolsLine c={{ k: "tools", label: t("The top 10"), total: "$0.05", steps: TOP10_TOOLS, open: true }} />}
    </div>
  );
}
