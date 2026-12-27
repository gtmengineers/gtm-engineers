"use client";
// One issue. Review 1: pick what goes in (the plan). Review 2: a checklist (To · From · Subject · Send time ·
// Content), each row turning green, the editor (Header / Body / Footer blocks), preview and test, then Approve and
// schedule, which puts it in the customer's own tool.
import Link from "next/link";
import { useParams } from "next/navigation";
import { useState } from "react";
import { AgentPage, AttachedCreative, ClaudeGate, STATE_TAG } from "@/components/gtm-ui";
import { Empty, Glyph, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { atLabel, gtm, useGtm, type Issue, fromLabel } from "@/lib/gtm";
import { issueDay, issueTime, planItems, planPicks } from "@/lib/gtm/issue";
import { issueWriting, liveWriteIssue } from "@/lib/gtm/livewrite";
import { fmtClock } from "@/lib/dates";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { UsedFacts } from "@/components/used-facts";
import { copyHtml, downloadHtml, pushLive, testLive, unscheduleLive, useNlAudiences, useNlSync } from "@/lib/gtm/nlsend";

const nlDate = (d: string) => new Date(d).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });
function IssueState({ s }: { s: string }) {
  const copy = useGtm().newsletter.tool?.key === "copy";  // copy and paste: approved here, nothing scheduled
  const [label, tone] = s === "scheduled" && copy ? ["Approved", "good"] : STATE_TAG[s] ?? [s, "mute"];
  return <Status tone={tone as "good" | "warn" | "acc" | "mute"}>{s === "plan" ? "Needs you" : label}</Status>;
}

export default function IssuePage() {
  const g = useGtm(); const { id } = useParams<{ id: string }>(); const i = g.newsletter.issues.find((x) => x.id === id); useNlSync();
  const [gone, setGone] = useState<Issue | null>(null);
  if (!i && gone) return <AgentPage agent="newsletter"><Empty icon="mail" title={`Issue #${gone.no} deleted`} action={<span className="row"><button className="btn" onClick={() => { gtm.restoreIssue(gone); setGone(null); }}>Undo</button><Link className="btn ghost" href="/newsletter/issues">Issues</Link></span>} /></AgentPage>;
  if (!i) return <AgentPage agent="newsletter"><Empty icon="mail" title="Issue not found" action={<Link className="btn" href="/newsletter/issues">Issues</Link>} /></AgentPage>;
  return (
    <AgentPage agent="newsletter">
      <PageHeader back={["/newsletter/issues", "Issues"]} title={i.subject ? `#${i.no} ${i.subject}` : `Issue #${i.no}`}
        sub={[i.sendAt ? `${nlDate(i.sendAt)}, ${fmtClock(issueTime(i, g.newsletter))}` : "No send day yet", g.newsletter.tool?.name, i.to.count ? `${i.to.count.toLocaleString("en-US")} people` : ""].filter(Boolean).join(" · ")}
        actions={<span className="row"><IssueState s={i.state} />{i.state !== "sent" && <DeleteIssue i={i} onGone={setGone} />}</span>} />
      {i.state === "plan" && <Plan i={i} />}
      {(i.state === "writing" || i.state === "waiting_claude") && <Writing i={i} />}
      {(i.state === "review" || i.state === "scheduled") && <Checklist i={i} />}
      {i.state === "sent" && <List><Row icon={<Glyph icon="check2" tint="var(--ok)" />} title={i.to.count ? `Sent to ${i.to.count.toLocaleString("en-US")} people` : "Sent"} meta={nlDate(i.sendAt)} right={<Link className="btn small" href={`/newsletter/reports?i=${i.id}`}>View report</Link>} /></List>}
      {i.log.length > 0 && (
        <Section title="History">
          <List>{i.log.slice(0, 8).map((l, k) => <Row key={k} title={l.text} right={<span className="small dim">{atLabel(l.at)}</span>} />)}</List>
        </Section>
      )}
    </AgentPage>
  );
}

/** Writing, or waiting: live, the customer's AI writes the issue on the server. A failed or interrupted
 *  write shows why and one button to try again; with no AI connected, the gate says to connect one. */
function Writing({ i }: { i: Issue }) {
  const s = useStore(); const running = issueWriting(i.id);
  if (running || (i.state === "writing" && !isLive())) return <div className="row small dim"><span className="spin" />Your AI is writing the issue and 3 subject lines · usually 1 to 3 minutes · you can leave this page</div>;
  if (isLive() && s.connections.claude) return <div className="nudge"><span className="ai">✦</span><div className="spread" style={{ gap: 12 }}><span className="small">{i.state === "writing" ? "Writing stopped before it finished." : i.log[0]?.text ?? "Not written yet."}</span><button className="btn small" onClick={() => void liveWriteIssue(i.id)}>Write the issue</button></div></div>;
  return <ClaudeGate what="This issue is" />;
}

function Plan({ i }: { i: Issue }) {
  const g = useGtm(); const [t, setT] = useState(""); const on = g.newsletter.ideas.filter((x) => x.on);
  const own = planItems(i); const planned = own.length > 0; const picks = planPicks(g, i); const plain = (x: string) => x.replace(/^(Lead|Item)\s*:\s*/i, "");
  const add = () => { const x = t.trim(); if (!x) return; if (planned) gtm.addPlanItem(i.id, x); else gtm.addNlIdea(x); setT(""); };
  return (
    <Section title={<span title={`${g.newsletter.sections}. The first ticked item leads.`}>What goes in <span className="dim" style={{ fontWeight: 400 }}>{picks.length}</span></span>}
      action={<button className="btn primary" disabled={!picks.length} onClick={() => gtm.approveIssuePlan(i.id)}>Approve {picks.length} item{picks.length === 1 ? "" : "s"}</button>}>
      <ClaudeGate what="Issues are" />
      <List>
        {own.map((x, n) => (
          <div className="lrow" key={`${n}:${x}`}>
            {n === 0 && <span className="tag acc">Lead</span>}
            <textarea aria-label={`Item ${n + 1}`} className="input grow" rows={Math.min(8, x.split("\n").length + Math.floor(x.length / 90))} defaultValue={plain(x)} onBlur={(e) => { if (e.target.value !== plain(x)) gtm.editPlanItem(i.id, n, e.target.value); }} />
            <span className="lright">{n > 0 && <button className="btn small ghost" onClick={() => gtm.leadPlanItem(i.id, n)}>Make it the lead</button>}<button className="btn small ghost" onClick={() => gtm.editPlanItem(i.id, n, "")}>Remove</button></span>
          </div>
        ))}
        {planned && g.newsletter.ideas.filter((x) => !own.includes(x.text)).map((x) => (
          <Row key={x.id} icon={<Glyph icon="plus" tint="var(--n500)" />} title={plain(x.text)} meta={fromLabel(x.from)} right={<button className="btn small" onClick={() => gtm.addPlanItem(i.id, x.text)}>Add to this issue</button>} />
        ))}
        {!planned && g.newsletter.ideas.map((x) => (
          <Row key={x.id} onClick={() => gtm.toggleIdea(x.id)} muted={!x.on} icon={<input type="checkbox" checked={x.on} readOnly />}
            title={<>{on[0]?.id === x.id && <span className="tag acc" style={{ marginRight: 8 }}>Lead</span>}{x.text.replace(/^(Lead|Item)\s*:\s*/i, "")}</>}
            right={<span className="small dim" title="Where the idea came from">{fromLabel(x.from)}</span>} />
        ))}
        <div className="lrow">
          <span className="lic"><Glyph icon="plus" tint="var(--n500)" /></span>
          <input aria-label="Add something: “We launched approval workflows”" className="input grow" placeholder="Add something: “We launched approval workflows”" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); }} />
          <span className="lright"><button className="btn small" disabled={!t.trim()} onClick={add}>Add</button></span>
        </div>
        <div className="lrow"><input aria-label="Call to action" className="input grow" placeholder="Call to action: what readers should do next, and its link" value={i.plan.cta} onChange={(e) => gtm.editIssueCta(i.id, e.target.value)} /></div>
      </List>
    </Section>
  );
}

function Checklist({ i }: { i: Issue }) {
  const g = useGtm(); const nl = g.newsletter; const [open, setOpen] = useState<string | null>("Content"); const [mobile, setMobile] = useState(false); const s = useStore(); const [test, setTest] = useState(isLive() ? (nl.fromEmail || "") : "ana@fernway.io");
  const red = i.flags.filter((f) => f.level === "red" && !f.done).length; const locked = i.state === "scheduled";
  // Live: Mailchimp or Kit really sends; any other tool is copy and paste. Only what the tool did is shown.
  const live = isLive(); const key = nl.tool?.key; const sender = live && (key === "mailchimp" || key === "kit"); const copy = live && !sender;
  const aud = useNlAudiences(); const segs = (aud?.segments ?? []).filter((x) => !x.listId || x.listId === nl.tool?.listId);
  const [busy, setBusy] = useState<"" | "test" | "push" | "unschedule">(""); const [err, setErr] = useState(""); const [copied, setCopied] = useState(false);
  const act = async (what: "test" | "push" | "unschedule", f: () => Promise<unknown>) => { setBusy(what); setErr(""); try { await f(); } catch (e) { setErr((e as Error)?.message || "That didn't work · try again"); } setBusy(""); };
  // Into their own Mailchimp or Kit: a second click says exactly what happens (it goes out on its own at the send time).
  const [sure, setSure] = useState(false);
  const approve = () => { if (sender && !sure) { setSure(true); return; } setSure(false); return sender ? act("push", () => pushLive(i.id)) : gtm.approveIssue(i.id); };
  const sureLabel = nl.draftOnly ? `Save as a draft in ${nl.tool?.name}` : `Yes, schedule: sends ${nlDate(i.sendAt)}, ${fmtClock(issueTime(i, nl))}${i.to.count ? ` to ${i.to.count.toLocaleString("en-US")} people` : ` to ${i.to.segment}`}`;
  const unsched = () => (live ? act("unschedule", () => unscheduleLive(i.id)) : gtm.unscheduleIssue(i.id));
  const lockedLabel = copy ? "Approved" : live ? (i.pushed?.state === "draft" ? `Draft in ${nl.tool?.name}` : `Scheduled in ${nl.tool?.name}`) : nl.draftOnly ? `Draft in ${nl.tool?.name}` : `Scheduled in ${nl.tool?.name}`;
  const approveLabel = copy ? "Approve issue" : nl.draftOnly ? `Approve and save to ${nl.tool?.name}` : "Approve and schedule";
  const rows: [string, boolean, string][] = [
    ["To", live ? !!i.to.segment : i.to.count > 0, live ? `${i.to.segment}${i.to.count ? ` · ${i.to.count.toLocaleString("en-US")}` : ""}` : `${i.to.segment} · ${i.to.count.toLocaleString("en-US")}`],
    ["From", !!(i.from.email || nl.fromEmail), `${i.from.name || nl.fromName} · ${i.from.email || nl.fromEmail}`],
    ["Subject", !!i.subject && !!i.preview, i.subject || "Pick a subject line"],
    ["Send time", !!i.sendAt, i.sendAt ? `${nlDate(i.sendAt)}, ${fmtClock(issueTime(i, nl))}` : "Pick a day"],
    ["Content", red === 0, red ? `${red} to fix` : `${i.blocks.length} blocks · checks clear`],
  ];
  const ready = rows.every((r) => r[1]);
  return (
    <>
      <Section title="Checklist" action={locked
        ? <span className="row"><Status tone="good">{lockedLabel}</Status><button className="btn small" disabled={!!busy} onClick={unsched}>{busy === "unschedule" ? "Unscheduling…" : copy ? "Edit again" : "Unschedule"}</button></span>
        : <span className="row">{sure && !busy && <button className="btn ghost small" onClick={() => setSure(false)}>Cancel</button>}<button className="btn primary" disabled={!ready || !!busy || !!i.fixing} title={ready ? (sure ? `${nl.tool?.name} sends it on its own at that time; Unschedule stops it` : "") : "Every row needs a tick"} onClick={approve}>{busy === "push" ? `Putting it in ${nl.tool?.name}…` : sure ? sureLabel : approveLabel}</button></span>}>
        {err && <div className="nudge small" role="alert" style={{ marginBottom: 8 }}>{err}</div>}
        <List>
          {rows.map(([label, ok, sum]) => (
            <div key={label} className="lrow nl-ck">
              <div className="row" style={{ flexWrap: "nowrap", gap: 14, width: "100%" }}>
                <span className="lic"><span className={`ckdot ${ok ? "on" : ""}`}>{ok ? "✓" : ""}</span></span>
                <span className="lmain"><span className="ltitle">{label}</span><span className="lmeta">{sum}</span></span>
                {!locked && <span className="lright"><button className="btn small ghost" onClick={() => setOpen(open === label ? null : label)}>{open === label ? "Done" : "Edit"}</button></span>}
              </div>
              {open === label && !locked && <div className="nl-ckbd">
                {label === "To" && !live && <div className="chips">{["All subscribers", "Customers", "Not customers yet"].map((s) => <button key={s} className={i.to.segment === s ? "on" : ""} onClick={() => gtm.editIssue(i.id, { segment: s })}>{s}</button>)}</div>}
                {label === "To" && copy && <div className="small dim">Pick who gets it in {nl.tool?.name} when you paste it</div>}
                {label === "To" && sender && (aud === undefined ? <span className="small dim">Reading your segments…</span> : <div className="chips">
                  <button className={!i.segmentId ? "on" : ""} onClick={() => gtm.editIssue(i.id, { segment: nl.tool?.audience ?? "Your list", segmentId: "", count: nl.tool?.count ?? 0 })}>{nl.tool?.audience ?? "Your list"}{nl.tool?.count ? ` · ${nl.tool.count.toLocaleString("en-US")}` : ""}</button>
                  {segs.map((x) => <button key={x.id} className={i.segmentId === x.id ? "on" : ""} onClick={() => gtm.editIssue(i.id, { segment: x.name, segmentId: x.id, count: x.count ?? 0 })}>{x.name}{x.count !== null ? ` · ${x.count.toLocaleString("en-US")}` : ""}</button>)}
                </div>)}
                {label === "From" && <div className="small dim">Change it in <Link className="linkbtn" href="/newsletter/settings">Settings</Link></div>}
                {label === "Subject" && <div className="col" style={{ gap: 8 }}>
                  {i.subjectOptions.map((o, n) => <label key={n} className="nl-pick" style={{ cursor: "pointer" }}><input type="radio" checked={i.subject === o.subject} onChange={() => gtm.pickSubject(i.id, n)} /><span className="grow"><b className="small">{o.subject}</b><div className="small dim">{o.preview}</div></span><span className="small dim">{o.subject.length} chars</span></label>)}
                  <input aria-label="Subject" className="input" value={i.subject} onChange={(e) => gtm.editIssue(i.id, { subject: e.target.value })} /><input aria-label="Preview text" className="input" value={i.preview} placeholder="Preview text" onChange={(e) => gtm.editIssue(i.id, { preview: e.target.value })} />
                </div>}
                {label === "Send time" && <span className="row"><input aria-label="Send date" className="input" type="date" style={{ width: 200 }} value={issueDay(i)} onChange={(e) => gtm.editIssue(i.id, { sendAt: e.target.value })} /><input aria-label="Time" className="input" type="time" style={{ width: 130 }} value={issueTime(i, nl)} onChange={(e) => e.target.value && gtm.editIssue(i.id, { sendTime: e.target.value })} /></span>}
                {label === "Content" && <div className="col" style={{ gap: 6 }}>
                  {i.fixing && <div className="row small dim"><span className="spin" />Your AI: {i.fixing}</div>}
                  {i.flags.length === 0 && <span className="small dim">No checks</span>}
                  {i.flags.map((f) => <div key={f.id} className={`flag ${f.done ? "done" : f.level}`}><span title={f.fix}>{f.done ? "✓ " : f.level === "red" ? "Must fix · " : "Look at · "}{f.text}</span>{!f.done && <span className="row" style={{ gap: 4 }}><button className="btn small" disabled={!!i.fixing} onClick={() => gtm.fixIssueFlag(i.id, f.id, "claude")}>Ask AI to fix</button><button className="btn ghost small" onClick={() => gtm.fixIssueFlag(i.id, f.id, "ok")}>It's OK</button></span>}</div>)}
                </div>}
              </div>}
            </div>
          ))}
          {(!live || key === "mailchimp") && <div className="lrow">
            <span className="lic"><Glyph icon="send" tint="var(--n500)" /></span>
            <input aria-label="Emails, comma separated" className="input grow" style={{ maxWidth: 320 }} value={test} title="Emails, comma separated" onChange={(e) => setTest(e.target.value)} />
            <button className="btn small" disabled={!!busy || !test.trim()} onClick={() => { const to = test.split(",").map((x) => x.trim()).filter(Boolean); if (live) void act("test", () => testLive(i.id, to)); else gtm.sendTest(i.id, to); }}>{busy === "test" ? "Sending…" : "Send a test"}</button>
            {i.tested && <span className="small dim">Sent to {i.tested.join(", ")}</span>}
          </div>}
          {live && key === "kit" && <div className="lrow small dim"><span className="lic"><Glyph icon="send" tint="var(--n500)" /></span>Send a test from Kit once it&apos;s in as a draft</div>}
        </List>
      </Section>
      <Section title="Preview" action={<span className="row" style={{ gap: 8 }}>{live && <>
        <button className="btn small" onClick={async () => { setCopied(await copyHtml(i)); setTimeout(() => setCopied(false), 1800); }}>{copied ? "Copied" : "Copy HTML"}</button>
        <button className="btn small" onClick={() => downloadHtml(i)}>Download</button></>}<div className="chips"><button className={!mobile ? "on" : ""} onClick={() => setMobile(false)}>Desktop</button><button className={mobile ? "on" : ""} onClick={() => setMobile(true)}>Mobile</button></div></span>}>
        <div className="nlpaper">
          <div className="tiny dim" style={{ maxWidth: mobile ? 360 : 600, margin: "0 auto 8px" }}><b>{i.from.name || nl.fromName}</b> · {i.subject} — <span className="dim">{i.preview}</span></div>
          <div className="nlbody" style={{ maxWidth: mobile ? 360 : 600 }}>
            {i.blocks.map((b, n) => <Block key={b.id} i={i} b={b} n={n} locked={locked} />)}
            <div className="nlblock tiny dim" style={{ textAlign: "center", padding: "18px 28px", background: "#fafafa" }} title={`${nl.tool?.name} adds these; every newsletter tool requires them`}>{isLive() ? `${s.context?.company ?? g.creatives.brand?.logoText ?? "Your company"} · your address from ${nl.tool?.name ?? "your newsletter tool"}` : "Fernway · 548 Market St, San Francisco"} · <u>Unsubscribe</u> · <u>Update preferences</u></div>
          </div>
          {i.facts && <div style={{ maxWidth: mobile ? 360 : 600, margin: "8px auto 0" }}><UsedFacts ids={i.facts} /></div>}
        </div>
      </Section>
    </>
  );
}

function Block({ i, b, n, locked }: { i: Issue; b: Issue["blocks"][number]; n: number; locked: boolean }) {
  const [edit, setEdit] = useState(false); const [t, setT] = useState(b.text);
  const tools = !locked && <div className="tools"><button className="btn small" onClick={() => gtm.moveBlock(i.id, n, -1)}>↑</button><button className="btn small" onClick={() => gtm.moveBlock(i.id, n, 1)}>↓</button><select className="btn small" aria-label="Add a block" value="" onChange={(e) => { if (e.target.value) gtm.addBlock(i.id, e.target.value as "text", n); }}><option value="">+ Add below</option><option value="heading">Heading</option><option value="text">Text</option><option value="button">Button</option><option value="divider">Divider</option></select><button className="btn small" onClick={() => gtm.removeBlock(i.id, b.id)}>✕</button></div>;
  if (b.kind === "image") return <div className="nlblock" style={{ padding: 0 }}>{b.creativeId ? <AttachedCreative id={b.creativeId} width={600} /> : <div className="imgph">Image</div>}{tools}</div>;
  if (b.kind === "divider") return <div className="nlblock"><hr style={{ border: 0, borderTop: "1px solid #e5e5e5" }} />{tools}</div>;
  if (b.kind === "button") return <div className="nlblock" style={{ textAlign: "center", padding: "14px 28px" }}>{edit ? <input aria-label="Text" className="input" value={t} onChange={(e) => setT(e.target.value)} onBlur={() => { gtm.editBlock(i.id, b.id, t); setEdit(false); }} autoFocus /> : <span className="nlbtn" onClick={() => !locked && setEdit(true)}>{b.text}</span>}<div className="tiny dim">{b.href}</div>{tools}</div>;
  const style = b.kind === "heading" ? { fontSize: 24, fontWeight: 800, color: "#1F3A5F", lineHeight: 1.2 } : { fontSize: 15, lineHeight: 1.6 };
  return (
    <div className="nlblock">
      {edit ? <textarea aria-label="Text" className="input" rows={b.kind === "heading" ? 2 : 6} value={t} onChange={(e) => setT(e.target.value)} onBlur={() => { gtm.editBlock(i.id, b.id, t); setEdit(false); }} autoFocus />
        : <div style={{ ...style, whiteSpace: "pre-wrap", cursor: locked ? "default" : "text" }} onClick={() => { if (!locked) { setT(b.text); setEdit(true); } }}>{b.text.split(/(\*\*[^*]+\*\*)/).map((part, k) => part.startsWith("**") ? <b key={k}>{part.slice(2, -2)}</b> : part)}</div>}
      {tools}
    </div>
  );
}

/** Delete an issue: a second click confirms; one scheduled in Mailchimp or Kit comes off their schedule first. */
function DeleteIssue({ i, onGone }: { i: Issue; onGone: (i: Issue) => void }) {
  const [sure, setSure] = useState(false); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const go = async () => {
    if (!sure) { setSure(true); return; }
    setBusy(true); setErr("");
    try { if (isLive() && i.state === "scheduled") await unscheduleLive(i.id); const copy = structuredClone({ ...i, state: i.state === "scheduled" ? "review" as const : i.state, pushed: undefined }); gtm.deleteIssue(i.id); onGone(copy); }
    catch (e) { setErr((e as Error)?.message || "Couldn't delete · try again"); setBusy(false); setSure(false); }
  };
  return <span className="row">{err && <span className="small dim" role="alert">{err}</span>}{sure && !busy && <button className="btn ghost small" onClick={() => setSure(false)}>Cancel</button>}
    <button className="btn small" disabled={busy} onClick={go}>{busy ? "Deleting…" : sure ? (i.state === "scheduled" ? "Unschedule and delete" : "Yes, delete") : "Delete issue"}</button></span>;
}
