"use client";
import { tx, t, msg, tn } from "@/lib/i18n";

// PR & Media's deeper panels on a real company, in LinkedIn's panel pattern. Each one does the old live screen's job on the same routes (components/pr-outreach.tsx LiveJournalist,
// LivePitch, LivePodcasts, LiveListings; components/pr-guest-posts.tsx LiveGuestPosts): /api/pr/journalists/:id,
// /api/pr/pitches/:id, /api/pr/podcasts, /api/pr/listings, /api/pr/guest-posts. Every rule (approval rights, daily limit,
// the one follow-up, Don't pitch) is enforced on the server; its refusal shows as it is.
import { centsPrice } from "@/lib/job-price";
import { RiExternalLinkLine } from "@remixicon/react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { UsedFacts } from "@/components/used-facts";
import { useCredits } from "@/lib/credits-store";
import { cents } from "@/lib/money";
import { everyVisible } from "@/lib/poll";
import { OPT_OUT, PITCH_MAX_WORDS } from "@/lib/pr-rules";
import { AWARDS, PRODUCT_HUNT } from "@/lib/pr-inspiration";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Warn } from "../../linkedin/_shared/cards";
import { prCategory, SuggestedCategory } from "./suggest";
import { useCompanyProfile } from "@/components/agent-frame/suggest";

// ---- plumbing (as the old screens: the server's message is shown as it is)
async function api<T>(path: string, body?: unknown, method?: string): Promise<T> {
  const r = await fetch(path, body === undefined && !method ? { cache: "no-store" } : { method: method ?? "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}
function useLoad<T>(path: string) {
  const [data, setData] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => { api<T>(path).then((d) => { setData(d); setErr(""); }).catch((e) => setErr((e as Error).message)); }, [path]);
  useEffect(load, [load]);
  return { data, setData, err, load };
}
function useBusy() {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState(""); const [note, setNote] = useState("");
  const run = async <T,>(what: string, f: () => Promise<T>): Promise<T | undefined> => { setBusy(what); setErr(""); setNote(""); try { return await f(); } catch (e) { setErr((e as Error).message); return undefined; } finally { setBusy(""); } };
  return { busy, err, note, setNote, setErr, run };
}
function usePrice(action: string): string | undefined {
  const p = useCredits()?.prices?.[action];
  return p === undefined || p === 0 ? undefined : centsPrice(p);
}
/** "2026-10-30" inside a sentence → "Oct 30, 2026". */
const usDates = (t: string) => t.replace(/\b(\d{4})-(\d{2})-(\d{2})\b/g, (_, y, m, d) => new Date(Number(y), Number(m) - 1, Number(d)).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" }));
const short = (d: string | null | undefined) => (d ? new Date(d).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
const Flash = ({ err, note }: { err: string; note?: string }) => <>{err && <Warn>{tx(err)}</Warn>}{note && <Done>{note}</Done>}</>;
const Ext = ({ href, children }: { href: string; children: ReactNode }) => <a href={href} target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-1 hover:underline">{children}<RiExternalLinkLine className="size-3.5 shrink-0 text-text-tertiary" aria-hidden /></a>;
const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
const area = cx(input, "h-auto w-full py-2");
const Quiet = ({ children }: { children: ReactNode }) => <span className="text-body-2-regular text-text-tertiary">{children}</span>;
function download(name: string, text: string) {
  const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" })); a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function Copy({ text, label = t("Copy") }: { text: string; label?: string }) {
  const [done, setDone] = useState(false);
  return <Primary label={done ? t("Copied") : tx(label)} variant="secondary" onClick={() => void navigator.clipboard?.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1500); }).catch(() => {})} />;
}
/** Pills to pick one, as the frame's set-up forms draw them. */
function Pills<T extends string>({ label, options, on, pick }: { label: string; options: [T, string][]; on: T; pick: (v: T) => void }) {
  return (
    <span role="group" aria-label={tx(label)} className="flex flex-wrap gap-1.5">
      {options.map(([v, l]) => <button key={v} type="button" aria-pressed={on === v} onClick={() => pick(v)}
        className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset", on === v ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-secondary-hover")}>{tx(l)}</button>)}
    </span>
  );
}
const Loading = ({ err, load, what }: { err: string; load: () => void; what: string }) => (err ? <LoadFailed what={what} onRetry={load} /> : <Skeleton rows={4} />);
const KIND_LABEL: Record<string, string> = { react: msg("React to news"), data: msg("Data story"), launch: msg("Launch"), expert: msg("Expert comment") }; // data-ok: the angle kinds' names

/* ================================================================ Journalist */

type Jr = { id: string; name: string; outlet: string; beat: string; email: string | null; emailStatus: string; emailSource: string | null; source: string; foundAt: string; notes: string; dontPitch: boolean; articles: { url: string; title: string; publishedAt: string | null; source: string; foundAt: string }[]; blocked: string | null; recent?: string | null };
const emailLabel = (s: string) => (s === "verified" ? t("Email verified") : s === "catch_all" ? t("Email (accepts all)") : s === "missing" ? t("No email found") : t("No email yet"));

export function LivePrJournalist({ id }: { id: string }) {
  const { openArtifact } = useFrame();
  const { data, setData, err, load } = useLoad<Jr & { pitches: { pitchId: string; title: string; state: string; sentAt: string | null; repliedAt: string | null }[] }>(`/api/pr/journalists/${encodeURIComponent(id)}`);
  const b = useBusy(); const price = usePrice("pr.journalist_email"); const [notes, setNotes] = useState<string | null>(null); const [sure, setSure] = useState(false);
  if (!data) return <Loading err={err} load={load} what={t("this journalist")} />;
  const j = data; const found = j.emailStatus === "verified" || j.emailStatus === "catch_all";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={j.name} sub={[j.outlet, j.beat].filter(Boolean).join(" · ")}
        right={<Primary busy={b.busy === "pitch"} label={b.busy === "pitch" ? t("Drafting…") : t("Pitch {value1}", { value1: j.name.split(" ")[0] })} disabled={!!j.blocked || !!b.busy} title={j.blocked ?? t("Your AI writes a personal opening; you approve it before it's sent")}
          onClick={() => void b.run("pitch", async () => { const r = await api<{ id: string }>("/api/pr/pitches", { ids: [j.id], title: t("Pitch to {value1}", { value1: j.name }) }); openArtifact(`pitch:${r.id}`); })} />} />
      <Flash err={b.err} note={b.note} />
      {(j.blocked ?? j.recent) && <Warn>{j.blocked ?? j.recent}</Warn>}

      <Group title={t("Contact")}>
        <Row label={j.email ?? emailLabel(j.emailStatus)} sub={j.emailSource ?? t("Found only when you ask")}
          value={found ? emailLabel(j.emailStatus) : <Primary busy={b.busy === "email"} label={b.busy === "email" ? t("Looking…") : j.emailStatus === "missing" ? t("Find email again") : t("Find email")} price={price} variant="secondary" disabled={!!b.busy}
            onClick={() => void b.run("email", async () => { const r = await api<Jr>(`/api/pr/journalists/${encodeURIComponent(id)}/email`, {}); setData({ ...data, ...r }); if (!r.email) b.setNote(t("No verified email found. You weren't charged.")); })} />} />
        <Row label={t("Found {value1}", { value1: short(j.foundAt) })} sub={j.source} />
      </Group>

      <Group title={t("Recent articles · {value1}", { value1: j.articles.length })}>
        {j.articles.length ? j.articles.map((a) => <Row key={a.url} label={<Ext href={a.url}>{a.title}</Ext>} sub={[a.publishedAt ? short(a.publishedAt) : t("Date unknown"), a.source, t("found {value1}", { value1: short(a.foundAt) })].join(" · ")} />)
          : <Row label={<Quiet>{t("None yet")}</Quiet>} />}
      </Group>

      <Group title={t("Pitch history")}>
        {data.pitches.length ? data.pitches.map((p) => <Row key={p.pitchId} label={p.title} sub={p.repliedAt ? t("Replied {value1}", { value1: short(p.repliedAt) }) : p.sentAt ? t("Sent {value1}", { value1: short(p.sentAt) }) : t("Not sent")} onClick={() => openArtifact(`pitch:${p.pitchId}`)} />)
          : <Row label={<Quiet>{t("Not pitched yet")}</Quiet>} />}
      </Group>

      <Group title={t("Notes")} action={<Primary label={t("Save notes")} variant="ghost" disabled={notes === null || !!b.busy} onClick={() => void b.run("notes", async () => { await api(`/api/pr/journalists/${encodeURIComponent(id)}`, { notes }); setNotes(null); load(); })} />}>
        <div className="py-3 pe-3"><textarea aria-label={t("Notes")} rows={3} className={area} value={notes ?? j.notes} onChange={(e) => setNotes(e.target.value)} /></div>
      </Group>

      <Group title={t("Their data")}>
        <Row label={j.dontPitch ? t("On Don't pitch") : t("Don't pitch")} sub={j.dontPitch ? t("Never pitched again until you allow it") : t("Keeps them out of every pitch")}
          value={<Primary label={j.dontPitch ? t("Allow pitching again") : t("Add to Don't pitch")} variant="secondary" disabled={!!b.busy} onClick={() => void b.run("dp", async () => setData({ ...data, ...(await api<Jr>(`/api/pr/journalists/${encodeURIComponent(id)}`, { dontPitch: !j.dontPitch })) }))} />} />
        <Row label={t("Delete their data")} sub={<span title={t("On their request: removes them and their articles; keeps only a hash so they're never added again")}>{t("On their request")}</span>}
          value={<span className="flex gap-1">{sure && <Primary label={t("Cancel")} variant="ghost" onClick={() => setSure(false)} />}
            <Primary label={sure ? t("Yes, delete their data") : t("Delete their data")} variant="secondary" disabled={!!b.busy}
              onClick={() => { if (!sure) { setSure(true); return; } void b.run("erase", async () => { await api(`/api/pr/journalists/${encodeURIComponent(id)}`, {}, "DELETE"); openArtifact("journalists"); }); }} /></span>} />
      </Group>
    </div>
  );
}

/* ================================================================ Pitch */

type Flag = { level: "red" | "amber"; text: string; fix?: "competitor" | "email"; ask?: boolean };
type Msg = { id: string; journalistId: string | null; name: string; outlet: string; email: string | null; emailStatus: string; opening: string; state: string; skipped: string | null; flags: Flag[]; tied: { title: string; url: string } | null; articles: { title: string; url: string; publishedAt: string | null }[]; notes: string; sentAt: string | null; repliedAt: string | null; replySource: string | null; followUp: { text: string; state: string; at: string | null } | null; followDue: string | null; words: number };
type Pitch = { id: string; kind: string; title: string; angleKind: string; subject: string; body: string; exclusive: string; embargo: string | null; competitorOk: boolean; state: string; draftError: string | null; msgs: Msg[]; facts?: string[]; counts: { draft: number; approved: number; queued: number; sent: number; replied: number; skipped: number } };
type PitchAct = (what: string, payload: Record<string, unknown>) => void;

export function LivePrPitch({ id }: { id: string }) {
  const { openArtifact, openSettings } = useFrame();
  const { data, setData, err, load } = useLoad<Pitch>(`/api/pr/pitches/${encodeURIComponent(id)}`);
  const b = useBusy();
  const [subject, setSubject] = useState<string | null>(null); const [body, setBody] = useState<string | null>(null);
  useEffect(() => (data?.state === "writing" ? everyVisible(load, 3000) : undefined), [data?.state, load]);
  const act: PitchAct = (what, payload) => void b.run(what, async () => { const r = await api<Pitch & { message?: string; pitch?: Pitch }>(`/api/pr/pitches/${encodeURIComponent(id)}`, payload); setData(r.pitch ?? r); if (r.message) b.setNote(r.message); });
  if (!data) return <Loading err={err} load={load} what={t("this pitch")} />;
  const x = data; const ready = x.counts.approved + x.counts.queued;
  const competitor = x.msgs.some((m) => m.flags.some((f) => f.fix === "competitor"));
  const kind = x.kind === "podcast" ? t("Podcast") : x.kind === "author" ? t("Best-of list") : KIND_LABEL[x.angleKind] ?? "";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={x.title} sub={[kind, t("{value1} sent", { value1: x.counts.sent }), t("{value1} replied", { value1: x.counts.replied })].filter(Boolean).join(" · ")}
        right={<Primary busy={b.busy === "send"} label={b.busy === "send" ? t("Sending…") : ready ? t("Send {ready} approved", { ready }) : t("Send approved")} disabled={!ready || !!b.busy} title={t("Sends the approved pitches from your mailbox now, up to today's limit; replies go to your spokesperson")} onClick={() => act("send", { action: "send" })} />} />
      <Flash err={b.err || (data ? "" : err)} note={b.note} />

      {x.state === "writing" ? <Group><Row label={t("Your AI is writing one opening per journalist")} sub={t("From their recent articles · you can leave this panel")} /></Group>
        : x.state === "waiting_ai" || x.state === "failed" ? <Group><Row label={x.state === "failed" ? t("The draft didn't finish") : t("Waiting for your AI")} sub={x.draftError ?? undefined}
          value={<span className="flex gap-1"><Primary label={t("Connect your AI")} variant="ghost" onClick={() => openSettings("ai")} /><Primary label={t("Write it again")} variant="secondary" disabled={!!b.busy} onClick={() => act("redraft", { action: "redraft" })} /></span>} /></Group>
        : <>
          <Group title={t("Same for everyone")} action={<Primary label={t("Save for everyone")} variant="ghost" disabled={(subject === null && body === null) || !!b.busy} title={t("Saving takes back every approval")}
            onClick={() => { act("edit", { action: "edit", ...(subject !== null ? { subject } : {}), ...(body !== null ? { body } : {}) }); setSubject(null); setBody(null); }} />}>
            <Row label={t("Subject")}><span className="w-full pb-1"><input aria-label={t("Subject")} className={cx(input, "w-full")} value={subject ?? x.subject} onChange={(e) => setSubject(e.target.value)} /></span></Row>
            <Row label={<span title={t("{proof} becomes a real customer result from your company's facts")}>{t("Body")}</span>}>
              <span className="flex w-full flex-col gap-1 pb-1"><textarea aria-label={t("Body")} rows={6} className={area} value={body ?? x.body} onChange={(e) => setBody(e.target.value)} /><UsedFacts ids={x.facts} /></span>
            </Row>
            <Row label={t("Exclusive")} value={<span className="flex flex-wrap items-center gap-2">
              <Pills label={t("Exclusive")} options={[["none", t("None")], ["exclusive", t("Exclusive")], ["embargo", t("Embargo")]]} on={x.exclusive as "none"} pick={(v) => act("edit", { action: "edit", exclusive: v })} />
              {x.exclusive === "embargo" && <input aria-label={t("Embargo until")} type="date" className={input} value={x.embargo ?? ""} onChange={(e) => act("edit", { action: "edit", embargo: e.target.value })} />}
            </span>} />
            {competitor && <Row label={t("Names a competitor")} sub={t("Naming a competitor in a pitch needs your yes")}
              value={x.competitorOk ? "Allowed" : <Primary label={t("Yes, name the competitor")} variant="secondary" disabled={!!b.busy} onClick={() => act("edit", { action: "edit", competitorOk: true })} />} />}
            <Row label={t("Every email ends")} sub={`“${OPT_OUT}”`} />
          </Group>
          {x.msgs.map((m) => <MsgGroup key={m.id} m={m} x={x} busy={!!b.busy} act={act} />)}
        </>}
    </div>
  );
}

function MsgGroup({ m, x, busy, act }: { m: Msg; x: Pitch; busy: boolean; act: PitchAct }) {
  const { openArtifact } = useFrame();
  const [text, setText] = useState(m.opening); const [fu, setFu] = useState(m.followUp?.text ?? "");
  useEffect(() => setText(m.opening), [m.opening]); useEffect(() => setFu(m.followUp?.text ?? ""), [m.followUp?.text]);
  const state = m.skipped ? t("Left out") : m.state === "replied" ? t("Replied{value1}", { value1: m.replySource === "bcc" ? t(" (BCC)") : "" }) : m.sentAt ? t("Sent {value1}", { value1: short(m.sentAt) }) : m.state === "queued" ? t("Sends tomorrow") : m.state === "approved" ? t("Approved") : t("Draft");
  const blocked = m.flags.some((f) => f.level === "red" || (f.fix === "competitor" && !x.competitorOk));
  const warned = m.flags.some((f) => f.ask); const fuWords = fu.trim().split(/\s+/).filter(Boolean).length;
  return (
    <Group title={<span>{m.name} <span className="text-body-2-regular text-text-tertiary">· {m.outlet}{m.email ? ` · ${m.email}` : ""}</span></span>} action={<Quiet>{state}</Quiet>}>
      {m.skipped ? <Row label={<Quiet>{m.skipped}</Quiet>} />
        : m.sentAt ? <>
          <Row label={m.opening} />
          {m.state !== "replied"
            ? <Row label={t("Reply")} sub={t("They replied to your spokesperson")} value={<Primary label={t("Mark replied")} variant="secondary" disabled={busy} onClick={() => act("replied", { action: "replied", msgId: m.id })} />} />
            : m.replySource === "marked" && <Row label={t("Marked replied")} value={<Primary label={t("Not replied")} variant="ghost" onClick={() => act("replied", { action: "replied", msgId: m.id, undo: true })} />} />}
          {m.followUp?.state === "sent" && <Row label={t("Followed up {value1}", { value1: short(m.followUp.at) })} sub={t("Most journalists don't want a second")}
            value={m.state === "sent" ? <Primary label={t("Draft another follow-up")} variant="ghost" disabled={busy} onClick={() => act("followup", { action: "followup", msgId: m.id, anyway: true })} /> : undefined} />}
          {!m.followUp && m.state === "sent" && m.followDue && (Date.parse(m.followDue) <= Date.now()
            ? <Row label={t("Follow-up")} sub={t("They haven't replied")} value={<Primary label={t("Draft follow-up")} variant="secondary" disabled={busy} onClick={() => act("followup", { action: "followup", msgId: m.id })} />} />
            : <Row label={t("Follow-up")} sub={t("Drafted for you {value1}", { value1: short(m.followDue) })} value={<Primary label={t("Draft it now")} variant="ghost" disabled={busy} onClick={() => act("followup", { action: "followup", msgId: m.id, anyway: true })} />} />)}
          {m.followUp?.state === "draft" && <Row label={t("Follow-up")}>
            <span className="flex w-full flex-col gap-2 pb-1"><textarea aria-label={t("Follow-up")} rows={2} className={area} value={fu} onChange={(e) => setFu(e.target.value)} />
              {fuWords > 80 && <Quiet>{t("{value1} words · follow-ups under 80 get more replies", { value1: fuWords })}</Quiet>}
              <span className="flex justify-end"><Primary label={fuWords > 80 ? t("Send anyway") : t("Send follow-up")} variant="secondary" disabled={busy || !fu.trim()} onClick={() => act("followupSend", { action: "followupSend", msgId: m.id, text: fu, ...(fuWords > 80 ? { anyway: true } : {}) })} /></span></span>
          </Row>}
        </> : <>
          <Row label={t("Opening")} sub={<span>{m.words} {t("of")} {PITCH_MAX_WORDS} {t("words")}{m.tied ? <> {t("· ties to")} <Ext href={m.tied.url}>“{m.tied.title}”</Ext></> : null}</span>}>
            <span className="w-full pb-1"><textarea aria-label={t("Opening for {name}", { name: m.name })} rows={3} className={area} value={text} onChange={(e) => setText(e.target.value)} onBlur={() => { if (text !== m.opening) act("opening", { action: "opening", msgId: m.id, text }); }} /></span>
          </Row>
          {m.flags.map((f) => <Row key={f.text} label={<span className={f.level === "red" ? "text-text-primary" : "text-text-secondary"}>{f.level === "red" ? t("Must fix · ") : t("Look at · ")}{f.text}</span>}
            value={f.fix === "email" && m.journalistId ? <Primary label={t("Find email")} variant="ghost" onClick={() => openArtifact(`journalist:${m.journalistId}`)} /> : undefined} />)}
          {m.articles.length > 0 && <Row label={t("Their last articles")} sub={<span className="flex flex-col">{m.articles.map((a) => <Ext key={a.url} href={a.url}>{a.title}</Ext>)}</span>} />}
          {m.notes && <Row label={t("Your notes")} sub={m.notes} />}
          <Row label={m.flags.length ? t("Approve") : t("Ready to approve")} value={<span className="flex gap-1">
            <Primary label={t("Leave out")} variant="ghost" disabled={busy} onClick={() => act("drop", { action: "drop", msgId: m.id })} />
            {m.state === "approved" || m.state === "queued" ? <Primary label={t("Undo approve")} variant="secondary" disabled={busy} onClick={() => act("unapprove", { action: "unapprove", msgId: m.id })} />
              : <Primary label={warned && !blocked ? t("Approve anyway") : t("Approve")} variant="secondary" disabled={busy || blocked} title={blocked ? t("Fix what's marked first") : undefined} onClick={() => act("approve", { action: "approve", msgId: m.id, ...(warned ? { anyway: true } : {}) })} />}
          </span>} />
        </>}
    </Group>
  );
}

/* ================================================================ Podcasts */

type Pod = { id: string; name: string; publisher: string; about: string; url: string; episodes: { title: string; date: string | null; url: string }[]; lastEpisodeAt: string | null; active: boolean; topic: string; hostId: string | null; host: { name: string; email: string | null; emailStatus: string; domain: string } | null; guestSheet: string | null; sheetState: string | null; state: string; pitchId: string | null };

export function LivePrPodcasts() {
  const { data, setData, err, load } = useLoad<{ podcasts: Pod[] }>("/api/pr/podcasts");
  const b = useBusy(); const price = usePrice("pr.find_podcasts"); const [topic, setTopic] = useState(""); const [last, setLast] = useState("");
  useEffect(() => (data?.podcasts.some((p) => p.sheetState === "writing") ? everyVisible(load, 4000) : undefined), [data, load]);
  const search = (more = false) => void b.run("search", async () => {
    const r = await api<{ status: string; podcasts: Pod[] }>("/api/pr/podcasts", { topic, more });
    if (r.status !== "done") throw new Error(r.status === "out_of_credits" ? t("Not enough in your wallet · add money in Settings › Plan & usage") : t("We couldn't search podcasts this time. Try again in a few minutes."));
    setLast(topic); if (!r.podcasts.length) b.setNote(more ? t("No other shows on this topic. Try another one.") : t("No shows came up. Try a broader topic."));
    setData({ podcasts: [...r.podcasts, ...(data?.podcasts ?? []).filter((x) => !r.podcasts.some((y) => y.id === x.id))] });
  });
  const ok = topic.trim().length > 2;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Podcasts")} sub={t("Shows that fit, the host, a pitch and a guest sheet")}
        right={<Primary busy={b.busy === "search"} label={b.busy === "search" ? t("Searching…") : t("Find podcasts")} price={price} disabled={!!b.busy || !ok} title={ok ? undefined : t("Type a topic first")} onClick={() => search()} />} />
      <input aria-label={t("Topic")} placeholder={t("Topic")} className={cx(input, "w-full")} value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && ok) search(); }} />
      <Flash err={b.err || (data ? err : "")} note={b.note} />
      {!data ? (err ? <LoadFailed what={t("podcasts")} onRetry={load} /> : <Skeleton rows={4} />) : !data.podcasts.length ? <Empty agent="pr" title={t("No shows yet")} line={t("Type a topic to find shows that fit.")} />
        : data.podcasts.map((p) => <PodGroup key={p.id} p={p} onChange={load} />)}
      {last && last === topic && <div className="px-1"><Primary label={t("Find more shows")} variant="secondary" price={price} title={t("The next shows on this topic")} disabled={!!b.busy} onClick={() => search(true)} /></div>}
    </div>
  );
}

function PodGroup({ p, onChange }: { p: Pod; onChange: () => void }) {
  const { openArtifact, openSettings } = useFrame();
  const b = useBusy(); const price = usePrice("pr.journalist_email"); const [name, setName] = useState(""); const [domain, setDomain] = useState("");
  const reachable = p.host && (p.host.emailStatus === "verified" || p.host.emailStatus === "catch_all");
  const state = p.state === "booked" ? t("Booked") : p.state === "pitched" ? t("Pitched") : p.active ? t("Active · {value1}", { value1: short(p.lastEpisodeAt) }) : t("Quiet lately");
  const go = (what: string, body: Record<string, unknown>) => void b.run(what, async () => { await api(`/api/pr/podcasts/${p.id}`, body); onChange(); });
  return (
    <Group title={<span><Ext href={p.url}>{p.name}</Ext> <span className="text-body-2-regular text-text-tertiary">· {p.publisher}</span></span>} action={<Quiet>{state}</Quiet>}>
      {p.about && <Row label={<span className="text-body-2-regular text-text-secondary">{p.about.slice(0, 220)}{p.about.length > 220 ? "…" : ""}</span>} />}
      {p.episodes.length > 0 && <Row label={t("Latest")} sub={<span>{p.episodes.map((e, i) => <span key={e.title}>{i ? " · " : ""}{e.url ? <Ext href={e.url}>{e.title}</Ext> : e.title}</span>)}</span>} />}
      {!p.host ? (
        <Row label={t("Host")}>
          <span className="flex w-full flex-wrap gap-2 pb-1">
            <input aria-label={t("Host name")} placeholder={t("Full name")} className={cx(input, "w-44")} value={name} onChange={(e) => setName(e.target.value)} />
            <input inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Show website")} placeholder={t("Show website")} className={cx(input, "flex-1")} value={domain} onChange={(e) => setDomain(e.target.value)} />
            <Primary label={t("Save host")} variant="secondary" disabled={!name.trim() || !domain.trim() || !!b.busy} onClick={() => go("host", { action: "host", name, domain })} />
          </span>
        </Row>
      ) : <>
        <Row label={t("Host: {value1}", { value1: p.host.name })} sub={p.host.email ?? emailLabel(p.host.emailStatus)}
          value={!reachable ? <Primary busy={b.busy === "email"} label={b.busy === "email" ? t("Looking…") : t("Find host email")} price={price} variant="secondary" disabled={!!b.busy || !p.host.domain} title={p.host.domain ? undefined : t("Add the show's website")}
            onClick={() => void b.run("email", async () => { const r = await api<{ email: string | null }>(`/api/pr/journalists/${p.hostId}/email`, {}); if (!r.email) b.setNote(t("No verified email found. You weren't charged.")); onChange(); })} /> : undefined} />
        <Row label={t("Pitch")} sub={p.pitchId ? t("Pitch and guest sheet drafted") : t("A short pitch to the host and a one-page guest sheet")}
          value={<span className="flex flex-wrap justify-end gap-1">
            {p.state === "idea" && !p.pitchId && <Primary label={t("Skip")} variant="ghost" disabled={!!b.busy} onClick={() => go("state", { action: "state", state: "skipped" })} />}
            {p.state !== "booked" && p.state !== "idea" && <Primary label={t("Mark booked")} variant="ghost" disabled={!!b.busy} onClick={() => go("state", { action: "state", state: "booked" })} />}
            {p.pitchId ? <Primary label={t("Open the pitch")} variant="secondary" onClick={() => openArtifact(`pitch:${p.pitchId}`)} />
              : <Primary busy={b.busy === "pitch"} label={b.busy === "pitch" ? t("Drafting…") : t("Draft pitch and guest sheet")} variant="secondary" disabled={!!b.busy}
                onClick={() => void b.run("pitch", async () => { const r = await api<{ pitchId: string }>(`/api/pr/podcasts/${p.id}`, { action: "pitch" }); openArtifact(`pitch:${r.pitchId}`); })} />}
          </span>} />
      </>}
      {p.sheetState === "writing" && <Row label={t("Your AI is writing the guest sheet")} />}
      {p.sheetState === "waiting_ai" && <Row label={t("Guest sheet waits for your AI")} value={<Primary label={t("Connect your AI")} variant="ghost" onClick={() => openSettings("ai")} />} />}
      {p.guestSheet && <Row label={t("Guest sheet")} value={<span className="flex gap-1"><Copy text={p.guestSheet} /><Primary label={t("Download")} variant="ghost" onClick={() => download(`guest-sheet-${p.name.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.txt`, p.guestSheet!)} /></span>}>
        <details className="w-full pb-2"><summary className="cursor-pointer text-body-2-regular text-text-secondary">{t("Show it")}</summary><pre className="mt-2 whitespace-pre-wrap text-body-2-regular text-text-primary">{p.guestSheet}</pre></details>
      </Row>}
      {(b.err || b.note) && <div className="py-2 pe-3"><Flash err={b.err} note={b.note} /></div>}
    </Group>
  );
}

/* ================================================================ Reviews and lists */

type Listings = {
  reviews: { site: string; url: string; count: number | null; rating: number | null; checkedAt: string; ok: boolean }[]; ask: { text: string; state: string; at: string | null }; ph: string[]; awards: Record<string, string>;
  g2Url: string; capterraUrl: string; category: string; bar: number;
  bestLists: { id: string; url: string; title: string; site: string; keyword: string; position: number | null; aiCited: number; author: string; authorId: string | null; mentionsYou: boolean | null; named: string[]; state: string }[];
};

/** How far a count is toward the bar, as a slim bar. */
const Bar = ({ n, of }: { n: number; of: number }) => <span className="inline-block h-1.5 w-16 overflow-hidden rounded-full bg-background-primary-default align-middle"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${Math.min(100, (n / Math.max(1, of)) * 100)}%` }} /></span>;

export function LivePrReviews() {
  const { openArtifact, openSettings } = useFrame();
  const { data, setData, err, load } = useLoad<Listings>("/api/pr/listings");
  const b = useBusy(); const pRead = usePrice("pr.listings_check"); const pBest = usePrice("pr.best_lists");
  const knownCat = !!prCategory(useCompanyProfile());
  useEffect(() => (data?.ask.state === "writing" ? everyVisible(load, 3000) : undefined), [data?.ask.state, load]);
  const act = (what: string, body: Record<string, unknown>) => void b.run(what, async () => { const r = await api<Listings & { pitchId?: string }>("/api/pr/listings", body); if (r.pitchId) openArtifact(`pitch:${r.pitchId}`); else setData(r); });
  if (!data) return <Loading err={err} load={load} what={t("review sites and lists")} />;
  const sites = [{ site: "G2", url: data.g2Url }, { site: t("Capterra"), url: data.capterraUrl }];
  const anyPage = !!(data.g2Url || data.capterraUrl);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Reviews and lists")} sub={t("Reviews, best-of lists, Product Hunt, awards")}
        right={anyPage ? <Primary busy={b.busy === "reviews"} label={b.busy === "reviews" ? t("Reading…") : t("Read review counts")} price={pRead} disabled={!!b.busy} title={t("Reads your public profile pages")} onClick={() => act("reviews", { action: "reviews" })} /> : undefined} />
      <Flash err={b.err} note={b.note} />

      <Group title={t("Reviews")}>
        {sites.map((x) => {
          const r = data.reviews.find((y) => y.site === x.site);
          return <Row key={x.site} label={x.url ? <Ext href={x.url}>{x.site}</Ext> : x.site}
            sub={!x.url ? undefined : r ? (r.ok ? t("{count} reviews{value1} · read {value2}", { count: r.count, value1: r.rating !== null ? ` · ${r.rating} of 5` : "", value2: short(r.checkedAt) }) : t("Couldn't read the page")) : t("Not read yet")}
            value={!x.url ? <Primary label={t("Add your {site} page", { site: x.site })} variant="secondary" onClick={() => openArtifact("setup")} />
              : r?.count != null ? <span className="flex items-center gap-2" title={t("10 reviews is the bar many buyers and G2's own awards look for")}><Bar n={r.count} of={data.bar} />{r.count}/{data.bar}</span> : undefined} />;
        })}
        <Row label={t("Ask happy customers for a review")} sub={data.ask.text ? t("You send it from your own email: we never email your customers") : t("A short, no-pressure email with {first name} and {review link} to fill in")}
          value={<Primary busy={data.ask.state === "writing" || b.busy === "ask"} label={data.ask.state === "writing" ? t("Writing…") : data.ask.text ? t("Write it again") : t("Draft the email")} variant="secondary" disabled={!!b.busy || data.ask.state === "writing"} onClick={() => act("ask", { action: "ask" })} />}>
          {data.ask.state === "waiting_ai" && <span className="flex w-full items-center justify-between gap-2 pb-1"><Quiet>{t("Waiting for your AI")}</Quiet><Primary label={t("Connect your AI")} variant="ghost" onClick={() => openSettings("ai")} /></span>}
          {data.ask.text && data.ask.state !== "writing" && <span className="flex w-full flex-col gap-2 pb-2">
            <textarea key={data.ask.text} aria-label={t("Review request")} rows={6} className={area} defaultValue={data.ask.text} onBlur={(e) => { if (e.target.value !== data.ask.text) act("askEdit", { action: "askEdit", text: e.target.value }); }} />
            <span className="flex justify-end gap-1"><Copy text={data.ask.text} /><Primary label={t("Download")} variant="ghost" onClick={() => download("review-request.txt", data.ask.text)} /></span>
          </span>}
        </Row>
      </Group>

      <Group title={t("Best-of lists{value1}", { value1: data.bestLists[0] ? ` · “${data.bestLists[0].keyword}”` : "" })}
        action={<Primary busy={b.busy === "best"} label={b.busy === "best" ? t("Reading…") : t("Find lists")} price={pBest} variant="ghost" disabled={!!b.busy || !data.category} title={data.category ? t("Reads the search results and the pages AI answers cite") : t("Add your category in PR settings first")} onClick={() => act("best", { action: "best" })} />}>
        {!data.bestLists.length && !data.category && knownCat ? <SuggestedCategory onSaved={load} onEdit={() => openArtifact("setup")} />
          : !data.bestLists.length
          ? <Row label={<Quiet>{data.category ? t("Find lists reads “best {category} software”", { category: data.category }) : t("Add your category first")}</Quiet>} value={data.category ? undefined : <Primary label={t("Add your category")} variant="secondary" onClick={() => openArtifact("setup")} />} />
          : data.bestLists.map((x) => <Row key={x.id} label={<Ext href={x.url}>{x.title}</Ext>}
            sub={[x.site, x.position ? t("#{value1} on Google", { value1: x.position }) : "", x.aiCited ? tn(x.aiCited, "cited in {count} AI answer", "cited in {count} AI answers") : "", x.named.length ? t("names {value1}", { value1: x.named.join(", ") }) : "", x.author ? t("by {value1}", { value1: x.author }) : ""].filter(Boolean).join(" · ")}
            value={x.mentionsYou ? t("You're on it") : x.authorId ? <Primary label={x.state === "pitched" ? t("Open pitch") : t("Pitch the author")} variant="secondary" disabled={!!b.busy} onClick={() => act("pitch", { action: "pitchAuthor", id: x.id })} /> : <Quiet>{t("No author found")}</Quiet>} />)}
      </Group>

      <Group title={t("Product Hunt launch · {value1}/{length}", { value1: data.ph.length, length: PRODUCT_HUNT.length })}>
        {PRODUCT_HUNT.map((x) => { const done = data.ph.includes(x.step); return (
          <Row key={x.step} label={<label className="flex cursor-pointer items-center gap-2"><input type="checkbox" className="size-4" checked={done} onChange={() => act("ph", { action: "ph", step: x.step })} /><span className={done ? "line-through text-text-tertiary" : undefined}>{x.step}</span></label>}
            sub={<span>{x.detail} · <Ext href={x.source}>{t("Source")}</Ext></span>} />); })}
      </Group>

      <Group title={t("Awards")}>
        {AWARDS.map((a) => <Row key={a.id} label={<Ext href={a.url}>{a.name}</Ext>} sub={`${a.category} · ${a.entry} · ${usDates(a.window)}`}
          value={<Pills label={a.name} options={[["idea", t("To do")], ["entered", t("Entered")], ["skipped", t("Skip")]]} on={(data.awards[a.id] ?? "idea") as "idea"} pick={(k) => act("award", { action: "award", id: a.id, state: k })} />} />)}
      </Group>
    </div>
  );
}

/* ================================================================ Guest posts */

type Score = { total: number; seo: number; ai: number; keyword: string; missing: string[]; low: string[]; questions: string[]; at: string };
type Site = {
  id: string; domain: string; name: string; guidelinesUrl: string; recent: { title: string; url: string }[]; authority: number | null; linkingDomains: number | null; topic: string;
  editor: { id: string; name: string; email: string | null; emailStatus: string } | null; ideas: { title: string; why: string }[]; ideasState: string | null; chosen: number | null;
  draft: string | null; draftState: string | null; checks: { words?: number; links_to_us?: number; em_dashes?: number; max_words?: number | null; score?: Score };
  state: string; pitchId: string | null; liveUrl: string | null; linkState: string | null; linkCheckedAt: string | null; limit?: number | null;
};
const siteState = (s: Site) => (s.linkState === "live" ? t("Live · link found") : s.linkState === "missing" ? t("Live · our link is missing") : s.state === "published" ? t("Live")
  : s.state === "drafted" ? t("Draft ready") : s.state === "accepted" ? t("They said yes") : s.state === "pitched" ? t("Pitched") : t("Not pitched"));

export function LivePrGuestPosts() {
  const { data, setData, err, load } = useLoad<{ sites: Site[] }>("/api/pr/guest-posts");
  const b = useBusy(); const price = usePrice("pr.find_guest_posts"); const [topic, setTopic] = useState(""); const [last, setLast] = useState(""); const [sel, setSel] = useState<string | null>(null);
  useEffect(() => (data?.sites.some((s) => s.ideasState === "writing" || s.draftState === "writing") ? everyVisible(load, 4000) : undefined), [data, load]);
  const search = (more = false) => void b.run("search", async () => {
    const r = await api<{ status: string; sites: Site[] }>("/api/pr/guest-posts", { topic, more });
    if (r.status === "out_of_credits") throw new Error(t("Not enough in your wallet · add money in Settings › Plan & usage"));
    if (r.status !== "done") throw new Error(t("We couldn't search this time. Try again in a few minutes."));
    setLast(topic);
    if (!r.sites.length) b.setNote(more ? t("No other sites on this topic. You weren't charged.") : t("No sites that take guest posts came up. Try a broader topic. You weren't charged."));
    setData({ sites: [...r.sites, ...(data?.sites ?? []).filter((x) => !r.sites.some((y) => y.id === x.id))] });
  });
  const ok = topic.trim().length > 2;
  const sites = data?.sites ?? []; const cur = sites.find((s) => s.id === sel) ?? null;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Guest posts")} sub={sites.length ? t("{value1} sites with DA 40+ that take guest posts", { value1: sites.filter((s) => (s.authority ?? 0) >= 40).length }) : t("Sites in your niche that take guest posts")}
        right={<Primary busy={b.busy === "search"} label={b.busy === "search" ? t("Searching…") : t("Find sites")} price={price} disabled={!!b.busy || !ok} title={ok ? undefined : t("Type a topic first")} onClick={() => search()} />} />
      <input aria-label={t("Topic")} placeholder={t("Topic")} className={cx(input, "w-full")} value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && ok) search(); }} />
      <Flash err={b.err || (data ? err : "")} note={b.note} />
      {!data ? (err ? <LoadFailed what={t("guest post sites")} onRetry={load} /> : <Skeleton rows={4} />) : !sites.length ? <Empty agent="pr" title={t("No sites yet")} line={t("Type a topic to find sites that take guest posts.")} />
        : cur ? <SiteDetail key={cur.id} s={cur} back={() => setSel(null)} onChange={load} />
        : <Group title={tn(sites.length, "{count} site", "{count} sites")}>{sites.map((x) => (
          <Row key={x.id} label={x.name || x.domain} sub={[x.domain, x.authority != null ? t("DA {value1}", { value1: x.authority }) : "", x.editor?.name ?? t("Editor not named yet"), x.topic].filter(Boolean).join(" · ")} value={siteState(x)} onClick={() => setSel(x.id)} />
        ))}</Group>}
      {!cur && last && last === topic && <div className="px-1"><Primary label={t("Find more sites")} variant="secondary" price={price} title={t("The next sites on this topic")} disabled={!!b.busy} onClick={() => search(true)} /></div>}
    </div>
  );
}

function SiteDetail({ s, back, onChange }: { s: Site; back: () => void; onChange: () => void }) {
  const { openArtifact, openSettings } = useFrame();
  const b = useBusy(); const [name, setName] = useState(""); const [url, setUrl] = useState("");
  const run = (what: string, action: string, extra?: Record<string, unknown>) => void b.run(what, async () => {
    const r = await api<{ pitchId?: string }>(`/api/pr/guest-posts/${s.id}`, { action, ...extra });
    if (action === "pitch" && r?.pitchId) openArtifact(`pitch:${r.pitchId}`); else if (action === "state") back(); onChange();
  });
  const c = s.checks; const over = c.max_words && c.words ? c.words > c.max_words : false; const limit = c.max_words ?? s.limit;
  const who = s.editor?.name && !/^Editor at /.test(s.editor.name) ? s.editor.name.split(" ")[0] : t("the editor");
  const yes = s.state === "pitched" || s.state === "accepted";
  // One next step on top: ideas, then the pitch, then open it.
  const next = !s.ideas.length && s.ideasState !== "writing" ? <Primary busy={b.busy === "ideas"} label={b.busy === "ideas" ? t("Asking your AI…") : t("Get 3 topic ideas")} disabled={!!b.busy} onClick={() => run("ideas", "ideas")} />
    : s.ideas.length > 0 && s.state === "idea" && !s.pitchId ? <Primary busy={b.busy === "pitch"} label={b.busy === "pitch" ? t("Drafting…") : t("Draft pitch")} disabled={!!b.busy || !s.editor} title={s.editor ? t("Your AI writes a short pitch offering the 3 topics; you review it before it's sent") : t("Name the editor first")} onClick={() => run("pitch", "pitch")} />
    : s.pitchId ? <Primary label={t("Open the pitch")} onClick={() => openArtifact(`pitch:${s.pitchId}`)} /> : undefined;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2 px-1">
        <Primary label={t("All sites")} variant="ghost" onClick={back} />
        <span className="flex gap-1">{s.state === "idea" && <Primary label={t("Skip this site")} variant="ghost" disabled={!!b.busy} onClick={() => run("skip", "state", { state: "skipped" })} />}{next}</span>
      </div>
      <PanelTitle title={s.name || s.domain} sub={[s.domain, siteState(s)].join(" · ")} />
      <Flash err={b.err} note={b.note} />

      <Group title={t("Pitch to {who}", { who })}>
        {!s.editor ? <Row label={t("Editor")} sub={t("From their guidelines or the site's about page")}>
          <span className="flex w-full flex-wrap gap-2 pb-1"><input aria-label={t("Editor's full name")} placeholder={t("Full name")} className={cx(input, "flex-1")} value={name} onChange={(e) => setName(e.target.value)} />
            <Primary label={t("Save editor")} variant="secondary" disabled={!name.trim() || !!b.busy} onClick={() => run("editor", "editor", { name })} /></span>
        </Row> : <Row label={s.editor.name} sub={s.editor.email ?? t("No email yet")} value={s.editor.email ? undefined : <Primary label={t("Find their email")} variant="secondary" onClick={() => openArtifact(`journalist:${s.editor!.id}`)} />} />}
        {s.ideasState === "writing" ? <Row label={t("Your AI is writing 3 topic ideas from their recent posts")} />
          : s.ideasState === "waiting_ai" ? <Row label={t("Ideas wait for your AI")} value={<Primary label={t("Connect your AI")} variant="ghost" onClick={() => openSettings("ai")} />} />
          : s.ideas.length ? s.ideas.map((x, i) => <Row key={i} label={`${i + 1}. ${x.title}${s.chosen === i && s.draft ? " · written" : ""}`} sub={x.why}
            value={yes && !s.draft && s.draftState !== "writing" ? <Primary label={t("Write it")} variant="secondary" disabled={!!b.busy} title={t("They said yes to this one: your AI writes the draft")} onClick={() => run("draft", "draft", { chosen: i })} /> : undefined} />)
          : <Row label={<Quiet>{s.ideasState === "failed" ? t("Couldn't write ideas this time") : t("Three topics that fit their readers, from their recent posts")}</Quiet>} />}
      </Group>

      <Group title={t("The post")} action={s.draft ? <span className="flex gap-1"><Copy text={s.draft} label={t("Copy draft")} /><Primary label={t("Download")} variant="ghost" onClick={() => download(t("guest-post-{value1}.md", { value1: s.domain }), s.draft!)} /></span> : undefined}>
        <Row label={t("Authority")} value={s.authority != null ? `DA ${s.authority}` : "–"} sub={s.linkingDomains ? t("{value1} sites link to it", { value1: s.linkingDomains.toLocaleString("en-US") }) : undefined} />
        <Row label={t("Their limit")} value={limit ? t("{value1} words", { value1: limit.toLocaleString("en-US") }) : t("Not stated")} />
        {s.recent.length > 0 && <Row label={t("Recent posts")} sub={s.recent.slice(0, 3).map((r) => r.title).join(" · ")} />}
        <Row label={t("Guidelines")} value={<Ext href={s.guidelinesUrl}>{t("Open their page")}</Ext>} />
        {s.draftState === "writing" && <Row label={t("Your AI is writing the draft")} />}
        {s.draftState === "waiting_ai" && <Row label={t("The draft waits for your AI")} value={<Primary label={t("Connect your AI")} variant="ghost" onClick={() => openSettings("ai")} />} />}
        {s.draft && <>
          <Row label={t("Checks")} sub={[t("{value1} words{value2}", { value1: c.words?.toLocaleString("en-US"), value2: over ? ", over their limit" : "" }), c.links_to_us === 1 ? t("one link back to you") : c.links_to_us ? t("{value1} links back, keep one", { value1: c.links_to_us }) : t("no link back to you"), c.em_dashes ? t("{value1} em dashes", { value1: c.em_dashes }) : ""].filter(Boolean).join(" · ")}
            value={over || c.links_to_us !== 1 || c.em_dashes ? t("Fix before sending") : "Clear"} />
          {c.score ? <Row label={<span title={t("SEO {value1} · AI answers {value2}", { value1: c.score.seo, value2: c.score.ai })}>{t("Content Score {value1}", { value1: c.score.total })}</span>}
            sub={[t("for “{value1}”", { value1: c.score.keyword }), c.score.missing.length ? t("missing: {value1}", { value1: c.score.missing.join(", ") }) : "", c.score.low.length ? t("use more: {value1}", { value1: c.score.low.join(", ") }) : "", c.score.questions.length ? t("not answered: {value1}", { value1: c.score.questions.join(" · ") }) : ""].filter(Boolean).join(" · ")}
            value={<Primary busy={b.busy === "score"} label={b.busy === "score" ? t("Scoring…") : t("Score again")} variant="ghost" disabled={!!b.busy} title={t("After you edit the draft, score it again")} onClick={() => run("score", "score")} />} />
            : <Row label={t("Content Score")} sub={t("Scored like a page in Search & AI, against the keyword this post should rank for")} value={<Primary busy={b.busy === "score"} label={b.busy === "score" ? t("Scoring…") : t("Get its Content Score")} variant="secondary" disabled={!!b.busy} onClick={() => run("score", "score")} />} />}
          <Row label={t("Draft")}><pre className="max-h-72 w-full overflow-auto whitespace-pre-wrap pb-2 text-body-2-regular text-text-primary">{s.draft}</pre></Row>
        </>}
        {!s.draft && s.draftState !== "writing" && <Row label={<Quiet>{yes ? t("When they pick a topic, press Write it next to that idea") : t("The draft comes after the editor says yes")}</Quiet>} />}
        {(s.state === "drafted" || s.state === "accepted") && !s.liveUrl && <Row label={t("It's live")}>
          <span className="flex w-full flex-wrap gap-2 pb-1"><input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Live post address")} placeholder={`https://${s.domain}/…`} className={cx(input, "flex-1")} value={url} onChange={(e) => setUrl(e.target.value)} />
            <Primary label={t("Check the link")} variant="secondary" disabled={!url.trim() || !!b.busy} title={t("We check your link is on it now and every week")} onClick={() => run("live", "live", { url })} /></span>
        </Row>}
        {s.liveUrl && <Row label={<Ext href={s.liveUrl}>{s.liveUrl.replace(/^https?:\/\/(www\.)?/, "")}</Ext>} sub={s.linkCheckedAt ? t("Checked {value1} · weekly", { value1: short(s.linkCheckedAt) }) : undefined}
          value={<Primary busy={b.busy === "check"} label={b.busy === "check" ? t("Checking…") : t("Check again")} variant="ghost" disabled={!!b.busy} onClick={() => run("check", "check")} />} />}
      </Group>
    </div>
  );
}
