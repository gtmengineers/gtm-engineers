"use client";
import { AgentDrafts, useAgentDrafts } from "@/components/agent-frame/agent-drafts";
import { t, tn, tx } from "@/lib/i18n";
// Outbound's records, plays and saved AI columns on a real company's own data, in the new look.
// Same server routes as the old screens: Accounts / People = app/outbound/accounts|people (GET /api/outbound/audiences),
// a record = app/outbound/{accounts,people}/[id] (GET /api/outbound/records/[id]); Plays = app/outbound/plays (GET
// /api/outbound/plays; Add a play from the ready ones = GET ?templates=1 then POST; Ask for a play = POST /api/plays/requests),
// a play = app/outbound/plays/[id] (GET with its price before a test or Run now, pipeline/plays/price.ts; pause/resume,
// test and run with POST /api/outbound/plays/[id]; set-up questions answered in place (answer), Publish play, a CSV or
// webhook play's file read here and priced by its rows × the steps' price per row; the rows run on the worker's run_cell task); Saved AI
// columns = app/outbound/saved (GET /api/outbound/saved). Only for a signed-in company (live-resolve.tsx).
import { RiPlayList2Line, RiSparkling2Line, RiStackLine } from "@remixicon/react";
import { useState } from "react";
import { DataTable, EmptyState, Status, useFrame, type Column } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row, Tabs } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { cents } from "@/lib/money";
import { area, day, input, Loading, Note, nf, plural, Problem, send, useGet, when } from "./live-bits";

/* ================================================================ Accounts & People */

type Rec = { id: string; key: string; name: string; attrs: Record<string, any>; updated_at: string };
type Segment = { id: string; name: string; kind: string; count: number };
type Records = { segments: Segment[]; total: number; rows: Rec[] };

export function LiveRecords({ kind: start = "company" }: { kind?: "company" | "person" }) {
  const { openArtifact } = useFrame();
  const [kind, setKind] = useState<"company" | "person">(start);
  const [seg, setSeg] = useState("");
  const { d, err, load } = useGet<Records>(`/api/outbound/audiences?kind=${kind}${seg ? `&segment=${seg}` : ""}`);
  const cols: Column<Rec>[] = kind === "company"
    ? [{ id: "name", label: t("Company"), cell: (r) => r.name || r.key, sort: (r) => r.name ?? "" },
      { id: "domain", label: t("Website"), cell: (r) => r.attrs?.domain ?? r.key, sort: (r) => r.attrs?.domain ?? r.key },
      { id: "industry", label: t("Industry"), cell: (r) => r.attrs?.industry ?? "–" },
      { id: "size", label: t("Size"), cell: (r) => r.attrs?.employees ?? r.attrs?.size ?? "–", num: true },
      { id: "at", label: t("Updated"), cell: (r) => day(r.updated_at), sort: (r) => r.updated_at }]
    : [{ id: "name", label: t("Person"), cell: (r) => r.name || r.attrs?.email || r.key, sort: (r) => r.name ?? "" },
      { id: "title", label: t("Title"), cell: (r) => r.attrs?.title ?? "–" },
      { id: "company", label: t("Company"), cell: (r) => r.attrs?.company ?? r.attrs?.domain ?? "–" },
      { id: "email", label: t("Email"), cell: (r) => r.attrs?.email ?? "–" },
      { id: "at", label: t("Updated"), cell: (r) => day(r.updated_at), sort: (r) => r.updated_at }];
  const segs = (d?.segments ?? []).filter((s) => s.kind === kind);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Accounts & People")} sub={d ? kind === "company" ? tn(d.total, "{count} account", "{count} accounts") : tn(d.total, "{count} person", "{count} people") : undefined} right={d && !d.rows.length ? <Primary label={t("Find leads")} variant="secondary" onClick={() => openArtifact("find")} /> : undefined} />
      <Tabs items={[["company", t("Accounts")], ["person", t("People")]]} value={kind} onChange={(v) => { setKind(v as "company" | "person"); setSeg(""); }} />
      {segs.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {[{ id: "", name: t("All"), count: 0 } as Segment, ...segs].map((s) => <button key={s.id || "all"} type="button" aria-pressed={seg === s.id} onClick={() => setSeg(s.id)} className={`min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium tabular-nums ${seg === s.id ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`}>{s.name}{s.id ? ` · ${nf(s.count)}` : ""}</button>)}
        </div>
      )}
      {!d ? (err ? <LoadFailed what={t("your records")} onRetry={() => void load()} /> : <Loading />)
        : !d.rows.length ? <EmptyState icon={RiStackLine} title={kind === "company" ? t("No accounts yet") : t("No people yet")} hint={t("Lists you save and plays you run fill these.")} />
        : <DataTable label={kind === "company" ? t("Accounts") : t("People")} rows={d.rows} columns={cols.map((c, i) => (i === 0 ? { ...c, cell: (r: Rec) => <button type="button" className="cursor-pointer text-start hover:underline" onClick={() => openArtifact(`record:${r.id}`)}>{c.cell(r)}</button> } : c))} minWidth="min-w-[720px]" />}
      {d && d.rows.length < d.total && <Note>{t("Showing the latest {value1}.", { value1: nf(d.rows.length) })}</Note>} {/* not-a-count: counts the rows this panel shows */}
    </div>
  );
}

type RecPage = { record: Rec & { kind: string }; people: { id: string; name: string; attrs: Record<string, any> }[]; company: { id: string; name: string } | null; timeline: { at: string; what: string; detail: string | null }[] };

export function LiveRecord({ id }: { id: string }) {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<RecPage>(`/api/outbound/records/${id}`);
  if (!d) return err ? <LoadFailed what={t("this record")} onRetry={() => void load()} /> : <Loading />;
  const r = d.record; const a = r.attrs ?? {};
  const facts: [string, unknown][] = r.kind === "company"
    ? [[t("Website"), a.domain ?? r.key], [t("Industry"), a.industry], [t("Size"), a.employees ?? a.size], [t("Location"), a.country ?? a.location]]
    : [[t("Title"), a.title], [t("Email"), a.email], [t("Company"), a.company ?? a.domain], ["LinkedIn", a.linkedin]];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={r.name || r.key} sub={r.kind === "company" ? t("Account") : t("Person")} />
      <Group>{facts.filter(([, v]) => v !== undefined && v !== null && v !== "").map(([k, v]) => <Row key={k} label={k} value={<span className="break-all">{String(v)}</span>} />)}</Group>
      {d.company && <Group title={t("Company")}><Row label={d.company.name} onClick={() => openArtifact(`record:${d.company!.id}`)} /></Group>}
      {d.people.length > 0 && <Group title={tn(d.people.length, "{count} person", "{count} people")}>{d.people.map((p) => <Row key={p.id} label={p.name} sub={p.attrs?.title} value={p.attrs?.email ? <span className="text-body-2-regular text-text-tertiary">{p.attrs.email}</span> : undefined} onClick={() => openArtifact(`record:${p.id}`)} />)}</Group>}
      <Group title={t("Timeline")}>{d.timeline.length ? d.timeline.map((t, i) => <Row key={i} label={t.what} sub={t.detail ?? undefined} value={<span className="text-body-2-regular text-text-tertiary">{day(t.at)}</span>} />) : <Row label={<span className="text-text-tertiary">{t("Nothing sent yet")}</span>} />}</Group>
    </div>
  );
}

/* ================================================================ Plays */

type Play = { id: string; name: string; status: string; trigger_label: string; job?: string; to_review: number; sent: number; replied: number; last_run_at: string | null; last_records: number | null; last_table_id: string | null; needs: string[]; finder?: boolean; next_run_at: string | null };
const tone = (s: string) => (s === "live" ? "good" : s === "paused" ? "amber" : "neutral") as "good" | "amber" | "neutral";
const word = (s: string) => (s === "live" ? t("Live") : s === "paused" ? t("Paused") : t("Draft"));

type Template = { key: string; name: string; job: string; description: string; trigger: string; needs: string | null; uses?: string[] };

/** Ready plays to add (the old Plays page's gallery, by job), and "Ask for a play" for one that isn't there: plays are
 *  built by our team; a customer picks a built one or asks (POST /api/plays/requests). */
function AddPlay({ onClose }: { onClose: () => void }) {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<{ templates: Template[] }>("/api/outbound/plays?templates=1");
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState("");
  const [asking, setAsking] = useState(false); const [text, setText] = useState(t("A play that ")); const [sent, setSent] = useState(false);
  const add = async (t: Template) => { setBusy(t.key); setProblem(""); const r = await send("/api/outbound/plays", { template: t.key }); setBusy(null); if (!r.ok) return setProblem(r.error); openArtifact(`play:${r.j.play_id}`); };
  const ask = async () => { setBusy("ask"); setProblem(""); const r = await send("/api/plays/requests", { agent: "outbound", text: text.trim() }); setBusy(null); if (!r.ok) return setProblem(r.error); setSent(true); };
  if (!d) return err ? <LoadFailed what={t("the plays")} onRetry={() => void load()} /> : <Loading />;
  const jobs = [...new Set(d.templates.map((t) => t.job))];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Add a play")} sub={t("Ready plays · free to add")} right={<Primary label={t("Back to plays")} variant="ghost" onClick={onClose} />} />
      <Problem text={problem} />
      {jobs.map((j) => (
        <Group key={j} title={tx(j)}>
          {d.templates.filter((t) => t.job === j).map((textValue) => (
            <Row key={textValue.key} label={tx(textValue.name)} sub={[tx(textValue.description), tx(textValue.trigger), textValue.uses?.length ? t("uses {tools}", { tools: textValue.uses.join(", ") }) : ""].filter(Boolean).join(" · ")}>
              {textValue.needs ? <span className="text-body-2-regular text-text-tertiary" title={tx(textValue.needs)}>{t("Not available")}</span> : <Primary busy={busy === textValue.key} label={busy === textValue.key ? t("Adding…") : t("Add play")} variant="secondary" compact disabled={!!busy} onClick={() => void add(textValue)} />}
            </Row>
          ))}
        </Group>
      ))}
      <Group title={t("Don't see it?")}>
        {sent ? <Row label={t("Sent to your GTM Engineers team")} sub={t("It shows up here once it's built")} value={<Primary label={t("Ask for another")} variant="ghost" onClick={() => { setSent(false); setText(t("A play that ")); }} />} />
          : asking ? (
            <div className="flex flex-col gap-2 py-2.5 pe-3">
              <textarea aria-label={t("The play you want")} autoFocus className={area} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("Who it's for, when it starts, what happens")} />
              <div className="flex flex-wrap gap-2"><Primary busy={busy === "ask"} label={busy === "ask" ? t("Sending…") : t("Send request")} disabled={!!busy || text.trim().length < 8} onClick={() => void ask()} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setAsking(false)} /></div>
            </div>
          ) : <Row label={t("Our team builds it for you")} value={<Primary label={t("Ask for a play")} variant="secondary" compact onClick={() => setAsking(true)} />} />}
      </Group>
    </div>
  );
}

export function LivePlays({ adding: start = false }: { adding?: boolean }) {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<Play[]>("/api/outbound/plays");
  const [adding, setAdding] = useState(start);
  // An email sequence written in a chat (save_draft) shows here as a draft, above the plays.
  const drafts = useAgentDrafts("outbound");
  if (adding) return <AddPlay onClose={() => { setAdding(false); void load(); }} />;
  if (!d) return err ? <LoadFailed what={t("your plays")} onRetry={() => void load()} /> : <Loading />;
  const plays = d.filter((p) => !p.finder);
  const live = plays.filter((p) => p.status === "live").length, review = plays.reduce((a, p) => a + p.to_review, 0);
  const addBtn = <Primary label={t("Add a play")} variant={plays.length ? "secondary" : "primary"} onClick={() => setAdding(true)} />;
  if (!plays.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Plays")} right={addBtn} /><AgentDrafts agent="outbound" />{!drafts.length && <EmptyState icon={RiPlayList2Line} title={t("No plays yet")} hint={t("A play finds people on a trigger and drafts their emails for your review. Or ask in the chat for an email sequence and it shows here.")} />}</div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plays")} sub={t("{value} · {value2} live{value3}", { value: tn(plays.length, "{count} play", "{count} plays"), value2: nf(live), value3: review ? t(" · {value1} to review", { value1: nf(review) }) : "" })} right={<span className="flex flex-wrap gap-2">{review ? <Primary label={t("Review drafts")} onClick={() => openArtifact("drafts")} /> : null}{addBtn}</span>} />
      <AgentDrafts agent="outbound" />
      <Group>
        {plays.map((p) => (
          <Row key={p.id} onClick={() => openArtifact(`play:${p.id}`)} label={p.name}
            sub={<span className="tabular-nums">{[tx(p.trigger_label), p.last_run_at ? t("last run {date}", { date: day(p.last_run_at) }) : t("not run yet"), p.to_review ? t("{count} to review", { count: nf(p.to_review) }) : "", p.sent ? t("{sent} emailed · {replied} replied", { sent: nf(p.sent), replied: nf(p.replied) }) : "", p.needs.length ? t("needs {tools}", { tools: p.needs.join(", ") }) : ""].filter(Boolean).join(" · ")}</span>}
            value={<Status tone={tone(p.status)} size="sm">{word(p.status)}</Status>} />
        ))}
      </Group>
    </div>
  );
}

type Price = { rows: number; up: number; per_row?: number; needs_file?: boolean; note?: string } | null;
type Question = { field: string; question: string; options: string[]; multi: boolean; free: boolean; why: string; left: number };
type PlayPage = { play: { id: string; name: string; status: string; job?: string; description?: string; next_run_at: string | null; version: number; trigger?: { type?: string } }; trigger_label: string; ready: boolean; changed?: boolean; question?: Question | null; webhook_url?: string; runs: { id: string; test: boolean; status: string; records_in: number | null; table_id: string | null; created_at: string; summary?: { note?: string } | null }[]; needs: { name: string; ok?: boolean; connected?: boolean }[]; price?: { test: Price; run: Price } };

/** One set-up question in place (the old page asked it in its chat): pick an option, several, or write your own. */
function PlayQuestion({ id, qn, onDone }: { id: string; qn: Question; onDone: () => Promise<void> }) {
  const [pick, setPick] = useState<string[]>([]); const [own, setOwn] = useState("");
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  const answer = async (v: string | string[]) => {
    setBusy(true); setProblem("");
    const r = await send(`/api/outbound/plays/${id}`, { action: "answer", field: qn.field, value: v });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    setPick([]); setOwn(""); await onDone();
  };
  const freeOnly = qn.free && !qn.options.length;
  return (
    <Group title={<span title={tx(qn.why)}>{tx(qn.question)}</span>} action={<span className="text-body-2-regular text-text-tertiary tabular-nums">{t("{value1} left", { value1: tn(qn.left, "{count} question", "{count} questions") })}</span>}>
      <div className="flex flex-col gap-2 py-2.5 pe-3">
        <Problem text={problem} />
        {qn.options.length > 0 && (
          <span className="flex flex-wrap gap-1.5">
            {qn.options.map((o) => qn.multi
              ? <button key={o} type="button" aria-pressed={pick.includes(o)} onClick={() => setPick(pick.includes(o) ? pick.filter((x) => x !== o) : [...pick, o])} className={`min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ${pick.includes(o) ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`}>{tx(o)}</button>
              : <button key={o} type="button" disabled={busy} onClick={() => void answer(o)} className="min-h-9 cursor-pointer rounded-full bg-background-tertiary-default px-3 text-body-2-medium text-text-secondary hover:text-text-primary">{tx(o)}</button>)}
          </span>
        )}
        {(qn.free || qn.multi) && (freeOnly
          ? <textarea aria-label={tx(qn.question)} className={area} value={own} onChange={(e) => setOwn(e.target.value)} placeholder={t("One a line")} />
          : qn.free ? <input aria-label={t("Your own answer")} className={`${input} w-full`} value={own} onChange={(e) => setOwn(e.target.value)} placeholder={t("Or write your own")} /> : null)}
        {(qn.multi || qn.free) && <span><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save answer")} variant="secondary" compact disabled={busy || (!pick.length && !own.trim())} onClick={() => void answer(own.trim() ? (freeOnly ? own.split(/\n/).map((x) => x.trim()).filter(Boolean).join(", ") : [...pick, own.trim()]) : pick)} /></span>}
      </div>
    </Group>
  );
}

export function LivePlay({ id }: { id: string }) {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<PlayPage>(`/api/outbound/plays/${id}`);
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  // A CSV or webhook play has no rows until a file comes in: the file's rows, read here, run with its price first.
  const [file, setFile] = useState<{ name: string; rows: Record<string, string>[] } | null>(null);
  if (!d) return err ? <LoadFailed what={t("this play")} onRetry={() => void load()} /> : <Loading />;
  const p = d.play;
  const toggle = async () => { setBusy("toggle"); setProblem(""); const r = await send(`/api/outbound/plays/${id}`, { action: p.status === "live" ? "pause" : "resume" }); if (!r.ok) setProblem(r.error); setBusy(null); await load(); };
  const publish = async () => { setBusy("publish"); setProblem(""); const r = await send(`/api/outbound/plays/${id}`, { action: "publish" }); if (!r.ok) setProblem(r.error); else setDone(t("Published · the play is on")); setBusy(null); await load(); };
  // A test (the draft's steps, up to 10 rows) or Run now (the live steps): its price first, then the run on the worker.
  const start = async (action: "test" | "run") => {
    setBusy(action); setProblem(""); setDone("");
    const rows = file ? (action === "test" ? file.rows.slice(0, 10) : file.rows) : undefined;
    const r = await send(`/api/outbound/plays/${id}`, { action, ...(rows ? { rows } : {}) });
    setBusy(null);
    if (!r.ok) return setProblem(r.error);
    setDone(r.j?.records ? t("{value1} started · {value2}", { value1: action === "test" ? t("Test") : t("Run"), value2: tn(r.j.records, "{count} row", "{count} rows") }) : t("Nothing came in · no rows to run"));
    await load();
  };
  const pickFile = async (f?: File) => {
    if (!f) return; setProblem("");
    try {
      const { readSpreadsheet } = await import("@/lib/csv");
      const all = await readSpreadsheet(f); const head = (all[0] ?? []).map((h, i) => String(h ?? "").trim() || `column_${i + 1}`);
      setFile({ name: f.name, rows: all.slice(1).filter((l) => l.some((x) => String(x ?? "").trim())).map((l) => Object.fromEntries(head.map((h, i) => [h, String(l[i] ?? "")]))) });
    } catch { setProblem(t("Couldn't read that file · use a .csv or .xlsx")); }
  };
  const textValue = d.price?.test, run = d.price?.run;
  const needsFile = !!(textValue?.needs_file || run?.needs_file);
  // The most it can cost: a file's rows × the steps' price per row; otherwise the count the source gives.
  const priced = (x: Price, rows: number) => (!x ? undefined : x.needs_file ? (x.per_row ? t("up to {value1}", { value1: cents(x.per_row * rows) }) : undefined) : x.up ? t("up to {value1}", { value1: cents(x.up) }) : undefined);
  const testRows = needsFile ? Math.min(10, file?.rows.length ?? 0) : textValue?.rows ?? 0; // not-a-count: the uploaded file, not a response
  const runRows = needsFile ? file?.rows.length ?? 0 : run?.rows ?? 0; // not-a-count: the uploaded file, not a response
  const running = d.runs.some((r) => r.status === "running");
  const draft = p.version === 0 || !!d.changed;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={p.name} sub={[tx(d.trigger_label), p.next_run_at && p.status === "live" ? t("next {date}", { date: when(p.next_run_at) }) : ""].filter(Boolean).join(" · ")}
        right={<span className="flex flex-wrap items-center gap-2"><Status tone={tone(p.status)} size="sm">{word(p.status)}</Status>{p.version > 0 && <Primary busy={busy === "toggle"} label={busy === "toggle" ? t("Saving…") : p.status === "live" ? t("Pause play") : t("Turn play on")} variant="secondary" onClick={() => void toggle()} />}{d.ready && (textValue || (p.status === "live" && run)) && !(textValue?.note) ? <>{p.status === "live" && run && runRows > 0 && <Primary busy={busy === "run"} label={busy === "run" ? t("Starting…") : t("Run now · {value}", { value: tn(runRows, "{count} row", "{count} rows") })} price={priced(run, runRows)} title={t("The most it can cost: rows with nothing found and cached look-ups cost less")} disabled={!!busy || running} onClick={() => void start("run")} />}
          {textValue && testRows > 0 && <Primary busy={busy === "test"} label={busy === "test" ? t("Starting…") : t("Test on {value}", { value: tn(testRows, "{count} row", "{count} rows") })} price={priced(textValue, testRows)} variant={p.status === "live" ? "secondary" : "primary"} title={t("Runs the steps on a few rows; nothing is sent")} disabled={!!busy || running} onClick={() => void start("test")} />}</> : null}</span>} />
      <Problem text={problem} />
      {(p.description || p.job) && <Note>{tx(p.description || p.job || "")}</Note>}
      {d.question && <PlayQuestion id={id} qn={d.question} onDone={load} />}
      {d.ready && draft && (
        <Group><Row label={p.version === 0 ? t("Ready to publish") : t("Changes not live yet")} sub={p.version === 0 ? t("Publishing turns it on with these steps") : t("The live play keeps its steps until you publish")}>
          <Primary busy={busy === "publish"} label={busy === "publish" ? t("Publishing…") : t("Publish play")} variant="secondary" compact disabled={!!busy} onClick={() => void publish()} />
        </Row></Group>
      )}
      {done && <Note>{tx(done)}</Note>}
      {d.ready && needsFile && (
        <Group title={p.trigger?.type === "webhook" ? t("Rows from your tool, or a file") : t("Rows from a file")}>
          {p.trigger?.type === "webhook" && d.webhook_url && <Row label={t("Webhook URL")} sub={<span className="break-all">{d.webhook_url}</span>} value={<Primary label={t("Copy URL")} variant="ghost" onClick={() => void navigator.clipboard?.writeText(d.webhook_url!)} />} />}
          {textValue?.per_row ? <Row label={t("Each row")} sub={t("The most a row can cost · misses cost less")} value={<span className="text-body-2-regular text-text-tertiary tabular-nums">{t("up to {value1}", { value1: cents(textValue.per_row) })}</span>} /> : null}
          <Row label={file ? `${file.name} · ${tn(file.rows.length, "{count} row", "{count} rows")}` : t("A .csv or .xlsx · the first row is the column names")}> {/* not-a-count: the uploaded file */}
            <label className="min-h-11 cursor-pointer content-center rounded-lg px-2 text-body-medium text-text-secondary hover:bg-background-secondary-hover lg:min-h-8">{file ? t("Pick another file") : t("Pick a file")}<input type="file" accept=".csv,.xlsx,.xls,.tsv,text/csv" className="sr-only" onChange={(e) => void pickFile(e.target.files?.[0])} /></label>
          </Row>
        </Group>
      )}
      {(textValue?.note || run?.note) && <Note>{tx(textValue?.note ?? run?.note ?? "")}</Note>}
      <Group title={t("Runs")}>
        {d.runs.length ? d.runs.slice(0, 12).map((r) => (
          <Row key={r.id} label={`${when(r.created_at)}${r.test ? t(" · test") : ""}`} sub={r.summary?.note ? tx(r.summary.note) : undefined} value={<span className="tabular-nums">{r.status === "running" ? t("Running") : r.records_in === null ? tx(r.status) : tn(r.records_in, "{count} row", "{count} rows")}</span>}
            onClick={r.table_id ? () => openArtifact(`list:${r.table_id}`) : undefined} />
        )) : <Row label={<span className="text-text-tertiary">{t("Not run yet")}</span>} />}
      </Group>
      <div className="flex flex-wrap gap-2"><Primary label={t("Review drafts")} variant="secondary" onClick={() => openArtifact("drafts")} /><Primary label={t("Campaign plan")} variant="ghost" onClick={() => openArtifact(`campaign:${id}`)} /></div>
    </div>
  );
}

/* ================================================================ Saved AI columns & recipes */

type Saved = { id: string; kind: string; name: string; prompt?: string | null; updated_at: string; status?: string; deleted_at?: string | null; used_in: { table_id: string; table: string; column: string }[] };

export function LiveSaved() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<{ items: Saved[] }>("/api/outbound/saved");
  const [open, setOpen] = useState<string | null>(null);
  if (!d) return err ? <LoadFailed what={t("saved columns")} onRetry={() => void load()} /> : <Loading />;
  const items = d.items.filter((x) => !x.deleted_at);
  if (!items.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Saved AI columns")} right={<Primary label={t("Open lists")} variant="secondary" onClick={() => openArtifact("lists")} />} /><EmptyState icon={RiSparkling2Line} title={t("No saved AI columns yet")} hint={t("Save an AI column from a list to use it on any list.")} /></div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Saved AI columns")} sub={tn(items.length, "{count} saved column", "{count} saved columns")} />
      <Group>
        {items.map((s) => (
          <div key={s.id}>
            <Row label={s.name} sub={`${s.kind === "ai" ? t("AI column") : t("Saved step")} · ${s.used_in.length ? t("on {lists}", { lists: tn(s.used_in.length, "{count} list", "{count} lists") }) : t("not used yet")} · ${day(s.updated_at)}`}
              onClick={() => setOpen(open === s.id ? null : s.id)} />
            {open === s.id && (
              <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3">
                {s.prompt && <p className="whitespace-pre-wrap text-body-2-regular text-text-secondary">{s.prompt}</p>}
                {s.used_in.map((u) => <button key={`${u.table_id}-${u.column}`} type="button" onClick={() => openArtifact(`list:${u.table_id}`)} className="cursor-pointer self-start text-body-2-medium text-accent-600 hover:underline">{u.table} › {u.column}</button>)}
              </div>
            )}
          </div>
        ))}
      </Group>
    </div>
  );
}
