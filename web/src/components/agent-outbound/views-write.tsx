"use client";
import { t } from "@/lib/i18n";
// Campaign plan (review 1, a Ghost-style document), Drafts (review 2: one email at a time with checks and a queue rail;
// large = the sequence view with bulk Approve clean), Replies (intent, age clock, drafted answer) and Meetings (show
// rate, reminders, Did they show?). Sending, replies and reminders wait on "connect later".
import { RiAlertLine, RiArrowLeftSLine, RiArrowRightSLine, RiCheckLine, RiTimeLine } from "@remixicon/react";
import { useState } from "react";
import { PersonAvatar, RecipeEditor, runAction, useView } from "@/components/agent-ui/kit";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row, Warn, Skeleton } from "@/components/agent-frame/ui";
import type { Draft } from "@/contracts/outbound";
import { Act, Blank, CopyButton, downloadCsv, PanelTitle, PhoneNote, Primary, Status, Tabs } from "./ui";

/* ------------------------------------------------------------------ Campaign plan */

export function CampaignView({ variant }: { variant?: string; expanded?: boolean }) {
  const [ok, setOk] = useState(false);
  const plan = useView("outbound.campaignPlan").data;
  if (!plan) return <Skeleton rows={4} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Campaign plan")} right={ok ? undefined : <span className="flex flex-wrap items-center gap-2"><Act label="Ask Jordan to review" variant="ghost" done="Sent to Jordan · waiting for his review" /><Primary label={t("Approve the plan")} onClick={() => { setOk(true); void runAction("outbound.approveCampaignPlan", {}); }} /></span>} />
      {variant === "proof" && <Warn>{t("This framework needs a customer result. Add one, or pick another framework.")}</Warn>}
      {variant === "competitor" && <Warn>{t("The opening names Ironclad. Naming a competitor needs your yes.")}</Warn>}
      <RecipeEditor name={plan.summary.name} steps={plan.summary.steps} versions={plan.summary.versions} onSave={(steps) => { void runAction("outbound.saveCampaignPlan", { steps }); }}
        sample={["Anika Rao · Brightwell Health", "Dana Ruiz · Kestrel Logistics", "Elena Park · Northwind Freight", "Grace Liu · Summit Rail Partners", "Aisha Khan · Meridian Carriers"]} />
      {ok && <Done onUndo={() => setOk(false)}>{t("Approved · your AI writes 5 samples first")}</Done>}
    </div>
  );
}

/* ------------------------------------------------------------------ Drafts */

export function DraftsView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const [i, setI] = useState(variant === "red" ? 3 : 0);
  const [state, setState] = useState<Record<string, Draft["state"]>>({});
  const drafts = useView("outbound.drafts").data?.rows;
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Drafts")} /><Blank title={t("All caught up.")} line={t("New drafts from campaigns and plays land here for your review.")} state="done" /></div>;
  if (variant === "done") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Drafts · {campaign}", { campaign: "Carriers Q1" })} sub={t("198 approved · 7 held for fixes · downloaded Dec 6 10:40")} />
      <Warn>{t("Sending to Smartlead is coming soon. Your 198 approved emails wait here.")}</Warn>
      <Group title={t("Approved")}><Row label={t("198 emails")} sub={t("Leaving out 18 risky (catch-all)")} value={<Primary label={t("Download CSV")} variant="secondary" onClick={() => downloadCsv("carriers-q1-approved.csv", [["To", "Company", "Subject", "Body"], ...(drafts ?? []).map((x) => [x.to, x.company, x.subject, x.body])])} />} /></Group>
    </div>
  );
  if (!drafts) return <Skeleton rows={4} />;
  if (!drafts.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Drafts")} /><Blank title={t("No drafts yet.")} line={t("Drafts from campaigns and plays land here for your review.")} state="done" /></div>;
  const DRAFTS = drafts;
  const approveClean = () => { const ids = DRAFTS.filter((x) => (state[x.id] ?? x.state) !== "red").map((x) => x.id); setState({ ...state, ...Object.fromEntries(ids.map((id) => [id, "approved" as const])) }); void runAction("outbound.approveDrafts", { ids }); };
  if (expanded) return <Sequence drafts={drafts} state={state} setState={setState} />;
  const d = DRAFTS[i]!;
  const st = state[d.id] ?? (variant === "ai" ? "ai" : variant === "writing" ? "writing" : d.state);
  const red = st === "red";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Drafts · {campaign}", { campaign: "Carriers Q1" })} sub={<span className="tabular-nums">{variant === "samples" ? t("{value} of 5 samples · check them, then write the rest", { value: Math.min(i + 1, 5) }) : t("{value} of 198 · 7 held for fixes", { value: i + 1 })}</span>} right={
        <span className="flex flex-wrap items-center gap-1">
          {st !== "approved" && st !== "skipped" && <><Primary label={t("Skip")} variant="secondary" onClick={() => setState({ ...state, [d.id]: "skipped" })} /><Primary label={t("Approve")} disabled={red || st === "ai" || st === "writing"} title={red ? t("Fix the red checks first") : undefined} onClick={() => { setState({ ...state, [d.id]: "approved" }); setI(Math.min(DRAFTS.length - 1, i + 1)); }} /></>}
          <button type="button" aria-label={t("Previous draft")} onClick={() => setI(Math.max(0, i - 1))} className="flex size-10 cursor-pointer items-center justify-center rounded-full hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-5" aria-hidden /></button>
          <button type="button" aria-label={t("Next draft")} onClick={() => setI(Math.min(DRAFTS.length - 1, i + 1))} className="flex size-10 cursor-pointer items-center justify-center rounded-full hover:bg-background-secondary-hover"><RiArrowRightSLine className="size-5" aria-hidden /></button>
        </span>
      } />
      <Group>
        <Row label={t("To")} value={<span className="text-body-regular">{d.to} · {d.company}</span>} />
        <Row label={t("When approved")} sub={t("Sending to Smartlead is coming soon")} value={<span className="text-body-regular">{t("Download as CSV · or your Instantly key")}</span>} />
        <Row label={t("Campaign")} value={<span className="text-body-regular">{t("{campaign} · variant A", { campaign: "Carriers Q1" })}</span>} />
      </Group>
      <div className="rounded-2xl bg-background-primary-default px-4 py-4">
        {st === "ai" ? <Line>{t("Waiting for your AI. Connect Claude or ChatGPT to write 198 drafts.")}</Line> : st === "writing" ? <Line>{t("Writing draft…")}</Line> : (
          <>
            <input aria-label={t("Subject")} defaultValue={d.subject} className="w-full bg-transparent text-headline-medium text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
            <textarea aria-label={t("Body")} defaultValue={red && d.checks[0]?.startsWith("1 blank") ? d.body.replace("Kestrel cut review time by 41% in their first quarter.", "[NEED: customer result]") : d.body} className="mt-3 min-h-64 w-full resize-y bg-transparent text-[16px] leading-7 text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
          </>
        )}
      </div>
      {st !== "ai" && st !== "writing" && <><Group title={t("Checks")} action={red ? <span className="text-body-2-regular text-text-secondary">{t("{value1} to fix", { value1: d.checks.length })}</span> : <span className="text-body-2-regular text-text-tertiary">{t("All pass")}</span>}>
        {red ? d.checks.map((c) => <Row key={c} icon={RiAlertLine} label={c} />) : <Row icon={RiCheckLine} label={t("No blanks · links work · no spam words · not too similar")} />}
        <Row label={t("Follow-up")} sub={t("After 3 days: “Worth a look, or should I close this?”")} />
      </Group>
      <Group title={t("What it used")}><Row label={t("Offer")} sub={t("Cut carrier contract review from a week to a day")} /><Row label={t("Proof")} sub="Kestrel Logistics · review time down 41%" /><Row label={t("Facts")} sub={d.first} /></Group></>}
      {red && <p className="text-body-2-regular text-text-secondary">{t("Fix the red checks in the draft first: {value1}.", { value1: d.checks[0] })}</p>}
      {st === "approved" ? <Done onUndo={() => setState({ ...state, [d.id]: "ready" })}>{t("Approved")}</Done> : st === "skipped" ? <Done onUndo={() => setState({ ...state, [d.id]: "ready" })}>{t("Skipped {value1}", { value1: d.to })}</Done> : (
        <div><Primary label={t("Approve all clean · 191")} variant="ghost" onClick={approveClean} /></div>
      )}
    </div>
  );
}

function Sequence({ drafts: DRAFTS, state, setState }: { drafts: Draft[]; state: Record<string, Draft["state"]>; setState: (s: Record<string, Draft["state"]>) => void }) {
  const [sel, setSel] = useState<Set<string>>(new Set());
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Drafts · {campaign}", { campaign: "Carriers Q1" })} sub={t("198 drafts · 7 held for fixes · Review 2 of 2")} />
      <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2">
        <span className="text-body-2-medium text-text-primary tabular-nums">{sel.size ? t("{size} selected", { size: sel.size }) : t("198 drafts")}</span>
        <span className="ms-auto flex flex-wrap items-center gap-2"><Primary label={t("Skip selected")} variant="ghost" disabled={!sel.size} title={!sel.size ? t("Select drafts first") : undefined} onClick={() => { setState({ ...state, ...Object.fromEntries([...sel].map((id) => [id, "skipped" as const])) }); setSel(new Set()); }} /><Primary label={t("Approve all clean · 191")} onClick={() => { const ids = DRAFTS.filter((x) => (state[x.id] ?? x.state) !== "red").map((x) => x.id); setState({ ...state, ...Object.fromEntries(ids.map((id) => [id, "approved" as const])) }); void runAction("outbound.approveDrafts", { ids }); }} /></span>
      </div>
      <div className="@container flex flex-col divide-y divide-border-table rounded-2xl bg-background-primary-default lg:hidden">
        {DRAFTS.map((d) => { const st = state[d.id] ?? d.state; return (
          <div key={d.id} className="flex flex-col gap-2 px-3 py-3">
            <span className="flex items-center gap-2"><PersonAvatar name={d.to} size="sm" /><span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{d.to}</span><span className="truncate text-body-2-regular text-text-tertiary">{d.subject} · {d.company}</span></span></span>
            <span className="flex items-center gap-2">{st === "red" ? <Status tone="red" size="sm">{t("{value1} to fix", { value1: d.checks.length })}</Status> : st === "approved" ? <Status tone="good" size="sm">{t("Approved")}</Status> : <Status size="sm">{t("Pass")}</Status>}<span className="ms-auto">{st !== "approved" && st !== "red" && <button type="button" onClick={() => setState({ ...state, [d.id]: "approved" })} className="h-11 cursor-pointer rounded-xl bg-accent-500/12 px-4 text-body-2-medium text-accent-600">{t("Approve")}</button>}</span></span>
          </div>
        ); })}
      </div>
      <div className="hidden overflow-x-auto rounded-2xl bg-background-primary-default shadow-xs ring-1 ring-inset ring-black/5 lg:block">
        <table className="w-full min-w-[760px] border-separate border-spacing-0 text-body-2-regular">
          <thead><tr className="text-start text-text-tertiary">{["", t("Person"), t("Subject"), t("First line"), t("Checks"), ""].map((h, k) => <th key={k} className="border-b border-border-table px-3 py-2 text-start font-normal">{h}</th>)}</tr></thead>
          <tbody>
            {DRAFTS.map((d) => { const st = state[d.id] ?? d.state; return (
              <tr key={d.id} className="hover:bg-background-secondary-hover/40">
                <td className="w-10 border-b border-border-table px-3"><Checkbox slot={null} aria-label={t("Select {to}", { to: d.to })} isSelected={sel.has(d.id)} onChange={(v) => { const n = new Set(sel); if (v) n.add(d.id); else n.delete(d.id); setSel(n); }} /></td>
                <td className="border-b border-border-table px-3 py-2.5"><span className="flex items-center gap-2"><PersonAvatar name={d.to} size="xs" /><span className="flex flex-col"><span className="text-text-primary">{d.to}</span><span className="text-text-tertiary">{d.company}</span></span></span></td>
                <td className="border-b border-border-table px-3 text-text-primary">{d.subject}</td>
                <td className="max-w-[320px] truncate border-b border-border-table px-3 text-text-secondary">{d.first}</td>
                <td className="border-b border-border-table px-3">{st === "red" ? <Status tone="red" size="sm">{t("{value1} to fix", { value1: d.checks.length })}</Status> : st === "approved" ? <Status tone="good" size="sm">{t("Approved")}</Status> : <Status size="sm">{t("Pass")}</Status>}</td>
                <td className="border-b border-border-table px-3 text-end">{st !== "approved" && st !== "red" && <button type="button" onClick={() => setState({ ...state, [d.id]: "approved" })} className="min-h-9 cursor-pointer rounded-lg px-2 text-body-2-medium text-accent-600 hover:bg-accent-500/8">{t("Approve")}</button>}</td>
              </tr>
            ); })}
          </tbody>
        </table>
      </div>
      <PhoneNote what={t("review 198 drafts as a table")} />
    </div>
  );
}

/* ------------------------------------------------------------------ Replies */

export function RepliesView({ variant }: { variant?: string }) {
  const [tab, setTab] = useState("answer");
  const [open, setOpen] = useState(variant === "list" || variant === "huge" ? -1 : variant === "wrong" ? 2 : 0);
  const [sent, setSent] = useState(false);
  const [later, setLater] = useState<string | null>(null);
  const replies = useView("outbound.replies", variant === "huge" ? { variant } : undefined).data;
  if (variant === "cl") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Replies")} />
      <Blank title={t("Replies arrive once your sending tool is connected.")} line={t("Sending is coming soon. Instantly users can paste their own key now (Drafts › Use my Instantly key).")} state="waiting" />
    </div>
  );
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Replies")} /><Blank title={t("No replies to answer.")} line={t("Snoozed and closed replies stay in their tabs.")} state="done" /></div>;
  if (!replies) return <Skeleton rows={4} />;
  const REPLIES = replies.rows;
  const r = REPLIES[open] ?? REPLIES[0]!;
  const tabRows = tab === "snoozed" ? REPLIES.filter((x) => x.intent === "Not now") : tab === "closed" ? REPLIES.filter((x) => x.intent === "Out of office" || x.intent === "No") : tab === "answered" ? [] : REPLIES.filter((x) => !["Not now", "Out of office", "No"].includes(x.intent));
  const huge = variant === "huge";
  const rows = huge ? replies.summary.huge ?? [] : tabRows;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Replies")} sub={huge ? t("200 to answer · oldest first · showing 24") : "3 to answer · 1 is Jordan's · reply clock: oldest 7 min"} />
      <Tabs items={[["answer", huge ? t("To answer · 200") : t("To answer · 3")], ["snoozed", t("Snoozed · 1")], ["answered", t("Answered · 12")], ["closed", t("Closed · 1")]]} value={tab} onChange={setTab} />
      {open < 0 ? (
        <Group>
          {rows.length === 0 /* not-a-count: empty tab */ ? <Row label={t("Answered replies from the last 30 days show here")} /> : rows.map((x, k) => (
            <Row key={x.id} onClick={() => setOpen(huge ? k % 3 : REPLIES.indexOf(x))} label={<span className="flex items-center gap-2"><PersonAvatar name={x.name} size="xs" />{x.name} · {x.company}</span>} sub={x.owner ? t("{value1} · Jordan's", { value1: x.intent }) : x.intent}
              value={<span className={cx("flex items-center gap-1 text-body-2-regular tabular-nums", "text-text-tertiary")}><RiTimeLine className="size-3.5" aria-hidden />{x.age}</span>} />
          ))}
        </Group>
      ) : (
        <>
          <button type="button" onClick={() => setOpen(-1)} className="flex min-h-11 items-center gap-1 self-start text-body-2-medium text-accent-600 hover:underline lg:min-h-0"><RiArrowLeftSLine className="size-4" aria-hidden />{t("All replies")}</button>
          <Group>
            <Row label={<span className="flex items-center gap-2"><PersonAvatar name={r.name} size="xs" />{r.name} · {r.company}</span>} value={<span className={cx("flex items-center gap-1 text-body-2-regular tabular-nums", "text-text-tertiary")}><RiTimeLine className="size-3.5" aria-hidden />{t("waiting")} {r.age}</span>} />
            <Row label={t("Reply clock")} value={<span className="tabular-nums">{r.age}</span>} sub={r.late ? t("Past 5 min · hot replies answered within 5 min book more meetings") : t("Answer within 5 min · you get an alert (profile › Tell me when)")} />
            <Row label={t("Intent")} value={<Status tone={r.intent === "Interested" ? "good" : "neutral"} size="sm">{variant === "intent" ? t("Not now · snoozed to Mar 2") : r.intent}</Status>} />
            {r.owner && <Row label={t("Owner")} value={<span className="text-body-regular">Jordan Lee</span>} />}
          </Group>
          <div className="rounded-2xl bg-background-secondary-default px-4 py-3 text-body-regular text-text-primary">{r.text}</div>
          {variant === "ai" ? (
            <div className="rounded-2xl bg-background-primary-default px-4 py-3">
              <p className="pb-2 text-body-2-regular text-text-tertiary">{t("Write your own answer, or connect your AI to draft one.")}</p>
              <textarea aria-label={t("Your answer")} placeholder={t("Write your answer")} className="min-h-28 w-full resize-y bg-transparent text-[16px] leading-7 text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
            </div>
          ) : (
            <div className="rounded-2xl bg-background-primary-default px-4 py-3">
              <p className="pb-2 text-body-2-regular text-text-tertiary">{t("To {value1} · from sarah@fernway-mail.com · same thread", { value1: variant === "wrong" ? t("Ana Gomez · cc Victor Hale") : r.name })}</p>
              <textarea aria-label={t("Your answer")} defaultValue={r.draft} className="min-h-36 w-full resize-y bg-transparent text-[16px] leading-7 text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
            </div>
          )}
          {variant === "fail" && <Warn>{t("Smartlead didn't send: mailbox paused. Resume the mailbox, then send again.")}</Warn>}
          {later ? <Done onUndo={() => setLater(null)}>{later}</Done> : sent ? <Done onUndo={() => setSent(false)}>{t("Sent to {value1} from sarah@fernway-mail.com", { value1: r.name.split(" ")[0] })}</Done> : (
            <div className="flex flex-wrap items-center gap-2">
              <Primary label={variant === "fail" ? t("Resume mailbox") : t("Send")} onClick={() => setSent(true)} />
              <Primary label={t("Snooze")} variant="secondary" onClick={() => setLater("Snoozed till tomorrow 9:00")} /><Primary label={t("Close")} variant="ghost" onClick={() => setLater("Closed · no answer sent")} />
            </div>
          )}
        </>
      )}
    </div>
  );
}

/* ------------------------------------------------------------------ Meetings */

export function MeetingsView({ variant }: { variant?: string }) {
  const [res, setRes] = useState<Record<string, string>>({});
  const MEETINGS = useView("outbound.meetings").data;
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Meetings")} /><Blank title={t("No meetings yet.")} line={t("Bookings from Calendly or Cal.com land here, or tell me about one you booked.")} /></div>;
  if (!MEETINGS) return <Skeleton rows={4} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Meetings")} sub={variant === "low" ? t("Show rate 48% · aim for 70–80%") : t("Show rate {rate} · aim for 70–80%", { rate: MEETINGS.summary.rate })} />
      {variant === "noconn" && (
        <Group title={t("Connect your calendar to count meetings")}>
          <Row label={t("Calendly or Cal.com webhook")} sub={t("Paste it in Calendly › Integrations › Webhooks")} value={<CopyButton variant="primary" label={t("Copy the Calendly webhook")} text="https://in.example.com/m/fw-calendly-5d1r" />} />
        </Group>
      )}
      <Group title={t("Upcoming")}>
        {MEETINGS.rows.map((m) => <Row key={m.id} label={<span className="flex items-center gap-2"><PersonAvatar name={m.who} size="xs" />{m.who} · {m.company}</span>} sub={`${m.when} · ${m.via} · ${m.reminders}`} value={<span className="text-body-2-regular text-text-tertiary">{m.owner}</span>} />)}
      </Group>
      <Group title={t("Past")}>
        {MEETINGS.summary.past.map((m) => <Row key={m.id} label={`${m.who} · ${m.company}`} sub={m.when} value={<Status tone={m.result === "Showed" ? "good" : m.result === "No-show" ? "amber" : "neutral"} size="sm">{m.result}</Status>} />)}
        <Row label="Anika Rao · Brightwell Health" sub={t("Thu Dec 11 · Did they show?")} value={res.p ? <Status tone="good" size="sm">{res.p}</Status> : <span className="flex gap-1"><Primary label={t("Showed")} variant="secondary" onClick={() => setRes({ p: "Showed" })} /><Primary label={t("No-show")} variant="ghost" onClick={() => setRes({ p: "No-show" })} /></span>} />
      </Group>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Reminders go from your mailbox once sending is connected: confirm, 24 h, 4 h, 1 h, 10 min.")}</p>
    </div>
  );
}
