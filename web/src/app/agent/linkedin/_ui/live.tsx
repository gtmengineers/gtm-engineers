"use client";
import { knownTopics, useCompanyProfile } from "@/components/agent-frame/suggest";
import { msg, t, tn, tx } from "@/lib/i18n";
// LinkedIn on a real company's own data: the same saved LinkedIn store the old screens and the posting
// worker use (the 'gtm' document; pipeline/social/publish.ts posts from it), in the new look. Week, one post, voice and
// posting days, who posts, and the header views (Calendar, Posts, Results). The demo keeps its own mock panels.
import { flushState } from "@/lib/state-sync";
import { their } from "@/lib/possessive";
import { RiArrowGoBackLine, RiComputerLine, RiLoader4Line, RiSmartphoneLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { runAction, Status, useFrame, useView } from "@/components/agent-ui/kit";
import { ConfirmButton, useUndo } from "@/components/agent-ui/kit/a11y";
import { AutoTextarea, Quiet } from "@/components/agent-search/ui";
import { PostPicture } from "../_shared/post-picture";
import { everyVisible } from "@/lib/poll";
import { useLoaded } from "@/lib/store/provider";
import { blankIn } from "@/lib/article";
import { fromPost } from "@/lib/infographic";
import { atLabel, cantSend, gtm, ideaPool, kindLabel, nextFreeSlot, slotLabel, team, useGtm, whoOf, type Gtm, type Post } from "@/lib/gtm";
import { authorChoices, authorGone, authorOf, authorValue, goesOutAs } from "@/lib/gtm/li-author";
import { copyText, useLinkedInPeople } from "@/app/connections/linkedin-who";
import { Group, PanelTitle, Primary, Row, Tabs } from "../_shared/panels";
import { Line, Warn } from "../_shared/cards";
import { LinkedInPost } from "../_shared/visuals";
import { useWide } from "../_shared/wide";
import { dayKey, mondayOf, PostCalendar, rangeLabel, WeekNav, zonePlace, type CalPost, type CalSlot } from "./calendar";

const DAYS = [msg("Sun"), msg("Mon"), msg("Tue"), msg("Wed"), msg("Thu"), msg("Fri"), msg("Sat")];
/** Posting times every half hour, 6 AM to 9 PM, shown US style ("8:30 AM"). */
const TIMES = Array.from({ length: 31 }, (_, k) => `${String(6 + Math.floor(k / 2)).padStart(2, "0")}:${k % 2 ? "30" : "00"}`);
const EDITS = [msg("Rewrite the opening"), msg("Shorter"), msg("Add a story"), msg("Add proof")];
const KINDS: [Post["kind"], string][] = [["text", msg("Text")], ["image", msg("Picture")], ["carousel", msg("Carousel")], ["poll", msg("Poll")]];
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;

/** A post's state in words, the same ones on every LinkedIn screen. */
export function stateWord(p: Post): string {
  if (p.failed && p.state === "review") return t("Couldn't post");
  if (p.writeFailed && p.state === "waiting_claude") return t("Couldn't write it");
  return ({ planned: t("Planned"), writing: t("Writing"), waiting_claude: t("Needs your AI"), review: t("To approve"), scheduled: t("Scheduled"), ready: t("You post this"), posted: t("Posted"), skipped: t("Dropped") } as const)[p.state];
}
const byHand = (p: Post) => p.account === "page" || p.kind === "poll";
const shown = (g: Gtm) => g.social.posts.filter((p) => p.state !== "skipped");
const when = (g: Gtm, p: Post) => (p.state === "posted" ? t("Posted {when}", { when: atLabel(p.postedAt ?? "") }) : byHand(p) && p.state === "ready" ? t("You post it") : slotLabel(p.slot ?? nextFreeSlot(g, p.account)));

function Btn({ children, onClick, disabled, title }: { children: ReactNode; onClick: () => void; disabled?: boolean; title?: string }) {
  return <Quiet onClick={onClick} disabled={disabled} title={title}>{children}</Quiet>;
}

// ---- Set up ----------------------------------------------------------------------------------------------------------
/** Not set up yet: connect LinkedIn, then voice and posting days (one panel). */
function SetupFirst() {
  const { openArtifact } = useFrame();
  const g = useGtm(); useLinkedInPeople();
  const linked = g.social.accounts.profile.connected;
  return (
    <div className="flex flex-col gap-4">
      {/* A title of its own: "Set up LinkedIn" is one the panel header already says, so it was hidden and
          the Calendar tab started with the sub-line. */}
      <PanelTitle title={t("Get LinkedIn ready to post")} sub={t("Two steps, about two minutes. Nothing posts without your yes. Or ask in the chat for a post: drafts show here.")} />
      <Group>
        <Row label={t("Connect your LinkedIn")} sub={linked ? t("Connected as {value1}", { value1: g.social.accounts.profile.name }) : t("Posts go out as you")} value={linked ? <Status size="sm">{t("Connected")}</Status> : <Primary label={t("Connect LinkedIn")} onClick={() => openArtifact("connections")} />} />
        <Row label={t("Your voice and posting days")} sub={t("From your brand · edit it")} value={<Primary label={t("Set your voice")} variant={linked ? "primary" : "secondary"} onClick={() => openArtifact("voice")} />} />
      </Group>
    </div>
  );
}

/** Set-up as one line above posts that already exist (drafts from a chat): nothing posts until it's done. */
function SetupLine() {
  const { openArtifact } = useFrame();
  const g = useGtm();
  return <Group><Row label={t("Finish setting up LinkedIn")} sub={t("Connect your LinkedIn and set your voice and posting days. Nothing posts without your yes.")}
    value={<Primary label={g.social.accounts.profile.connected ? t("Set your voice") : t("Connect LinkedIn")} variant="secondary" onClick={() => openArtifact(g.social.accounts.profile.connected ? "voice" : "connections")} />} /></Group>;
}

/** Voice (about, readers, tone, topics) and the posting days; "Plan my first week" finishes set-up. */
export function LiveVoice() {
  const g = useGtm(); const v = g.social.voice; const { openArtifact } = useFrame(); const pl = usePlan();
  const [topic, setTopic] = useState("");
  // An empty voice starts from what set-up read about the company (its pitch, buyers and what it sells), to edit.
  const ctx = useView("search.workspace").data?.summary.context;
  const known = useCompanyProfile();
  useEffect(() => {
    if ((!ctx && !known.ready) || v.about || v.audience || v.tone || v.pillars.length) return;
    const offers = (ctx?.offerings ?? []).filter((o) => o.trim());
    const company = ctx?.company || known.name; const pitch = ctx?.pitch || known.pitch;
    const audience = ctx?.buyers || known.buyers.map((b) => [b.titles || b.name, b.size ? `${b.size}` : ""].filter(Boolean).join(", ")).join("; ") || known.market;
    const topics = known.topics.length ? known.topics : offers.length ? offers : knownTopics(known);
    gtm.editVoice({ about: company ? `${company}${pitch ? `: ${pitch}` : offers.length ? `: ${offers.slice(0, 3).join(", ").toLowerCase()}` : ""}` : "", audience, tone: known.tone, pillars: topics.slice(0, 5) });
  }, [ctx, known.ready]); // eslint-disable-line react-hooks/exhaustive-deps
  const done = g.social.setup === "done";
  const field = (label: string, k: "about" | "audience" | "tone", ph: string) => (
    <label className="flex flex-col gap-1.5 px-1">
      <span className="text-body-2-medium text-text-secondary">{tx(label)}</span>
      <AutoTextarea aria-label={tx(label)} value={v[k]} placeholder={tx(ph)} onChange={(e) => gtm.editVoice({ [k]: e.target.value })} className="min-h-11 w-full resize-none rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />
    </label>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Voice and topics")} sub={done ? t("Saved as you type") : t("From your brand · edit it, then plan your first week")}
        right={!done ? <Primary label={t("Plan my first week")} disabled={!v.about.trim()} title={v.about.trim() ? undefined : t("Say what you do first")} onClick={() => { void pl.plan(); openArtifact("week"); }} /> : undefined} />
      {field(t("About you"), "about", t("What you do, in a line"))}
      {field(t("Who you write for"), "audience", t("Heads of finance at 50–500 person companies"))}
      {field(t("How you sound"), "tone", t("Plain, calm, practical"))}
      <div className="flex flex-col gap-1.5 px-1">
        <span className="text-body-2-medium text-text-secondary">{t("Topics")}</span>
        <div className="flex flex-wrap gap-1.5">
          {v.pillars.map((p) => <button key={p} type="button" title={t("Remove")} onClick={() => gtm.editVoice({ pillars: v.pillars.filter((x) => x !== p) })} className="flex min-h-9 cursor-pointer items-center gap-1 rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover">{p}<span className="text-text-tertiary">✕</span></button>)}
          <input aria-label={t("Add a topic")} placeholder={t("Add a topic")} value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim()) { gtm.editVoice({ pillars: [...v.pillars, topic.trim()] }); setTopic(""); } }}
            className="h-9 w-40 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />
        </div>
      </div>
      <PostingDays />
    </div>
  );
}

/** The posting days: day, time and who, one row each. */
function PostingDays() {
  const g = useGtm(); const slots = g.social.slots; const undoable = useUndo();
  const ppl = [...team(g).filter((p) => p.connected || p.id === "profile").map((p) => ({ id: p.id, name: p.id === "profile" ? whoOf(g, "profile").name : p.name })), { id: "page", name: t("Company page (you post it)") }];
  const put = (i: number, s: Partial<Gtm["social"]["slots"][number]>) => gtm.setSlots(slots.map((x, j) => (j === i ? { ...x, ...s } : x)));
  const sel = "h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none";
  return (
    <Group title={t("Posting days · {value1} a week", { value1: tn(slots.length, "{count} post", "{count} posts") })} action={<Btn onClick={() => gtm.setSlots([...slots, { day: 4, time: "08:30", account: "profile" }])}>{t("Add a day")}</Btn>}>
      {slots.length === 0 && <Row label={t("No posting days")} sub={t("Add one and posts are planned into it")} />}
      {slots.map((s, i) => (
        <Row key={i} label={<span className="flex flex-wrap items-center gap-2">
          <select aria-label={t("Day")} className={sel} value={s.day} onChange={(e) => put(i, { day: Number(e.target.value) })}>{DAYS.map((d, n) => <option key={d} value={n}>{tx(d)}</option>)}</select>
          <select aria-label={t("Time")} className={sel} value={s.time} onChange={(e) => put(i, { time: e.target.value })}>{(TIMES.includes(s.time) ? TIMES : [s.time, ...TIMES]).map((localT) => <option key={localT} value={localT}>{clock(`2000-01-01T${localT}:00`)}</option>)}</select>
          <select aria-label={t("Posts as")} className={sel} value={s.account} onChange={(e) => put(i, { account: e.target.value })}>{ppl.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>
        </span>} value={<Btn onClick={() => { const was = slots; gtm.setSlots(slots.filter((_, j) => j !== i)); undoable({ message: t("Posting day removed"), run: () => {}, onUndo: () => gtm.setSlots(was) }); }}>{t("Remove day")}</Btn>} />
      ))}
    </Group>
  );
}

// ---- Planning -------------------------------------------------------------------------------------------------------
/** Plan next week: ideas from the brand when there are some; otherwise the company's own AI plans it (the
 *  linkedin.planWeek job, in this voice) and its posts land in the calendar, one per free posting slot. */
function usePlan() {
  const g = useGtm(); const week = useView("linkedin.week"); const version = week.data?.version;
  const [st, setSt] = useState<{ from?: number; err: string }>({ err: "" });
  const waiting = st.from !== undefined;
  useEffect(() => {
    if (!waiting || version === undefined || version === st.from) return;
    const rows = (week.data?.rows ?? []).slice(0, Math.max(1, g.social.slots.length));
    const n = gtm.fromPlan(rows.map((r) => ({ title: r.title, notes: r.why ? `Why this post: ${r.why}` : null, source: "your AI's plan" })));
    setSt({ err: n ? "" : t("Your AI's plan had nothing new · try again") });
    // Its "Next week planned" item on Work is done: the posts are in the calendar now.
    if (n) void runAction("frame.decideWork", { id: "linkedin:week-planned", choice: "primary" }).catch(() => {});
  }, [version]); // eslint-disable-line react-hooks/exhaustive-deps
  const plan = async () => {
    gtm.confirmVoice();
    if (ideaPool().length) return;
    setSt({ from: version ?? -1, err: "" });
    try { const r = (await runAction("linkedin.planWeek", { voice: g.social.voice })) as { jobId?: string }; if (!r?.jobId) setSt({ err: t("Couldn't start · try again") }); }
    catch (e) { setSt({ err: e instanceof Error ? e.message : t("Couldn't start · try again") }); }
  };
  return { plan, planning: waiting, err: st.err };
}

// ---- The week --------------------------------------------------------------------------------------------------------
/** Everything coming up and what needs you, from the real posts. A row opens the post. */
export function LiveWeek({ view }: { view?: boolean }) {
  const g = useGtm(); const { state, openArtifact, openSettings } = useFrame(); const li = useLinkedInPeople(); const wide = useWide();
  const [who, setWho] = useState("all"); const pl = usePlan();
  // One week opens on this week until Wednesday, then on next week (what's still to come); two weeks start this Monday.
  const [moved, setStart] = useState<Date | null>(null);
  // Set-up never hides real posts: drafts written in a chat show here before LinkedIn is set up, with
  // the set-up step as one line above them.
  const notSet = g.social.setup !== "done";
  if (notSet && !shown(g).length) return <SetupFirst />;
  // The panel shows one week; widened (or as the header's Calendar view), two weeks with a drafts lane.
  const big = view || (state.expanded && wide); const days = big ? 14 : 7;
  const start = moved ?? (() => { const m = mondayOf(new Date()); const dow = new Date().getDay(); if (!big && (dow === 0 || dow >= 4)) m.setDate(m.getDate() + 7); return m; })();
  const mine = (p: Post) => who === "all" || p.account === who;
  const all = shown(g).filter(mine);
  const needs = all.filter((p) => p.state === "review" || p.state === "ready").sort((a, b) => (a.slot ?? "9").localeCompare(b.slot ?? "9"));
  const waitingAi = all.filter((p) => p.state === "waiting_claude").length;
  const planned = shown(g).filter((p) => p.state === "planned").length;
  const writing = all.filter((p) => p.state === "writing").length;
  const photo = (acct: string) => li.all?.people.find((x) => x.person === acct)?.photo ?? null;
  const cal = (p: Post, day?: string): CalPost => ({ id: p.id, day, time: p.slot && p.state !== "posted" ? clock(p.slot) : p.state === "posted" ? "Posted" : "", title: p.title, who: goesOutAs(g, p), photo: photo(p.account), page: p.account === "page", format: kindLabel(p.kind), status: stateWord(p), why: p.from && p.from !== "You" ? p.from : undefined });
  const dated = all.filter((p) => p.state === "posted" ? !!(p.postedAt ?? p.slot) : !!p.slot).map((p) => cal(p, p.state === "posted" ? (p.postedAt && p.postedAt.length === 10 ? p.postedAt : dayKey(new Date(p.postedAt ?? p.slot!))) : dayKey(new Date(p.slot!))));
  const drafts = all.filter((p) => !p.slot && p.state !== "posted").map((p) => cal(p));
  const slots: CalSlot[] = g.social.slots.filter((s) => who === "all" || s.account === who).map((s) => ({ weekday: s.day, time: s.time, label: clock(`2000-01-01T${s.time}:00`), account: s.account }));
  const add = (day: string, s?: CalSlot) => { const id = gtm.writeNew("text", s?.account ?? (who === "all" ? "profile" : who)); gtm.moveSlot(id, new Date(`${day}T${s?.time ?? "09:00"}:00`).toISOString()); openArtifact(`post:${id}`); };
  const ppl = team(g).filter((p) => p.connected);
  const tabs: [string, string][] = [["all", msg("Everyone")], ...ppl.map((p) => [p.id, p.id === "profile" ? whoOf(g, "profile").name.split(" ")[0]! : p.name.split(" ")[0]!] as [string, string]), ["page", msg("Company page")]];
  const zone = zonePlace();
  return (
    <div className="flex flex-col gap-3">
      {notSet && <SetupLine />}
      <div className="flex flex-wrap items-center gap-2">
        <WeekNav start={start} onMove={setStart} label={rangeLabel(start, days)} />
        <span className="flex-1" />
        {planned > 0 && !g.social.weekApproved ? <Primary label={t("Approve the plan · {value1}", { value1: tn(planned, "{count} post", "{count} posts") })} onClick={() => gtm.approveWeek()} /> : <Primary label={t("Write a post")} onClick={() => openArtifact(`post:${gtm.writeNew("text", "profile")}`)} />}
        <Primary busy={!!pl.planning} label={pl.planning ? t("Planning…") : t("Plan next week")} variant="secondary" disabled={pl.planning} onClick={() => void pl.plan()} />
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">
        {needs.length ? <><button type="button" className="cursor-pointer font-medium text-accent-600 hover:underline" onClick={() => openArtifact(`post:${needs[0]!.id}`)}>{t("{value1} to approve", { value1: needs.length })}</button> · </> : null}
        {writing ? t("{writing} being written · ", { writing }) : ""}
        {waitingAi ? <><button type="button" className="cursor-pointer hover:underline" title={t("Connect your AI and they get written")} onClick={() => openSettings("ai")}>{t("{waitingAi} waiting for your AI", { waitingAi })}</button> · </> : null}
        {g.social.slots.length ? t("Posting {value1}", { value1: g.social.slots.map((s) => tx(DAYS[s.day]!)).join(", ") }) : t("No posting days yet")} · <button type="button" className="cursor-pointer hover:underline" onClick={() => openArtifact("voice")}>{t("Change")}</button>{zone ? t(" · times are {zone}", { zone }) : ""}
      </p>
      {pl.planning && <p className="flex items-center gap-2 px-1 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Your AI is planning next week · it's on Work while it runs")}</p>}
      {pl.err && <Warn>{tx(pl.err)}</Warn>}
      {tabs.length > 2 && <Tabs items={tabs} value={who} onChange={setWho} />}
      <PostCalendar start={start} days={days} posts={dated} drafts={drafts} slots={slots} compact={!big} onOpen={(id) => openArtifact(`post:${id}`)} onAdd={add} />
    </div>
  );
}
/** "8:30 AM" in the viewer's time. */
const clock = (iso: string) => new Date(iso).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });

// ---- One post --------------------------------------------------------------------------------------------------------
/** One post: LinkedIn's own preview (click to edit; saves as you type), your AI's edits, and what happens next. */
export function LivePost({ id }: { id: string }) {
  const g = useGtm(); const p = g.social.posts.find((x) => x.id === id);
  if (!p) return <div className="flex flex-col gap-3"><PanelTitle title={t("Post")} /><Line>{t("This post was deleted.")}</Line></div>;
  return <PostBody key={p.id} p={p} />;
}
function PostBody({ p }: { p: Post }) {
  const g = useGtm(); const { openArtifact } = useFrame(); const li = useLinkedInPeople();
  const [text, setText] = useState(p.text); const [editing, setEditing] = useState(!p.text.trim());
  const [device, setDevice] = useState<"desktop" | "phone">("desktop");
  const [tab, setTab] = useState("settings"); const [ask, setAsk] = useState(""); const [copied, setCopied] = useState(false); const [url, setUrl] = useState("");
  // Only a change from elsewhere (your AI, another tab) replaces what you type.
  const sent = useRef(p.text); const saveT = useRef<ReturnType<typeof setTimeout> | undefined>(undefined); const now = useRef(text); now.current = text;
  useEffect(() => { if (p.text !== sent.current) { sent.current = p.text; setText(p.text); } }, [p.text]);
  const flush = () => { clearTimeout(saveT.current); if (now.current !== sent.current) { sent.current = now.current; gtm.editPost(p.id, now.current); } };
  useEffect(() => () => flush(), []); // eslint-disable-line react-hooks/exhaustive-deps
  usePostResult(p);
  const known = useLoaded(); useEffect(() => { if (known) gtm.checkPost(p.id); }, [known, p.id, p.text, p.state]);
  const busy = p.state === "writing" || p.state === "waiting_claude";
  const type = (v: string) => { setText(v); now.current = v; if (busy) gtm.takeOver(p.id); clearTimeout(saveT.current); saveT.current = setTimeout(flush, 700); };
  // Writing it yourself takes it off your AI at once: while it was still "writing" with no words, the box never opened.
  const mine = () => { gtm.takeOver(p.id); setEditing(true); };
  const posted = p.state === "posted"; const hand = byHand(p);
  const red = p.flags.filter((f) => f.level === "red" && !f.done).length;
  const blank = blankIn(text); const noSend = cantSend(g, { ...p, text });
  const person = hand ? undefined : li.all?.people.find((x) => x.person === p.account);
  const gone = !hand && authorGone(p, li.all);   // the person or page it was approved for isn't connected any more
  const liBroken = !hand && !!li.all && (p.postAs ? gone : !person || person.status !== "active");
  const choose = () => { setTab("settings"); setTimeout(() => { const el = document.getElementById(`as-${p.id}`); el?.scrollIntoView({ block: "center" }); el?.focus(); }, 0); };
  const stop = p.writeFailed && busy ? t("Nothing written yet") : busy || p.editing ? t("Your AI is writing") : !text.trim() ? t("Write something first") : blank ? t("Fill the blank: {blank}", { blank }) : noSend ? noSend : red ? t("Clear the red checks first") : gone && p.state !== "posted" ? t("Choose who it goes out as") : "";
  const posting = p.state === "scheduled" && !!p.slot && p.slot <= new Date().toISOString();
  const name = goesOutAs(g, p);
  const late = !!p.failed?.reason.startsWith("Missed its time");
  const del = () => { gtm.removePost(p.id); void flushState(); openArtifact("week"); };   // saved at once, not after the usual pause: a post due now must not go out
  const action = posting ? <span className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Posting…")}</span>
    : p.state === "scheduled" ? <span className="flex gap-2"><Primary label={t("Post now")} variant="secondary" disabled={!!blank || !!noSend || gone} title={gone ? t("Choose who it goes out as") : blank ? t("Fill the blank: {blank}", { blank }) : noSend ?? undefined} onClick={() => { flush(); gtm.postNow(p.id); }} /><Primary label={t("Unschedule")} variant="ghost" onClick={() => gtm.unschedule(p.id)} /></span>
    : posted ? (p.postUrl ? <Primary label={t("See it on LinkedIn")} variant="secondary" href={p.postUrl} /> : null)
    : p.state === "ready" ? <Primary label={t("Back to drafts")} variant="ghost" onClick={() => gtm.unschedule(p.id)} />
    : p.failed && p.failed.reconnect && liBroken ? <Primary label={t("Reconnect LinkedIn")} onClick={() => openArtifact("connections")} />
    : p.failed ? <span className="flex flex-wrap gap-2">
        <Primary label={late ? t("Post it now") : t("Post again")} disabled={!!stop} title={stop || undefined} onClick={() => { flush(); gtm.postAgain(p.id); }} />
        {!!p.slot && p.slot > new Date().toISOString() ? <Primary label={t("Approve and schedule")} price={slotLabel(p.slot)} variant="secondary" disabled={!!stop} title={stop || undefined} onClick={() => { flush(); gtm.approvePost(p.id); }} />
          : <Primary label={t("Pick a new time")} variant="secondary" onClick={() => { setTab("settings"); setTimeout(() => { const el = document.getElementById(`when-${p.id}`) as HTMLInputElement | null; el?.scrollIntoView({ block: "center" }); el?.focus(); }, 0); }} />}
      </span>
    : <span className="flex flex-wrap gap-2">
        <Primary label={hand ? t("Approve") : t("Approve and schedule")} price={stop || (hand ? t("You post it") : slotLabel(p.slot ?? nextFreeSlot(g, p.account)))} disabled={!!stop} onClick={() => { flush(); gtm.approvePost(p.id); }} />
        {!hand && <ConfirmButton label={t("Post now")} variant="secondary" question={t("Post on {value1} LinkedIn now?", { value1: their(name) })} yes={t("Post now")} disabled={!!stop} title={stop || t("Posts it on {value1} LinkedIn now", { value1: their(name) })} onConfirm={() => { flush(); gtm.approvePost(p.id); gtm.postNow(p.id); }} />}
      </span>;
  const media = p.infographicId ? <PostPicture id={p.infographicId} width={520} /> : undefined;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-3 px-1">
        <div className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
          <h2 className="text-body-medium text-text-primary">{p.title}</h2>
          <p className="text-body-2-regular text-text-tertiary">{t("{value1} · {value2} · as {name}", { value1: stateWord(p), value2: when(g, p), name })}</p>
        </div>
        {action}
        {!posting && <ConfirmButton label={t("Delete post")} question={posted ? t("Delete it here? It stays on LinkedIn.") : t("Delete this post?")} yes={t("Delete")} onConfirm={del} />}
      </div>
      {p.failed && p.state === "review" && <Warn>{t("Couldn't post ({value1}): {value2}{value3}", { value1: atLabel(p.failed.at), value2: tx(p.failed.reason), value3: p.failed.reconnect ? t(" · it goes out by itself once LinkedIn is reconnected") : "" })}{gone && <> <button type="button" className="cursor-pointer font-medium underline" onClick={() => openArtifact("connections")}>{t("Reconnect LinkedIn")}</button> · <button type="button" className="cursor-pointer font-medium underline" onClick={choose}>{t("Choose who it goes out as")}</button></>}</Warn>}
      {!p.failed && liBroken && (p.state === "scheduled" || p.state === "review") && text.trim() && <Warn>{gone ? t("{name} isn't connected any more, so this post can't go out as them", { name: p.postAs?.name || t("Who it was approved for") }) : !person ? t("LinkedIn isn't connected, so it can't post yet") : person.error ? tx(person.error) : t("LinkedIn stopped accepting this connection")}. <button type="button" className="cursor-pointer font-medium underline" onClick={() => openArtifact("connections")}>{person || gone ? t("Reconnect LinkedIn") : t("Connect LinkedIn")}</button>{gone && <> · <button type="button" className="cursor-pointer font-medium underline" onClick={choose}>{t("Choose who it goes out as")}</button></>}</Warn>}
      {p.state === "ready" && (
        <Group title={t("Ready: you post it {value1}", { value1: p.account === "page" ? "on the company page" : "on LinkedIn" })}>
          <Row label={t("Copy the text, post it, then tell me")} value={<Primary label={copied ? t("Copied") : t("Copy text")} variant="secondary" onClick={async () => setCopied(await copyText(text))} />} />
          <Row label={<input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Its link on LinkedIn (optional)")} placeholder={t("Its link on LinkedIn (optional)")} value={url} onChange={(e) => setUrl(e.target.value)} className="h-9 w-full rounded-lg bg-background-primary-default px-3 text-body-2-regular outline-none ring-1 ring-border-button-default" />} value={<Primary label={t("I posted it")} onClick={() => gtm.markPosted(p.id, url)} />} />
        </Group>
      )}
      {p.prev !== undefined && !p.editing && !posted && <div className="flex items-center gap-2 rounded-xl bg-accent-500/8 px-3 py-2 text-body-2-regular text-accent-600"><RiArrowGoBackLine className="size-4" aria-hidden />{t("Your AI changed it.")}<Quiet className="ms-auto" onClick={() => gtm.undoAiEdit(p.id)}>{t("Undo")}</Quiet></div>}
      {p.editing && <p className="flex items-center gap-2 px-1 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Your AI:")}{p.editing} {t("· you can keep editing")}</p>}

      <div className="flex items-center justify-between gap-2 px-1">
        <SegmentedControl aria-label={t("Preview")} selectedKeys={new Set([device])} onSelectionChange={(k) => setDevice(String([...k][0] ?? "desktop") as "desktop" | "phone")}>
          <SegmentedControlItem id="desktop"><RiComputerLine className="size-4" aria-hidden />{t("Desktop")}</SegmentedControlItem>
          <SegmentedControlItem id="phone"><RiSmartphoneLine className="size-4" aria-hidden />{t("Phone")}</SegmentedControlItem>
        </SegmentedControl>
        <span className="text-body-2-regular text-text-tertiary tabular-nums">{text.length} / 3,000</span>
      </div>
      {busy && !text.trim() && p.writeFailed ? (
        <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-12 text-center">
          <p className="text-body-medium text-text-primary">{t("Your AI couldn't write it")}</p>
          <Line>{tx(p.writeFailed)}</Line>
          <span className="flex flex-wrap justify-center gap-2"><WriteNow id={p.id} /><Primary label={t("Write it yourself")} variant="ghost" onClick={mine} /></span>
        </div>
      ) : busy && !text.trim() ? (
        <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-12 text-center">
          <RiLoader4Line className="size-6 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />
          <p className="text-body-medium text-text-primary">{p.state === "writing" ? t("Your AI is writing…") : t("Waiting for your AI")}</p>
          <Line>{t("You can leave; it keeps writing. Or")}<button type="button" className="cursor-pointer underline" onClick={mine}>{t("write it yourself")}</button>.</Line>
          {p.state === "waiting_claude" && <WriteNow id={p.id} />}
        </div>
      ) : editing && !posted ? (
        <div className="rounded-2xl bg-background-primary-default p-4 ring-1 ring-separator-border">
          <AutoTextarea aria-label={t("Post text")} autoFocus value={text} placeholder={p.kind === "poll" ? t("The question, then each answer on its own line starting with ◯") : t("Write your post")} onChange={(e) => type(e.target.value)} onBlur={flush} className="min-h-40 w-full resize-none bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
          <div className="flex justify-end pt-2"><Primary label={t("Done editing")} variant="secondary" onClick={() => { flush(); setEditing(false); }} /></div>
        </div>
      ) : (
        <button type="button" onClick={() => !posted && setEditing(true)} title={posted ? undefined : t("Click to edit")} className="cursor-text rounded-2xl text-start">
          <LinkedInPost who={{ name, short: p.account === "page" ? "Company page" : "", photo: person?.photo ?? "" }} text={text} media={media} when={posted ? t("Posted") : t("Now")} device={device} />
        </button>
      )}
      {!posted && !busy && text.trim() && (
        <div className="flex flex-wrap gap-1.5 px-1">
          {EDITS.map((q) => <button key={q} type="button" disabled={!!p.editing} onClick={() => { flush(); gtm.aiEdit(p.id, q); }} className="flex min-h-11 cursor-pointer items-center rounded-full border border-separator-border bg-background-primary-default px-3 text-body-2-regular text-text-secondary hover:bg-background-secondary-default disabled:opacity-50 lg:min-h-8">{tx(q)}</button>)}
          <input aria-label={t("Tell your AI what to change")} placeholder={t("Or say what to change…")} value={ask} onChange={(e) => setAsk(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && ask.trim()) { flush(); gtm.aiEdit(p.id, ask.trim()); setAsk(""); } }}
            className="h-11 min-w-48 flex-1 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500 lg:h-8" />
        </div>
      )}

      <Tabs items={[["settings", msg("Post settings")], ["checks", red ? t("Checks · {red} to fix", { red }) : msg("Checks")], ["history", msg("History")]]} value={tab} onChange={setTab} />
      {tab === "settings" && (
        <Group>
          <Row label={p.state === "scheduled" ? t("Goes out as") : t("Posts as")} value={posted ? name : <select id={`as-${p.id}`} aria-label={t("Posts as")} value={authorValue(p, li.all)} onChange={(e) => { const c = authorOf(e.target.value, li.all); gtm.setAccount(p.id, c.account, c.author); }} className="h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular ring-1 ring-border-button-default">
            {authorChoices(p, team(g).filter((x) => x.connected || x.id === "profile" || x.id === p.account).map((x) => ({ id: x.id, name: x.id === "profile" ? whoOf(g, "profile").name : x.name })), li.all).map((x) => <option key={x.value} value={x.value} disabled={x.gone}>{x.page ? t("{name} (page)", { name: x.name }) : x.gone ? t("{name} (not connected)", { name: x.name || t("Who it was approved for") }) : x.name}</option>)}
            <option value="page">{t("Company page (you post it)")}</option>
          </select>} />
          <Row label={t("When")} value={posted || hand ? when(g, p) : <input id={`when-${p.id}`} aria-label={t("When")} type="datetime-local" value={toLocal(p.slot ?? nextFreeSlot(g, p.account))} onChange={(e) => e.target.value && gtm.moveSlot(p.id, new Date(e.target.value).toISOString())} className="h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular ring-1 ring-border-button-default" />} />
          <Row label={t("Format")} value={posted || busy ? tx(kindLabel(p.kind)) : <select aria-label={t("Format")} value={p.kind} onChange={(e) => gtm.setKind(p.id, e.target.value as Post["kind"])} className="h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular ring-1 ring-border-button-default">{KINDS.map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select>} />
          <Row label={t("First comment")} sub={t("The link goes here, so the post isn't held back")} value={<input aria-label={t("First comment")} disabled={posted} placeholder={t("Link goes here")} value={p.firstComment ?? ""} onChange={(e) => gtm.setFirstComment(p.id, e.target.value)} className="h-9 w-56 rounded-lg bg-background-primary-default px-2 text-body-2-regular ring-1 ring-border-button-default" />} />
          {p.from && p.from !== "You" && <Row label={t("Idea from")} sub={p.from} />}
          {p.infographicId ? <Row label={p.kind === "carousel" ? t("Slides") : t("Picture")} sub={posted ? undefined : t("Goes out with the post")} value={<span className="flex gap-1"><Primary label={t("Open")} variant="ghost" onClick={() => openArtifact(`picture:${p.infographicId}`)} />{!posted && <Primary label={t("Remove")} variant="ghost" onClick={() => gtm.detachInfographic(p.id)} />}</span>} />
            : !posted && !busy && (p.kind === "carousel" || p.kind === "image") ? <Row label={p.kind === "carousel" ? t("Slides") : t("Picture")} sub={t("Made from this post's words, in your style")} value={<Primary label={p.kind === "carousel" ? t("Make the slides") : t("Make the picture")} variant="secondary" disabled={!text.trim()} title={text.trim() ? undefined : t("Write the post first")} onClick={() => { flush(); openArtifact(`picture-new:${p.id}:${p.kind === "carousel" ? "carousel" : "single"}`); }} />} />
            : !posted && !busy && !p.igOff && text.trim() && fromPost(text, p.angle) ? <Row label={t("Would make a good infographic")} sub={t("Its list or steps, as a picture")} value={<span className="flex gap-1"><Primary label={t("Make one")} variant="secondary" onClick={() => { flush(); openArtifact(`picture-new:${p.id}`); }} /><Primary label={t("Not for this post")} variant="ghost" onClick={() => gtm.skipInfographic(p.id)} /></span>} />
            : null}
        </Group>
      )}
      {tab === "checks" && (
        <Group>
          {p.flags.length === 0 && <Row label={t("All clear")} />}
          {p.flags.map((f) => <Row key={f.id} label={<span className={f.done ? "text-text-tertiary" : "text-text-primary"}>{tx(f.text)}</span>} sub={tx(f.fix)} value={f.done ? <Status size="sm">{t("Done")}</Status> : <span className="flex gap-1"><Primary label={t("Fix with your AI")} variant="secondary" disabled={!!p.editing} onClick={() => { flush(); gtm.fixFlag(p.id, f.id, "claude"); }} /><Primary label={t("It's OK")} variant="ghost" onClick={() => gtm.fixFlag(p.id, f.id, "ok")} /></span>} />)}
          {p.unmet?.length ? <Row label={t("Rules your AI didn't meet")} sub={p.unmet.map((line) => tx(line)).join("; ")} /> : null}
        </Group>
      )}
      {tab === "history" && <Group>{p.log.length ? p.log.slice(0, 12).map((l, i) => <Row key={i} label={tx(l.text)} sub={atLabel(l.at)} />) : <Row label={t("Nothing yet")} />}</Group>}
    </div>
  );
}
const toLocal = (iso: string) => { const d = new Date(iso); d.setMinutes(d.getMinutes() - d.getTimezoneOffset()); return d.toISOString().slice(0, 16); };

/** Write it now with your AI (after a reload, or when it stopped). */
function WriteNow({ id }: { id: string }) {
  const [busy, setBusy] = useState(false);
  return <Primary busy={!!busy} label={busy ? t("Writing…") : t("Write it now")} disabled={busy} onClick={async () => { setBusy(true); const { liveWritePost } = await import("@/lib/gtm/livewrite"); await liveWritePost(id); setBusy(false); }} />;
}

/** Once a post's time has come the worker posts it; check the server's copy until it shows Posted or Couldn't post. */
function usePostResult(p: Post) {
  const due = p.state === "scheduled" && !!p.slot && p.slot <= new Date(Date.now() + 60_000).toISOString();
  useEffect(() => {
    if (!due) return;
    let stop = false;
    const look = () => fetch("/api/state?key=gtm", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => {
      const sp = (j?.doc?.social?.posts ?? []).find((x: Post) => x.id === p.id) as Post | undefined;
      if (!stop && sp && (sp.state === "posted" || (sp.state === "review" && sp.failed))) gtm.takePostResult(sp);
    }).catch(() => {});
    const stopPoll = everyVisible(look, 6000); void look();
    return () => { stop = true; stopPoll(); };
  }, [due, p.id]);
}

// ---- Who posts -------------------------------------------------------------------------------------------------------
/** Everyone who posts: their LinkedIn, their days, a connect link for a teammate (copied, never shown to retype). */
export function LivePeople() {
  const g = useGtm(); const li = useLinkedInPeople(); const { openArtifact } = useFrame();
  const [name, setName] = useState(""); const [note, setNote] = useState<Record<string, string>>({});
  const ppl = team(g);
  const link = async (id: string, n: string) => {
    const r = await li.invite(id, n);
    if (!r.url) { setNote((x) => ({ ...x, [id]: r.error ?? t("Couldn't make a link · try again") })); return; }
    gtm.invitePerson(id);
    setNote((x) => ({ ...x, [id]: "" })); void copyText(r.url).then((ok) => setNote((x) => ({ ...x, [id]: ok ? t("Copied · send it to {name} · lasts 7 days", { name: n.split(" ")[0] }) : t("Copy didn't work · try again") })));
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Who posts")} sub={t("{value1} connected · each posts as themselves", { value1: ppl.filter((p) => p.connected).length })} />
      <Group>
        {ppl.map((p) => {
          const srv = li.all?.people.find((x) => x.person === p.id);
          const on = srv ? srv.status === "active" : p.connected;
          const who = p.id === "profile" ? whoOf(g, "profile").name : p.name;
          // Days from the same place Voice and days edits (the posting slots), plus any set on the person.
          const days = [...new Set([...g.social.slots.filter((x) => x.account === p.id).map((x) => x.day), ...p.days])].sort((x, y) => x - y);
          const role = p.role || (p.id === "profile" ? (who === "You" ? "" : t("You")) : t("Teammate"));
          return <Row key={p.id} label={who} sub={note[p.id] || `${[role, days.length ? days.map((d) => tx(DAYS[d]!)).join(", ") : t("no days yet")].filter(Boolean).join(" · ")}${srv?.error ? ` · ${tx(srv.error)}` : ""}`}
            value={on ? <Status size="sm">{t("Connected")}</Status> : p.id === "profile" ? <Primary label={t("Connect LinkedIn")} onClick={() => openArtifact("connections")} /> : <span className="flex gap-1"><Primary label={t("Copy connect link")} variant="secondary" onClick={() => void link(p.id, p.name)} /><ConfirmButton label={t("Remove teammate")} question={t("Remove {value1}?", { value1: p.name })} onConfirm={() => gtm.removePerson(p.id)} /></span>} />;
        })}
      </Group>
      <div className="flex gap-2 px-1">
        <input aria-label={t("Teammate's name")} placeholder={t("Teammate's name")} value={name} onChange={(e) => setName(e.target.value)} className="h-9 flex-1 rounded-lg bg-background-primary-default px-3 text-body-2-regular outline-none ring-1 ring-border-button-default" />
        <Primary label={t("Add a teammate")} variant="secondary" disabled={!name.trim() || ppl.length >= 20} onClick={() => { gtm.addPerson(name.trim(), ""); setName(""); }} />
      </div>
      <Line>{t("Each teammate opens their link (no account needed), connects their own LinkedIn, and posts on their own days.")}</Line>
    </div>
  );
}

// ---- Header views ----------------------------------------------------------------------------------------------------
/** Calendar, Posts and Results, from the real posts. */
export function LiveViewList({ which }: { which: "calendar" | "posts" | "results" }) {
  const g = useGtm(); const { openArtifact } = useFrame();
  if (which === "results") return <LiveResults g={g} />;
  if (which === "calendar") return <LiveWeek view />;
  // Posts: what waits for you (drafts from a chat or the planner, marked Draft) above what's been posted.
  const posted = shown(g).filter((p) => p.state === "posted").sort((x, y) => (y.postedAt ?? "").localeCompare(x.postedAt ?? ""));
  const coming = shown(g).filter((p) => p.state !== "posted").sort((x, y) => (x.slot ?? "9").localeCompare(y.slot ?? "9"));
  const draft = (p: Post) => p.state === "review" || p.state === "planned" || p.state === "writing" || p.state === "waiting_claude";
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-3 px-1">
        <p className="flex-1 text-body-2-regular text-text-tertiary">{coming.length ? t("{value1} coming · {value2} posted", { value1: tn(coming.length, "{count} post", "{count} posts"), value2: posted.length }) : t("{value1} posted", { value1: tn(posted.length, "{count} post", "{count} posts") })}</p>
        <Primary label={t("Write a post")} onClick={() => openArtifact(`post:${gtm.writeNew("text", "profile")}`)} />
      </div>
      {g.social.setup !== "done" && coming.length > 0 && <SetupLine />}
      {coming.length > 0 && <Group title={t("Coming up")}>{coming.map((p) => <Row key={p.id} label={p.title} sub={`${tx(when(g, p))} · ${goesOutAs(g, p)} · ${tx(kindLabel(p.kind))}`} value={<span className="flex items-center gap-1.5">{draft(p) && <Status size="sm">{t("Draft")}</Status>}<Status size="sm">{tx(stateWord(p))}</Status></span>} onClick={() => openArtifact(`post:${p.id}`)} />)}</Group>}
      <Group title={coming.length ? t("Posted") : undefined}>{posted.length ? posted.map((p) => <Row key={p.id} label={p.title} sub={`${tx(when(g, p))} · ${goesOutAs(g, p)} · ${tx(kindLabel(p.kind))}`} value={<Status size="sm">{tx(stateWord(p))}</Status>} onClick={() => openArtifact(`post:${p.id}`)} />)
        : <Row label={t("Nothing posted yet")} sub={coming.length ? t("Approve a post above and it goes out on its day") : t("Ask LinkedIn in the chat to write a post, or press Write a post. Posts you approve show up here.")} />}</Group>
    </div>
  );
}
function LiveResults({ g }: { g: Gtm }) {
  const posted = shown(g).filter((p) => p.state === "posted");
  const withStats = posted.filter((p) => p.stats);
  const sum = (k: "impressions" | "reactions" | "comments") => withStats.reduce((s, p) => s + (p.stats?.[k] ?? 0), 0);
  return (
    <div className="flex flex-col gap-3">
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("{value1} posted{value2}", { value1: tn(posted.length, "{count} post", "{count} posts"), value2: withStats.length ? ` · ${sum("impressions").toLocaleString("en-US")} impressions · ${sum("reactions")} reactions · ${sum("comments")} comments` : " · see each post's numbers on LinkedIn" })}</p>
      <Group>{posted.length ? posted.map((p) => <Row key={p.id} label={p.title} sub={`${tx(when(g, p))} · ${goesOutAs(g, p)}`} value={p.stats ? tn(p.stats.impressions, "{count} impression", "{count} impressions") : p.postUrl ? <a className="text-accent-600 hover:underline" href={p.postUrl} target="_blank" rel="noreferrer">{t("See on LinkedIn")}</a> : undefined} />)
        : <Row label={t("Nothing posted yet")} sub={t("Once you post from here, each post and its numbers show up here")} />}</Group>
    </div>
  );
}

// ---- Chat starts -----------------------------------------------------------------------------------------------------
/** A real company's first LinkedIn step in the chat, from its saved LinkedIn: set up first, else plan or write. */
export function LiveStart({ what }: { what: "setup" | "plan" | "post" | "people" | "carousel" | "infographic" | "trending" | "comment" }) {
  const g = useGtm(); const { openArtifact } = useFrame();
  const ready = g.social.setup === "done";
  const posts = shown(g); const need = posts.filter((p) => p.state === "review" || p.state === "ready").length;
  const card = (title: string, line: string, act: ReactNode) => (
    <div className="flex flex-col gap-3 rounded-2xl bg-background-primary-default p-4 ring-1 ring-separator-border">
      <div className="flex flex-col gap-0.5"><p className="text-body-medium text-text-primary">{title}</p><p className="text-body-2-regular text-text-secondary">{line}</p></div>
      <div className="flex flex-wrap gap-2">{act}</div>
    </div>
  );
  if (what === "people") return card(t("Who posts"), t("{value1} connected. Each teammate connects their own LinkedIn and posts as themselves.", { value1: team(g).filter((p) => p.connected).length }), <Primary label={t("Open who posts")} onClick={() => openArtifact("people")} />);
  if (what === "trending") return card(t("What to post about"), t("What's trending on X and LinkedIn for your topics, and talking points your AI draws from it."), <Primary label={t("Open trending")} onClick={() => openArtifact("trending")} />);
  if (what === "comment") return card(t("Comment today"), t("Posts on your topics worth a comment, each with a draft from your AI. You post them yourself."), <Primary label={t("Open comments")} onClick={() => openArtifact("comments")} />);
  if (what === "carousel" || what === "infographic") { const n = (g.social.infographics ?? []).filter((x) => x.v2).length;
    return card(what === "carousel" ? t("Make a carousel") : t("Make an infographic"), t("Your AI writes the words; it's made in your {value1} and checked. From a post, content you have, or an idea.", { value1: g.social.igLooks?.[0] ? `main style (${g.social.igLooks[0].name})` : "style" }),
      <><Primary label={what === "carousel" ? t("Make a carousel") : t("Make an infographic")} onClick={() => openArtifact(what === "carousel" ? "picture-new::carousel" : "picture-new")} />{n > 0 && <Primary label={t("Open pictures · {n}", { n })} variant="secondary" onClick={() => openArtifact("pictures")} />}</>); }
  if (!ready || what === "setup") return card(ready ? t("Your voice and posting days") : t("Set up LinkedIn"), ready ? t("{value1} posting days a week. Change them any time.", { value1: g.social.slots.length }) : t("Connect your LinkedIn, then your voice and posting days · about 2 minutes. Nothing posts without your yes."),
    <><Primary label={ready ? t("Open voice and days") : t("Set your voice")} onClick={() => openArtifact("voice")} />{!ready && !g.social.accounts.profile.connected && <Primary label={t("Connect LinkedIn")} variant="secondary" onClick={() => openArtifact("connections")} />}</>);
  if (what === "post") return card(t("Write a post"), t("Your AI writes it in your voice; you approve it before it goes out."), <><Primary label={t("Write a post")} onClick={() => openArtifact(`post:${gtm.writeNew("text", "profile")}`)} /><Primary label={t("Open the week")} variant="secondary" onClick={() => openArtifact("week")} /></>);
  return card(t("Your week"), t("{value1} coming · {need} need you.", { value1: tn(posts.filter((p) => ["planned", "writing", "scheduled"].includes(p.state)).length, "{count} post", "{count} posts"), need }), <><Primary label={t("Open the week")} onClick={() => openArtifact("week")} /><Primary label={t("Plan next week")} variant="secondary" onClick={() => openArtifact("week")} /></>);
}
