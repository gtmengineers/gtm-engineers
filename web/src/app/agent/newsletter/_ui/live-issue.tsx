"use client";
import { t, msg, tn, tx } from "@/lib/i18n";
// One newsletter issue on a real company, in LinkedIn's panel pattern. Everything the old issue editor (app/newsletter/i/[id]) did, on the same store and routes: review 1
// shows the issue's own planned items, to edit, take out or add to (one with none yet: tick ideas); your AI writes it (lib/gtm/livewrite); review 2 is the checklist (To · From · Subject ·
// Send time · Content), a test send, the preview with editable blocks, then Approve, which puts it in the company's own
// Mailchimp or Kit (lib/gtm/nlsend) or, copy and paste, marks it approved. Delete with Undo. LiveNextIssue is the old
// Issues ?new=1: the issue already waiting for its plan, else a newly planned one.
import { RiAddLine, RiArrowDownLine, RiArrowUpLine, RiCloseLine } from "@remixicon/react";
import { useEffect, useRef, useState } from "react";
import { Status, useFrame, type Tone } from "@/components/agent-ui/kit";
import { useUndo } from "@/components/agent-ui/kit/a11y";
import { cx } from "@/components/agent-ui/utils/cx";
import { CreativeArt } from "@/components/gtm-ui";
import { UsedFacts } from "@/components/used-facts";
import { fmtClock } from "@/lib/dates";
import { atLabel, fromLabel, gtm, gtmSnapshot, useGtm, type Gtm, type Issue } from "@/lib/gtm";
import { issueDay, issueTime, planItems, planPicks } from "@/lib/gtm/issue";
import { issueWriting, liveWriteIssue } from "@/lib/gtm/livewrite";
import { copyHtml, downloadHtml, pushLive, testLive, unscheduleLive, useNlAudiences, useNlSync } from "@/lib/gtm/nlsend";
import { serverReady } from "@/lib/state-sync";
import { useLoaded } from "@/lib/store/provider";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { Warn } from "../../linkedin/_shared/cards";

const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
const day = (i: Issue) => (issueDay(i) ? new Date(`${issueDay(i)}T12:00:00`).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) : t("No send day yet"));
const when = (i: Issue, nl: Gtm["newsletter"]) => (issueDay(i) ? `${day(i)}, ${fmtClock(issueTime(i, nl))}` : day(i));
const plain = (x: string) => x.replace(/^(Lead|Item)\s*:\s*/i, "");
const people = (n: number) => n.toLocaleString("en-US");

function Pills<T extends string>({ label, options, on, pick }: { label: string; options: [T, string][]; on: (v: T) => boolean; pick: (v: T) => void }) {
  return (
    <span role="group" aria-label={tx(label)} className="flex flex-wrap gap-1.5">
      {options.map(([v, l]) => <button key={v} type="button" aria-pressed={on(v)} onClick={() => pick(v)}
        className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset", on(v) ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-secondary-hover")}>{l}</button>)}
    </span>
  );
}

/** The issue's state in words and colour, as the issues list says it. */
function stateOf(i: Issue, copy: boolean, tool: string, draftOnly: boolean): [string, Tone] {
  switch (i.state) {
    case "plan": return [t("Needs your plan"), "amber"];
    case "writing": return [t("Your AI is writing"), "blue"];
    case "waiting_claude": return [t("Waiting for your AI"), "amber"];
    case "review": return [t("Needs your review"), "amber"];
    case "scheduled": return [copy ? t("Approved") : i.pushed?.state === "draft" || draftOnly ? t("Draft in {tool}", { tool }) : t("Scheduled in {tool}", { tool }), "good"];
    case "sent": return [t("Sent"), "good"];
  }
}

/** Plan the next issue (old Issues ?new=1): once the company's copy is here, the issue already waiting for its plan, else a
 *  newly planned one; then that issue's panel. Plans at most once. */
export function LiveNextIssue() {
  const g = useGtm(); const nl = g.newsletter; const { openArtifact } = useFrame();
  const [id, setId] = useState(""); const asked = useRef(false);
  const ready = nl.setup === "done"; const synced = serverReady("gtm");
  useEffect(() => {
    if (asked.current || !ready || !synced) return;
    asked.current = true;
    const nlId = nl.lists?.some((x) => x.id === nl.active) ? nl.active : "main";
    const waiting = nl.issues.filter((i) => (i.nl ?? "main") === nlId).find((i) => i.state === "plan");
    if (!waiting) gtm.planNextIssue();
    setId(waiting?.id ?? gtmSnapshot().newsletter.issues[0]?.id ?? "");
  }, [ready, synced, nl]);
  if (synced && !ready) return <Empty agent="newsletter" title={t("Set up the newsletter first")} line={t("Your tool, your list and how often.")} action={<Primary label={t("Set up the newsletter")} onClick={() => openArtifact("setup")} />} />;
  return id ? <LiveIssue id={id} /> : <Skeleton rows={4} />;
}

export function LiveIssue({ id }: { id: string }) {
  const g = useGtm(); const nl = g.newsletter; const { openArtifact } = useFrame(); useNlSync();
  const i = nl.issues.find((x) => x.id === id);
  const [gone, setGone] = useState<Issue | null>(null);
  if (!i && gone) return <Group><Row label={t("Issue #{value1} deleted", { value1: gone.no })} value={<span className="flex gap-1"><Primary label={t("Undo")} variant="secondary" onClick={() => { gtm.restoreIssue(gone); setGone(null); }} /><Primary label={t("Open issues")} variant="ghost" onClick={() => openArtifact("issues")} /></span>} /></Group>;
  if (!i) return serverReady("gtm") ? <Empty agent="newsletter" title={t("Issue not found")} line={t("It may have been deleted.")} action={<Primary label={t("Open issues")} variant="secondary" onClick={() => openArtifact("issues")} />} /> : <Skeleton rows={4} />;
  const tool = nl.tool?.name ?? t("your tool"); const copy = nl.tool?.key === "copy";
  const [label, tone] = stateOf(i, copy, tool, nl.draftOnly);
  const sub = [when(i, nl), nl.tool?.name, i.to.count ? tn(i.to.count, "{count} person", "{count} people") : ""].filter(Boolean).join(" · ");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={i.subject ? `#${i.no} ${i.subject}` : t("Issue #{value1}", { value1: i.no })} sub={<span className="flex flex-wrap items-center gap-2"><Status size="sm" tone={tone}>{tx(label)}</Status>{sub}</span>}
        right={i.state === "plan" ? <ApprovePlan i={i} /> : i.state === "sent" ? <Primary label={t("Open the report")} onClick={() => openArtifact(`report:${i.id}`)} /> : undefined} />
      {i.state === "plan" && <Plan i={i} />}
      {(i.state === "writing" || i.state === "waiting_claude") && <Writing i={i} />}
      {(i.state === "review" || i.state === "scheduled") && <Checklist i={i} />}
      {i.state === "sent" && <Group><Row label={i.to.count ? t("Sent to {value1} people", { value1: people(i.to.count) }) : t("Sent")} sub={day(i)} /></Group>}
      {i.log.length > 0 && <Group title={t("History")}>{i.log.slice(0, 8).map((l, k) => <Row key={k} label={tx(l.text)} value={<span className="text-body-2-regular text-text-tertiary">{atLabel(l.at)}</span>} />)}</Group>}
      {i.state !== "sent" && <DeleteIssue i={i} onGone={setGone} />}
    </div>
  );
}

/* ---------------------------------------------------------------- review 1: what goes in */

function ApprovePlan({ i }: { i: Issue }) {
  const n = planPicks(useGtm(), i).length;
  return <Primary label={tn(n, "Approve {count} item", "Approve {count} items")} disabled={!n} title={n ? t("Your AI writes the issue from these") : t("Add at least one item")} onClick={() => gtm.approveIssuePlan(i.id)} />;
}

function Plan({ i }: { i: Issue }) {
  const g = useGtm(); const nl = g.newsletter; const [localT, setT] = useState("");
  // Planned already (a chat, the API): its own items, and ideas to add. Nothing in it yet: tick the ideas that go in.
  const own = planItems(i); const planned = own.length > 0;
  const on = nl.ideas.filter((x) => x.on); const more = planned ? nl.ideas.filter((x) => !own.includes(x.text)) : [];
  const add = () => { const x = localT.trim(); if (!x) return; if (planned) gtm.addPlanItem(i.id, x); else gtm.addNlIdea(x); setT(""); };
  return (
    <>
    <Group title={<span title={planned ? undefined : t("{value1}. The first ticked item leads.", { value1: nl.sections })}>{t("What goes in · {value1}", { value1: planned ? own.length : on.length })}</span>}>
      {own.map((x, n) => (
        <Row key={`${n}:${x}`}
          label={<span className="flex w-full items-start gap-2.5">
            {n === 0 && <span className="pt-1.5 text-body-2-medium text-text-secondary">{t("Lead")}</span>}
            <textarea aria-label={t("Item {value1}", { value1: n + 1 })} rows={Math.min(8, x.split("\n").length + Math.floor(x.length / 90))} className={cx(input, "h-auto flex-1 resize-y py-1.5")} defaultValue={plain(x)}
              onBlur={(e) => { if (e.target.value !== plain(x)) gtm.editPlanItem(i.id, n, e.target.value); }} />
          </span>}
          value={<span className="flex gap-1">
            {n > 0 && <Primary label={t("Make it the lead")} variant="ghost" onClick={() => gtm.leadPlanItem(i.id, n)} />}
            <Primary label={t("Remove")} variant="ghost" onClick={() => gtm.editPlanItem(i.id, n, "")} />
          </span>} />
      ))}
      {!planned && !nl.ideas.length && <Row label={t("Nothing suggested yet")} sub={t("Add what you want in this issue")} />}
      {!planned && nl.ideas.map((x) => (
        <Row key={x.id}
          label={<label className={cx("flex cursor-pointer items-start gap-2.5", !x.on && "text-text-tertiary")}>
            <input type="checkbox" checked={x.on} onChange={() => gtm.toggleIdea(x.id)} className="mt-1 size-4 shrink-0 cursor-pointer accent-[var(--color-accent-500)]" />
            <span>{on[0]?.id === x.id && <span className="me-2 text-body-2-medium text-text-secondary">{t("Lead")}</span>}{plain(x.text)}</span>
          </label>}
          value={<span className="text-body-2-regular text-text-tertiary" title={t("Where the idea came from")}>{fromLabel(x.from)}</span>} />
      ))}
      <Row label={<span className="flex w-full gap-2">
        <input aria-label={t("Add an item")} placeholder={t("Add an item")} className={cx(input, "flex-1")} value={localT} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); }} />
        <Primary label={t("Add item")} variant="secondary" disabled={!localT.trim()} onClick={add} />
      </span>} />
      <Row label={<label className="flex w-full flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Call to action")}</span>
        <input className={input} placeholder={t("What readers should do next, and its link")} value={i.plan.cta} onChange={(e) => gtm.editIssueCta(i.id, e.target.value)} /></label>} />
    </Group>
    {more.length > 0 && <Group title={t("Ideas you can add")}>
      {more.map((x) => <Row key={x.id} label={plain(x.text)} sub={fromLabel(x.from)} value={<Primary label={t("Add to this issue")} variant="ghost" onClick={() => gtm.addPlanItem(i.id, x.text)} />} />)}
    </Group>}
    </>
  );
}

/* ---------------------------------------------------------------- writing */

function Writing({ i }: { i: Issue }) {
  const { openSettings } = useFrame(); const running = issueWriting(i.id);
  const [err, setErr] = useState("");
  if (running) return <Group><Row label={t("Your AI is writing the issue and 3 subject lines")} sub={t("Usually 1 to 3 minutes · you can leave this panel")} /></Group>;
  return (
    <>
      <Group><Row label={i.state === "writing" ? t("Writing stopped before it finished") : i.log[0]?.text ?? t("Not written yet")} sub={t("Written by your own AI, on your plan")}
        value={<span className="flex gap-1"><Primary label={t("Connect your AI")} variant="ghost" onClick={() => openSettings("ai")} /><Primary label={t("Write the issue")} variant="secondary" onClick={() => void liveWriteIssue(i.id).catch((e) => setErr((e as Error)?.message || t("That didn't work · try again")))} /></span>} /></Group>
      {err && <Warn>{tx(err)}</Warn>}
    </>
  );
}

/* ---------------------------------------------------------------- review 2: the checklist */

function Checklist({ i }: { i: Issue }) {
  const g = useGtm(); const nl = g.newsletter; const { openArtifact } = useFrame();
  const known = useLoaded(); useEffect(() => { if (known) gtm.checkIssue(i.id); }, [known, i.id, i.blocks, i.subject, i.state]);
  const key = nl.tool?.key; const tool = nl.tool?.name ?? t("your tool"); const sender = key === "mailchimp" || key === "kit"; const copy = !sender;
  const locked = i.state === "scheduled"; const red = i.flags.filter((f) => f.level === "red" && !f.done).length;
  const aud = useNlAudiences(); const segs = (aud?.segments ?? []).filter((x) => !x.listId || x.listId === nl.tool?.listId);
  const [open, setOpen] = useState<string | null>(locked ? null : t("Content"));
  const [busy, setBusy] = useState<"" | "test" | "push" | "unschedule">(""); const [err, setErr] = useState(""); const [sure, setSure] = useState(false);
  const [test, setTest] = useState(nl.fromEmail || ""); const [copied, setCopied] = useState(false); const [phone, setPhone] = useState(false);
  const act = async (what: "test" | "push" | "unschedule", f: () => Promise<unknown>) => { setBusy(what); setErr(""); try { await f(); } catch (e) { setErr((e as Error)?.message || t("That didn't work · try again")); } setBusy(""); };
  const rows: [string, boolean, string][] = [
    [msg("To"), !!i.to.segment, `${i.to.segment || t("Pick who gets it")}${i.to.count ? ` · ${people(i.to.count)}` : ""}`],
    [msg("From"), !!(i.from.email || nl.fromEmail), [i.from.name || nl.fromName, i.from.email || nl.fromEmail].filter(Boolean).join(" · ") || t("Add who it's from")],
    [msg("Subject"), !!i.subject && !!i.preview, i.subject || t("Pick a subject line")],
    [msg("Send time"), !!i.sendAt, issueDay(i) ? when(i, nl) : t("Pick a day")],
    [msg("Content"), red === 0, red ? t("{red} to fix", { red }) : t("{count} blocks · checks clear", { count: i.blocks.length })],
  ];
  const ready = rows.every((r) => r[1]);
  const approve = () => { if (sender && !sure) { setSure(true); return; } setSure(false); if (sender) void act("push", () => pushLive(i.id)); else gtm.approveIssue(i.id); };
  const sureLabel = nl.draftOnly ? t("Save as a draft in {tool}", { tool }) : t("Yes, schedule for {day}, {time}", { day: day(i), time: fmtClock(issueTime(i, nl)) });
  const approveLabel = copy ? t("Approve issue") : nl.draftOnly ? t("Approve and save to {tool}", { tool }) : t("Approve and schedule");
  const head = locked
    ? <Primary busy={busy === "unschedule"} label={busy === "unschedule" ? t("Unscheduling…") : copy ? t("Edit again") : t("Unschedule in {tool}", { tool })} variant="secondary" disabled={!!busy} onClick={() => void act("unschedule", async () => { if (sender) await unscheduleLive(i.id); else gtm.unscheduleIssue(i.id); })} />
    : <span className="flex gap-1">{sure && !busy && <Primary label={t("Cancel")} variant="ghost" onClick={() => setSure(false)} />}
        <Primary busy={busy === "push"} label={busy === "push" ? t("Putting it in {tool}…", { tool }) : sure ? sureLabel : approveLabel} disabled={!ready || !!busy || !!i.fixing}
          title={ready ? (sure ? t("{tool} sends it on its own at that time; Unschedule stops it", { tool }) : undefined) : t("Every row needs a tick")} onClick={approve} /></span>;
  return (
    <>
      <Group title={t("Checklist")} action={head}>
        {rows.map(([label, ok, sum]) => (
          <div key={label} className="flex flex-col">
            <Row label={<span className="flex items-center gap-2.5"><span aria-hidden className={cx("flex size-5 shrink-0 items-center justify-center rounded-full text-[11px]", ok ? "bg-[var(--color-success-500,#16a34a)] text-white" : "ring-1 ring-border-button-default")}>{ok ? "✓" : ""}</span>{tx(label)}</span>}
              sub={sum} value={!locked ? <Primary label={open === label ? t("Done") : t("Edit {value1}", { value1: label.toLowerCase() })} variant="ghost" onClick={() => setOpen(open === label ? null : label)} /> : undefined} />
            {open === label && !locked && <div className="flex flex-col gap-2 pb-3 ps-8 pe-3">
              {label === "To" && (copy ? <span className="text-body-2-regular text-text-tertiary">{t("Pick who gets it in {tool} when you paste it", { tool })}</span>
                : aud === undefined ? <span className="text-body-2-regular text-text-tertiary">{t("Reading your segments…")}</span>
                : <Pills label={t("To")} on={(v) => (v === "" ? !i.segmentId : i.segmentId === v)}
                    options={[["", `${nl.tool?.audience ?? t("Your list")}${nl.tool?.count ? ` · ${people(nl.tool.count)}` : ""}`], ...segs.map((x) => [x.id, `${x.name}${x.count !== null ? ` · ${people(x.count)}` : ""}`] as [string, string])]}
                    pick={(v) => { const s = segs.find((x) => x.id === v); gtm.editIssue(i.id, s ? { segment: s.name, segmentId: s.id, count: s.count ?? 0 } : { segment: nl.tool?.audience ?? t("Your list"), segmentId: "", count: nl.tool?.count ?? 0 }); }} />)}
              {label === "From" && <span className="flex items-center gap-2 text-body-2-regular text-text-tertiary">{t("Set in newsletter settings")}<Primary label={t("Open settings")} variant="ghost" onClick={() => openArtifact("settings")} /></span>}
              {label === "Subject" && <>
                {i.subjectOptions.map((o, n) => (
                  <label key={n} className="flex cursor-pointer items-start gap-2.5 rounded-lg px-1 py-1 hover:bg-background-secondary-hover">
                    <input type="radio" className="mt-1" checked={i.subject === o.subject} onChange={() => gtm.pickSubject(i.id, n)} />
                    <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-2-medium text-text-primary">{o.subject}</span><span className="text-body-2-regular text-text-tertiary">{o.preview}</span></span>
                    <span className="text-body-2-regular text-text-tertiary">{o.subject.length}</span>
                  </label>))}
                <input aria-label={t("Subject")} placeholder={t("Subject")} className={input} value={i.subject} onChange={(e) => gtm.editIssue(i.id, { subject: e.target.value })} />
                <input aria-label={t("Preview text")} placeholder={t("Preview text")} className={input} value={i.preview} onChange={(e) => gtm.editIssue(i.id, { preview: e.target.value })} />
              </>}
              {label === "Send time" && <span className="flex flex-wrap gap-2">
                <input aria-label={t("Send date")} type="date" className={cx(input, "w-48")} value={issueDay(i)} onChange={(e) => gtm.editIssue(i.id, { sendAt: e.target.value })} />
                <input aria-label={t("Time")} type="time" className={cx(input, "w-32")} value={issueTime(i, nl)} onChange={(e) => e.target.value && gtm.editIssue(i.id, { sendTime: e.target.value })} />
              </span>}
              {label === "Content" && <>
                {i.fixing && <span className="text-body-2-regular text-text-tertiary">{t("Your AI: {value1}", { value1: i.fixing })}</span>}
                {!i.flags.length && <span className="text-body-2-regular text-text-tertiary">{t("No checks")}</span>}
                {i.flags.map((f) => (
                  <div key={f.id} className="flex flex-wrap items-center justify-between gap-2">
                    <span title={tx(f.fix)} className={cx("text-body-2-regular", f.done ? "text-text-tertiary line-through" : f.level === "red" ? "text-text-primary" : "text-text-secondary")}>{f.done ? "" : f.level === "red" ? t("Must fix · ") : t("Look at · ")}{tx(f.text)}</span>
                    {!f.done && <span className="flex gap-1"><Primary label={t("Ask AI to fix")} variant="secondary" disabled={!!i.fixing} onClick={() => gtm.fixIssueFlag(i.id, f.id, "claude")} /><Primary label={t("Mark it OK")} variant="ghost" onClick={() => gtm.fixIssueFlag(i.id, f.id, "ok")} /></span>}
                  </div>))}
              </>}
            </div>}
          </div>
        ))}
        {key === "mailchimp" && <Row label={<span className="flex w-full flex-wrap items-center gap-2">
          <input type="email" multiple spellCheck={false} autoCapitalize="off" aria-label={t("Test emails")} title={t("Emails, comma separated")} placeholder="you@company.com" className={cx(input, "min-w-48 flex-1")} value={test} onChange={(e) => setTest(e.target.value)} />
          <Primary busy={busy === "test"} label={busy === "test" ? t("Sending…") : t("Send a test")} variant="secondary" disabled={!!busy || !test.trim()} onClick={() => void act("test", () => testLive(i.id, test.split(",").map((x) => x.trim()).filter(Boolean)))} />
        </span>} sub={i.tested ? t("Sent to {value1}", { value1: i.tested.join(", ") }) : undefined} />}
        {key === "kit" && <Row label={t("Send a test")} sub={t("From Kit, once it's in as a draft")} />}
      </Group>
      {err && <Warn>{tx(err)}</Warn>}
      {locked && <Done>{copy ? t("Approved · paste it into your tool") : `${stateOf(i, copy, tool, nl.draftOnly)[0]} · ${when(i, nl)}`}</Done>}

      <Group title={t("Preview")} action={<span className="flex flex-wrap gap-1">
        <Primary label={copied ? t("Copied") : t("Copy HTML")} variant="ghost" onClick={async () => { setCopied(await copyHtml(i)); setTimeout(() => setCopied(false), 1800); }} />
        <Primary label={t("Download HTML")} variant="ghost" onClick={() => downloadHtml(i)} />
        <Primary label={phone ? t("Show desktop") : t("Show phone")} variant="ghost" onClick={() => setPhone(!phone)} />
      </span>}>
        <div className="rounded-xl bg-[#eef0f4] px-3 py-5">
          <div className="mx-auto mb-2 text-[12px] text-[#5d6275]" style={{ maxWidth: phone ? 360 : 600 }}><b>{i.from.name || nl.fromName}</b> · {i.subject} <span className="text-[#8a8fa3]">{i.preview}</span></div>
          <div className="mx-auto flex flex-col gap-4 overflow-hidden rounded-lg bg-white px-7 py-7 text-[#1f2433] shadow-[0_1px_3px_rgba(16,20,40,.08)]" style={{ maxWidth: phone ? 360 : 600, fontFamily: "Inter, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif" }}>
            {i.blocks.map((b, n) => <Block key={b.id} i={i} b={b} n={n} locked={locked} />)}
            <div className="-mx-7 -mb-7 mt-2 bg-[#f7f7fa] px-7 py-5 text-center text-[12px] text-[#8a8fa3]" title={t("{tool} adds these; every newsletter tool requires them", { tool })}>{t("Your address from")}{tool} · <u>{t("Unsubscribe")}</u> · <u>{t("Update preferences")}</u></div>
          </div>
          {i.facts && <div className="mx-auto mt-2" style={{ maxWidth: phone ? 360 : 600 }}><UsedFacts ids={i.facts} /></div>}
        </div>
      </Group>
    </>
  );
}

/** One block of the email: click (or Enter) to edit its words; ↑ ↓ ✕ and Add below on hover or keyboard focus. Remove has Undo. */
function Block({ i, b, n, locked }: { i: Issue; b: Issue["blocks"][number]; n: number; locked: boolean }) {
  const g = useGtm(); const [edit, setEdit] = useState(false); const [localT, setT] = useState(b.text); const [adding, setAdding] = useState(false);
  const [hidden, setHidden] = useState(false); const undoable = useUndo();
  const open = () => { if (!locked) { setT(b.text); setEdit(true); } };
  const save = () => { gtm.editBlock(i.id, b.id, localT); setEdit(false); };
  const tool = "flex size-7 cursor-pointer items-center justify-center rounded-md bg-white text-[#555] shadow ring-1 ring-black/10 hover:bg-[#f4f4f6]";
  const tools = !locked && (
    <span className="absolute -right-2 -top-3 hidden items-center gap-1 group-hover/b:flex group-focus-within/b:flex">
      <button type="button" className={tool} aria-label={t("Move up")} onClick={() => gtm.moveBlock(i.id, n, -1)}><RiArrowUpLine className="size-4" aria-hidden /></button>
      <button type="button" className={tool} aria-label={t("Move down")} onClick={() => gtm.moveBlock(i.id, n, 1)}><RiArrowDownLine className="size-4" aria-hidden /></button>
      <button type="button" className={tool} aria-label={t("Add a block below")} onClick={() => setAdding(!adding)}><RiAddLine className="size-4" aria-hidden /></button>
      <button type="button" className={tool} aria-label={t("Remove block")} onClick={() => { setHidden(true); undoable({ message: t("Block removed"), run: () => gtm.removeBlock(i.id, b.id), onUndo: () => setHidden(false) }); }}><RiCloseLine className="size-4" aria-hidden /></button>
    </span>
  );
  const box = "w-full rounded-md p-2 text-[15px] text-[#1f2433] ring-1 ring-[#155dfc]/50 outline-none";
  const c = b.creativeId ? g.creatives.items.find((x) => x.id === b.creativeId) : undefined; const brand = g.creatives.brand;
  const body = b.kind === "image" ? (c && brand ? <CreativeArt c={c} size={c.sizes[0] ?? "li-1x1"} brand={brand} width={540} /> : <div className="flex h-40 items-center justify-center rounded-md bg-[#f1f2f6] text-[13px] text-[#8a8fa3]">{t("Picture")}</div>)
    : b.kind === "divider" ? <hr className="border-0 border-t border-[#e5e5e5]" />
    : b.kind === "button" ? <div className="flex flex-col items-center gap-1">{edit ? <input aria-label={t("Button text")} autoFocus className={cx(box, "max-w-72 text-center")} value={localT} onChange={(e) => setT(e.target.value)} onBlur={save} />
        : locked ? <span className="rounded-full bg-[#1f3a5f] px-5 py-2.5 text-[15px] font-semibold text-white">{b.text}</span>
        : <button type="button" aria-label={t("Edit button text: {value1}", { value1: b.text })} className="cursor-text rounded-full bg-[#1f3a5f] px-5 py-2.5 text-[15px] font-semibold text-white" onClick={open}>{b.text}</button>}<span className="text-[11px] text-[#8a8fa3]">{b.href}</span></div>
    : edit ? <textarea aria-label={t("Text")} autoFocus rows={b.kind === "heading" ? 2 : 6} className={box} value={localT} onChange={(e) => setT(e.target.value)} onBlur={save} />
    : (() => {
        const cls = cx("block w-full whitespace-pre-wrap text-start", b.kind === "heading" ? "text-[22px] font-extrabold leading-tight text-[#1f3a5f]" : "text-[15px] leading-relaxed");
        const words = b.text.split(/(\*\*[^*]+\*\*)/).map((part, k) => (part.startsWith("**") ? <b key={k}>{part.slice(2, -2)}</b> : part));
        return locked ? <div className={cls}>{words}</div> : <button type="button" aria-label={t("Edit {value1}", { value1: b.kind === "heading" ? "heading" : "text" })} className={cx(cls, "cursor-text rounded-sm")} onClick={open}>{words}</button>;
      })();
  if (hidden) return null;
  return (
    <div className={cx("group/b relative rounded-md", !locked && "hover:outline hover:outline-1 hover:outline-offset-4 hover:outline-[#155dfc]/40")}>
      {body}{tools}
      {adding && <span className="mt-2 flex flex-wrap gap-1">{(["heading", "text", "button", "divider"] as const).map((k) => (
        <button key={k} type="button" className="cursor-pointer rounded-full bg-[#f1f2f6] px-3 py-1 text-[12px] text-[#3b4054] hover:bg-[#e6e8ee]" onClick={() => { gtm.addBlock(i.id, k, n); setAdding(false); }}>{t("Add {k}", { k })}</button>))}</span>}
    </div>
  );
}

/** Delete an issue: a second click confirms; one scheduled in Mailchimp or Kit comes off their schedule first. */
function DeleteIssue({ i, onGone }: { i: Issue; onGone: (i: Issue) => void }) {
  const [sure, setSure] = useState(false); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const go = async () => {
    if (!sure) { setSure(true); return; }
    setBusy(true); setErr("");
    try {
      if (i.state === "scheduled" && i.pushed) await unscheduleLive(i.id);
      const kept = structuredClone({ ...i, state: i.state === "scheduled" ? "review" as const : i.state, pushed: undefined });
      gtm.deleteIssue(i.id); onGone(kept);
    } catch (e) { setErr((e as Error)?.message || t("Couldn't delete · try again")); setBusy(false); setSure(false); }
  };
  return (
    <>
      <div className="flex justify-end gap-1">
        {sure && !busy && <Primary label={t("Cancel")} variant="ghost" onClick={() => setSure(false)} />}
        <Primary busy={!!busy} label={busy ? t("Deleting…") : sure ? (i.state === "scheduled" ? t("Unschedule and delete") : t("Yes, delete it")) : t("Delete issue")} variant="ghost" disabled={busy} onClick={() => void go()} />
      </div>
      {err && <Warn>{tx(err)}</Warn>}
    </>
  );
}
