"use client";
import { t } from "@/lib/i18n";
// List (panel) and the Table workspace (large), the Column slide-in (inputs, waterfall providers, test on a row,
// price per row), Import, and Lists (your lists, templates, from plays, trash; large = folders). flows.md §3.
import { RiDraggable, RiFileExcel2Line, RiFolder3Line, RiLockLine, RiStarLine, RiUploadCloud2Line, RiDeleteBinLine, RiShareLine, RiTimeLine } from "@remixicon/react";
import { useState } from "react";
import { Loaded, useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row, Toggle, Warn, Skeleton } from "@/components/agent-frame/ui";
import { ExportButtons } from "./cards";
import { ListGrid, type GridMode } from "./grid";
import type { ObListsView } from "@/contracts/outbound";
import { Act, Blank, CopyButton, Focus, ForLine, Money, PanelTitle, PhoneNote, Primary, Status, Tabs } from "./ui";
import { walletOn } from "@/lib/mode";

/* ------------------------------------------------------------------ List */

/** The list. Full screen ("Open table") is the shared Clay-style table; `panel` opens one of its side panels. */
export function ListView({ variant, expanded, panel, copy }: { variant?: string; expanded: boolean; panel?: string; copy?: boolean }) {
  const huge = variant === "huge";
  const mode: GridMode = (["running", "held", "ai", "errors", "notrun", "empty"].includes(variant ?? "") ? variant : "normal") as GridMode;
  const meta = huge ? { name: "Webinar leads Nov", total: 12400, run: "Nov 28", spent: "$0.00" } : variant === "carriers" ? { name: "Mid-size carriers", total: 210, run: "Dec 4", spent: "$9.80" } : variant === "heads" ? { name: "Legal ops heads · Dec 6", total: 100, run: "today", spent: "$1.00" } : { name: "Legal ops Q1", total: 412, run: "Dec 5", spent: "$14.20" };
  const { name, total } = meta;
  const { openArtifact } = useFrame();
  if (mode === "empty") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={name} sub={t("0 rows · 9 columns")} right={<span className="flex flex-wrap items-center gap-2"><Primary label={t("Import a file")} variant="secondary" onClick={() => openArtifact("import:empty")} /><Primary label={t("Find leads")} onClick={() => openArtifact("find")} /></span>} />
      <Blank title={t("This list is empty.")} line={t("Add rows first: find leads, import a file, or send rows to its address.")} />
    </div>
  );
  if (expanded) return <div className="flex h-full min-h-0 min-w-0 flex-col gap-2"><ListGrid mode={mode} total={total} label={name} panel={panel} copy={copy} /><PhoneNote /></div>;
  return (
    <div className="flex min-w-0 flex-col gap-3">
      {expanded ? <PanelTitle title={name} sub={<span className="tabular-nums">{t("{value1} rows · 9 columns · last run {value2} · {value3} spent", { value1: total.toLocaleString("en-US"), value2: meta.run, value3: meta.spent })}</span>} />
        : <Focus label={t("Rows · last run {run}", { run: meta.run })} value={total.toLocaleString("en-US")} note={mode === "running" ? t("Running 212 cells") : t("{value} with a verified email", { value: Math.round(total * 0.73).toLocaleString("en-US") })} />}
      <ForLine icp="Legal ops" extra={mode === "notrun" ? "1 column not run yet" : mode === "running" ? "Running 212 cells" : undefined} />
      {mode === "held" && walletOn() && <Warn>{t("212 cells are on hold: the wallet is empty. They run again by themselves after a top-up.")}</Warn>}
      {mode === "ai" && <Warn>{t("First line waits for your AI. Data columns keep running; only the writing waits.")}</Warn>}
      {huge && <Line>{t("Importing 8,000 of 22,000 in the background. Open table to see rows as they land.")}</Line>}
      {expanded ? <ListGrid full mode={mode} total={total} label={name} /> : <ListSummary mode={mode} total={total} />}
      {expanded && <PhoneNote />}
    </div>
  );
}

/** The list in the panel (calm pass): grey label-value groups; the table itself lives in the full view. */
function ListSummary({ mode, total }: { mode: GridMode; total: number }) {
  const { setExpanded } = useFrame();
  const n = (f: number) => Math.round(total * f).toLocaleString("en-US");
  return (
    <>
      <Group title={t("Columns")}>
        <Row label={t("Work email")} value={mode === "running" ? t("{value1} of {value2}", { value1: n(0.51), value2: total.toLocaleString("en-US") }) : n(0.73)} sub={mode === "running" ? t("Finding…") : t("Verified")} />
        <Row label={t("Fit")} value={n(0.94)} sub={t("Keep")} />
        <Row label={t("Tech stack")} value={mode === "notrun" ? "Not run yet" : mode === "errors" ? t("{value1} · 12 errors", { value1: n(0.9) }) : mode === "held" ? "212 on hold" : n(0.9)} />
        <Row label={t("First line")} value={mode === "ai" ? "Waiting for your AI" : mode === "held" ? "On hold" : n(1)} sub={t("Your AI")} />
      </Group>
      <Group title={t("Ready to send")}>
        <Row label={t("Verified and a fit")} value={n(0.694)} />
        <Row label={t("Unsure")} value={n(0.022)} />
        <Row label={t("No email")} value={n(0.269)} />
      </Group>
      <div><Primary label={t("Open table")} variant="secondary" onClick={() => setExpanded(true)} /></div>
    </>
  );
}

/* ------------------------------------------------------------------ Column (slide-in) */

export function ColumnView({ variant }: { variant?: string }) {
  const kind = variant ?? "tech";
  const [auto, setAuto] = useState(true);
  const [tested, setTested] = useState(kind !== "ai-off");
  const { openSettings } = useFrame();
  const cols = useView("outbound.columns").data;
  if (!cols) return <Skeleton rows={4} />;
  if (kind === "email" || kind === "order") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Work email")} sub={t("Finds a work email, then checks it before anyone sends")} right={<span className="flex flex-wrap items-center gap-2"><Act label={t("Find emails for 301")} price="$6.30" title={t("Up to $9.03; you pay only for emails found")} done={t("Finding emails for 301 · they fill in on the list")} /><Act label={t("Run 10 first")} price="$0.30" variant="secondary" done={t("Running on the first 10 rows")} /></span>} />
      <Group title={t("Inputs")}><Row label={t("Person")} value="Person" /><Row label={t("Company website")} value="Domain" /></Group>
      <Group title={t("Tools, in order")} action={<span className="text-body-2-regular text-text-tertiary">{t("Stops at the first verified email")}</span>}>
        <Row label={auto ? t("Automatic order") : t("Your order")} sub={auto ? t("Learned from US results this month") : t("Drag to change")}><Toggle label={t("Automatic order")} on={auto} onChange={setAuto} /></Row>
        {cols.rows.map((w, i) => (
          <Row key={w.tool} label={<span className="flex items-center gap-2">{!auto && <RiDraggable className="size-4 text-foreground-icon-tertiary" aria-hidden />}<span className="tabular-nums text-text-tertiary">{i + 1}</span>{w.tool}</span>} sub={<span className="flex items-center gap-2"><span className="block h-1 w-20 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${w.hit * 2.4}%` }} /></span><span className="tabular-nums">{t("{value1}% found here · {value2} last run", { value1: w.hit, value2: w.found })}</span></span>} value={<Money>{t("{value1} a found", { value1: w.price })}</Money>} />
        ))}
        <Row label={t("Verify with MillionVerifier")} sub={t("Catch-all domains are marked Risky and left out of sends")} value={<Money>{t("$0.002 each")}</Money>} />
        <Row label={t("Second check for catch-alls (BounceBan)")} sub={t("Offered when catch-alls are found")} value={<Money>{t("$0.004 each")}</Money>} />
      </Group>
      {kind === "order" && <Warn>{t("Findymail didn't answer on the last run; Prospeo was tried next and found 8. Details: Findymail 503 at 10:42.")}</Warn>}
      <Group title={t("When it runs")}><Row label={t("Only run if")} value="Fit is Keep" /><Row label={t("New rows")} value="Ask first" /></Group>
      <Group title={t("Price")}><Row label={t("Per found email")} value="$0.03" /><Row label={t("For this list (301 left)")} value={<span title={t("Up to $9.03; you pay only for emails found")}>$6.30</span>} /><Row label={t("Not found or timed out")} value="Not charged" /></Group>
    </div>
  );
  if (kind === "ai" || kind === "ai-off") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("First line")} sub={t("Your AI writes one opening line per person")} right={<span className="flex flex-wrap items-center gap-2">{kind === "ai-off" ? <Primary label={t("Connect Claude or ChatGPT")} onClick={() => openSettings("ai")} /> : <Act label={t("Write 412 first lines")} done={t("Your AI is writing 412 first lines")} />}<Primary label={t("Test on row 3")} variant="secondary" onClick={() => setTested(true)} /><Act label={t("Save as a saved AI column")} variant="ghost" done={t("Saved to Saved AI columns")} /></span>} />
      {kind === "ai-off" && <Warn>{t("Connect your AI to write 412 first lines. Data columns keep running; only the writing waits. Cells show \"Waiting for your AI\".")}</Warn>}
      <Group title={t("Inputs")}><Row label={t("Person")} value="Person · Title" /><Row label={t("Company")} value="Company · Recent news" /><Row label={t("Offer")} value="Company › Offers & proof" /></Group>
      <Group title={t("Prompt")}><div className="py-2.5 pe-3"><textarea aria-label={t("Prompt")} defaultValue="Write one opening line (under 25 words) that connects something recent at {Company} to contract volume. No flattery, no questions." className="min-h-24 w-full resize-y rounded-xl bg-background-primary-default p-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" /></div></Group>
      <Group title={t("Test on row 3 · Ardent Capital")}>
        {tested ? <Row label={t("Noticed Ardent is hiring a Contracts Manager; usually means redlines are piling up.")} sub={t("Your AI · 2 s")} /> : <Row label={t("Not tested yet")} sub={t("Testing is free on your AI")} />}
      </Group>
      <Group title={t("Price")}><Row label={t("Per row")} value="Your AI" /></Group>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Tech stack")} sub={t("Tools the company uses, from its website")} right={<span className="flex flex-wrap items-center gap-2">{kind === "failed" ? <Act label={t("Retry 12 errors")} price="$0.48" done={t("Retrying 12 rows")} /> : <Act label={t("Run on 412 rows")} price="$16.48" done={t("Running on 412 rows")} />}
        <Act label={t("Run 10 first")} price="$0.40" variant="secondary" done={t("Running on the first 10 rows")} />
        <Act label={t("Add without running")} variant="ghost" done={t("Added to the list · not run yet")} /></span>} />
      {kind === "failed" && <Warn>{t("BuiltWith timed out on 12 rows (Details: timeout after 30 s). Nothing was charged for those.")}</Warn>}
      <Group title={t("What it does")}><Row label={t("Reads the company website and lists the tools it runs")} sub={t("From BuiltWith")} /></Group>
      <Group title={t("Inputs")}><Row label={t("Company website")} value="Domain" /></Group>
      <Group title={t("Test on row 3 · Ardent Capital")}><Row label={t("Salesforce, Ironclad, Slack")} sub={t("BuiltWith · 1.2 s · $0.04")} /></Group>
      <Group title={t("When it runs")}><Row label={t("Only run if")} value="Fit is Keep" /><Row label={t("New rows")} value="Ask first" /><Row label={t("Re-run")} value="Every 30 days · $16 a run" /></Group>
      <Group title={t("Price")}><Row label={t("Per row")} value="$0.04" /><Row label={t("For this list (412 rows)")} value="$16.48" /></Group>
    </div>
  );
}

/* ------------------------------------------------------------------ Import */

const ROWS_IN = "https://in.example.com/r/fw-legal-q1-7k2m";

export function ImportView({ variant }: { variant?: string }) {
  const [made, setMade] = useState(false);
  const [pasting, setPasting] = useState(false);
  const [rows, setRows] = useState("");
  const { openArtifact } = useFrame();
  if (variant === "empty") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Import a list")} />
      <label className="flex cursor-pointer flex-col items-center gap-2 rounded-2xl border border-dashed border-border-button-default bg-background-secondary-default px-6 py-10 text-center">
        <RiUploadCloud2Line className="size-7 text-foreground-icon-tertiary" aria-hidden />
        <span className="text-body-medium text-text-primary">{t("Drop a CSV or Excel file")}</span>
        <span className="text-body-2-regular text-text-tertiary">{t("Up to 50,000 rows. Big files import in the background.")}</span>
        <input type="file" accept=".csv,.xlsx,.xls" className="sr-only" aria-label={t("Upload a file")} onChange={(e) => { if (e.target.files?.length) openArtifact("import"); }} />
      </label>
      <Group title={t("Or bring rows from")}>
        <Row label={t("Paste rows")} sub={t("From a sheet or a page")} value={!pasting && <Primary label={t("Paste")} variant="secondary" onClick={() => setPasting(true)} />} />
        {pasting && (
          <div className="flex flex-col gap-2 py-2.5 pe-3">
            <textarea aria-label={t("Rows to paste")} autoFocus value={rows} onChange={(e) => setRows(e.target.value)} placeholder={t("Paste rows from a sheet, with the header row")} className="min-h-24 w-full resize-y rounded-xl bg-background-primary-default p-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
            <div className="flex gap-2"><Primary label={t("Use these rows")} disabled={!rows.trim()} onClick={() => openArtifact("import")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setPasting(false)} /></div>
          </div>
        )}
        <Row label={t("HubSpot or Salesforce list")} sub={t("Coming soon: export as CSV from your CRM and drop it here")} value={<Status size="sm">{t("Coming soon")}</Status>} />
        <Row label={t("HeyReach, lemlist, Expandi, Waalaxy")} sub={t("Your own key · reads your lists only")} value={<Primary label={t("Paste a key")} variant="secondary" onClick={() => openArtifact("connections")} />} />
        <Row label={t("Send rows to an address")} sub={t("A webhook for forms and other tools")} value={<CopyButton label={t("Copy address")} text={ROWS_IN} />} />
      </Group>
    </div>
  );
  if (variant === "webhook") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title="Rows in · Legal ops Q1" sub={t("Anything posted here becomes a row")} />
      <Group title={t("Address")}><Row label={<code className="text-body-2-regular break-all">{ROWS_IN}</code>} value={<CopyButton text={ROWS_IN} />} /></Group>
      <Group title={t("Fields it reads")}><Row label={t("email, full_name, company, domain, title")} sub={t("Other fields land as extra columns")} /></Group>
      <Group title={t("Last rows in")}><Row label={t("Waiting for the first row")} sub={t("Send a test from your form tool")} /></Group>
    </div>
  );
  const nomap = variant === "nomap";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title="webinar-leads.csv" sub={t("1,240 rows · header row 1")} right={made ? undefined : <Primary label={t("Create the list")} onClick={() => setMade(true)} />} />
      {nomap && <Warn>{t("None of these columns look like a company or person. Which one is the company?")}</Warn>}
      <Group title={t("Columns (guessed)")}>
        {[["Full Name", "full_name"], ["Company", nomap ? "Pick one" : "company"], ["Work Email", "email"], ["Website", "domain"], ["Job Title", "title"], ["Webinar", t("extra column")]].map(([a, b]) => (
          <Row key={a} label={a} value={<span className={cx("text-body-2-regular", "text-text-secondary")}>→ {b}</span>} />
        ))}
      </Group>
      <Group title={t("List")}>
        <Row label={t("Name")} value="Webinar leads Nov" />
        <Row label={t("Merge duplicates")} sub={t("Same email or same person at the same company")}><Toggle label={t("Merge duplicates")} on /></Row>
        <Row label={t("Skip never contact")} sub={t("1,204 customers · 6 domains")}><Toggle label={t("Skip never contact")} on /></Row>
      </Group>
      {made && <Done onUndo={() => setMade(false)}>{t("Imported 1,240 · 37 duplicates merged · 12 on never contact skipped")}</Done>}
    </div>
  );
}

/* ------------------------------------------------------------------ Lists */

export function ListsView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  return <Loaded q={useView("outbound.lists")} skeleton={<Skeleton rows={4} />}>{(d) => <ListsBody d={d} variant={variant} expanded={expanded} />}</Loaded>;
}
function ListsBody({ d, variant, expanded }: { d: ObListsView; variant?: string; expanded: boolean }) {
  const { openArtifact } = useFrame();
  const [tab, setTab] = useState(variant === "trash" ? "trash" : "yours");
  const [trashed, setTrashed] = useState<Record<string, "restored" | "deleted">>({});
  const [shared, setShared] = useState(true);
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Lists")} right={<Primary label={t("Find leads")} onClick={() => openArtifact("find")} />} /><Blank title={t("No lists yet.")} line={t("Lists you build, import or get from plays land here.")} /></div>;
  const undoTrash = (k: string) => { const n = { ...trashed }; delete n[k]; setTrashed(n); };
  const body = tab === "trash" ? (
    <Group title={t("Trash · kept 30 days")}>
      {([["Test list Nov", "Deleted Dec 1 · 22 rows"], ["Old carriers (copy)", "Deleted Nov 29 · 118 rows"]] as const).map(([k, sub]) => trashed[k]
        ? <div key={k} className="py-3 pe-3"><Done onUndo={() => undoTrash(k)}>{trashed[k] === "restored" ? t("Restored {k} to Your lists", { k }) : t("Deleted {k} for good", { k })}</Done></div>
        : <Row key={k} label={k} sub={sub} value={<span className="flex gap-1"><Primary label={t("Restore")} variant="secondary" onClick={() => setTrashed({ ...trashed, [k]: "restored" })} /><Primary label={t("Delete forever")} variant="ghost" onClick={() => setTrashed({ ...trashed, [k]: "deleted" })} /></span>} />)}
    </Group>
  ) : tab === "templates" ? (
    <Group title={t("Templates")}><Row label={t("Legal ops starter")} sub={t("9 columns · used 3 times")} value={<Primary label={t("Use")} variant="secondary" onClick={() => openArtifact("list:empty")} />} /><Row label={t("Carrier research pack")} sub={t("11 columns · our team")} value={<Primary label={t("Use")} variant="secondary" onClick={() => openArtifact("list:empty")} />} /></Group>
  ) : (
    <Group>
      {d.rows.filter((l) => tab !== "plays" || l.from).map((l) => (
        <Row key={l.id} onClick={() => openArtifact(l.id === "webinar" ? "list:huge" : "list")} label={<span className="flex items-center gap-1.5">{l.name}{l.locked && <RiLockLine className="size-3.5 text-foreground-icon-tertiary" aria-label={t("Locked by {owner}", { owner: l.owner })} />}</span>}
          sub={<span className="tabular-nums">{t("{value1} rows · last run {value2}{value3}{value4}", { value1: l.rows.toLocaleString("en-US"), value2: l.lastRun, value3: l.schedule ? ` · ${l.schedule}` : l.from ? ` · ${l.from}` : "", value4: expanded ? ` · ${l.owner}` : "" })}</span>}
          value={<Money>{l.spent}</Money>} />
      ))}
    </Group>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Lists")} sub={t("6 lists · 2,160 rows")} />
      <Tabs items={[["yours", t("Your lists")], ["recent", t("Recents")], ["fav", t("Favorites")], ["templates", t("Templates")], ["plays", t("From plays")], ["trash", t("Trash")]]} value={tab} onChange={setTab} />
      {expanded && tab === "yours" ? (
        <div className="grid gap-4 @3xl:grid-cols-[220px_minmax(0,1fr)]">
          <Group title={t("Folders")}>{d.summary.folders.map((f) => <Row key={f.name} icon={RiFolder3Line} label={f.name} value={<span className="text-body-2-regular text-text-tertiary">{f.lists}</span>} />)}<Row icon={RiStarLine} label={t("Favorites")} /><Row icon={RiTimeLine} label={t("Recents")} /></Group>
          {body}
        </div>
      ) : body}
      {variant === "share" && (shared ? <Group title="Read-only link · Legal ops Q1"><Row icon={RiShareLine} label={<code className="text-body-2-regular">example.com/l/fw-q1-9xa2</code>} value={<span className="flex gap-1"><CopyButton text="https://example.com/l/fw-q1-9xa2" /><Primary label={t("Stop sharing")} variant="ghost" onClick={() => setShared(false)} /></span>} /></Group> : <Done onUndo={() => setShared(true)}>{t("Stopped sharing · the link no longer opens")}</Done>)}
      <div className="flex flex-wrap items-center gap-2"><RiFileExcel2Line className="size-4 text-foreground-icon-tertiary" aria-hidden /><ExportButtons n={412} /><RiDeleteBinLine className="ms-2 size-4 text-foreground-icon-tertiary" aria-hidden /><span className="text-body-2-regular text-text-tertiary">{t("Deleted lists stay in Trash 30 days")}</span></div>
    </div>
  );
}

