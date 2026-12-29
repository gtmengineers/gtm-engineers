"use client";
import { tx, t, msg, tn } from "@/lib/i18n";

// PR & Media on a real company's own PR, in the new look. Same server routes and rules as the old
// live screens (components/pr-outreach.tsx, /api/pr/*): story ideas from today's news on its topics, journalists from
// recent bylines, pitches written by the company's own AI and sent from its own mailbox after each is approved, coverage
// checked weekly. A pitch, a journalist, podcasts, reviews and lists, guest posts and settings open the old screen whole
// (live-resolve.tsx). The demo never reaches these: live-resolve.tsx answers only for a signed-in company.
import { centsPrice } from "@/lib/job-price";
import { RiExternalLinkLine } from "@remixicon/react";
import { useCallback, useEffect, useState } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { useCredits } from "@/lib/credits-store";
import { cents } from "@/lib/money";
import { everyVisible } from "@/lib/poll";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Ask, Warn } from "../../linkedin/_shared/cards";
import { SuggestedTopics } from "./suggest";
import { knownTopics, useCompanyProfile } from "@/components/agent-frame/suggest";

// ---- plumbing (as the old screens: the server's message is shown as it is)
async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}
function useLoad<T>(path: string, every = 0) {
  const [data, setData] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => { api<T>(path).then((d) => { setData(d); setErr(""); }).catch((e) => setErr((e as Error).message)); }, [path]);
  useEffect(() => { load(); return every ? everyVisible(load, every) : undefined; }, [load, every]);
  return { data, setData, err, load };
}
function useBusy() {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState(""); const [note, setNote] = useState("");
  const run = async <T,>(what: string, f: () => Promise<T>): Promise<T | undefined> => { setBusy(what); setErr(""); setNote(""); try { return await f(); } catch (e) { setErr((e as Error).message); return undefined; } finally { setBusy(""); } };
  return { busy, err, note, setNote, setErr, run };
}
/** An action's usual price, as the old screens' CreditTag (small grey text on the button). */
function usePrice(action: string, times = 1): string | undefined {
  const p = useCredits()?.prices?.[action];
  return p === undefined ? undefined : p === 0 ? undefined : centsPrice(p * times);
}
const short = (d: string | null | undefined) => (d ? new Date(d).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const Flash = ({ err, note }: { err: string; note?: string }) => <>{err && <Warn>{tx(err)}</Warn>}{note && <Done>{note}</Done>}</>;
const Ext = ({ href, children }: { href: string; children: React.ReactNode }) => <a href={href} target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-1 hover:underline">{children}<RiExternalLinkLine className="size-3.5 shrink-0 text-text-tertiary" aria-hidden /></a>;
const KIND_LABEL: Record<string, string> = { react: msg("React to news"), data: msg("Data story"), launch: msg("Launch"), expert: msg("Expert comment") }; // data-ok: the angle kinds' names

type Ov = { setup?: { id: string; label: string; done: boolean; why: string }[]; topics: string[]; waiting: { approve: number; followUps: number; replied: number; queued: number }; stats: { coverage30: number; sent30: number; replied30: number } };
type ListRow = { id: string; name: string; count: number };

/** No topics yet: the one step that fills PR (its settings: topics, competitors, mailbox). */
function NoTopics({ onSaved }: { onSaved: () => void }) {
  const { openArtifact } = useFrame();
  const known = knownTopics(useCompanyProfile()).length > 0;
  if (known) return <div className="flex flex-col gap-4"><PanelTitle title={t("Story ideas")} sub={t("From today's news on your topics and competitors")} /><SuggestedTopics onSaved={onSaved} onEdit={() => openArtifact("setup")} /></div>;
  return <Empty agent="pr" title={t("Add your PR topics")} line={t("Story ideas and journalists come from today's news on your topics and competitors.")} action={<Primary label={t("Add your topics")} onClick={() => openArtifact("setup")} />} />;
}

/* ================================================================ Story ideas */

type Angle = { id: string; query: string; match: string; title: string; url: string; outlet: string; by: string; publishedAt: string | null; lines: Record<string, string | undefined>; draftState: string | null };
type Angles = { angles: Angle[]; lastScan: string | null; scan?: { state: "running" | "done" | "failed"; message: string; at: string } | null; reach?: { all: number; daily: number; units: number } };

export function LivePrIdeas() {
  const { openArtifact, openSettings } = useFrame();
  const { data, err, load } = useLoad<Angles>("/api/pr/angles");
  const ov = useLoad<Ov>("/api/pr/overview"); const lists = useLoad<{ lists: ListRow[] }>("/api/pr/lists");
  const b = useBusy(); const price = usePrice("pr.angle_scan"); const priceAll = usePrice("pr.angle_scan", data?.reach?.units); const [listId, setListId] = useState(""); const [gone, setGone] = useState<{ id: string; title: string } | null>(null);
  const running = data?.scan?.state === "running" || !!data?.angles.some((a) => a.draftState === "writing");
  useEffect(() => (running ? everyVisible(load, 5000) : undefined), [running, load]);
  if (ov.data && !ov.data.topics.length) return <NoTopics onSaved={() => { ov.load(); load(); }} />;
  if (!data) return err ? <LoadFailed what={t("story ideas")} onRetry={load} /> : <Skeleton rows={4} />;
  const ls = lists.data?.lists ?? []; const pick = listId || ls[0]?.id || "";
  const scanLine = data.scan && data.scan.state !== "running" && Date.now() - Date.parse(data.scan.at) < 6 * 3600_000 ? data.scan : null;
  const draft = (a: Angle, kind: string) => b.run("draft", async () => { const r = await api<{ id: string }>("/api/pr/pitches", { angleId: a.id, kind, listId: pick }); openArtifact(`pitch:${r.id}`); });
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Story ideas")} sub={data.lastScan ? t("Updated {value1} from today's news", { value1: short(data.lastScan) }) : t("From today's news on your topics and competitors")}
        right={<Primary label={running ? t("Reading today's news…") : t("Find story ideas")} price={price} disabled={!!b.busy || running}
          onClick={() => b.run("scan", async () => { const r = await api<{ started: boolean; message?: string }>("/api/pr/angles", { action: "scan" }); if (!r.started && r.message) b.setNote(r.message); load(); })} />} />
      <Flash err={b.err || err} note={b.note} />
      {data.reach && data.reach.all > data.reach.daily && <Group><Row label={t("{daily} of your {all} topics, offerings and competitors are read each day, in turns", { daily: data.reach.daily, all: data.reach.all })}
        value={<Primary label={t("Read all {all} now", { all: data.reach.all })} variant="secondary" price={priceAll} disabled={!!b.busy || running}
          onClick={() => b.run("scan-all", async () => { const r = await api<{ started: boolean; message?: string }>("/api/pr/angles", { action: "scan", all: true }); if (!r.started && r.message) b.setNote(r.message); load(); })} />} /></Group>}
      {gone && <Group><Row label={t("Dismissed “{title}”", { title: gone.title })} value={<Primary label={t("Undo")} variant="ghost" onClick={() => b.run("undo", async () => { await api(`/api/pr/angles/${gone.id}`, { undo: true }); setGone(null); load(); })} />} /></Group>}
      {scanLine && (scanLine.state === "failed" ? <Warn>{scanLine.message}</Warn> : <Done>{scanLine.message}</Done>)}
      {ls.length > 0 && <label className="flex items-center gap-2 px-1 text-body-2-regular text-text-tertiary">{t("Pitch to")} <select aria-label={t("List")} value={pick} onChange={(e) => setListId(e.target.value)} className="rounded-lg bg-background-secondary-default px-2 py-1 text-body-2-regular text-text-primary">{ls.map((l) => <option key={l.id} value={l.id}>{l.name} ({l.count})</option>)}</select></label>}
      {!data.angles.length ? <Empty agent="pr" title={t("No story ideas yet")} line={t("Find story ideas reads today's news on your topics and competitors.")} />
        : data.angles.map((a) => (
          <Group key={a.id} title={<span className="text-body-2-regular text-text-tertiary">{a.match === "competitor" ? t("Competitor: {query}", { query: a.query }) : t("Topic: {query}", { query: a.query })} · {a.outlet}{a.publishedAt ? ` · ${short(a.publishedAt)}` : ""}</span>}
            action={<Primary label={t("Dismiss")} variant="ghost" onClick={() => b.run("dismiss", async () => { await api(`/api/pr/angles/${a.id}`, {}); setGone({ id: a.id, title: a.title }); load(); })} />}>
            <Row label={<Ext href={a.url}>{a.title}</Ext>} sub={a.by || undefined} />
            {a.draftState === "writing" ? <Row label={t("Your AI is writing angles")} />
              : a.draftState === "waiting_ai" ? <Row label={t("Waiting for your AI")} value={<Primary label={t("Connect your AI")} variant="secondary" onClick={() => openSettings("ai")} />} />
              : Object.keys(KIND_LABEL).filter((k) => a.lines[k]).map((k) => (
                <Row key={k} label={a.lines[k]} sub={KIND_LABEL[k]}
                  value={pick ? <Primary label={t("Draft pitch")} variant="secondary" disabled={!!b.busy} onClick={() => void draft(a, k)} /> : <Primary label={t("Pick journalists")} variant="secondary" onClick={() => openArtifact("journalists")} />} />
              ))}
          </Group>
        ))}
    </div>
  );
}

/* ================================================================ Journalists */

type Jr = { id: string; name: string; outlet: string; beat: string; emailStatus: string; articles: { title: string; publishedAt: string | null }[]; blocked: string | null; recent?: string | null };
const emailLabel = (s: string) => (s === "verified" ? t("Email verified") : s === "catch_all" ? t("Email (accepts all)") : s === "missing" ? t("No email found") : t("No email yet"));

export function LivePrJournalists() {
  const { openArtifact } = useFrame();
  const [listId, setListId] = useState("");
  const { data, setData, err, load } = useLoad<{ journalists: Jr[]; lists: ListRow[] }>(`/api/pr/journalists${listId ? t("?list={listId}", { listId }) : ""}`);
  const b = useBusy(); const price = usePrice("pr.find_journalists");
  const [topic, setTopic] = useState(""); const [last, setLast] = useState(""); const [picked, setPicked] = useState<string[]>([]); const [to, setTo] = useState(""); const [name, setName] = useState("");
  if (!data) return err ? <LoadFailed what={t("journalists")} onRetry={load} /> : <Skeleton rows={4} />;
  const list = data.lists.find((l) => l.id === listId); const rows = data.journalists;
  const search = (more = false) => b.run("search", async () => {
    const r = await api<{ status: string; journalists: Jr[] }>("/api/pr/journalists", { topic, more });
    setLast(topic);
    if (r.status === "out_of_credits") throw new Error(t("Not enough in your wallet · add money in Settings › Plan & usage"));
    if (r.status === "failed") throw new Error(t("We couldn't read the news this time. Try again in a few minutes."));
    b.setNote(r.journalists.length ? t("{value1} wrote about “{topic}” lately.", { value1: tn(r.journalists.length, "{count} journalist", "{count} journalists"), topic }) : more ? t("Nobody new on “{topic}”. Try another topic.", { topic }) : t("No bylines found for “{topic}”. Try a broader topic.", { topic }));
    setData((d) => (d ? { ...d, journalists: [...r.journalists, ...d.journalists.filter((x) => !r.journalists.some((y) => y.id === x.id))] } : d));
  });
  const input = "min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Journalists")} sub={list ? `${list.name} · ${list.count}` : t("Who wrote about your topics lately")} />
      <div className="flex flex-wrap items-center gap-2 px-1">
        <input className={input} aria-label={t("Topic")} placeholder={t("Topic")} value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim().length > 2) void search(); }} />
        <Primary busy={b.busy === "search"} label={b.busy === "search" ? t("Reading bylines…") : t("Find journalists")} price={price} disabled={!!b.busy || topic.trim().length < 3} onClick={() => void search()} />
        {last && last === topic && <Primary label={t("Find more")} variant="secondary" price={price} title={t("The next articles on this topic, without the ones already read")} disabled={!!b.busy} onClick={() => void search(true)} />}
      </div>
      {data.lists.length > 0 && <div className="flex flex-wrap gap-1 px-1" role="group" aria-label={t("Lists")}>
        <Primary label={t("Everyone")} variant={listId ? "ghost" : "secondary"} onClick={() => setListId("")} />
        {data.lists.map((l) => <Primary key={l.id} label={`${l.name} ${l.count}`} variant={listId === l.id ? "secondary" : "ghost"} onClick={() => setListId(l.id)} />)}
      </div>}
      <Flash err={b.err || err} note={b.note} />
      {picked.length > 0 && <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2">
        <span className="text-body-2-medium text-text-primary">{t("{value1} picked", { value1: picked.length })}</span>
        <select aria-label={t("Add to list")} value={to} onChange={(e) => setTo(e.target.value)} className="rounded-lg bg-background-primary-default px-2 py-1 text-body-2-regular"><option value="">{t("Add to list…")}</option>{data.lists.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}<option value="new">{t("New list")}</option></select>
        {to === "new" && <input className={input} aria-label={t("List name")} placeholder={t("List name")} value={name} onChange={(e) => setName(e.target.value)} />}
        <Primary label={t("Add to list")} variant="secondary" disabled={!to || (to === "new" && !name.trim()) || !!b.busy} onClick={() => void b.run("add", async () => { const r = await api<{ listId: string }>("/api/pr/lists", { action: "add", listId: to === "new" ? null : to, name, ids: picked }); setPicked([]); setTo(""); setName(""); setListId(r.listId); })} />
        {list && <Primary label={t("Remove from {name}", { name: list.name })} variant="ghost" disabled={!!b.busy} onClick={() => void b.run("remove", async () => { for (const id of picked) await api("/api/pr/lists", { action: "remove", listId: list.id, id }); b.setNote(t("Removed {value1} from {value2}", { value1: picked.length, value2: list.name })); setPicked([]); load(); })} />}
        <Primary label={t("Pitch {length}", { length: picked.length })} disabled={!!b.busy} onClick={() => void b.run("pitch", async () => { const r = await api<{ id: string }>("/api/pr/pitches", { ids: picked, listId: listId || undefined, title: list ? t("Pitch to {value1}", { value1: list.name }) : undefined }); openArtifact(`pitch:${r.id}`); })} />
      </div>}
      {!rows.length ? <Empty agent="pr" title={list ? t("Nobody on this list yet") : t("No journalists yet")} line={t("Type a topic: we read who wrote about it lately.")} />
        : <Group>{rows.map((j) => (
          <div key={j.id} className="flex items-center gap-3 border-b border-separator-border pe-3 last:border-b-0">
            <input type="checkbox" aria-label={t("Pick {name}", { name: j.name })} checked={picked.includes(j.id)} onChange={() => setPicked((p) => (p.includes(j.id) ? p.filter((x) => x !== j.id) : [...p, j.id]))} className="size-4 shrink-0" />
            <div className="min-w-0 flex-1"><Row label={`${j.name} · ${j.outlet}`} sub={[j.beat, j.articles[0] ? `“${j.articles[0].title}” ${short(j.articles[0].publishedAt)}` : "", j.blocked ?? j.recent ?? ""].filter(Boolean).join(" · ")} value={emailLabel(j.emailStatus)} onClick={() => openArtifact(`journalist:${j.id}`)} /></div>
          </div>
        ))}</Group>}
      {err && <Primary label={t("Try again")} variant="ghost" onClick={load} />}
    </div>
  );
}

/* ================================================================ Pitches */

type PitchRow = { id: string; kind: string; title: string; angleKind: string; state: string; createdAt: string; drafts: number; ready: number; sent: number; replied: number; lastSent: string | null };
const pitchState = (x: PitchRow) => (x.state === "writing" ? t("Your AI is writing") : x.state === "waiting_ai" ? t("Waiting for your AI") : x.state === "failed" ? t("Draft failed") : x.drafts ? t("Needs you") : x.ready ? t("Ready to send") : x.replied ? t("Replied") : t("Sent"));

export function LivePrPitches() {
  const { openArtifact } = useFrame();
  const { data, err, load } = useLoad<{ pitches: PitchRow[] }>("/api/pr/pitches", 30_000);
  const ov = useLoad<Ov>("/api/pr/overview");
  if (!data) return err ? <LoadFailed what={t("pitches")} onRetry={load} /> : <Skeleton rows={4} />;
  const w = ov.data?.waiting;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Pitches")} sub={w ? [w.approve ? t("{value1} to approve", { value1: w.approve }) : "", w.followUps ? t("{value1} ready", { value1: tn(w.followUps, "{count} follow-up", "{count} follow-ups") }) : "", w.queued ? t("{value1} sending tomorrow (daily limit)", { value1: w.queued }) : ""].filter(Boolean).join(" · ") || t("One personal pitch per journalist, from your own mailbox") : undefined}
        right={<Primary label={t("Draft from a story idea")} onClick={() => openArtifact("ideas")} />} />
      {!data.pitches.length ? <Empty agent="pr" title={t("No pitches yet")} line={t("Start from a story idea, or pick journalists.")} action={<Primary label={t("Open story ideas")} variant="secondary" onClick={() => openArtifact("ideas")} />} />
        : <Group>{data.pitches.map((x) => (
          <Row key={x.id} label={x.title} sub={t("{value1}{value2} · {sent} sent · {replied} replied{value3}", { value1: x.kind === "podcast" ? "Podcast · " : x.kind === "author" ? "Best-of list · " : "", value2: KIND_LABEL[x.angleKind] ?? "", sent: x.sent, replied: x.replied, value3: x.lastSent ? ` · last ${short(x.lastSent)}` : "" })} value={pitchState(x)} onClick={() => openArtifact(`pitch:${x.id}`)} />
        ))}</Group>}
    </div>
  );
}

/* ================================================================ Coverage */

type Cov = { coverage: { id: string; url: string; title: string; outlet: string; author: string; publishedAt: string | null; linksToYou: boolean | null; pitchId: string | null; pitchTitle: string | null; sharedAt: string | null }[]; ai: { engine: string; runs: number; named: number; cited: number; week: string | null }[]; lastScan: string | null };

export function LivePrCoverage() {
  const { openArtifact } = useFrame();
  const { data, setData, err, load } = useLoad<Cov>("/api/pr/coverage");
  const b = useBusy(); const price = usePrice("pr.coverage_scan"); const [url, setUrl] = useState(""); const [title, setTitle] = useState("");
  if (!data) return err ? <LoadFailed what={t("coverage")} onRetry={load} /> : <Skeleton rows={4} />;
  const input = "min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Coverage")} sub={data.lastScan ? t("Checked {value1} · every Monday", { value1: short(data.lastScan) }) : t("Checked every Monday")}
        right={<Primary label={t("Check now")} price={price} disabled={!!b.busy} title={t("Looks for your name in this week's news")} onClick={() => void b.run("scan", async () => { await api("/api/pr/coverage", { action: "scan" }); b.setNote(t("Checking this week's news. New mentions show here shortly.")); window.setTimeout(load, 6000); })} />} />
      <Flash err={b.err || err} note={b.note} />
      {data.ai.length > 0 && <Group title={t("AI answers · week of {value1}", { value1: data.ai[0]!.week ?? "" })}>{data.ai.map((a) => <Row key={a.engine} label={a.engine} sub={t("{cited} cited your site", { cited: a.cited })} value={`${a.named}/${a.runs} named you`} />)}</Group>}
      {!data.coverage.length ? <Empty agent="pr" title={t("No coverage yet")} line={t("Mentions of your company in the news show here, tied to the pitch that won them.")} />
        : <Group title={t("Mentions · {value1}", { value1: data.coverage.length })}>{data.coverage.map((c) => (
          <Row key={c.id} label={<Ext href={c.url}>{c.title || c.url}</Ext>} sub={[c.outlet, c.author, short(c.publishedAt), c.linksToYou ? t("links to you") : "", c.pitchTitle ? t("from {value1}", { value1: c.pitchTitle }) : ""].filter(Boolean).join(" · ")}
            value={c.sharedAt ? "Shared" : <span className="flex gap-1">{c.pitchId && <Primary label={t("Open pitch")} variant="ghost" onClick={() => openArtifact(`pitch:${c.pitchId}`)} />}<Primary label={t("Share it")} variant="secondary" title={t("Drafts a LinkedIn post and a newsletter item; nothing is posted without you")} disabled={!!b.busy} onClick={() => void b.run("share", async () => { await api("/api/pr/coverage", { action: "share", id: c.id }); b.setNote(t("LinkedIn and newsletter drafts are made. Nothing is posted without you.")); load(); })} /></span>} />
        ))}</Group>}
      <div className="flex flex-wrap items-center gap-2 px-1">
        <input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" className={input} aria-label={t("Link")} placeholder={t("Add a mention by link")} value={url} onChange={(e) => setUrl(e.target.value)} />
        <input className={input} aria-label={t("Title")} placeholder={t("Title")} value={title} onChange={(e) => setTitle(e.target.value)} />
        <Primary label={t("Add mention")} variant="secondary" disabled={!url || !!b.busy} onClick={() => void b.run("add", async () => { setData(await api<Cov>("/api/pr/coverage", { action: "add", url, title })); setUrl(""); setTitle(""); })} />
      </div>
    </div>
  );
}

/* ================================================================ the chat's first jobs */

const JOB: Record<string, [string, string, string]> = { // data-ok: each first job's card (title, line, panel)
  ideas: [msg("Find story ideas"), msg("From today's news on your topics and competitors."), "ideas"],
  journalists: [msg("Find journalists"), msg("Who wrote about your topics lately, from recent bylines."), "journalists"],
  pitch: [msg("Pitches"), msg("Your AI writes one opening per journalist; you approve each before it goes from your mailbox."), "pitches"],
  podcasts: [msg("Find podcasts"), msg("Shows whose guests and topics fit; a short pitch to the host."), "podcasts"],
  lists: [msg("Reviews and lists"), msg("Best-of lists you're missing from, and your reviews against the 10-review bar."), "reviews"],
  reviews: [msg("Reviews and lists"), msg("Best-of lists you're missing from, and your reviews against the 10-review bar."), "reviews"],
  guest: [msg("Guest posts"), msg("Sites that take guest posts, the pitch, the draft and the link back."), "guest"],
  "write-guest": [msg("Guest posts"), msg("Sites that take guest posts, the pitch, the draft and the link back."), "guest"],
  coverage: [msg("Coverage"), msg("Mentions in the news, tied to the pitch that won them · checked every Monday."), "coverage"],
};

/** The chat's card for a first job, from the company's own PR (topics saved or not, what's waiting). */
export function PrCard({ job }: { job: string }) {
  const { data, load } = useLoad<Ov>("/api/pr/overview");
  const { openArtifact } = useFrame();
  const known = knownTopics(useCompanyProfile()).length > 0;
  if (!data) return null;
  if (!data.topics.length && known) return <SuggestedTopics onSaved={load} onEdit={() => openArtifact("setup")} />;
  if (!data.topics.length) return <Ask title={t("Add your PR topics")} line={t("3 topics you want to be known for, and your competitors · two minutes. Story ideas and journalists come from these.")} primary={{ label: t("Add your topics"), open: "setup" }} />;
  if (job === "setup") { const next = data.setup?.find((x) => !x.done); return <Ask title={next ? t("Set up: {label}", { label: next.label }) : t("PR is set up")} line={next ? next.why : t("Topics: {value1}.", { value1: data.topics.join(", ") })} primary={{ label: next ? t("Open PR settings") : t("Find story ideas"), open: next ? "setup" : "ideas" }} secondary={next ? { label: t("Find story ideas"), open: "ideas" } : { label: t("Open PR settings"), open: "setup" }} />; }
  if (job === "requests") return <Ask title={t("Press requests aren't on yet")} line={t("Story ideas from today's news work now.")} primary={{ label: t("Open story ideas"), open: "ideas" }} />;
  const [title, line, panel] = JOB[job] ?? JOB.ideas!;
  const w = data.waiting; const waiting = job === "pitch" && (w.approve || w.followUps) ? ` ${[w.approve ? `${w.approve} to approve` : "", w.followUps ? `${tn(w.followUps, "{count} follow-up", "{count} follow-ups")} ready` : ""].filter(Boolean).join(", ")}.` : "";
  return <Ask title={title} line={`${line}${waiting}`} primary={{ label: t("Open {value1}", { value1: title.replace(/^Find /, "").toLowerCase() }), open: panel }} />;
}
