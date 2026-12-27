"use client";
import { t, tx, tn } from "@/lib/i18n";

// The work views Search gains in Phase A (questions/search.md Q2 B, Q36, Q37): Content audit (Large) and one item to
// optimize, the one-off tool runs (keyword research, SERP analysis, page check), AI site check, the outreach email.
import { RiCheckLine, RiCloseLine, RiDownload2Line, RiFileCopyLine, RiLoader4Line, RiSearchLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { DataTable, Delta, Status, type Column } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Row } from "@/components/agent-frame/ui";
import { SiteLogo } from "../logos";
import { AutoTextarea, CalmTabs, PanelTitle, Primary, Quiet } from "../ui";
import { ToolsLine } from "./chat";
import { AUDIT, BOTS, KW_RESEARCH, SERP, TOP10_TOOLS, type AuditRow } from "./fixtures";

const n = (x: number) => x.toLocaleString("en-US");

/** Save the rows on screen as a CSV file. */
function downloadCsv(name: string, head: string[], rows: (string | number)[][]) {
  const cell = (v: string | number) => (/[",\n]/.test(String(v)) ? `"${String(v).replace(/"/g, '""')}"` : String(v));
  const url = URL.createObjectURL(new Blob([[head, ...rows].map((r) => r.map(cell).join(",")).join("\n")], { type: "text/csv" }));
  const a = document.createElement("a"); a.href = url; a.download = name; a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
/** A paid re-run button that turns into a running line with Stop. */
function Again({ label, price, run }: { label: string; price?: string; run: string }) {
  const [on, setOn] = useState(false);
  return on ? <span className="flex items-center gap-1"><Status size="sm"><RiLoader4Line className="size-3.5 motion-safe:animate-spin" aria-hidden />{run}</Status><Quiet onClick={() => setOn(false)}>{t("Stop")}</Quiet></span>
    : <Primary label={tx(label)} price={price} variant="secondary" onClick={() => setOn(true)} />;
}
/** What a button did (demo), with Undo; replaces the buttons it came from. */
function useNote(): [(node: ReactNode) => ReactNode, (msg: string) => void] {
  const [note, setNote] = useState<string | null>(null);
  return [(node) => (note ? <Done onUndo={() => setNote(null)}>{note}</Done> : node), setNote];
}

function Score({ v, target }: { v: number; target: number }) {
  return <span className={cx("inline-flex min-w-[52px] justify-end tabular-nums", v >= target ? "text-[color:var(--gtm-good-text)]" : v >= target - 10 ? "text-text-primary" : "text-[color:var(--gtm-amber-text)]")}>{v}<span className="text-text-tertiary">/{target}</span></span>;
}

/** Large · Content audit: To optimize · Page two · All, search, CSV (G74). */
export function AuditView() {
  const [tab, setTab] = useState("optimize");
  const [q, setQ] = useState("");
  const rows = AUDIT.filter((r) => (tab === "all" || r.group === tab) && (!q || `${r.title} ${r.url}`.toLowerCase().includes(q.toLowerCase())));
  const cols: Column<AuditRow>[] = [
    { id: "p", label: t("Page"), cell: (r) => <span className="flex flex-col"><span className="text-text-primary">{r.title}</span><span className="text-text-tertiary">{r.url}</span></span>, sort: (r) => r.title },
    { id: "s", label: t("Score"), cell: (r) => <Score v={r.score} target={r.target} />, sort: (r) => r.score - r.target, num: true },
    { id: "c", label: t("Clicks (28 d)"), cell: (r) => n(r.clicks), sort: (r) => r.clicks, num: true },
    { id: "d", label: t("Change"), cell: (r) => <Delta value={r.change} />, sort: (r) => r.change, num: true },
    { id: "pos", label: t("Position"), cell: (r) => r.pos.toFixed(1), sort: (r) => r.pos, num: true },
    { id: "f", label: t("To fix"), cell: (r) => (r.fixes.length ? `${r.fixes.length}` : "–"), sort: (r) => r.fixes.length, num: true },
  ];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Content audit")} sub={t("52 pages scored against today's top 10 · Dec 4 · $0.36")} right={<Again label={t("Audit again")} price="$0.36" run="Auditing 52 pages" />} />
      <div className="flex flex-wrap items-center gap-2">
        <CalmTabs items={[["optimize", t("To optimize · 2")], ["page2", t("Page two · 2")], ["all", t("All · 52")]]} value={tab} onChange={setTab} />
        <label className="focus-within:ring-2 focus-within:ring-border-focus-ring flex h-10 w-full min-w-0 items-center gap-2 rounded-xl bg-background-secondary-default px-3 sm:ms-auto sm:w-auto sm:flex-1 sm:max-w-[240px] max-lg:h-11">
          <RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden /><input aria-label={t("Search pages")} value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Search pages")} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
        </label>
        <Quiet title={t("Every page with its score, clicks and fixes")} onClick={() => downloadCsv("content-audit.csv", [t("Page"), t("Address"), t("Keyword"), t("Score"), t("Target"), t("Clicks (28 d)"), t("Change %"), t("Position"), t("To fix")], AUDIT.map((r) => [r.title, t("fernway.io{value1}", { value1: r.url }), r.kw, r.score, r.target, r.clicks, r.change, r.pos, r.fixes.join("; ")]))}><RiDownload2Line className="me-1 size-4" aria-hidden />CSV</Quiet>
      </div>
      <DataTable label={t("Content audit")} rows={rows} columns={cols} selectable bulkPrimary={(s) => t("Refresh {value1}", { value1: s.length })} bulkPrice={(s) => `$${(s.length * 0.04).toFixed(2)}`} minWidth="min-w-[720px]" empty={t("No pages match")}
        mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.title}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} · {value2} clicks · {value3}{value4}%", { value1: r.url, value2: n(r.clicks), value3: r.change > 0 ? "+" : "", value4: r.change })}</span></span><Score v={r.score} target={r.target} /></div>} />
      <ToolsLine c={{ k: "tools", label: t("The audit"), total: "$0.36", steps: [{ step: t("Read 52 pages"), tool: "Crawl4AI", outcome: "ok", cost: "$0.05" }, { step: t("Top 10 for each keyword"), tool: "DataForSEO", outcome: "ok", cost: "$0.31" }, { step: t("Clicks and positions"), tool: "Search Console", outcome: "ok", cost: "$0.00" }] }} />
    </div>
  );
}

/** One page to optimize: the changes (untick, notes) → Rewrite with these changes · $0.04 / new article / Skip (G75). */
export function OptimizeItem() {
  const r = AUDIT[0]!;
  const [on, setOn] = useState(r.fixes.map(() => true));
  const [notes, setNotes] = useState("");
  const count = on.filter(Boolean).length;
  const [after, setNote] = useNote();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={r.title} sub={t("fernway.io{value1} · {value2} clicks, {value3}% in 28 days · position {value4}", { value1: r.url, value2: n(r.clicks), value3: r.change, value4: r.pos })}
        right={after(true) === true ? <Primary label={t("Rewrite with these {count} changes", { count })} price="$0.04" disabled={!count} onClick={() => setNote(t("Your AI is rewriting it with {count} changes · you review it before anything changes", { count }))} /> : undefined} />
      <div className="flex items-center gap-3 rounded-2xl bg-background-secondary-default px-3 py-3">
        <span className="flex flex-1 flex-col"><span className="text-body-2-regular text-text-tertiary">{t("Content Score")}</span><span className="text-title-3-semibold tabular-nums text-text-primary"><Score v={r.score} target={r.target} /></span></span>
        <span className="text-body-2-regular text-text-tertiary">{t("Target from today's top 10")}</span>
      </div>
      <Group title={t("Changes to make · {count} of {value2}", { count, value2: r.fixes.length })}>
        {r.fixes.map((f, i) => (
          <label key={f} className="flex min-h-12 cursor-pointer items-start gap-3 border-b border-separator-border py-3 pe-3 last:border-b-0">
            <Checkbox isSelected={on[i]} onChange={(v) => setOn(on.map((x, j) => (j === i ? v : x)))} aria-label={f} className="mt-0.5" />
            <span className={cx("text-body-regular", on[i] ? "text-text-primary" : "text-text-tertiary line-through")}>{f}</span>
          </label>
        ))}
      </Group>
      <label className="flex flex-col gap-1.5 px-1">
        <span className="text-body-medium text-text-secondary">{t("Notes for your AI")}</span>
        <AutoTextarea value={notes} onChange={(e) => setNotes(e.target.value)} placeholder={t("Keep the pricing table; our customers call it a ‘subscription agreement’")} rows={2} className="min-h-11 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />
      </label>
      {after(<div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">
        <Primary label={t("Write a new article instead")} variant="secondary" onClick={() => setNote(t("Added a new article for “saas contract” to the plan"))} />
        <Primary label={t("Skip")} variant="ghost" onClick={() => setNote(t("Skipped · it comes back at the next audit if still true"))} />
      </div>)}
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("The rewrite keeps the address fernway.io{value1} and waits for your review before anything changes on the site.", { value1: r.url })}</p>
    </div>
  );
}

/** A one-off tool run: Keyword research (G76), SERP analysis (G77), Page check (G78). */
export function ToolRun({ tool }: { tool: string }) {
  const [after, setNote] = useNote();
  if (tool === "serp") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("SERP analysis · contract renewal checklist")} sub={t("880 SV · KD 22 · United States · Dec 6")} right={<Again label={t("Search again")} price="$0.02" run="Searching" />} />
      <div className="grid grid-cols-3 gap-2">
        {([[t("Typical length"), t("1,900 words")], [t("Content Score to beat"), "78"], [t("Kind of page"), t("Guides, 4 of 6")]] as const).map(([l, v]) => <div key={l} className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default px-3 py-3"><span className="text-body-2-regular text-text-tertiary">{tx(l)}</span><span className="text-headline-medium tabular-nums text-text-primary">{v}</span></div>)}
      </div>
      <DataTable label={t("Top results")} rows={SERP} minWidth="min-w-[680px]"
        columns={[{ id: "p", label: "#", cell: (r) => r.pos, num: true, className: "w-10" }, { id: "t", label: t("Page"), cell: (r) => <span className="flex items-center gap-2"><SiteLogo domain={r.domain} size={16} /><span className="flex flex-col"><span className="text-text-primary">{r.title}</span><span className="text-text-tertiary">{r.domain}</span></span></span> }, { id: "w", label: t("Words"), cell: (r) => n(r.words), sort: (r) => r.words, num: true }, { id: "dr", label: "DR", cell: (r) => r.dr, sort: (r) => r.dr, num: true }, { id: "s", label: t("Score"), cell: (r) => r.score, sort: (r) => r.score, num: true }, { id: "k", label: t("Kind"), cell: (r) => r.type }]}
        mobileCard={(r) => <div className="flex items-center gap-3"><span className="w-5 text-body-medium tabular-nums text-text-tertiary">{r.pos}</span><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.title}</span><span className="text-body-2-regular text-text-tertiary">{tn(r.words, "{value1} · {count} word", "{value1} · {count} words", { value1: r.domain })}</span></span><span className="text-body-medium tabular-nums">{r.score}</span></div>} />
      {after(<div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Write the brief")} price="$0.04" onClick={() => setNote(t("Writing the brief for “contract renewal checklist”"))} /><Primary label={t("Download CSV")} variant="ghost" onClick={() => downloadCsv("serp-contract-renewal-checklist.csv", [t("Position"), t("Site"), t("Page"), t("Words"), "DR", t("Score"), t("Kind")], SERP.map((r) => [r.pos, r.domain, r.title, r.words, r.dr, r.score, r.type]))} /></div>)}
      <ToolsLine c={{ k: "tools", label: t("This search"), total: "$0.02", steps: TOP10_TOOLS.slice(0, 1).concat({ step: t("Read the 6 pages"), tool: "Crawl4AI", outcome: "ok", cost: "$0.00" }) }} />
    </div>
  );
  if (tool === "pagecheck") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Page check · /guides/nda-template")} sub={t("Against today's top 10 for nda template · Dec 6 · $0.01")} right={<Again label={t("Check again")} price="$0.01" run="Checking" />} />
      <div className="flex items-center gap-4 rounded-2xl bg-background-secondary-default px-4 py-4">
        <span className="flex size-16 items-center justify-center rounded-full text-title-3-semibold tabular-nums text-text-primary ring-4 ring-inset ring-separator-border">61</span>
        <span className="flex flex-col gap-0.5"><span className="text-body-medium text-text-primary">{t("Content Score 61 · target 74")}</span><span className="text-body-2-regular text-text-tertiary">{t("Position 7.8 · 488 clicks in 28 days, 21% fewer")}</span></span>
      </div>
      <Group title={t("What the top 10 have that this page doesn't")}>
        {[[t("Mutual vs one-way NDA"), t("7 of 10 cover it")], [t("When an NDA expires"), t("6 of 10")], [t("A downloadable .docx"), t("8 of 10")]].map(([l, s]) => <Row key={l} label={tx(l)} sub={s} />)}
      </Group>
      <Group title={t("On the page")}>
        {[[t("Title length"), t("71 characters · Google shows about 60"), false], [t("Links in from your guides"), "3", true], [t("Words"), t("1,120 · the top 10 average 1,640"), false], [t("Page speed"), t("Good"), true]].map(([l, s, ok]) => <Row key={String(l)} label={typeof l === "string" ? tx(l) : l} sub={s}>{ok ? <Status size="sm" tone="good">{t("Fine")}</Status> : <Status size="sm" tone="amber">{t("Fix")}</Status>}</Row>)}
      </Group>
      {after(<div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Refresh it")} price="$0.04" onClick={() => setNote(t("Refreshing it · the new brief comes to you for review"))} /><Primary label={t("Add to the plan")} variant="secondary" onClick={() => setNote(t("Added to the plan"))} /></div>)}
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Keyword research · contract renewal")} sub={t("Around a topic · United States · 7 of 214 shown · Dec 6")} right={<Again label={t("Search again")} price="$0.02" run="Searching" />} />
      <DataTable label={t("Keyword research")} rows={KW_RESEARCH} selectable bulkPrimary={(s) => t("Add {value1} to the plan", { value1: s.length })} minWidth="min-w-[640px]"
        columns={[{ id: "k", label: t("Keyword"), cell: (r) => <span className="flex items-center gap-2">{r.keyword}{r.inPlan && <Status size="sm">{t("In plan")}</Status>}</span>, sort: (r) => r.keyword }, { id: "sv", label: "SV", cell: (r) => n(r.sv), sort: (r) => r.sv, num: true }, { id: "kd", label: "KD", cell: (r) => r.kd, sort: (r) => r.kd, num: true }, { id: "cpc", label: "CPC", cell: (r) => r.cpc, num: true }, { id: "i", label: t("Buying stage"), cell: (r) => r.intent }]}
        mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.keyword}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} SV · KD {value2} · {value3}", { value1: n(r.sv), value2: r.kd, value3: r.intent })}</span></span>{r.inPlan && <Status size="sm">{t("In plan")}</Status>}</div>} />
      <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Download CSV")} variant="ghost" onClick={() => downloadCsv("keyword-research-contract-renewal.csv", [t("Keyword"), "SV", "KD", "CPC", t("Buying stage"), t("In plan")], KW_RESEARCH.map((r) => [r.keyword, r.sv, r.kd, r.cpc, r.intent, r.inPlan ? "yes" : ""]))} /></div>
      <ToolsLine c={{ k: "tools", label: t("This search"), total: "$0.02", steps: [{ step: t("Keyword ideas"), tool: "DataForSEO", outcome: "ok", cost: "$0.02" }, { step: t("Buying stage"), tool: t("GTM Engineers check"), outcome: "ok", cost: "$0.00" }] }} />
    </div>
  );
}

/** AI site check: each AI bot allowed or blocked, llms.txt, markup → Draft the fix (your AI) → Copy (G83). Free. */
export function AiSiteCheck() {
  const [fix, setFix] = useState(false);
  const [copied, setCopied] = useState(false);
  const [checked, setChecked] = useState(false);
  const FIX = "# robots.txt, line 14\nUser-agent: Google-Extended\nAllow: /\n\n# fernway.io/llms.txt\n# Fernway: contract software for small legal and ops teams\n- [Guides](https://fernway.io/guides/)";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Can AI search read fernway.io?")} sub={checked ? t("Checked again just now · nothing changed") : t("Checked just now")} right={<Primary label={t("Check again")} variant="secondary" onClick={() => setChecked(true)} />} />
      <Group title={t("AI bots")}>
        {BOTS.map((b) => <Row key={b.bot} label={t("{value1} · {value2}", { value1: b.who, value2: b.bot })} sub={b.note}>{b.ok ? <Status size="sm" tone="good"><RiCheckLine className="size-3.5" aria-hidden />{t("Allowed")}</Status> : <Status size="sm" tone="amber"><RiCloseLine className="size-3.5" aria-hidden />{t("Blocked")}</Status>}</Row>)}
      </Group>
      <Group title={t("On your site")}>
        <Row label={"llms.txt"} sub={t("Not found at fernway.io/llms.txt")}><Status size="sm" tone="amber">{t("Missing")}</Status></Row>
        <Row label={t("Page markup")} sub={t("Article and FAQ markup on 31 of 52 guides")}><Status size="sm">{t("31 of 52")}</Status></Row>
        <Row label={t("Pages AI can read without scripts")} sub={t("All 52")}><Status size="sm" tone="good">{t("Fine")}</Status></Row>
      </Group>
      {fix ? (
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-medium text-text-primary">{t("The fix, drafted by your AI")}</p>
          <pre className="overflow-x-auto rounded-xl bg-background-primary-default p-3 text-body-2-regular text-text-primary">{FIX}</pre>
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={copied ? t("Copied") : t("Copy the fix")} onClick={() => { void navigator.clipboard?.writeText(FIX); setCopied(true); }} /><span className="text-body-2-regular text-text-tertiary">{t("Send it to whoever edits your site")}</span></div>
        </div>
      ) : <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Draft the fix")} onClick={() => setFix(true)} /><span className="text-body-2-regular text-text-tertiary">{t("Your AI writes it; you copy it")}</span></div>}
    </div>
  );
}

const PITCH = "Hi Alex,\n\nYour November piece on renewal season links to a 2024 checklist. We published an 11-step version this week with notice periods and price uplifts, and a free template:\nfernway.io/guides/contract-renewal-checklist\n\nIf it's useful for readers, a link would be great. Happy to send a quote from our legal ops lead too.\n\nSarah Kim, Fernway";

/** Link outreach: the pitch your AI drafted; you send it yourself → Copy · Mark as sent (G79). */
export function OutreachEmail() {
  const [sent, setSent] = useState(false);
  const [copied, setCopied] = useState(false);
  const [body, setBody] = useState(PITCH);
  const [asking, setAsking] = useState<string | null>(null);
  const [changing, setChanging] = useState(false);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Pitch: procurementmag.com")} sub={t("They link to Ironclad's renewal checklist · drafted by your AI · you send it yourself")} />
      <div className="flex flex-col gap-0 rounded-2xl bg-background-secondary-default">
        {([[t("To"), "editor@procurementmag.com"], [t("Subject"), t("A fresher renewal checklist for your November piece")]] as const).map(([l, v]) => <div key={l} className="flex min-h-11 items-center gap-3 border-b border-separator-border px-3"><span className="w-16 text-body-2-regular text-text-tertiary">{tx(l)}</span><span className="min-w-0 flex-1 truncate text-body-regular text-text-primary">{v}</span></div>)}
        <AutoTextarea value={body} onChange={(e) => setBody(e.target.value)} rows={9} className="w-full resize-none bg-transparent px-3 py-3 text-body-regular leading-relaxed text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
      </div>
      {sent ? <div className="flex items-center gap-2"><Status tone="good">{t("Marked as sent · Dec 6")}</Status><Quiet onClick={() => setSent(false)}>{t("Undo")}</Quiet></div> : (
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
          <Primary label={copied ? t("Copied") : t("Copy the email")} onClick={() => { void navigator.clipboard?.writeText(body); setCopied(true); }} />
          <Primary label={t("Mark as sent")} variant="secondary" onClick={() => setSent(true)} />
          {changing ? <Status size="sm"><RiLoader4Line className="size-3.5 motion-safe:animate-spin" aria-hidden />{t("Your AI is changing it")}</Status> : asking === null && <Primary label={t("Ask your AI to change it")} variant="ghost" onClick={() => setAsking("")} />}
        </div>
      )}
      {asking !== null && !sent && <div className="flex flex-col gap-2 sm:flex-row"><input aria-label={t("What to change")} autoFocus value={asking} onChange={(e) => setAsking(e.target.value)} placeholder={t("Shorter, and mention the template first")} className="h-10 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" /><Primary label={t("Send to your AI")} disabled={!asking.trim()} onClick={() => { setAsking(null); setChanging(true); }} /><Quiet onClick={() => setAsking(null)}>{t("Cancel")}</Quiet></div>}
      <p className="flex items-center gap-1.5 px-1 text-body-2-regular text-text-tertiary"><RiFileCopyLine className="size-4" aria-hidden />{t("Sending from your Gmail comes later with Outbound connections.")}</p>
    </div>
  );
}
