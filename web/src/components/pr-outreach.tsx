"use client";
import { everyVisible } from "@/lib/poll";
// PR & Media live outreach: Overview, Angles, Journalists (+ profile), Pitches (+ editor), Podcasts, Listings,
// Coverage, on the server routes under /api/pr. Demo pages are untouched; these render in live mode (PrPage's `live`).
// Every rule is enforced on the server; the screen shows the server's checks and says what each button does.
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { AgentMark } from "./agent-mark";
import { CreditTag } from "./credits";
import { Icon } from "./icons";
import { Meter, PR_START } from "./pr-ui";
import { StartCards } from "./agent-home";
import { Empty, ErrorLine, List, PageHeader, Row, Section, SkelTable, Stat, Stats, Status, Working } from "./ui";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { agoLabel, KIND_LABEL, shortDate, words } from "@/lib/pr";
import { OPT_OUT, PITCH_MAX_WORDS } from "@/lib/pr-rules";
import { AWARDS, INSPIRATION, JOURNALIST_WANTS, PRODUCT_HUNT, type AngleKind } from "@/lib/pr-inspiration";
import { UsedFacts } from "./used-facts";
import { walletOn } from "@/lib/mode";

// ---- plumbing -------------------------------------------------------------------------------------------------------
async function api<T>(path: string, body?: unknown, method?: string): Promise<T> {
  const r = await fetch(path, body === undefined && !method ? { cache: "no-store" } : { method: method ?? "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? "That didn't work. Try again.");
  return j as T;
}
function useLoad<T>(path: string | null) {
  const [data, setData] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => { if (!path) return; api<T>(path).then((d) => { setData(d); setErr(""); }).catch((e) => setErr(e.message)); }, [path]);
  useEffect(load, [load]);
  return { data, setData, err, setErr, load };
}
function useBusy() {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState(""); const [note, setNote] = useState("");
  const run = async <T,>(what: string, fn: () => Promise<T>): Promise<T | undefined> => {
    setBusy(what); setErr(""); setNote("");
    try { return await fn(); } catch (e) { setErr((e as Error).message); return undefined; } finally { setBusy(""); }
  };
  return { busy, err, note, setNote, setErr, run };
}
const Flash = ({ err, note }: { err: string; note?: string }) => <>{err && <div className="flag red small">{err}</div>}{note && <div className="flag done small">{note}</div>}</>;
const Loading = () => <SkelTable rows={4} cols={3} />;
const ago = (d: string | null | undefined) => (d ? agoLabel(d) : "");
function download(name: string, text: string) {
  const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" })); a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
function Copy({ text, label = "Copy" }: { text: string; label?: string }) {
  const [done, setDone] = useState(false);
  return <button className="btn small" onClick={() => navigator.clipboard?.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1500); }).catch(() => {})}>{done ? "Copied" : label}</button>;
}
const Ext = ({ href, children }: { href: string; children: ReactNode }) => <a href={href} target="_blank" rel="noopener noreferrer">{children}</a>;
const toneOf = (s: string): "good" | "warn" | "mute" => (s === "done" ? "good" : s === "doing" ? "warn" : "mute");
/** The matching inspiration for an angle kind (pitches first). */
export function exampleFor(kind: AngleKind, type: "pitch" | "release" = "pitch") { return INSPIRATION.find((x) => x.kind === type && x.kinds.includes(kind)) ?? INSPIRATION.find((x) => x.kind === type); }

// ---- Overview -------------------------------------------------------------------------------------------------------
type Basic = { id: string; label: string; state: "done" | "doing" | "todo"; detail: string; href: string };
type Angle = { id: string; query: string; match: string; title: string; url: string; outlet: string; by: string; publishedAt: string | null; lines: Partial<Record<AngleKind, string>>; draftState: string | null };
type Ov = { setup?: { id: string; label: string; done: boolean; href: string; why: string }[]; scanned?: boolean; basics: Basic[]; waiting: { approve: number; followUps: number; replied: number; queued: number }; desk: boolean; topics: string[]; stats: { coverage30: number; coverageAll: number; sent30: number; replied30: number; links: number }; angles: Angle[] };

export function LiveOverview() {
  const { data, err, load } = useLoad<Ov>("/api/pr/overview");
  const b = useBusy();
  // First visit: story ideas already made. No scan has ever run and there's something to read the news
  // on: start today's scan once, and look again while it works.
  const first = useRef(false); const polling = useRef<(() => void) | null>(null);
  useEffect(() => () => polling.current?.(), []);
  useEffect(() => {
    if (!data || data.scanned || first.current || !data.topics.length) return;   // topics come from the keyword plan or PR settings
    first.current = true;
    api<{ started: boolean; message?: string }>("/api/pr/angles", { action: "scan" }).then((r) => r.started ? b.setNote("Finding your first story ideas in today's news · they show below in a minute") : b.setErr(r.message ?? "")).catch(() => {});
    let n = 0; polling.current = everyVisible(() => { n++; load(); if (n >= 6) polling.current?.(); }, 20_000);
  }, [data, load, b]);
  if (err && !data) return <div><PageHeader title="PR & Media" /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!data) return <Loading />;
  const w = data.waiting; const s = data.stats;
  const due = [
    w.approve ? { t: `${w.approve} pitch${w.approve === 1 ? "" : "es"} to approve`, href: "/pr/pitches", btn: "Review" } : null,
    w.followUps ? { t: `${w.followUps} follow-up${w.followUps === 1 ? "" : "s"} ready`, href: "/pr/pitches", btn: "Follow up" } : null,
    w.replied ? { t: `${w.replied} repl${w.replied === 1 ? "y" : "ies"} in the last 2 weeks`, href: "/pr/pitches", btn: "Open" } : null,
    w.queued ? { t: `${w.queued} approved, sending tomorrow (daily limit)`, href: "/pr/pitches", btn: "Open" } : null,
  ].filter(Boolean) as { t: string; href: string; btn: string }[];
  // One message on the first visit: with no topics the news can't be read, so the one button is the setup's
  // next step, the setup bar says the same, and PR basics waits until setup is done.
  const next = data.setup?.find((x) => !x.done); const noTopics = !data.topics.length;
  return (
    <div>
      <PageHeader icon={<AgentMark agent="pr" size={32} />} title="PR & Media" sub={<span title={data.desk ? "Sends from your press desk" : "No press desk yet"}>{data.topics.length} topic{data.topics.length === 1 ? "" : "s"}</span>}
        actions={noTopics ? <Link className="btn primary" href={next?.href ?? "/pr/settings"}>{next ? `Set up: ${next.label}` : "Add topics"}</Link> : <><CreditTag action="pr.angle_scan" /><button className={`btn ${due.length ? "" : "primary"}`} disabled={!!b.busy} title="Reads today's news on your topics and competitors (once a day)"
          onClick={() => b.run("scan", async () => { const r = await api<{ started: boolean; status?: string; message?: string }>("/api/pr/angles", { action: "scan" }); if (r.started) b.setNote("Finding today's story ideas. They show on Story ideas in a minute."); else if (r.status === "today") b.setNote(r.message ?? ""); else throw new Error(r.message ?? "Couldn't start"); })}>{b.busy ? "Starting…" : "Find story ideas"}</button></>} />
      <Flash err={b.err} note={b.note} />
      {data.setup && data.setup.some((x) => !x.done) && (() => { const done = data.setup!.filter((x) => x.done).length; const next = data.setup!.find((x) => !x.done)!;
        return <div className="crsetup" title={data.setup!.map((x) => `${x.done ? "✓" : "○"} ${x.label}`).join("\n")}>
          <span className="crbar"><i style={{ width: `${(done / data.setup!.length) * 100}%` }} /></span>
          <span className="small"><b>{done} of {data.setup!.length}</b> set up · next: {next.label} <span className="dim">({next.why})</span></span>
          <Link className="btn small" href={next.href}>Continue</Link>
        </div>; })()}
      {/* The picture cards (one row), then what's due right under them, both on the first screen. */}
      <StartCards agent="pr" max={5} items={PR_START} />
      {due.length > 0 && <Section title={<>Your turn <span className="dim" style={{ fontWeight: 400 }}>{due.length}</span></>}>
        <List>{due.map((d, i) => <Row key={d.t} href={d.href} title={d.t} right={<Link className={`btn small${i === 0 ? " primary" : ""}`} href={d.href}>{d.btn}</Link>} />)}</List>
      </Section>}
      {!next && <Section title="PR basics" action={<Link href="/swipe?tab=pr">PR examples</Link>}>
        <List>{data.basics.map((x) => <Row key={x.id} href={x.href} title={x.label} meta={x.detail} right={<Status tone={toneOf(x.state)}>{x.state === "done" ? "Done" : x.state === "doing" ? "In progress" : "To do"}</Status>} />)}</List>
      </Section>}
      <Section title="Last 30 days" action={<Link href="/pr/coverage">Coverage</Link>}>
        <Stats>
          <Stat label="Coverage" value={s.coverage30} note={`${s.coverageAll} all time`} href="/pr/coverage" />
          <Stat label="Reply rate" value={s.sent30 ? `${Math.round((s.replied30 / s.sent30) * 100)}%` : "–"} note={<span title="Replies you marked or BCC'd to the press desk">{s.replied30} of {s.sent30} pitched</span>} />
          <Stat label="Pitches sent" value={s.sent30} href="/pr/pitches" />
          <Stat label="Links earned" value={s.links} note="Articles linking to you" />
        </Stats>
      </Section>
      <Section title="This week's story ideas" action={<Link href="/pr/angles">All story ideas</Link>}>
        {data.angles.length ? <List>{data.angles.map((a) => <Row key={a.id} href="/pr/angles" title={a.lines.react ?? a.title} meta={<span title={`“${a.title}”`}>{a.outlet} · {ago(a.publishedAt)}</span>} />)}</List>
          : <Empty icon="flame" title="No story ideas yet" text={noTopics ? "They come from today's news on your topics. Add your topics first." : "Find story ideas reads today's news on your topics."} action={noTopics ? <Link className="btn" href="/pr/settings">Add topics</Link> : undefined} />}
      </Section>
      <Section title="What journalists want">
        <List>{JOURNALIST_WANTS.slice(0, 4).map((f) => <Row key={f.fact} title={<span className="small">{f.fact}</span>} meta={<Ext href={f.source}>{f.sourceName}, {f.year}</Ext>} />)}</List>
      </Section>
    </div>
  );
}

// ---- Angles ---------------------------------------------------------------------------------------------------------
type ListRow = { id: string; name: string; notes: string; count: number };

export function LiveAngles() {
  const router = useRouter();
  const { data, err, load } = useLoad<{ angles: Angle[]; lastScan: string | null; scan?: { state: "running" | "done" | "failed"; message: string; at: string } | null }>("/api/pr/angles");
  const [asked, setAsked] = useState<{ message: string; bad: boolean; money?: boolean } | null>(null);
  const ov = useLoad<Ov>("/api/pr/overview"); const noTopics = !!ov.data && !ov.data.topics.length;   // no paid scan without topics
  // From More tools: ?story=<headline>&url=… adds that story as an idea (once), then shows the list.
  const tookStory = useRef(false);
  useEffect(() => { const u = new URLSearchParams(location.search); const t = u.get("story"), link = u.get("url"); if (!t || !link || tookStory.current) return; tookStory.current = true;
    api("/api/pr/angles", { action: "add", title: t, url: link, outlet: u.get("outlet") ?? "", by: u.get("by") ?? "" }).then(() => { load(); router.replace("/pr/story-ideas"); }).catch(() => {}); }, [load, router]);
  const lists = useLoad<{ lists: ListRow[] }>("/api/pr/lists");
  const b = useBusy();
  const [listId, setListId] = useState("");
  useEffect(() => { if (!data?.angles.some((a) => a.draftState === "writing") && data?.scan?.state !== "running") return; return everyVisible(load, 4000); }, [data, load]);
  // The scan's outcome: running, then what it found, or why it didn't (failed, wallet empty).
  const scan = data?.scan; const scanRecent = !!scan && Date.now() - Date.parse(scan.at) < 6 * 3600_000;
  const scanLine = asked ?? (scan && scanRecent && scan.state !== "running" ? { message: scan.message, bad: scan.state === "failed", money: /wallet/.test(scan.message) } : null);
  const ls = lists.data?.lists ?? [];
  const pick = listId || ls[0]?.id || "";
  const draft = (a: Angle, kind: AngleKind) => b.run("draft", async () => { const r = await api<{ id: string }>("/api/pr/pitches", { angleId: a.id, kind, listId: pick }); router.push(`/pr/pitches/${r.id}`); });
  return (
    <div>
      <PageHeader title="Story ideas" sub={data?.lastScan ? `Updated ${shortDate(data.lastScan)} from today's news` : "News on your topics, offerings and competitors"}
        actions={<>{!noTopics && <CreditTag action="pr.angle_scan" />}
          {data?.angles.some((a) => a.draftState === "waiting_ai" || a.draftState === "failed") && <button className="btn small" onClick={() => b.run("redraft", async () => { await api("/api/pr/angles", { action: "redraft" }); load(); })}>Write story ideas again</button>}
          {noTopics ? <Link className="btn primary" href="/pr/settings">Add topics</Link> : <button className="btn primary" disabled={!!b.busy || scan?.state === "running"} onClick={() => b.run("scan", async () => {
            const r = await api<{ started: boolean; status?: string; message?: string }>("/api/pr/angles", { action: "scan" });
            setAsked(r.started ? null : { message: r.message ?? "", bad: r.status === "out_of_credits" || r.status === "no_topics", money: r.status === "out_of_credits" }); load(); })}>{scan?.state === "running" ? "Reading today's news…" : "Find story ideas"}</button>}</>} />
      <Flash err={b.err || err} note={b.note} />
      {scan?.state === "running" && <Working>Reading today&apos;s news on your topics</Working>}
      {scanLine && (scanLine.bad ? <div className="flag red small row" style={{ gap: 8 }}><span className="grow">{scanLine.message}</span>{scanLine.money && walletOn() && <Link className="btn small primary" href="/settings/plan?view=budgets&add=1">Add money</Link>}</div>
        : <div className="flag done small">{scanLine.message}</div>)}
      {ls.length > 0 && <div className="row small" style={{ gap: 8, marginBottom: 12 }}><span className="dim">Pitch to</span>
        <select className="input" aria-label="List" value={pick} onChange={(e) => setListId(e.target.value)}>{ls.map((l) => <option key={l.id} value={l.id}>{l.name} ({l.count})</option>)}</select></div>}
      {!data ? <Loading /> : !data.angles.length ? <Empty icon="flame" title="No story ideas yet" text={noTopics ? "They come from today's news on your topics. Add your topics first." : "Find story ideas reads today's news on your topics and competitors."} />
        : <div className="col" style={{ gap: 12 }}>{data.angles.map((a) => (
          <div key={a.id} className="card col" style={{ gap: 8 }}>
            <div className="spread"><span className="tiny dim">{a.match === "competitor" ? `Competitor: ${a.query}` : `Topic: ${a.query}`} · {a.outlet}{a.by ? ` · ${a.by}` : ""} · {ago(a.publishedAt)}</span>
              <button className="btn ghost small" onClick={() => b.run("dismiss", async () => { await api(`/api/pr/angles/${a.id}`, {}); load(); })}>Dismiss</button></div>
            <b><Ext href={a.url}>{a.title}</Ext></b>
            {a.draftState === "writing" ? <Working>Your Claude is writing angles</Working>
              : a.draftState === "waiting_ai" ? <div className="small dim">Waiting for your Claude or ChatGPT · <Link href="/connections#claude">Reconnect</Link></div>
              : <List>{(Object.keys(KIND_LABEL) as AngleKind[]).filter((k) => a.lines[k]).map((k) => (
                <Row key={k} title={<span className="small">{a.lines[k]}</span>} meta={KIND_LABEL[k]}
                  right={pick ? <button className="btn small" disabled={!!b.busy} onClick={() => draft(a, k)}>Draft pitch</button> : <Link className="btn small" href="/pr/journalists">Make a list first</Link>} />
              ))}</List>}
          </div>
        ))}</div>}
    </div>
  );
}

// ---- Journalists ----------------------------------------------------------------------------------------------------
type Jr = { id: string; name: string; outlet: string; outletDomain: string; beat: string; kind: string; email: string | null; emailStatus: string; emailSource: string | null; source: string; foundAt: string; notes: string; dontPitch: boolean; articles: { url: string; title: string; publishedAt: string | null; source: string; foundAt: string }[]; lastPitched: string | null; blocked: string | null; lists: string[] };
const emailLabel = (j: Jr) => j.emailStatus === "verified" ? "Email verified" : j.emailStatus === "catch_all" ? "Email (accepts all)" : j.emailStatus === "missing" ? "No email found" : "No email yet";

export function LiveJournalists() {
  const router = useRouter(); const qs = useSearchParams();
  const listId = qs.get("list") ?? "";
  const { data, setData, err } = useLoad<{ journalists: Jr[]; lists: ListRow[] }>(`/api/pr/journalists${listId ? `?list=${listId}` : ""}`);
  const b = useBusy();
  const [topic, setTopic] = useState(""); const [picked, setPicked] = useState<string[]>([]); const [to, setTo] = useState(""); const [newName, setNewName] = useState("");
  const list = data?.lists.find((l) => l.id === listId);
  const search = () => b.run("search", async () => {
    const r = await api<{ status: string; journalists: Jr[] }>("/api/pr/journalists", { topic });
    if (r.status === "out_of_credits") throw new Error("Not enough in your wallet · add money in Settings › Plan & usage");
    if (r.status === "failed") throw new Error("We couldn't read the news this time. Try again in a few minutes.");
    b.setNote(r.journalists.length ? `${r.journalists.length} journalists wrote about “${topic}” lately.` : `No bylines found for “${topic}”. Try a broader topic.`);
    setData((d) => d ? { ...d, journalists: [...r.journalists, ...d.journalists.filter((x) => !r.journalists.some((y) => y.id === x.id))] } : d);
  });
  const add = () => b.run("add", async () => { const r = await api<{ listId: string }>("/api/pr/lists", { action: "add", listId: to === "new" ? null : to, name: newName, ids: picked }); setPicked([]); setTo(""); router.replace(`/pr/journalists?list=${r.listId}`); });
  const pitch = () => b.run("pitch", async () => { const r = await api<{ id: string }>("/api/pr/pitches", { ids: picked, listId: listId || undefined, title: list ? `Pitch to ${list.name}` : undefined }); router.push(`/pr/pitches/${r.id}`); });
  const rows = data?.journalists ?? [];
  return (
    <div>
      <PageHeader title="Journalists" sub={list ? `${list.name} · ${list.count}` : "Who wrote about your topics lately"} />
      <div className="row" style={{ gap: 8, marginBottom: 12 }}>
        <input className="input grow" aria-label="Topic" placeholder="Topic" value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim().length > 2) search(); }} />
        <CreditTag action="pr.find_journalists" />
        <button className="btn primary" disabled={!!b.busy || topic.trim().length < 3} onClick={search}>{b.busy === "search" ? "Reading bylines…" : "Find journalists"}</button>
      </div>
      <div className="chips" role="group" aria-label="Lists" style={{ marginBottom: 12 }}>
        <button className={!listId ? "on" : ""} onClick={() => router.replace("/pr/journalists")}>Everyone</button>
        {data?.lists.map((l) => <button key={l.id} className={listId === l.id ? "on" : ""} onClick={() => router.replace(`/pr/journalists?list=${l.id}`)}>{l.name} {l.count}</button>)}
      </div>
      <Flash err={b.err || err} note={b.note} />
      {picked.length > 0 && (
        <div className="card row" style={{ gap: 8, marginBottom: 12, flexWrap: "wrap" }}>
          <span className="small">{picked.length} picked</span>
          <select className="input" aria-label="Add to list" value={to} onChange={(e) => setTo(e.target.value)}><option value="">Add to list…</option>{data?.lists.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}<option value="new">New list</option></select>
          {to === "new" && <input className="input" aria-label="List name" placeholder="List name" value={newName} onChange={(e) => setNewName(e.target.value)} />}
          <button className="btn small" disabled={!to || !!b.busy} onClick={add}>Add to list</button>
          <button className="btn small primary" disabled={!!b.busy} onClick={pitch}>Pitch {picked.length}</button>
        </div>
      )}
      {!data ? <Loading /> : !rows.length ? <Empty icon="users" title={list ? "Nobody on this list yet" : "No journalists yet"} text="Search a topic: we read who wrote about it lately." />
        : <List>{rows.map((j) => (
          <Row key={j.id} href={`/pr/journalists/${j.id}`} muted={!!j.blocked}
            icon={<input type="checkbox" aria-label={`Pick ${j.name}`} checked={picked.includes(j.id)} onClick={(e) => e.stopPropagation()} onChange={() => setPicked((p) => p.includes(j.id) ? p.filter((x) => x !== j.id) : [...p, j.id])} />}
            title={<>{j.name} <span className="dim small">· {j.outlet}</span></>}
            meta={<span>{j.beat}{j.articles[0] ? ` · “${j.articles[0].title}” ${j.articles[0].publishedAt ? shortDate(j.articles[0].publishedAt) : ""}` : ""}{j.blocked ? ` · ${j.blocked}` : ""}</span>}
            right={<Status tone={j.emailStatus === "verified" ? "good" : j.emailStatus === "missing" ? "bad" : "mute"}>{emailLabel(j)}</Status>} />
        ))}</List>}
    </div>
  );
}

export function LiveJournalist({ id }: { id: string }) {
  const router = useRouter(); const s = useStore();
  const { data, setData, err, load } = useLoad<Jr & { pitches: { pitchId: string; title: string; state: string; sentAt: string | null; repliedAt: string | null }[] }>(`/api/pr/journalists/${id}`);
  const b = useBusy(); const [notes, setNotes] = useState<string | null>(null); const [sure, setSure] = useState(false);
  if (err && !data) return <div><PageHeader title="Journalist" back={["/pr/journalists", "Journalists"]} /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!data) return <Loading />;
  const j = data;
  return (
    <div className="pgnarrow">
      <PageHeader title={j.name} sub={`${j.outlet} · ${j.beat}`} back={["/pr/journalists", "Journalists"]}
        actions={<button className="btn primary" disabled={!!j.blocked || !!b.busy} title={j.blocked ?? undefined} onClick={() => b.run("pitch", async () => { const r = await api<{ id: string }>("/api/pr/pitches", { ids: [j.id], title: `Pitch to ${j.name}` }); router.push(`/pr/pitches/${r.id}`); })}>Pitch {j.name.split(" ")[0]}</button>} />
      <Flash err={b.err} note={b.note} />
      {j.blocked && <div className="flag amber small">{j.blocked}</div>}
      <Section title="Contact">
        <List>
          <Row icon={<Icon name="mail" size={16} />} title={j.email ?? emailLabel(j)} meta={j.emailSource ?? "Found only when you ask"}
            right={j.emailStatus === "verified" || j.emailStatus === "catch_all" ? <Status tone="good">{emailLabel(j)}</Status>
              : <><CreditTag action="pr.journalist_email" /><button className="btn small" disabled={!!b.busy} onClick={() => b.run("email", async () => { const r = await api<Jr>(`/api/pr/journalists/${id}/email`, {}); setData({ ...data, ...r }); if (!r.email) b.setNote("No verified email found. You weren't charged."); })}>{b.busy === "email" ? "Looking…" : j.emailStatus === "missing" ? "Try again" : "Find email"}</button></>} />
          <Row icon={<Icon name="info" size={16} />} title={<span className="small">Found {shortDate(j.foundAt)}</span>} meta={j.source} />
        </List>
      </Section>
      <Section title="Recent articles">
        <List>{j.articles.map((a) => <Row key={a.url} title={<Ext href={a.url}>{a.title}</Ext>} meta={`${a.publishedAt ? shortDate(a.publishedAt) : "Date unknown"} · ${a.source} · found ${shortDate(a.foundAt)}`} />)}</List>
      </Section>
      <Section title="Pitch history">
        {data.pitches.length ? <List>{data.pitches.map((p) => <Row key={p.pitchId} href={`/pr/pitches/${p.pitchId}`} title={p.title} meta={p.repliedAt ? `Replied ${shortDate(p.repliedAt)}` : p.sentAt ? `Sent ${shortDate(p.sentAt)}` : "Not sent"} />)}</List> : <span className="small dim">Not pitched yet.</span>}
      </Section>
      <Section title="Notes">
        <textarea className="input" rows={3} aria-label="Notes" value={notes ?? j.notes} onChange={(e) => setNotes(e.target.value)} />
        <div className="row" style={{ justifyContent: "flex-end", marginTop: 8 }}><button className="btn small" disabled={notes === null} onClick={() => b.run("notes", async () => { await api(`/api/pr/journalists/${id}`, { notes }); setNotes(null); load(); })}>Save notes</button></div>
      </Section>
      <Section title="Data">
        <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
          <button className="btn small" onClick={() => b.run("dp", async () => setData({ ...data, ...(await api<Jr>(`/api/pr/journalists/${id}`, { dontPitch: !j.dontPitch })) }))}>{j.dontPitch ? "Allow pitching again" : "Add to Don't pitch"}</button>
          <button className="btn small danger" disabled={!can(s, "pr", "approve")} title="On their request: removes them and their articles; keeps only a hash so they're never added again"
            onClick={() => { if (!sure) { setSure(true); return; } b.run("erase", async () => { await api(`/api/pr/journalists/${id}`, {}, "DELETE"); router.replace("/pr/journalists"); }); }}>{sure ? "Click again to delete their data" : "Delete their data"}</button>
        </div>
      </Section>
    </div>
  );
}

// ---- Pitches --------------------------------------------------------------------------------------------------------
type PitchListRow = { id: string; kind: string; title: string; angleKind: AngleKind; state: string; createdAt: string; drafts: number; ready: number; sent: number; replied: number; lastSent: string | null };
const pitchTone = (x: PitchListRow): [string, "good" | "warn" | "acc" | "mute"] =>
  x.state === "writing" ? ["Claude is writing", "acc"] : x.state === "waiting_ai" ? ["Waits for your Claude", "mute"] : x.state === "failed" ? ["Draft failed", "mute"]
    : x.drafts ? ["Needs you", "warn"] : x.ready ? ["Ready to send", "acc"] : x.replied ? ["Replied", "good"] : ["Sent", "mute"];

export function LivePitches() {
  const { data, err, load } = useLoad<{ pitches: PitchListRow[] }>("/api/pr/pitches");
  return (
    <div>
      <PageHeader title="Pitches" sub="One personal pitch per journalist, sent from your press desk" actions={<Link className="btn primary" href="/pr/angles">Draft from a story idea</Link>} />
      {err && <ErrorLine onRetry={load}>{err}</ErrorLine>}
      {!data ? <Loading /> : !data.pitches.length ? <Empty icon="send" title="No pitches yet" text="Start from a story idea or pick journalists." action={<Link className="btn primary" href="/pr/angles">Draft from a story idea</Link>} />
        : <List>{data.pitches.map((x) => { const [t, tone] = pitchTone(x); return (
          <Row key={x.id} href={`/pr/pitches/${x.id}`} title={x.title} meta={`${x.kind === "podcast" ? "Podcast · " : x.kind === "author" ? "Best-of list · " : ""}${KIND_LABEL[x.angleKind]} · ${x.sent} sent · ${x.replied} replied${x.lastSent ? ` · last ${shortDate(x.lastSent)}` : ""}`} right={<Status tone={tone}>{t}</Status>} />); })}</List>}
    </div>
  );
}

type Flag = { level: "red" | "amber"; text: string; fix?: "competitor" | "email"; ask?: boolean };
type Msg = { id: string; journalistId: string | null; name: string; outlet: string; email: string | null; emailStatus: string; opening: string; state: string; skipped: string | null; flags: Flag[]; tied: { title: string; url: string } | null; articles: { title: string; url: string; publishedAt: string | null }[]; notes: string; sentAt: string | null; repliedAt: string | null; replySource: string | null; followUp: { text: string; state: string; at: string | null } | null; followDue: string | null; words: number };
type Pitch = { id: string; kind: string; title: string; angleKind: AngleKind; subject: string; body: string; bodyOut: string; exclusive: string; embargo: string | null; competitorOk: boolean; state: string; draftError: string | null; msgs: Msg[]; facts?: string[]; counts: { draft: number; approved: number; queued: number; sent: number; replied: number; skipped: number } };

export function LivePitch({ id }: { id: string }) {
  const s = useStore(); const qs = useSearchParams();
  const { data, setData, err, load } = useLoad<Pitch>(`/api/pr/pitches/${id}`);
  const b = useBusy();
  const [subject, setSubject] = useState<string | null>(null); const [body, setBody] = useState<string | null>(null);
  useEffect(() => { if (data?.state !== "writing") return; return everyVisible(load, 3000); }, [data?.state, load]);
  const act = (what: string, payload: Record<string, unknown>) => b.run(what, async () => { const r = await api<Pitch & { message?: string; pitch?: Pitch }>(`/api/pr/pitches/${id}`, payload); setData(r.pitch ?? r); if (r.message) b.setNote(r.message); });
  if (err && !data) return <div><PageHeader title="Pitch" back={["/pr/pitches", "Pitches"]} /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!data) return <Loading />;
  const x = data; const may = can(s, "pr", "approve");
  const ex = exampleFor(x.angleKind);
  const ready = x.counts.approved + x.counts.queued;
  const competitor = x.msgs.some((m) => m.flags.some((f) => f.fix === "competitor"));
  const focus = qs.get("j");
  return (
    <div>
      <PageHeader title={x.title} back={["/pr/pitches", "Pitches"]} sub={`${KIND_LABEL[x.angleKind]} · ${x.counts.sent} sent · ${x.counts.replied} replied · from your press desk, replies to your spokesperson`}
        actions={<button className="btn primary" disabled={!ready || !!b.busy || !may} title={!may ? "You can edit here but not send. Ask an owner or admin." : "Sends the approved pitches now, up to today's limit"} onClick={() => act("send", { action: "send" })}>{b.busy === "send" ? "Sending…" : `Send ${ready || ""} approved`}</button>} />
      <Flash err={b.err} note={b.note} />
      {x.state === "writing" ? <Working>Your Claude is writing one opening per journalist from their recent articles</Working>
        : x.state === "waiting_ai" || x.state === "failed" ? <div className="nudge"><span className="ai">✦</span><div className="spread" style={{ gap: 12 }}><span className="small">{x.draftError}</span><span className="row" style={{ gap: 6 }}><Link className="btn small" href="/connections#claude">Connect Claude</Link><button className="btn small primary" onClick={() => act("redraft", { action: "redraft" })}>Write it again</button></span></div></div>
        : <>
          <div className="card col" style={{ gap: 8, marginBottom: 16 }}>
            <label className="col small" style={{ gap: 4 }}><span className="dim">Subject</span><input className="input" aria-label="Subject" value={subject ?? x.subject} onChange={(e) => setSubject(e.target.value)} /></label>
            <label className="col small" style={{ gap: 4 }}><span className="dim" title="{proof} becomes a real customer result from your Brain">Body · same for everyone</span><textarea className="input" rows={6} aria-label="Body" value={body ?? x.body} onChange={(e) => setBody(e.target.value)} /></label>
            <UsedFacts ids={x.facts} />
            <div className="spread" style={{ flexWrap: "wrap", gap: 8 }}>
              <span className="row small" style={{ gap: 8 }}>
                <select className="input" aria-label="Exclusive" value={x.exclusive} onChange={(e) => act("edit", { action: "edit", exclusive: e.target.value })}><option value="none">No exclusive</option><option value="exclusive">Exclusive</option><option value="embargo">Embargo</option></select>
                {x.exclusive === "embargo" && <input className="input" type="date" aria-label="Embargo until" value={x.embargo ?? ""} onChange={(e) => act("edit", { action: "edit", embargo: e.target.value })} />}
                {competitor && !x.competitorOk && <button className="btn small" disabled={!may} title="Naming a competitor in a pitch needs your yes" onClick={() => act("edit", { action: "edit", competitorOk: true })}>Yes, name the competitor</button>}
                {ex && <Link className="small" href={`/swipe?tab=pr&kind=pitch#${ex.id}`} title={ex.takeaway}>See a great {KIND_LABEL[x.angleKind].toLowerCase()} pitch</Link>}
              </span>
              <button className="btn small" disabled={subject === null && body === null} title="Saving takes back every approval" onClick={() => { act("edit", { action: "edit", ...(subject !== null ? { subject } : {}), ...(body !== null ? { body } : {}) }); setSubject(null); setBody(null); }}>Save for everyone</button>
            </div>
            <span className="tiny dim">Every email ends: “{OPT_OUT}”</span>
          </div>
          <div className="col" style={{ gap: 12 }}>{x.msgs.map((m) => <MsgCard key={m.id} m={m} x={x} may={may} busy={!!b.busy} act={act} open={focus === m.journalistId} />)}</div>
        </>}
    </div>
  );
}

function MsgCard({ m, x, may, busy, act, open }: { m: Msg; x: Pitch; may: boolean; busy: boolean; act: (w: string, p: Record<string, unknown>) => void; open: boolean }) {
  const [text, setText] = useState(m.opening); const [fu, setFu] = useState(m.followUp?.text ?? "");
  useEffect(() => setText(m.opening), [m.opening]); useEffect(() => setFu(m.followUp?.text ?? ""), [m.followUp?.text]);
  const tone = m.state === "replied" ? "good" : m.sentAt ? "mute" : m.state === "approved" ? "acc" : m.state === "queued" ? "warn" : "mute";
  return (
    <div className="card col" style={{ gap: 8, outline: open ? "2px solid var(--ag-pr)" : undefined }}>
      <div className="spread"><span><b>{m.name}</b> <span className="small dim">· {m.outlet}{m.email ? ` · ${m.email}` : ""}</span></span>
        <Status tone={m.skipped ? "mute" : tone}>{m.skipped ? "Left out" : m.state === "replied" ? `Replied${m.replySource === "bcc" ? " (BCC)" : ""}` : m.sentAt ? `Sent ${shortDate(m.sentAt)}` : m.state === "queued" ? "Sends tomorrow" : m.state === "approved" ? "Approved" : "Draft"}</Status></div>
      {m.skipped ? <span className="small dim">{m.skipped}</span> : m.sentAt ? <>
        <div className="prquote small">{m.opening}</div>
        <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
          {m.state !== "replied" ? <button className="btn small" disabled={busy} title="They replied to your spokesperson" onClick={() => act("replied", { action: "replied", msgId: m.id })}>Mark replied</button>
            : m.replySource === "marked" && <button className="btn ghost small" onClick={() => act("replied", { action: "replied", msgId: m.id, undo: true })}>Not replied</button>}
          {m.followUp?.state === "sent" && <span className="small dim">Followed up {shortDate(m.followUp.at ?? undefined)} {m.state === "sent" && <button className="btn ghost small" disabled={busy} onClick={() => act("followup", { action: "followup", msgId: m.id, anyway: true })}>Draft another follow-up</button>}</span>}
          {!m.followUp && m.state === "sent" && m.followDue && (Date.parse(m.followDue) <= Date.now()
            ? <button className="btn small" onClick={() => act("followup", { action: "followup", msgId: m.id })}>Draft follow-up</button>
            : <span className="small dim">Follow-up opens {shortDate(m.followDue)}</span>)}
        </div>
        {m.followUp?.state === "draft" && <div className="col" style={{ gap: 6 }}>
          <textarea className="input" rows={2} aria-label="Follow-up" value={fu} onChange={(e) => setFu(e.target.value)} />
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small primary" disabled={busy || !may} onClick={() => act("followupSend", { action: "followupSend", msgId: m.id, text: fu, anyway: words(fu) > 80 })}>{words(fu) > 80 ? "Send anyway" : "Send follow-up"}</button></div>
        </div>}
      </> : <div className="prpane" style={{ gridTemplateColumns: "2fr 1fr" }}>
        <div className="col" style={{ gap: 6 }}>
          <textarea className="input" rows={2} aria-label={`Opening for ${m.name}`} value={text} onChange={(e) => setText(e.target.value)} onBlur={() => { if (text !== m.opening) act("opening", { action: "opening", msgId: m.id, text }); }} />
          <span className="tiny dim">{m.words} of {PITCH_MAX_WORDS} words{m.tied ? <> · ties to <Ext href={m.tied.url}>“{m.tied.title}”</Ext></> : ""}</span>
          {m.flags.map((f) => <div key={f.text} className={`flag ${f.level} small`}>{f.text}{f.fix === "email" && m.journalistId && <> · <Link href={`/pr/journalists/${m.journalistId}`}>Find email</Link></>}</div>)}
          {!m.flags.length && <div className="flag done small">Ready to approve</div>}
          <div className="row" style={{ justifyContent: "flex-end", gap: 6 }}>
            <button className="btn ghost small" disabled={busy} onClick={() => act("drop", { action: "drop", msgId: m.id })}>Leave out</button>
            {m.state === "approved" || m.state === "queued" ? <button className="btn small" disabled={busy} onClick={() => act("unapprove", { action: "unapprove", msgId: m.id })}>Undo approve</button>
              : <button className="btn small primary" disabled={busy || !may || m.flags.some((f) => f.level === "red" || (f.fix === "competitor" && !x.competitorOk))} title={!may ? "You can edit here but not approve. Ask an owner or admin." : undefined} onClick={() => act("approve", { action: "approve", msgId: m.id, anyway: m.flags.some((f) => f.ask) })}>{m.flags.some((f) => f.ask) ? "Approve anyway" : "Approve"}</button>}
          </div>
        </div>
        <div className="col small" style={{ gap: 4 }}>
          <span className="tiny dim">Their last articles</span>
          {m.articles.map((a) => <Ext key={a.url} href={a.url}>{a.title}</Ext>)}
          {m.notes && <><span className="tiny dim" style={{ marginTop: 6 }}>Your notes</span><span>{m.notes}</span></>}
        </div>
      </div>}
    </div>
  );
}

// ---- Podcasts -------------------------------------------------------------------------------------------------------
type Pod = { id: string; name: string; publisher: string; about: string; url: string; episodes: { title: string; date: string | null; url: string }[]; lastEpisodeAt: string | null; active: boolean; topic: string; hostId: string | null; host: { name: string; email: string | null; emailStatus: string; domain: string } | null; guestSheet: string | null; sheetState: string | null; state: string; pitchId: string | null };

export function LivePodcasts() {
  const router = useRouter();
  const { data, setData, err, load } = useLoad<{ podcasts: Pod[] }>("/api/pr/podcasts");
  const b = useBusy(); const [topic, setTopic] = useState("");
  useEffect(() => { if (!data?.podcasts.some((p) => p.sheetState === "writing")) return; return everyVisible(load, 4000); }, [data, load]);
  // From More tools: ?q=<show or topic> fills the search.
  useEffect(() => { const q = new URLSearchParams(location.search).get("q"); if (q) setTopic(q); }, []);
  const search = () => b.run("search", async () => {
    const r = await api<{ status: string; podcasts: Pod[] }>("/api/pr/podcasts", { topic });
    if (r.status !== "done") throw new Error(r.status === "out_of_credits" ? "Not enough in your wallet · add money in Settings › Plan & usage" : "We couldn't search podcasts this time. Try again in a few minutes.");
    setData({ podcasts: [...r.podcasts, ...(data?.podcasts ?? []).filter((x) => !r.podcasts.some((y) => y.id === x.id))] });
  });
  return (
    <div>
      <PageHeader title="Podcasts" sub="Shows that fit, the host, a pitch and a guest sheet" />
      <div className="row" style={{ gap: 8, marginBottom: 12 }}>
        <input className="input grow" aria-label="Topic" placeholder="Topic" value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim().length > 2) search(); }} />
        <CreditTag action="pr.find_podcasts" />
        <button className="btn primary" disabled={!!b.busy || topic.trim().length < 3} onClick={search}>{b.busy === "search" ? "Searching…" : "Find podcasts"}</button>
      </div>
      <Flash err={b.err || err} note={b.note} />
      {!data ? <Loading /> : !data.podcasts.length ? <Empty icon="agent-pr" title="No shows yet" text="Search a topic to find shows that fit." />
        : <div className="col" style={{ gap: 12 }}>{data.podcasts.map((p) => <PodCard key={p.id} p={p} onChange={load} go={(id) => router.push(`/pr/pitches/${id}`)} />)}</div>}
    </div>
  );
}

function PodCard({ p, onChange, go }: { p: Pod; onChange: () => void; go: (id: string) => void }) {
  const b = useBusy(); const [name, setName] = useState(""); const [domain, setDomain] = useState("");
  const reachable = p.host && (p.host.emailStatus === "verified" || p.host.emailStatus === "catch_all");
  return (
    <div className="card col" style={{ gap: 8 }}>
      <div className="spread"><span><b><Ext href={p.url}>{p.name}</Ext></b> <span className="small dim">· {p.publisher}</span></span>
        <Status tone={p.state === "booked" ? "good" : p.state === "pitched" ? "acc" : p.active ? "warn" : "mute"}>{p.state === "booked" ? "Booked" : p.state === "pitched" ? "Pitched" : p.active ? `Active · ${shortDate(p.lastEpisodeAt ?? undefined)}` : "Quiet lately"}</Status></div>
      {p.about && <span className="small dim">{p.about.slice(0, 220)}{p.about.length > 220 ? "…" : ""}</span>}
      {p.episodes.length > 0 && <span className="small">Latest: {p.episodes.map((e, i) => <span key={e.title}>{i ? " · " : ""}{e.url ? <Ext href={e.url}>{e.title}</Ext> : e.title}</span>)}</span>}
      <Flash err={b.err} note={b.note} />
      {!p.host ? (
        <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
          <input className="input" aria-label="Host name" placeholder="Host's full name" value={name} onChange={(e) => setName(e.target.value)} />
          <input className="input" aria-label="Show website" placeholder="Show website" value={domain} onChange={(e) => setDomain(e.target.value)} />
          <button className="btn small" disabled={!name || !domain || !!b.busy} onClick={() => b.run("host", async () => { await api(`/api/pr/podcasts/${p.id}`, { action: "host", name, domain }); onChange(); })}>Save host</button>
        </div>
      ) : (
        <div className="row small" style={{ gap: 8, flexWrap: "wrap" }}>
          <span>Host: {p.host.name}{p.host.email ? ` · ${p.host.email}` : ""}</span>
          {!reachable && <><CreditTag action="pr.journalist_email" /><button className="btn small" disabled={!!b.busy || !p.host.domain} title={p.host.domain ? undefined : "Add the show's website"} onClick={() => b.run("email", async () => { const r = await api<Jr>(`/api/pr/journalists/${p.hostId}/email`, {}); if (!r.email) b.setNote("No verified email found. You weren't charged."); onChange(); })}>Find host email</button></>}
          {p.pitchId ? <Link className="btn small" href={`/pr/pitches/${p.pitchId}`}>Open the pitch</Link>
            : <button className="btn small primary" disabled={!!b.busy} onClick={() => b.run("pitch", async () => { const r = await api<{ pitchId: string }>(`/api/pr/podcasts/${p.id}`, { action: "pitch" }); go(r.pitchId); })}>Draft pitch + guest sheet</button>}
          {p.state !== "booked" && p.state !== "idea" && <button className="btn ghost small" onClick={() => b.run("state", async () => { await api(`/api/pr/podcasts/${p.id}`, { action: "state", state: "booked" }); onChange(); })}>Mark booked</button>}
          {p.state === "idea" && !p.pitchId && <button className="btn ghost small" onClick={() => b.run("state", async () => { await api(`/api/pr/podcasts/${p.id}`, { action: "state", state: "skipped" }); onChange(); })}>Skip</button>}
        </div>
      )}
      {p.sheetState === "writing" && <Working>Your Claude is writing the guest sheet</Working>}
      {p.sheetState === "waiting_ai" && <span className="small dim">Guest sheet waits for your Claude · <Link href="/connections#claude">Reconnect</Link></span>}
      {p.guestSheet && <details><summary className="small">Guest sheet</summary><pre className="prquote small" style={{ whiteSpace: "pre-wrap" }}>{p.guestSheet}</pre>
        <div className="row" style={{ gap: 6 }}><Copy text={p.guestSheet} /><button className="btn small" onClick={() => download(`guest-sheet-${p.name.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.txt`, p.guestSheet!)}>Download</button></div></details>}
    </div>
  );
}

// ---- Listings -------------------------------------------------------------------------------------------------------
type Listings = {
  reviews: { site: string; url: string; count: number | null; rating: number | null; checkedAt: string; ok: boolean }[]; ask: { text: string; state: string; at: string | null }; ph: string[]; awards: Record<string, string>;
  g2Url: string; capterraUrl: string; category: string; bar: number;
  bestLists: { id: string; url: string; title: string; site: string; keyword: string; position: number | null; aiCited: number; author: string; authorId: string | null; mentionsYou: boolean | null; named: string[]; state: string }[];
};

export function LiveListings() {
  const router = useRouter();
  const { data, setData, err, load } = useLoad<Listings>("/api/pr/listings");
  const b = useBusy();
  useEffect(() => { if (data?.ask.state !== "writing") return; return everyVisible(load, 3000); }, [data?.ask.state, load]);
  const act = (what: string, body: Record<string, unknown>) => b.run(what, async () => { const r = await api<Listings & { pitchId?: string }>("/api/pr/listings", body); if (r.pitchId) router.push(`/pr/pitches/${r.pitchId}`); else setData(r); });
  if (err && !data) return <div><PageHeader title="Reviews & lists" /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!data) return <Loading />;
  const sites = [{ site: "G2", url: data.g2Url }, { site: "Capterra", url: data.capterraUrl }];
  return (
    <div>
      <PageHeader title="Reviews & lists" sub="Reviews, best-of lists, Product Hunt, awards" />
      <Flash err={b.err} note={b.note} />
      <Section title="Reviews" action={<span className="row" style={{ gap: 6 }}><CreditTag action="pr.listings_check" /><button className="btn small" disabled={!!b.busy || (!data.g2Url && !data.capterraUrl)} title={!data.g2Url && !data.capterraUrl ? "Add your G2 or Capterra page in Settings" : "Reads your public profile pages"} onClick={() => act("reviews", { action: "reviews" })}>{b.busy === "reviews" ? "Reading…" : "Read review counts"}</button></span>}>
        <List>{sites.map((x) => { const r = data.reviews.find((y) => y.site === x.site); return (
          <Row key={x.site} title={x.url ? <Ext href={x.url}>{x.site}</Ext> : x.site}
            meta={!x.url ? <Link href="/pr/settings#listings">Add your {x.site} page</Link> : r ? (r.ok ? `${r.count} reviews${r.rating !== null ? ` · ${r.rating} of 5` : ""} · read ${shortDate(r.checkedAt)}` : "Couldn't read the page") : "Not read yet"}
            right={r?.count !== null && r?.count !== undefined ? <span className="row small" style={{ gap: 6 }}><Meter n={r.count} of={data.bar} /><span title="10 reviews is the bar many buyers and G2's own awards look for">{r.count}/{data.bar}</span></span> : undefined} />); })}</List>
        <div className="card col" style={{ gap: 8, marginTop: 12 }}>
          <div className="spread"><b className="small">Ask happy customers for a review</b>
            <button className="btn small" disabled={!!b.busy || data.ask.state === "writing"} onClick={() => act("ask", { action: "ask" })}>{data.ask.text ? "Write it again" : "Draft the email"}</button></div>
          {data.ask.state === "writing" ? <Working>Your Claude is writing it</Working> : data.ask.state === "waiting_ai" ? <span className="small dim">Waiting for your Claude · <Link href="/connections#claude">Reconnect</Link></span>
            : data.ask.text ? <><textarea className="input" rows={6} aria-label="Review request" defaultValue={data.ask.text} onBlur={(e) => { if (e.target.value !== data.ask.text) act("askEdit", { action: "askEdit", text: e.target.value }); }} />
              <div className="spread"><span className="tiny dim">You send it from your own email: we never email your customers.</span><span className="row" style={{ gap: 6 }}><Copy text={data.ask.text} /><button className="btn small" onClick={() => download("review-request.txt", data.ask.text)}>Download</button></span></div></>
            : <span className="small dim">A short, no-pressure email with {"{first name}"} and {"{review link}"} to fill in.</span>}
        </div>
      </Section>

      <Section title={`Best-of lists${data.bestLists[0] ? ` · “${data.bestLists[0].keyword}”` : ""}`} action={<span className="row" style={{ gap: 6 }}><CreditTag action="pr.best_lists" /><button className="btn small" disabled={!!b.busy} title="Reads the search results and the pages AI answers cite" onClick={() => act("best", { action: "best" })}>{b.busy === "best" ? "Reading…" : "Find lists"}</button></span>}>
        {!data.bestLists.length ? <Empty icon="list" title="No lists yet" text={data.category ? `Find lists reads “best ${data.category} software”.` : "Add your category in Settings first."} />
          : <List>{data.bestLists.map((x) => (
            <Row key={x.id} title={<Ext href={x.url}>{x.title}</Ext>}
              meta={`${x.site}${x.position ? ` · #${x.position} on Google` : ""}${x.aiCited ? ` · cited in ${x.aiCited} AI answer${x.aiCited === 1 ? "" : "s"}` : ""}${x.named.length ? ` · names ${x.named.join(", ")}` : ""}${x.author ? ` · by ${x.author}` : ""}`}
              right={x.mentionsYou ? <Status tone="good">You're on it</Status> : x.authorId ? <button className="btn small" disabled={!!b.busy} onClick={() => act("pitch", { action: "pitchAuthor", id: x.id })}>{x.state === "pitched" ? "Open pitch" : "Pitch the author"}</button> : <span className="small dim">No author found</span>} />
          ))}</List>}
      </Section>

      <Section title="Product Hunt launch">
        <List>{PRODUCT_HUNT.map((x) => { const done = data.ph.includes(x.step); return (
          <Row key={x.step} icon={<input type="checkbox" aria-label={x.step} checked={done} onChange={() => act("ph", { action: "ph", step: x.step })} />} title={<span className="small" style={{ textDecoration: done ? "line-through" : undefined }}>{x.step}</span>} meta={<span>{x.detail} · <Ext href={x.source}>Source</Ext></span>} />); })}</List>
      </Section>

      <Section title="Awards">
        <List>{AWARDS.map((a) => { const st = data.awards[a.id] ?? "idea"; return (
          <Row key={a.id} title={<Ext href={a.url}>{a.name}</Ext>} meta={`${a.category} · ${a.entry} · ${a.window} (checked ${a.checked})`}
            right={<div className="chips">{(["idea", "entered", "skipped"] as const).map((k) => <button key={k} className={st === k ? "on" : ""} onClick={() => act("award", { action: "award", id: a.id, state: k })}>{k === "idea" ? "To do" : k === "entered" ? "Entered" : "Skip"}</button>)}</div>} />); })}</List>
      </Section>
    </div>
  );
}

// ---- Coverage -------------------------------------------------------------------------------------------------------
type Cov = { coverage: { id: string; url: string; title: string; outlet: string; author: string; publishedAt: string | null; snippet: string; linksToYou: boolean | null; pitchId: string | null; pitchTitle: string | null; requestId: string | null; source: string; sharedAt: string | null }[]; ai: { engine: string; runs: number; named: number; cited: number; week: string | null }[]; lastScan: string | null };

export function LiveCoverage() {
  const { data, setData, err, load } = useLoad<Cov>("/api/pr/coverage");
  const b = useBusy(); const [url, setUrl] = useState(""); const [title, setTitle] = useState("");
  if (err && !data) return <div><PageHeader title="Coverage" /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!data) return <Loading />;
  return (
    <div>
      <PageHeader title="Coverage" sub={data.lastScan ? `Checked ${shortDate(data.lastScan)} · every Monday` : "Checked every Monday"}
        actions={<><CreditTag action="pr.coverage_scan" /><button className="btn primary" disabled={!!b.busy} title="Looks for your name in this week's news (once a week)" onClick={() => b.run("scan", async () => { await api("/api/pr/coverage", { action: "scan" }); b.setNote("Checking this week's news. New mentions show here shortly."); setTimeout(load, 6000); })}>Check now</button></>} />
      <Flash err={b.err || err} note={b.note} />
      {data.ai.length > 0 && <Section title={`AI answers · week of ${data.ai[0]!.week ?? ""}`} action={<Link href="/ai/overview">AI visibility</Link>}>
        <Stats>{data.ai.map((a) => <Stat key={a.engine} label={a.engine} value={`${a.named}/${a.runs}`} note={`named you · ${a.cited} cited your site`} />)}</Stats>
      </Section>}
      <Section title="Mentions">
        {!data.coverage.length ? <Empty icon="bars" title="No coverage yet" text="Mentions of your company in the news show here, tied to the pitch that won them." />
          : <List>{data.coverage.map((c) => (
            <Row key={c.id} title={<Ext href={c.url}>{c.title || c.url}</Ext>}
              meta={<span>{c.outlet}{c.author ? ` · ${c.author}` : ""}{c.publishedAt ? ` · ${shortDate(c.publishedAt)}` : ""}{c.linksToYou ? " · links to you" : ""}{c.pitchId ? <> · from <Link href={`/pr/pitches/${c.pitchId}`}>{c.pitchTitle}</Link></> : c.requestId ? <> · from <Link href={`/pr/requests?r=${c.requestId}`}>an answered request</Link></> : ""}</span>}
              right={c.sharedAt ? <Status tone="good">Shared</Status> : <button className="btn small" disabled={!!b.busy} title="Drafts a LinkedIn post and a Newsletter item on the Board" onClick={() => b.run("share", async () => { await api("/api/pr/coverage", { action: "share", id: c.id }); b.setNote("LinkedIn and Newsletter drafts are on the Board. Nothing is posted without you."); load(); })}>Share it</button>} />
          ))}</List>}
        <div className="row" style={{ gap: 6, marginTop: 12 }}>
          <input className="input grow" aria-label="Link" placeholder="Add a mention by link" value={url} onChange={(e) => setUrl(e.target.value)} />
          <input className="input" aria-label="Title" placeholder="Title" value={title} onChange={(e) => setTitle(e.target.value)} />
          <button className="btn small" disabled={!url || !!b.busy} onClick={() => b.run("add", async () => { setData(await api<Cov>("/api/pr/coverage", { action: "add", url, title })); setUrl(""); setTitle(""); })}>Add mention</button>
        </div>
      </Section>
    </div>
  );
}

// ---- Settings: outreach -------------------------------------------------------------------------------------------
type OutSettings = { pitchCap: number; followUpDays: number; g2Url: string; capterraUrl: string; category: string };

/** Outreach settings, shown under the press desk ones: pitches a day, the follow-up, review pages, category, Don't pitch. */
export function OutreachSettings({ st, save, desk }: { st: OutSettings; save: (patch: Partial<OutSettings>, what: string) => void; desk: string | null }) {
  const [g2, setG2] = useState(st.g2Url); const [cap, setCap] = useState(st.capterraUrl); const [cat, setCat] = useState(st.category);
  const dp = useLoad<{ list: { value: string; kind: string; reason: string }[] }>("/api/pr/dont-pitch");
  const b = useBusy(); const [add, setAdd] = useState("");
  return (
    <>
      <Section title="Pitches">
        <div className="formbox">
          <div className="sxrow"><span title="Approved pitches over the limit go out the next morning">Daily limit</span><div className="chips"><input type="number" min={1} aria-label="Pitches a day" className="input" style={{ width: 90 }} defaultValue={st.pitchCap} onBlur={(e) => { const n = Math.round(+e.target.value); if (n >= 1 && n !== st.pitchCap) void save({ pitchCap: n }, ""); }} /><span className="small dim">a day</span></div></div>
          <div className="sxrow"><span title="One follow-up, only if they haven't replied">Follow-up after</span><div className="chips"><input type="number" min={1} aria-label="Working days before the follow-up" className="input" style={{ width: 90 }} defaultValue={st.followUpDays} onBlur={(e) => { const n = Math.round(+e.target.value); if (n >= 1 && n !== st.followUpDays) void save({ followUpDays: n }, ""); }} /><span className="small dim">working days</span></div></div>
          {/* Only with a press desk to BCC (hidden for now). */}
          {desk && <div className="sxrow"><span title="Replies go to your spokesperson, so we only see them if you BCC the press desk or mark them">Replies</span>
            <span className="small">BCC your press desk when you reply so we can track it · <span className="mono">{desk}</span> <Copy text={desk} /></span></div>}
        </div>
      </Section>
      <Section title={<span id="listings">Listings</span>}>
        <div className="formbox">
          <label className="sxrow"><span>G2 page</span><input className="input" aria-label="G2 page" placeholder="https://www.g2.com/products/…" value={g2} onChange={(e) => setG2(e.target.value)} onBlur={() => g2 !== st.g2Url && save({ g2Url: g2 }, "")} /></label>
          <label className="sxrow"><span>Capterra page</span><input className="input" aria-label="Capterra page" placeholder="https://www.capterra.com/p/…" value={cap} onChange={(e) => setCap(e.target.value)} onBlur={() => cap !== st.capterraUrl && save({ capterraUrl: cap }, "")} /></label>
          <label className="sxrow"><span title='For "best X software" lists'>Category</span><input className="input" aria-label="Category" placeholder="Topic" value={cat} onChange={(e) => setCat(e.target.value)} onBlur={() => cat !== st.category && save({ category: cat }, "")} /></label>
        </div>
      </Section>
      <Section title="Don't pitch">
        <div className="formbox">
          <Flash err={b.err} />
          {dp.data?.list.length ? <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>{dp.data.list.map((x) => <span key={x.value} className="tag mute" title={x.reason}>{x.value}<button className="btn ghost small" style={{ padding: "0 2px", minHeight: 0 }} aria-label={`Remove ${x.value}`} onClick={() => b.run("rm", async () => dp.setData(await api("/api/pr/dont-pitch", { remove: x.value })))}>✕</button></span>)}</div> : <span className="small dim">Nobody yet.</span>}
          <div className="row"><input className="input grow" aria-label="Email or domain" placeholder="Email or domain" value={add} onChange={(e) => setAdd(e.target.value)} />
            <button className="btn small" disabled={!add.trim()} onClick={() => b.run("add", async () => { dp.setData(await api("/api/pr/dont-pitch", { add })); setAdd(""); })}>Add to Don't pitch</button></div>
        </div>
      </Section>
    </>
  );
}

// ---- route wrappers (the [id] pages) --------------------------------------------------------------------------------
export function LiveJournalistRoute() { const { id } = useParams<{ id: string }>(); return <LiveJournalist id={id} />; }
export function LivePitchRoute() { const { id } = useParams<{ id: string }>(); return <LivePitch id={id} />; }

// Shared with Guest posts.
export { api, useLoad, useBusy, Flash, Loading, download, Copy, Ext };
