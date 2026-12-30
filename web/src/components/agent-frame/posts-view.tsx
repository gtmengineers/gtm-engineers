"use client";
// Your posts: the accounts the app reads, how each post did against that platform's usual, and what works (each lesson
// with the posts behind it; a yes puts it in every later draft).
import { useState, type ReactNode } from "react";
import type { Lesson, OwnPost, PostAccount, PostPlatform } from "@/contracts/frame";
import { useView } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { runAction } from "@/lib/data/hooks";
import { msg, t, tn, tx } from "@/lib/i18n";
import { ConnectButton } from "./live-jobs";
import { Card, Group, LoadFailed, Primary, Row, Skeleton, Tabs, Toggle, ToolLogo } from "./ui";

const NAME: Record<PostPlatform, string> = { linkedin: "LinkedIn", x: "X", threads: "Threads", instagram: "Instagram", substack: "Substack", newsletter: msg("Newsletter") };
const HINT: Partial<Record<PostPlatform, string>> = { linkedin: "linkedin.com/in/your-name", substack: "yourname.substack.com", x: "@yourname", threads: "@yourname", instagram: "@yourname" };
const COUNTS: [string, string][] = [["views", msg("Views")], ["reach", msg("Reach")], ["likes", msg("Likes")], ["comments", msg("Comments")], ["reposts", msg("Reposts")], ["saves", msg("Saves")],
  ["sent", msg("Sent")], ["opens", msg("Opens")], ["clicks", msg("Clicks")], ["subscribers", msg("New subscribers")]];

const n0 = (x: number) => x.toLocaleString("en-US", { maximumFractionDigits: 1 });
const day = (iso?: string | null) => (iso ? new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
const failed = (what: string) => (e: unknown) => { toast(what, { description: e instanceof Error ? e.message : String(e), status: "error" }); };
/** A platform's result: responses, or for an email the share who opened it. */
const result = (platform: PostPlatform, x: number) => (platform === "newsletter" ? `${n0(x)}%` : n0(x));

function AccountRow({ a }: { a: PostAccount }) {
  const [busy, setBusy] = useState(false);
  const act = (go: Promise<unknown>) => { setBusy(true); void go.catch(failed(t("Didn't save"))).finally(() => setBusy(false)); };
  const shown = a.handle === "your account" ? t("Your account") : a.handle.replace(/^https:\/\/www\./, "");
  return (
    <Row label={tx(NAME[a.platform])} sub={<>{shown} · {a.error ? <span className="text-text-primary">{tx(a.error)}</span> : a.on ? tn(a.posts, "{count} post read", "{count} posts read") : t("Not being read")}{a.readAt && !a.error ? ` · ${t("last read {day}", { day: day(a.readAt) })}` : ""}</>}>
      <Toggle label={t("Read {name} daily", { name: tx(NAME[a.platform]) })} on={a.on} disabled={busy} onChange={(on) => act(runAction("chief.postAccountSet", { id: a.id, on }))} />
      <Primary compact variant="ghost" label={t("Remove")} disabled={busy} title={t("Its posts go too. Lessons you kept stay.")} onClick={() => act(runAction("chief.postAccountRemove", { id: a.id }))} />
    </Row>
  );
}

/** One place they post: its logo, what reading it costs, and one button. Add opens the field for their name there. */
function PlaceRow({ p, has, children }: { p: { key: PostPlatform; name: string; monthUsd: number }; /** One of theirs is already read. */ has: boolean; children?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const [handle, setHandle] = useState("");
  const [busy, setBusy] = useState(false);
  const month = p.monthUsd < 0.01 ? t("under $0.01 a month") : t("about ${usd} a month", { usd: p.monthUsd.toFixed(2) });
  const add = async () => {
    setBusy(true);
    try {
      const r = await runAction("chief.postAccountAdd", { platform: p.key, handle });
      if (r.error) toast(t("Added, but it couldn't be read"), { description: tx(r.error), status: "error" }); else { toast(t("Reading it daily from now"), { status: "success" }); setHandle(""); setOpen(false); }
    } catch (e) { failed(t("Didn't add it"))(e); }
    setBusy(false);
  };
  return (
    <div data-place={p.key} className="border-b border-separator-border last:border-b-0">
      <Row className="border-b-0" label={<span className="flex items-center gap-2"><ToolLogo name={p.name} size={24} />{p.name}</span>} sub={t("Your public posts, once a day · {price} on your data key", { price: month })}>
        <Primary compact variant={open ? "ghost" : "secondary"} label={open ? t("Cancel") : has ? t("Add another") : t("Add")} disabled={busy} onClick={() => setOpen(!open)} />
      </Row>
      {open && (
        <form className="flex flex-col gap-2 pb-3 pe-3" onSubmit={(e) => { e.preventDefault(); if (handle.trim() && !busy) void add(); }}>
          <span className="flex flex-wrap items-center gap-2">
            <input autoFocus value={handle} onChange={(e) => setHandle(e.target.value)} placeholder={HINT[p.key]} aria-label={t("Your {name} account", { name: p.name })} disabled={busy}
              className="h-9 min-w-[180px] flex-1 rounded-lg border border-separator-border bg-background-primary-default px-2.5 text-body-regular text-text-primary" />
            <Primary compact label={t("Start reading")} busy={busy} disabled={busy || !handle.trim()} onClick={() => void add()} />
          </span>
          {children}
        </form>
      )}
    </div>
  );
}

function LessonCard({ l }: { l: Lesson }) {
  const [busy, setBusy] = useState("");
  const say = async (state: "on" | "off" | "no") => {
    setBusy(state);
    try { await runAction("chief.lessonDecide", { id: l.id, state }); if (state === "on") toast(t("The next drafts follow it"), { status: "success" }); }
    catch (e) { failed(t("Didn't save"))(e); }
    setBusy("");
  };
  const behind = l.metric === "opened"
    ? tn(l.posts.length, "{count} issue like this: {with} opened it. The others: {without}.", "{count} issues like this: {with} opened them. The others: {without}.", { with: result(l.platform, l.with), without: result(l.platform, l.without) })
    : tn(l.posts.length, "{count} post like this got {with} responses. The others: {without}.", "{count} posts like this got {with} responses. The others: {without}.", { with: result(l.platform, l.with), without: result(l.platform, l.without) });
  const o = l.outcome;
  return (
    <Card title={l.rule} meta={tx(NAME[l.platform])} className="bg-background-secondary-default" footer={
      l.state === "suggested" ? <><Primary compact label={t("Use this from now on")} busy={busy === "on"} disabled={!!busy} onClick={() => void say("on")} /><Primary compact variant="ghost" label={t("No")} disabled={!!busy} onClick={() => void say("no")} /></>
        : <><Toggle label={t("Use this lesson")} on={l.state === "on"} disabled={!!busy} onChange={(on) => void say(on ? "on" : "off")} /><span className="text-body-2-regular text-text-secondary">{l.state === "on" ? t("Every new draft follows it") : t("Not used")}</span></>}>
      <p className="text-body-2-regular text-text-secondary">{l.why} {behind}</p>
      {o && <p className="pt-1 text-body-2-regular text-text-primary">{t("Since you said yes: {after}. Before: {before}.", { after: result(l.platform, o.after), before: result(l.platform, o.before) })}</p>}
    </Card>
  );
}

function PostRow({ p }: { p: OwnPost }) {
  const counts = COUNTS.filter(([k]) => p.numbers[k] != null).map(([k, name]) => `${tx(name)} ${n0(p.numbers[k]!)}`).join(" · ");
  const times = p.score != null && p.usual ? p.score / p.usual : null;
  const first = p.text.split("\n").find((x) => x.trim()) ?? t("Post");
  return (
    <Row label={p.url && /^https?:/.test(p.url) ? <a href={p.url} target="_blank" rel="noreferrer" className="line-clamp-2 hover:underline">{first}</a> : <span className="line-clamp-2">{first}</span>}
      sub={[tx(NAME[p.platform]), day(p.at), counts].filter(Boolean).join(" · ")}
      value={times != null ? <span title={t("Against your usual on {name}", { name: tx(NAME[p.platform]) })}>{t("{times}× usual", { times: times.toFixed(1) })}</span> : undefined} />
  );
}

/** `inside`: on the Data page, which has the heading. */
export function PostsView({ inside = false }: { inside?: boolean } = {}) {
  const v = useView("chief.posts");
  const [tab, setTab] = useState("all");
  const [busy, setBusy] = useState("");
  const d = v.data;
  if (v.error && !d) return <LoadFailed onRetry={() => void v.refetch()} />;
  if (!d) return <Skeleton rows={5} />;
  const s = d.summary;
  const seen = [...new Set(d.rows.map((p) => p.platform))];
  const rows = tab === "all" ? d.rows : d.rows.filter((p) => p.platform === tab);
  const look = async () => {
    setBusy("look");
    try { const r = await runAction("chief.postsReview", {}); toast(tx(r.said), { status: "success" }); } catch (e) { failed(t("Couldn't look just now"))(e); }
    setBusy("");
  };
  const read = async () => {
    setBusy("read");
    try { const r = await runAction("chief.postsRead", {}); toast(r.read ? t("Read again") : t("Already up to date"), { status: "success" }); } catch (e) { failed(t("Couldn't read just now"))(e); }
    setBusy("");
  };
  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-1">
        {!inside && <h1 className="text-headline-medium text-text-primary">{t("Post results")}</h1>}
        <p className="text-body-regular text-text-secondary">{s.review ? tx(s.review.said) : d.rows.length ? t("The first look comes once a platform has {count} posts at least two days old.", { count: String(s.enough) }) : t("Add the places you post. Your agents read how each post did, tell you what works each week, and write the next ones that way.")}</p>
      </header>
      {s.lessons.length > 0 && <section className="flex flex-col gap-2" aria-label={t("What works for you")}><h2 className="px-1 text-body-medium text-text-secondary">{t("What works for you")}</h2>{s.lessons.map((l) => <LessonCard key={l.id} l={l} />)}</section>}
      <Group title={t("Where you post")} action={s.accounts.some((a) => a.on) ? <Primary compact variant="ghost" label={t("Read now")} busy={busy === "read"} disabled={!!busy} onClick={() => void read()} /> : undefined}>
        {s.accounts.map((a) => <AccountRow key={a.id} a={a} />)}
        {s.platforms.filter((p) => p.add).map((p) => (
          <PlaceRow key={p.key} p={p} has={s.accounts.some((a) => a.platform === p.key)}>
            {p.key === "instagram" && !s.igConnected && <span className="flex items-center justify-between gap-3 text-body-2-regular text-text-secondary">{t("Or sign in for reach, views and saves too (Business or Creator accounts)")}<ConnectButton id="instagram-business" variant="secondary" /></span>}
          </PlaceRow>
        ))}
        {!s.newsletter && <Row label={<span className="flex items-center gap-2"><ToolLogo name="Mailchimp" size={24} />Mailchimp</span>} sub={t("Sign in and each issue's opens and clicks come in")}><ConnectButton id="mailchimp" variant="secondary" /></Row>}
        <Row label={t("Somewhere else")} sub={t("Paste the numbers, or drop the file you exported, in any chat and say \"save these results\"")} />
      </Group>
      {d.rows.length > 0 && (
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            {seen.length > 1 ? <Tabs label={t("Platform")} items={[["all", t("All")], ...seen.map((p) => [p, tx(NAME[p])] as [string, string])]} value={tab} onChange={setTab} /> : <h2 className="px-1 text-body-medium text-text-secondary">{t("Posts")}</h2>}
            <Primary compact variant="secondary" label={t("Look for what works now")} busy={busy === "look"} disabled={!!busy} onClick={() => void look()} />
          </div>
          <Group>{rows.map((p) => <PostRow key={`${p.platform}:${p.key}`} p={p} />)}</Group>
        </div>
      )}
    </div>
  );
}
