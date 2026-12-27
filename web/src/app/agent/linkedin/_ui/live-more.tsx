"use client";
import { msg, t, tn, tx } from "@/lib/i18n";
// LinkedIn panels that were the old screens shown whole.
// Same store and jobs as the old pages: Write a post = app/social/write (gtm.writeNew / startFrom), Talk into posts =
// app/social/write/from (writeFormat content-atoms / ship-post, gtm.addDrafts), How my posts did = app/social/analytics
// (each post's stats, the post-review job, gtm.repost / addIdea), Post search = components/agent-tools (GET/POST /api/tools).
import { centsPrice } from "@/lib/job-price";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { useEffect, useMemo, useState } from "react";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { consistency, dayLabel, gtm, ideaPool, kindLabel, useGtm, whoOf, type Post } from "@/lib/gtm";
import { writeFormat } from "@/lib/write";
import { about, cents } from "@/lib/money";
import { Group, PanelTitle, Primary, Row, Tabs } from "../_shared/panels";
import { Done, Line, Warn } from "../_shared/cards";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const KINDS: [Post["kind"], string][] = [["text", msg("Text")], ["image", msg("Picture")], ["carousel", msg("Carousel")], ["poll", msg("Poll")]];
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;

function Seg<T extends string>({ items, value, onChange, label }: { items: [T, string][]; value: T; onChange: (v: T) => void; label: string }) {
  return (
    <div role="group" aria-label={tx(label)} className="flex flex-wrap gap-1 px-1">
      {items.map(([k, l]) => <button key={k} type="button" aria-pressed={value === k} onClick={() => onChange(k)} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border", value === k ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-secondary-default")}>{tx(l)}</button>)}
    </div>
  );
}

/* ================================================================ Write a post (no post yet) */

/** A new post: type it and save the draft, or start from an idea, a page on the site, a trending post, a talk or what
 *  you shipped (your AI writes those). Nothing is saved for an empty visit. */
export function LiveWrite() {
  const { openArtifact } = useFrame();
  const [kind, setKind] = useState<Post["kind"]>("text"); const [text, setText] = useState(""); const [open, setOpen] = useState<"" | "idea" | "page">("");
  const ctx = useView("search.workspace").data?.summary.context;
  const ideas = ideaPool();
  const pages = (ctx?.offerings ?? []).filter((o) => o.trim()).slice(0, 6).map((o) => ({ title: o, from: t("Your site: {site}", { site: o }), angle: "story", pillar: o }));
  const from = (i: { title: string; from: string; angle: string; pillar: string }) => openArtifact(`post:${gtm.startFrom(i, kind, "profile")}`);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("New post")} sub={t("Write it yourself, or pick a start and your AI writes it")}
        right={<Primary label={t("Save draft")} disabled={!text.trim()} title={text.trim() ? t("It opens for review; nothing posts without your yes") : t("Write something first")} onClick={() => openArtifact(`post:${gtm.writeNew(kind, "profile", text)}`)} />} />
      <Seg label={t("Format")} items={KINDS} value={kind} onChange={setKind} />
      <div className="px-1">
        <AutoTextarea aria-label={t("Post text")} autoFocus value={text} onChange={(e) => setText(e.target.value)} placeholder={kind === "poll" ? t("The question, then each answer on its own line starting with ◯") : t("Write your post")} className={cx(input, "min-h-40 resize-none")} />
        <p className="pt-1 text-end text-caption-1-regular text-text-tertiary tabular-nums">{text.length} / 3,000</p>
      </div>
      <Group title={t("Or start from")}>
        <Row label={t("An idea")} sub={ideas.length ? t("{value1} from what you sell", { value1: ideas.length }) : t("Add what you sell in Company brain › Products")} value={ideas.length ? <Primary label={open === "idea" ? t("Hide ideas") : t("Pick an idea")} variant="ghost" onClick={() => setOpen(open === "idea" ? "" : "idea")} /> : undefined} />
        {open === "idea" && ideas.map((i) => <Row key={i.title} label={i.title} sub={i.pillar} value={<Primary label={t("Write it")} variant="secondary" onClick={() => from(i)} />} />)}
        <Row label={t("A page on your site")} sub={pages.length ? ctx?.site : t("Set up Search to read your site")} value={pages.length ? <Primary label={open === "page" ? t("Hide pages") : t("Pick a page")} variant="ghost" onClick={() => setOpen(open === "page" ? "" : "page")} /> : undefined} />
        {open === "page" && pages.map((i) => <Row key={i.title} label={i.title} value={<Primary label={t("Write it")} variant="secondary" onClick={() => from(i)} />} />)}
        <Row label={t("A trending post")} sub={t("On LinkedIn and X, for your topics")} value={<Primary label={t("Open trending")} variant="ghost" onClick={() => openArtifact("trending")} />} />
        <Row label={t("A webinar or podcast")} sub={t("Paste the transcript; 5 to 10 posts")} value={<Primary label={t("Paste a transcript")} variant="ghost" onClick={() => openArtifact("talk")} />} />
        <Row label={t("What you shipped")} sub={t("Release notes into one post")} value={<Primary label={t("Paste release notes")} variant="ghost" onClick={() => openArtifact("talk:ship")} />} />
      </Group>
    </div>
  );
}

/* ================================================================ Talk into posts / what you shipped */

type Src = "talk" | "ship";
type Atom = { type: string; moment?: string; at?: string; day?: number; text: string; firstComment?: string };
type Ship = { change: string; others: string[]; post: string; update: { title: string; body: string; subjects: string[]; preview: string } };
const TYPE: Record<string, string> = { quote: t("Quote"), story: t("Story"), tip: t("Tip"), contrarian: t("Hot take"), number: t("Number"), "behind-the-scenes": t("Behind the scenes") };

export function LiveTalk({ src: first }: { src?: Src }) {
  const { openArtifact } = useFrame();
  const [src, setSrc] = useState<Src>(first ?? "talk");
  const [text, setText] = useState(""); const [name, setName] = useState(""); const [pain, setPain] = useState(""); const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [unmet, setUnmet] = useState<string[]>([]);
  const [atoms, setAtoms] = useState<(Atom & { on: boolean })[] | null>(null); const [ship, setShip] = useState<Ship | null>(null); const [sent, setSent] = useState(false);
  const swap = (s: string) => { setSrc(s as Src); setAtoms(null); setShip(null); setSent(false); setErr(""); };
  const file = (f?: File) => { if (!f) return; void f.text().then((localT) => { setText(localT.replace(/^WEBVTT.*$/m, "").replace(/^\d+\s*$/gm, "").replace(/\n{3,}/g, "\n\n").slice(0, 80_000)); if (!name) setName(f.name.replace(/\.[a-z0-9]+$/i, "")); }); };
  const go = async () => {
    setBusy(true); setErr(""); setUnmet([]); setSent(false);
    try {
      if (src === "talk") {
        const r = await writeFormat("content-atoms", { kind: "text", title: name || t("A recording"), text, url: link || undefined });
        setAtoms((Array.isArray(r.out?.atoms) ? r.out.atoms : []).map((a: Atom) => ({ ...a, on: true })).sort((a: Atom, b: Atom) => (a.day ?? 0) - (b.day ?? 0))); setUnmet(r.failed);
      } else {
        const r = await writeFormat("ship-post", { kind: "text", title: t("What we shipped"), text: t("What was annoying before, and what's different now (the team's words): {value1}\n{value2}\nThe changes:\n{text}", { value1: pain || "not given", value2: link ? `Link: ${link}\n` : "", text }) });
        setShip({ change: String(r.out?.change ?? ""), others: Array.isArray(r.out?.others) ? r.out.others.map(String) : [], post: String(r.out?.post ?? ""), update: { title: String(r.out?.update?.title ?? t("What's new")), body: String(r.out?.update?.body ?? ""), subjects: Array.isArray(r.out?.update?.subjects) ? r.out.update.subjects.map(String) : [], preview: String(r.out?.update?.preview ?? "") } }); setUnmet(r.failed);
      }
    } catch (e) { setErr((e as Error)?.message || t("Couldn't write them")); }
    setBusy(false);
  };
  const picked = atoms?.filter((a) => a.on) ?? [];
  const ready = text.trim().length > (src === "talk" ? 400 : 20);
  const addAtoms = () => { gtm.addDrafts(picked.map((a) => ({ title: a.text.split("\n")[0] ?? "", text: a.text, from: name || t("a recording"), pillar: TYPE[a.type] ?? t("Webinar"), firstComment: a.firstComment || (link ? link : undefined) }))); setSent(true); };
  const addShip = () => { if (!ship) return; gtm.addDrafts([{ title: ship.post.split("\n")[0] ?? ship.change, text: ship.post, from: t("what you shipped"), pillar: t("Product") }]); gtm.addNlIdea(`${ship.update.title}: ${ship.update.body.slice(0, 2000)}${ship.update.subjects.length ? `\n\nSubject lines: ${ship.update.subjects.join(" / ")}` : ""}`); setSent(true); };
  const right = sent ? <Primary label={t("Open the week")} variant="secondary" onClick={() => openArtifact("week")} />
    : atoms ? <Primary label={t("Add {value1} to drafts", { value1: picked.length })} disabled={!picked.length} title={t("They take the next free slots, so they spread out")} onClick={addAtoms} />
    : ship ? <Primary label={t("Add post and newsletter section")} title={t("The post goes to drafts; the section to your next issue's ideas")} onClick={addShip} />
    : <Primary busy={!!busy} label={busy ? t("Your AI is reading it…") : src === "talk" ? t("Find the posts") : t("Write the post")} disabled={busy || !ready} title={ready ? undefined : src === "talk" ? t("Paste at least a few paragraphs") : t("Paste what you shipped first")} onClick={() => void go()} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Turn a talk into posts")} sub={src === "talk" ? t("Paste a transcript; your AI finds 5 to 10 posts in it") : t("Paste release notes; one post about the change customers notice")} right={right} />
      <Tabs items={[["talk", "Webinar or podcast"], ["ship", "What you shipped"]]} value={src} onChange={swap} />
      {err && <Warn>{tx(err)}</Warn>}
      {unmet.length > 0 && <Warn>{t("Check before posting: {value1}", { value1: unmet.join("; ") })}</Warn>}
      {sent && <Done>{atoms ? t("{value1} in drafts, spread over the next free slots", { value1: tn(picked.length, "{count} post", "{count} posts") }) : t("Post in drafts · section in your next newsletter's ideas")}</Done>}
      {!atoms && !ship && <div className="flex flex-col gap-2 px-1">
        {src === "talk" && <input aria-label={t("Name of the talk")} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Name of the talk, and who spoke")} className={input} />}
        <AutoTextarea aria-label={src === "talk" ? t("Transcript") : t("Release notes")} value={text} onChange={(e) => setText(e.target.value)} placeholder={src === "talk" ? t("Paste the transcript") : t("Paste release notes, a changelog or commit messages")} className={cx(input, "min-h-48 resize-none")} />
        <div className="flex flex-wrap items-center gap-2">
          <label className="inline-flex min-h-9 cursor-pointer items-center rounded-lg px-2.5 text-body-medium text-text-secondary hover:bg-background-tertiary-default"><input type="file" hidden accept={src === "talk" ? t(".txt,.vtt,.srt,.md") : t(".txt,.md")} onChange={(e) => file(e.target.files?.[0])} />{t("Upload a file")}</label>
          <span className="text-caption-1-regular text-text-tertiary">{src === "talk" ? t(".txt, .vtt or .srt") : t(".txt or .md")}{text ? t(" · {value1}K words", { value1: Math.round(text.split(/\s+/).length / 100) / 10 }) : ""}</span>
        </div>
        {src === "ship" && <input aria-label={t("What was annoying before, and what's different now")} title={t("What was annoying before, and what's different now")} value={pain} onChange={(e) => setPain(e.target.value)} placeholder={t("Before, and what's different now, in one sentence")} className={input} />}
        <input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Link")} value={link} onChange={(e) => setLink(e.target.value)} placeholder={src === "talk" ? t("Link to the recording (optional)") : t("Link to try it (optional)")} className={input} />
      </div>}
      {atoms && <>
        <div className="flex items-center gap-2 px-1"><p className="flex-1 text-body-2-regular text-text-tertiary">{t("{value1} from {value2} · untick any you don't want", { value1: tn(atoms.length, "{count} post", "{count} posts"), value2: name || "the recording" })}</p>{!sent && <Primary label={t("Start again")} variant="ghost" onClick={() => setAtoms(null)} />}</div>
        {atoms.map((a, i) => (
          <Group key={i} title={<label className="flex cursor-pointer items-center gap-2"><input type="checkbox" checked={a.on} disabled={sent} aria-label={t("Use this post")} onChange={(e) => setAtoms(atoms.map((x, k) => (k === i ? { ...x, on: e.target.checked } : x)))} />{TYPE[a.type] ?? a.type}{a.day ? <span className="text-text-tertiary">{t("· Day {value1}", { value1: a.day })}</span> : null}</label>}>
            <div className={cx("flex flex-col gap-1.5 p-1", !a.on && "opacity-50")}>
              {a.moment && <p className="truncate text-caption-1-regular text-text-tertiary" title={a.moment}>{a.at ? `${a.at} · ` : ""}“{a.moment}”</p>}
              <AutoTextarea aria-label={t("Post text")} value={a.text} disabled={sent} onChange={(e) => setAtoms(atoms.map((x, k) => (k === i ? { ...x, text: e.target.value } : x)))} className={cx(input, "resize-none")} />
            </div>
          </Group>))}
      </>}
      {ship && <>
        <Group title={t("The change")} action={!sent ? <Primary label={t("Start again")} variant="ghost" onClick={() => setShip(null)} /> : undefined}><Row label={ship.change} sub={ship.others.length ? t("Also shipped: {value1}", { value1: ship.others.join(" · ") }) : undefined} /></Group>
        <Group title={t("LinkedIn post")}><div className="p-1"><AutoTextarea aria-label={t("LinkedIn post")} value={ship.post} disabled={sent} onChange={(e) => setShip({ ...ship, post: e.target.value })} className={cx(input, "resize-none")} /></div></Group>
        <Group title={t("Newsletter section · {value1}", { value1: ship.update.title })}>
          {ship.update.subjects.length > 0 && <Row label={t("Subject lines")} sub={ship.update.subjects.join(" · ")} />}
          <div className="p-1"><AutoTextarea aria-label={t("Newsletter section")} value={ship.update.body} disabled={sent} onChange={(e) => setShip({ ...ship, update: { ...ship.update, body: e.target.value } })} className={cx(input, "resize-none")} /></div>
        </Group>
      </>}
    </div>
  );
}

/* ================================================================ How my posts did */

type K = "impressions" | "reactions" | "comments" | "clicks";
const KS: [K, string][] = [["impressions", msg("Impressions")], ["reactions", msg("Reactions")], ["comments", msg("Comments")], ["clicks", msg("Link clicks")]];
const rate = (p: Post) => ((p.stats!.reactions + p.stats!.comments) / Math.max(1, p.stats!.impressions)) * 100;
type Rv = { top: { id: string; why: string }[]; bottom: { id: string; lesson: string }[]; patterns: string[]; next: string[]; key: string; at: string };
const RVKEY = "gtm-post-review";

export function LivePostResults() {
  const g = useGtm(); const { openArtifact } = useFrame();
  const [sort, setSort] = useState<K>("impressions"); const [acct, setAcct] = useState("all"); const [done, setDone] = useState<string[]>([]);
  const out = g.social.posts.filter((p) => p.state === "posted");
  const posted = out.filter((p) => p.stats && (acct === "all" || p.account === acct)).sort((x, y) => y.stats![sort] - x.stats![sort]);
  const sum = (k: K) => posted.reduce((n, p) => n + p.stats![k], 0);
  const linked = g.social.accounts.profile.connected || g.social.accounts.page.connected;
  const who = [...new Set(out.map((p) => p.account))];
  const c = consistency(g, acct);
  if (!posted.length && acct === "all") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("How my posts did")} right={linked ? <Primary label={t("Open the week")} onClick={() => openArtifact("week")} /> : <Primary label={t("Connect LinkedIn")} onClick={() => openArtifact("connections")} />} />
      <Group>
        <Row label={t("No numbers yet")} sub={linked ? (out.length ? t("{posts} out · numbers show a day after a post goes out", { posts: tn(out.length, "{count} post", "{count} posts") }) : t("Your posts show here once they go out")) : t("Each post's numbers show here once LinkedIn is connected and posts go out")} />
        {c.perWeek > 0 && <Row label={t("Posting plan")} sub={t("{value1} a week", { value1: tn(c.perWeek, "{count} post", "{count} posts") })} />}
      </Group>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("How my posts did")} sub={t("{value1} with numbers", { value1: tn(posted.length, "{count} post", "{count} posts") })}
        right={who.length > 1 ? <select aria-label={t("Whose posts")} value={acct} onChange={(e) => setAcct(e.target.value)} className="h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular ring-1 ring-border-button-default"><option value="all">{t("Everyone")}</option>{who.map((a) => <option key={a} value={a}>{whoOf(g, a).name}</option>)}</select> : undefined} />
      <Group>
        {KS.map(([k, l]) => <Row key={k} label={tx(l)} value={<span className="tabular-nums">{posted.length ? sum(k).toLocaleString("en-US") : "–"}</span>} />)}
        {c.planWeeks > 0 && <Row label={t("On plan")} sub={t("{value1} a week planned", { value1: tn(c.perWeek, "{count} post", "{count} posts") })} value={t("{completed} of {total} weeks", { completed: c.onWeeks, total: c.planWeeks })} />}
      </Group>
      <Review posted={posted} />
      <Again posted={posted} />
      <Group title={<span className="flex items-center gap-2">{t("Posts")}<span className="text-text-tertiary tabular-nums">{posted.length}</span></span>}
        action={<select aria-label={t("Sort by")} value={sort} onChange={(e) => setSort(e.target.value as K)} className="h-8 rounded-lg bg-background-primary-default px-2 text-body-2-regular ring-1 ring-border-button-default">{KS.map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select>}>
        {posted.map((p) => (
          <Row key={p.id} onClick={() => openArtifact(`post:${p.id}`)} label={p.title}
            sub={<span className="tabular-nums">{t("{value1} · {value2} · {value3} · {value4} impressions · {value5} reactions · {value6} comments · {value7}%", { value1: dayLabel(p.postedAt), value2: whoOf(g, p.account).name, value3: kindLabel(p.kind), value4: p.stats!.impressions.toLocaleString("en-US"), value5: p.stats!.reactions, value6: p.stats!.comments, value7: rate(p).toFixed(1) })}</span>}
            value={<Primary label={done.includes(p.id) ? t("In next week") : t("Plan a new version")} variant="ghost" disabled={done.includes(p.id)} title={t("Adds a new version of this post to next week's plan")} onClick={() => { gtm.addIdea(`Repurpose: ${p.title}`, p.kind === "text" ? "carousel" : "text", p.account); setDone([...done, p.id]); }} />} />
        ))}
      </Group>
    </div>
  );
}

/** Your AI reads the last 8 weeks of posts with their numbers: what worked, what didn't, 3 changes for next week. */
function Review({ posted }: { posted: Post[] }) {
  const recent = posted.filter((p) => (p.postedAt ?? "") >= new Date(Date.now() - 56 * 864e5).toISOString().slice(0, 10)).slice(0, 30);
  const key = recent.map((p) => `${p.id}:${p.stats!.impressions}`).join(",");
  const [rv, setRv] = useState<Rv | null>(null); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  useEffect(() => { try { const x = JSON.parse(localStorage.getItem(RVKEY) ?? "null"); if (x?.key === key) setRv(x); } catch { /* none saved */ } }, [key]);
  if (recent.length < 4) return null;
  const localT = (id: string) => posted.find((p) => p.id === id);
  const run = async () => {
    setBusy(true); setErr("");
    try {
      const text = recent.map((p) => `id=${p.id} · ${dayLabel(p.postedAt)} · ${kindLabel(p.kind)} · ${p.stats!.impressions} impressions, ${p.stats!.reactions} reactions, ${p.stats!.comments} comments, ${p.stats!.clicks} clicks (${rate(p).toFixed(1)}% engagement)\n${p.text.slice(0, 600)}`).join("\n\n");
      const r = await writeFormat("post-review", { kind: "text", title: t("The company's LinkedIn posts from the last 8 weeks ({value1})", { value1: recent.length }), text });
      const x: Rv = { top: r.out?.top ?? [], bottom: r.out?.bottom ?? [], patterns: r.out?.patterns ?? [], next: r.out?.next ?? [], key, at: new Date().toISOString() };
      setRv(x); try { localStorage.setItem(RVKEY, JSON.stringify(x)); } catch { /* storage off */ }
    } catch (e) { setErr((e as Error)?.message || t("Couldn't review them")); }
    setBusy(false);
  };
  return (
    <Group title={t("Review")} action={<Primary busy={!!busy} label={busy ? t("Reviewing…") : rv ? t("Review again") : t("Review my posts")} variant={rv ? "ghost" : "secondary"} disabled={busy} title={t("What worked, what didn't, 3 changes for next week")} onClick={() => void run()} />}>
      {err && <div className="p-1"><Warn>{tx(err)}</Warn></div>}
      {!rv ? <Row label={t("{value1} in the last 8 weeks", { value1: tn(recent.length, "{count} post", "{count} posts") })} sub={t("Your AI says why the best worked and what to change")} />
        : <>
          {rv.next.map((n, i) => <Row key={`n${i}`} label={`${i + 1}. ${n}`} />)}
          {rv.top.map((x) => <Row key={`t${x.id}`} label={t("Worked: {value1}", { value1: localT(x.id)?.title ?? "A post" })} sub={x.why} value={localT(x.id) ? `${rate(localT(x.id)!).toFixed(1)}%` : undefined} />)}
          {rv.bottom.map((x) => <Row key={`b${x.id}`} label={t("Didn't: {value1}", { value1: localT(x.id)?.title ?? "A post" })} sub={x.lesson} value={localT(x.id) ? `${rate(localT(x.id)!).toFixed(1)}%` : undefined} />)}
          {rv.patterns.length > 0 && <Row label={t("Patterns")} sub={rv.patterns.join(" · ")} />}
        </>}
    </Group>
  );
}

/** Your best posts from 2+ months ago, written fresh (same idea, new hook). */
function Again({ posted }: { posted: Post[] }) {
  const [sent, setSent] = useState<string[]>([]);
  if (posted.length < 4) return null;
  const rates = posted.map(rate).sort((a, b) => b - a); const bar = rates[Math.floor(rates.length / 4)] ?? 0;
  const old = new Date(Date.now() - 60 * 864e5).toISOString().slice(0, 10);
  const list = posted.filter((p) => (p.postedAt ?? "9") < old && rate(p) >= bar).sort((a, b) => rate(b) - rate(a)).slice(0, 3);
  if (!list.length) return null;
  return (
    <Group title={t("Worth posting again")}>
      {list.map((p) => <Row key={p.id} label={p.title} sub={t("{value1} · {value2}% engagement · {value3} comments", { value1: dayLabel(p.postedAt), value2: rate(p).toFixed(1), value3: p.stats!.comments })}
        value={<Primary label={sent.includes(p.id) ? t("In drafts") : t("Post it again")} variant="secondary" disabled={sent.includes(p.id)} title={t("Your AI writes it fresh; it lands in drafts")} onClick={() => { gtm.repost(p); setSent([...sent, p.id]); }} />} />)}
    </Group>
  );
}

/* ================================================================ Post search (LinkedIn's data tools) */

type F = { key: string; type: string; required: boolean; label: string; placeholder: string | null; options: string[] | null; choices?: [string, string][] };
type Job = { why: string; opens: string; hide?: boolean; screen?: { label: string; href: string } };
type T = { id: string; agent: string; name: string; about: string; group: string; job: Job | null; credits: number; perRow: boolean; fields: F[] };
type Run = { id: string; tool: string; name: string; input: Record<string, unknown>; row_count: number; sample: boolean; table_id: string | null; created_at: string };
type Item = { title: string; by?: string; text?: string; url?: string; date?: string; stats: [string, string][] };
type Res = { items: Item[]; sample?: boolean; asked?: string | null; credits?: number; reused?: string | null };
const cost = (localT: T) => (localT.credits === 0 ? t("free") : centsPrice(localT.credits, localT.perRow ? t("a row") : undefined));
/** The button says what the tool gets (audit minor 2: not a bare "Run"): "Find posts", "Read comments", "See who engaged". */
const verb = (name: string) => {
  const n = name.toLowerCase();
  if (/who engaged/.test(n)) return t("See who engaged");
  if (/comments/.test(n)) return t("Read comments");
  if (/trending/.test(n)) return t("See what's trending");
  if (/launches/.test(n)) return t("See launches");
  const m = n.match(/\b(posts|threads|stories)\b/);
  return m ? t("Find {kind}", { kind: tx(m[1]!) }) : t("Look it up");
};
const ago = (iso: string) => new Date(iso).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

/** LinkedIn's data tools (find posts, who engaged…): pick one, fill it in, run it here; past runs below. */
export function LiveTools({ agent = "social" }: { agent?: string }) {
  const [tools, setTools] = useState<T[] | null>(null); const [runs, setRuns] = useState<Run[] | null>(null); const [err, setErr] = useState("");
  const [open, setOpen] = useState<string | null>(null); const [saved, setSaved] = useState<string | null>(null);
  const [runsFailed, setRunsFailed] = useState(false);
  const loadRuns = () => fetch(`/api/tools?runs=1&agent=${agent}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => { setRunsFailed(false); setRuns(j.runs ?? []); }).catch(() => setRunsFailed(true));
  const loadTools = () => { setErr(""); fetch(`/api/tools?agent=${agent}`, { cache: "no-store" }).then((r) => r.json()).then((j) => (j.tools ? setTools(j.tools) : setErr(j.error ?? t("Couldn't load the tools")))).catch(() => setErr(t("Couldn't load the tools"))); };
  useEffect(() => {
    loadTools();
    void loadRuns();
  }, [agent]); // eslint-disable-line react-hooks/exhaustive-deps
  const listed = useMemo(() => (tools ?? []).filter((localT) => !localT.job?.hide), [tools]);
  const cur = tools?.find((localT) => localT.id === open);
  if (cur) return <ToolRun key={`${cur.id}:${saved ?? ""}`} t={cur} saved={saved} onBack={() => { setOpen(null); setSaved(null); }} onRan={() => void loadRuns()} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("LinkedIn post search")} sub={tools ? t("{value1} · the usual cost shows on each", { value1: tn(listed.length, "{count} tool", "{count} tools") }) : undefined} />
      {!tools && (err ? <LoadFailed what={t("the tools")} onRetry={loadTools} /> : <Skeleton rows={3} />)}
      {tools && <Group>
        {listed.map((localT) => <Row key={localT.id} label={localT.name} sub={localT.job?.why ?? localT.about} value={<Primary label={verb(localT.name)} price={cost(localT)} variant="secondary" onClick={() => setOpen(localT.id)} />} />)}
        {!listed.length && <Row label={t("No tools here yet")} />}
      </Group>}
      {runsFailed && !runs && <LoadFailed what={t("past runs")} onRetry={() => void loadRuns()} />}
      {runs && runs.length > 0 && <Group title={t("Past runs")}>
        {runs.slice(0, 12).map((r) => {
          const what = Object.entries(r.input ?? {}).find(([k, x]) => !["country", "limit"].includes(k) && typeof x === "string" && x)?.[1] as string | undefined;
          return <Row key={r.id} label={`${r.name}${what ? `: ${what.replace(/^https?:\/\/(www\.)?/, "").slice(0, 50)}` : ""}`} sub={`${tn(r.row_count, "{count} result", "{count} results")} · ${ago(r.created_at)}${r.sample ? t(" · sample") : ""}`}
            onClick={() => { if (r.table_id) { location.href = `/agent/outbound?open=${encodeURIComponent(`list:${r.table_id}`)}`; return; } setSaved(r.id); setOpen(r.tool); }} />;
        })}
      </Group>}
    </div>
  );
}

function ToolRun({ t: localT, saved, onBack, onRan }: { t: T; saved: string | null; onBack: () => void; onRan: () => void }) {
  const [v, setV] = useState<Record<string, string>>({}); const [busy, setBusy] = useState(false); const [res, setRes] = useState<Res | null>(null); const [err, setErr] = useState("");
  useEffect(() => { if (!saved) return; fetch(`/api/tools?run=${saved}`, { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j.error) { setErr(j.error); return; } setRes(j); setV(Object.fromEntries(Object.entries(j.input ?? {}).map(([k, x]) => [k, String(x)]))); }).catch(() => setErr(t("Couldn't open that run"))); }, [saved]);
  const job = localT.job; const table = job?.opens === "table";
  const fields = localT.fields;
  const values = () => Object.fromEntries(Object.entries({ ...Object.fromEntries(fields.filter((f) => f.type === "country").map((f) => [f.key, "us"])), ...v }).filter(([, x]) => x.trim() !== ""));
  const missing = fields.some((f) => f.required && !(v[f.key] ?? "").trim() && f.type !== "country");
  const run = async () => {
    setBusy(true); setErr(""); setRes(null);
    const body = table ? { action: "to_table", id: localT.id, input: values(), every: "once" } : { id: localT.id, input: values() };
    const r = await fetch("/api/tools", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    if (!r?.ok) { setErr(j.error ?? t("Couldn't run it · try again")); setBusy(false); return; }
    onRan();
    if (table && j.tableId) { location.href = `/agent/outbound?open=${encodeURIComponent(`list:${j.tableId}`)}`; return; }
    if ((job?.opens === "list" || job?.opens === "cards") && j.run_id && !j.items) { const k = await fetch(`/api/tools?run=${j.run_id}`, { cache: "no-store" }).then((x) => x.json()).catch(() => null); setRes(k ?? { items: [] }); }
    else setRes(j);
    setBusy(false);
  };
  const verb = table ? t("Put in a table") : job?.opens === "list" || job?.opens === "cards" ? t("Find them") : t("Look it up");
  const items = res?.items ?? [];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={tx(localT.name)} sub={tx(job?.why ?? localT.about)} right={<span className="flex items-center gap-2"><Primary label={t("All tools")} variant="ghost" onClick={onBack} /><Primary busy={!!busy} label={busy ? (table ? t("Making the table…") : t("Running…")) : verb} price={cost(localT)} disabled={busy || missing} title={missing ? t("Fill in the required fields") : undefined} onClick={() => void run()} /></span>} />
      <div className="flex flex-col gap-2 px-1">
        {fields.map((f) => (
          <label key={f.key} className="flex flex-col gap-1.5">
            <span className="text-body-2-medium text-text-secondary">{tx(f.label)}{!f.required && <span className="font-normal text-text-tertiary"> {t("· optional")}</span>}</span>
            {f.type === "country" && f.choices ? <select aria-label={tx(f.label)} className={input} value={v[f.key] ?? "us"} onChange={(e) => setV({ ...v, [f.key]: e.target.value })}>{f.choices.map(([c, n]) => <option key={c} value={c}>{n}</option>)}</select>
              : f.type === "enum" && f.options ? <select aria-label={tx(f.label)} className={input} value={v[f.key] ?? ""} onChange={(e) => setV({ ...v, [f.key]: e.target.value })}><option value="">{t("Any")}</option>{f.options.map((o) => <option key={o} value={o}>{tx(o)}</option>)}</select>
              : f.type === "array" ? <AutoTextarea aria-label={tx(f.label)} className={cx(input, "min-h-20 resize-none")} placeholder={t("One a line")} value={v[f.key] ?? ""} onChange={(e) => setV({ ...v, [f.key]: e.target.value })} />
              : <input aria-label={tx(f.label)} className={input} inputMode={f.type === "integer" || f.type === "number" ? "numeric" : undefined} placeholder={f.placeholder ? tx(f.placeholder) : (f.key === "limit" ? "10" : "")} value={v[f.key] ?? ""} onChange={(e) => setV({ ...v, [f.key]: e.target.value })} />}
          </label>))}
      </div>
      {err && <Warn>{tx(err)}</Warn>}
      {res && <Group title={items.length ? `${tn(items.length, "{count} result", "{count} results")}${res.reused ? t(" · from an earlier run, free") : res.sample ? t(" · sample") : res.credits ? ` · ${cents(res.credits)}` : ""}` : undefined}>
        {!items.length && <Row label={t("Nothing found")} sub={t("Nothing was charged")} />}
        {items.slice(0, 30).map((x, i) => <Row key={i} label={x.url ? <a href={x.url} target="_blank" rel="noreferrer" className="hover:underline">{x.title}</a> : x.title}
          sub={[x.by, x.date, ...x.stats.slice(0, 3).map(([k, y]) => `${tx(k)} ${y}`)].filter(Boolean).join(" · ") || x.text?.slice(0, 140)} />)}
        {items.length > 30 && <Row label={t("and {value1} more", { value1: items.length - 30 })} />}
      </Group>}
    </div>
  );
}
