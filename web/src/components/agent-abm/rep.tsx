"use client";
import { t, msg, tx } from "@/lib/i18n";

// The rep's pages (no login, Q10 A): what Marcus and Priya open from an email or Slack. Agree the target accounts,
// take or decline a hand-off, connect a mailbox once, approve his own emails, confirm a gift address. Links are many-use
// until answered (scanner-safe, lesson A1) and expire after 14 days.
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { AgentAvatar, Logo } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row } from "@/components/agent-frame/ui";
import { Primary } from "./ui";
import { useThemeParam } from "@/components/agent-frame/url";
import { useAccounts } from "./use-abm";

function Shell({ title, sub, children }: { title: string; sub?: string; children: React.ReactNode }) {
  return (
    <div className="gtm-agent min-h-dvh w-full bg-background-full px-4 py-8">
      <div className="mx-auto flex w-full max-w-[640px] flex-col gap-5">
        <div className="flex items-center gap-2"><AgentAvatar tint="blue" size="sm" /><span className="text-body-medium text-text-secondary">{"Fernway · ABM"}</span></div>
        <div className="flex flex-col gap-1"><h1 className="text-title-3-semibold text-text-primary">{title}</h1>{sub && <p className="text-body-regular text-text-secondary">{sub}</p>}</div>
        {children}
        <p className="text-body-2-regular text-text-tertiary">{t("You don't need to log in. This link works until you answer, for 14 days.")}</p>
      </div>
    </div>
  );
}

const REASONS = [msg("Lost recently"), msg("Wrong fit"), msg("Already talking"), msg("Other")];
function Agree({ sent }: { sent?: boolean }) {
  const mine = useAccounts().rows.filter((a) => a.owner === "Marcus").slice(0, 11);
  const [ans, setAns] = useState<Record<string, string>>(sent ? Object.fromEntries(mine.map((a, i) => [a.id, i === 3 ? "Drop · Lost recently" : "Agree"])) : {});
  const [done, setDone] = useState(!!sent);
  const [noting, setNoting] = useState<string | null>(null);
  const [note, setNote] = useState("");
  return (
    <Shell title={"Agree Fernway's target accounts for Q1"} sub={"Sarah asked you to agree the 11 accounts you'd own. Agree, drop with a reason, or comment."}>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {mine.map((a) => (
          <div key={a.id} className="flex flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 items-center gap-2.5"><Logo name={a.name} /><span className="flex min-w-0 flex-col"><span className="text-body-medium text-text-primary">{a.name}</span><span className="text-body-2-regular text-text-tertiary">{t("Tier {tier} · {value}", { tier: a.tier, value: a.why ?? a.size })}</span></span></span>
            {ans[a.id] ? <span className={cx("text-body-2-regular", ans[a.id]!.startsWith("Drop") ? "text-text-secondary" : "text-text-secondary")}>{ans[a.id]}</span> : done ? null : (
              <span className="flex flex-wrap gap-1">
                <Primary label={t("Agree")} variant="secondary" onClick={() => setAns({ ...ans, [a.id]: "Agree" })} />
                <select aria-label={t("Drop {name}: reason", { name: a.name })} defaultValue="" onChange={(e) => e.target.value && setAns({ ...ans, [a.id]: `Drop · ${e.target.value}` })} className="h-11 rounded-lg bg-transparent px-2 text-body-medium text-text-secondary hover:bg-background-secondary-hover lg:h-8"><option value="" disabled>{t("Drop…")}</option>{REASONS.map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select>
                <Primary label={t("Comment")} variant="ghost" onClick={() => { setNoting(a.id); setNote(""); }} />
              </span>
            )}
            {noting === a.id && !ans[a.id] && (
              <span className="flex w-full gap-1 sm:w-auto">
                <input aria-label={t("Comment on {name}", { name: a.name })} autoFocus value={note} onChange={(e) => setNote(e.target.value)} placeholder={t("Your comment")} className="h-11 min-w-0 flex-1 rounded-lg bg-background-primary-default px-2 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-8" />
                <Primary label={t("Save comment")} variant="secondary" disabled={!note.trim()} onClick={() => { setAns({ ...ans, [a.id]: `Comment · ${note.trim()}` }); setNoting(null); }} />
              </span>
            )}
          </div>
        ))}
      </div>
      {done ? <Done>{"Sent your answers to Sarah · 10 agreed, 1 dropped"}</Done> : <div><Primary label={t("Send my answers")} disabled={!Object.keys(ans).length} title={!Object.keys(ans).length ? t("Answer at least one account") : undefined} onClick={() => setDone(true)} /></div>}
    </Shell>
  );
}

function Handoff({ mode }: { mode: "ask" | "notnow" | "taken" }) {
  const [st, setSt] = useState(mode);
  const [reason, setReason] = useState("Budget");
  return (
    <Shell title={"Brightwell is ready for you"} sub={"From Sarah (marketing) · Sales ready since Dec 5"}>
      <Group title={t("Why now")}><Row label={"New CFO, Elena Ortiz, started Nov 30"} sub="LinkedIn" /><Row label={t("3 of 5 buying group engaged in 14 days")} sub={t("Score 74 · Sales ready at 70")} /><Row label={"Someone at Brightwell visited pricing twice"} sub={t("HubSpot tracking · Dec 4")} /></Group>
      <Group title={t("Who")}><Row label={"Elena Ortiz, CFO"} sub={"Opened the Brightwell page Dec 5"} /><Row label={"Owen Hart, Director of Legal Ops (champion)"} sub={t("Clicked an email Dec 3")} /><Row label={"Jo Rivera, Head of Legal Ops"} sub={t("Replied to you Nov 28")} /></Group>
      <Group title={t("What to say")}><Row label={t("Lead with the two new hospitals")} sub={"One review flow for both sites · renewals found for them · Pellam went from 9 days to 3"} /></Group>
      {st === "taken" ? <Done>{"You took Brightwell · marketing switches to deal support when a deal opens"}</Done>
        : st === "notnow" ? (
          <div className="flex flex-col gap-3 rounded-2xl bg-background-primary-default p-4">
            <p className="text-body-medium text-text-primary">{t("Not now: why?")}</p>
            <div className="flex flex-wrap gap-2">{["Budget", "Timing", "Wrong person", "Already talking", "Other"].map((r) => <button key={r} type="button" onClick={() => setReason(r)} className={cx("min-h-11 cursor-pointer rounded-full border px-3.5 text-body-medium lg:min-h-9", reason === r ? "border-border-button-default bg-background-secondary-hover text-text-primary" : "border-separator-border text-text-primary")}>{r}</button>)}</div>
            <textarea aria-label={t("Note")} defaultValue="Budget freeze till Q2." className="min-h-20 rounded-xl bg-background-secondary-default p-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-border-focus-ring" />
            <Line>{"Sarah decides whether to keep marketing or pause Brightwell. Nothing personal goes out meanwhile."}</Line>
            <div><Primary label={t("Send Not now")} onClick={() => setSt("taken")} /></div>
          </div>
        ) : <div className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Take it")} onClick={() => setSt("taken")} /><Primary label={t("Not now")} variant="secondary" onClick={() => setSt("notnow")} /></div>}
    </Shell>
  );
}

function Mailbox() {
  const [st, setSt] = useState(false);
  return (
    <Shell title={t("Connect your mailbox once")} sub={"Sarah wants to send 4 emails to Brightwell's buying group from your address. You approve or Sarah approves, as your team set it."}>
      <Group><Row label={t("Gmail")} sub={t("Sign in with Google · send only, we never read your inbox")} /><Row label={t("Outlook")} sub={t("Sign in with Microsoft")} /></Group>
      {st ? <Done>{t("Connected marcus@fernway.io · the 4 emails can go now")}</Done> : <div className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Connect Gmail")} onClick={() => setSt(true)} /><Primary label={t("Connect Outlook")} variant="secondary" onClick={() => setSt(true)} /></div>}
    </Shell>
  );
}

function Emails() {
  const [st, setSt] = useState(false);
  const [editing, setEditing] = useState(false);
  const [saved, setSaved] = useState(false);
  return (
    <Shell title={"Approve your 4 emails to Brightwell"} sub={"Written by Sarah's AI from your hand-off. They go from marcus@fernway.io."}>
      {[["Elena Ortiz · CFO", "Cost per contract at two new hospitals"], ["Owen Hart · Champion", "The review flow we talked about"], ["Jo Rivera · Technical evaluator", "How approvals map to your setup"], ["Ken Alvarez · User", "Renewal dates, found for you"]].map(([n, s]) => <Group key={n} title={n}><Row label={s} sub={t("Open to read and edit")} /></Group>)}
      {editing && !st && (
        <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-4">
          <p className="text-body-medium text-text-primary">{"To Elena Ortiz · Cost per contract at two new hospitals"}</p>
          <textarea aria-label={"Email to Elena Ortiz"} defaultValue={"Hi Elena,\n\nCongrats on the new role. With two new hospitals coming on, one review flow for both sites keeps contract costs flat. Pellam went from 9 days to 3.\n\nWorth 20 minutes next week?\n\nMarcus"} className="min-h-40 rounded-xl bg-background-secondary-default p-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-border-focus-ring" />
          <div><Primary label={t("Save the email")} variant="secondary" onClick={() => { setEditing(false); setSaved(true); }} /></div>
        </div>
      )}
      {saved && !editing && !st && <Done>{"Saved your edit to Elena's email"}</Done>}
      {st ? <Done>{t("Approved · sending from your mailbox")}</Done> : <div className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Approve 4 emails")} onClick={() => setSt(true)} />{!editing && <Primary label={t("Edit one")} variant="secondary" onClick={() => setEditing(true)} />}</div>}
    </Shell>
  );
}

function Address() {
  const [st, setSt] = useState<false | "confirmed" | "other" | "new" | "none">(false);
  const [addr, setAddr] = useState("");
  return (
    <Shell title={"Confirm Elena's address for a gift"} sub={"A book for Elena Ortiz (CFO, Brightwell), with a note from you. Paid on Fernway's Goody account."}>
      <Group><Row label={"Brightwell Health, attn. Elena Ortiz"} sub={t("100 Harbor St, Boston, MA 02210 (from HubSpot)")} /></Group>
      {st === "confirmed" ? <Done>{t("Confirmed · Goody ships in 3 days")}</Done>
        : st === "new" ? <Done>{t("Confirmed the new address · Goody ships in 3 days")}</Done>
        : st === "none" ? <Done>{"No gift for Elena · Sarah is told"}</Done>
        : st === "other" ? (
          <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-4">
            <textarea aria-label={"Elena's address"} autoFocus value={addr} onChange={(e) => setAddr(e.target.value)} placeholder={t("Street, city, state, ZIP")} className="min-h-20 rounded-xl bg-background-secondary-default p-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-border-focus-ring" />
            <div className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Confirm this address")} disabled={!addr.trim()} onClick={() => setSt("new")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setSt(false)} /></div>
          </div>
        )
        : <div className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Confirm the address")} onClick={() => setSt("confirmed")} /><Primary label={t("Use a different address")} variant="secondary" onClick={() => setSt("other")} /><Primary label={t("Don't send a gift")} variant="ghost" onClick={() => setSt("none")} /></div>}
    </Shell>
  );
}

function Expired() {
  const [asked, setAsked] = useState(false);
  return <Shell title={t("This link is older than 14 days")} sub={"Ask Sarah for a new one."}>{asked ? <Done>{"Asked Sarah · she'll send you a new link"}</Done> : <div><Primary label={"Ask Sarah for a new link"} variant="secondary" onClick={() => setAsked(true)} /></div>}</Shell>;
}

export function RepPage() {
  useThemeParam();
  const s = useSearchParams()?.get("state") ?? "rep-agree";
  switch (s) {
    case "rep-agree-sent": return <Agree sent />;
    case "rep-expired": return <Expired />;
    case "rep-handoff": return <Handoff mode="ask" />;
    case "rep-notnow": return <Handoff mode="notnow" />;
    case "rep-taken": return <Handoff mode="taken" />;
    case "rep-mailbox": return <Mailbox />;
    case "rep-emails": return <Emails />;
    case "rep-address": return <Address />;
    default: return <Agree />;
  }
}
