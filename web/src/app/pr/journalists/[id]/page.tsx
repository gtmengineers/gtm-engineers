"use client";
// One journalist: their recent articles, your pitch history with them, your notes, and whether you can pitch them now.
import { LiveJournalistRoute } from "@/components/pr-outreach";
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useState } from "react";
import { Avatar } from "@/components/gtm-ui";
import { PrPage } from "@/components/pr-ui";
import { Empty, Glyph, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { agoLabel, blockedWhy, jOf, pr, shortDate, usePr } from "@/lib/pr";

export default function Journalist() { return <PrPage title="Journalist" live={<LiveJournalistRoute />}><Body /></PrPage>; }

const STATE: Record<string, [string, "good" | "warn" | "acc" | "mute"]> = { draft: ["Draft", "mute"], approved: ["Approved", "acc"], queued: ["Goes tomorrow", "acc"], sent: ["Sent", "mute"], opened: ["Opened", "warn"], replied: ["Replied", "good"] };

function Body() {
  const p = usePr(); const router = useRouter(); const { id } = useParams<{ id: string }>(); const j = jOf(p, id);
  const [to, setTo] = useState("");
  if (!j) return <Empty icon="users" title="Journalist not found" action={<Link className="btn" href="/pr/journalists">Journalists</Link>} />;
  const why = blockedWhy(p, j.id);
  const history = p.pitches.flatMap((x) => x.msgs.filter((m) => m.jid === j.id && !m.skipped).map((m) => ({ x, m })));
  const lists = p.lists.filter((l) => l.ids.includes(j.id));
  const pitch = () => router.push(`/pr/pitches/${pr.newPitch({ jids: [j.id], title: `Pitch to ${j.name}` })}`);
  return (
    <div className="pgnarrow">
      <PageHeader back={["/pr/journalists", "Journalists"]} icon={<Avatar name={j.name} size={32} />} title={j.name} sub={<>{j.outlet} · {j.beat} · <span className="mono">{j.email}</span></>}
        actions={<>
          <select className="input" aria-label="Add to list" style={{ width: "auto" }} value={to} onChange={(e) => { if (e.target.value) { pr.addToList(e.target.value, "", [j.id]); setTo(""); } }}>
            <option value="">Add to list…</option>{p.lists.filter((l) => !l.ids.includes(j.id)).map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
          </select>
          <button className="btn primary" disabled={!!why} title={why ?? "Your Claude writes a personal opening from their latest article; you approve it"} onClick={pitch}>Pitch</button>
        </>} />
      <div className="row" style={{ gap: 12, marginBottom: 8 }}>
        {why ? <Status tone={why.startsWith("On your") ? "bad" : "warn"}>{why}</Status> : <Status tone="good">Can be pitched</Status>}
        <span className="small dim" title="How often they reply to pitches">Replies to {j.replyRate}% of pitches</span>
        {lists.length > 0 && <span className="small dim">On {lists.map((l) => l.name).join(", ")}</span>}
        <span className="grow" />
        <label className="row small" style={{ gap: 6 }} title="Never pitched from this workspace while on"><input type="checkbox" checked={!!j.dontPitch || p.settings.dontPitch.includes(j.email.toLowerCase())} onChange={() => pr.toggleDontPitch(j.id)} />Don&apos;t pitch</label>
      </div>
      <Section title="Recent articles">
        <List>{j.articles.map((a) => <Row key={a.url} icon={<Glyph icon="file" tint="var(--n500)" />} title={<a href={a.url} target="_blank" rel="noopener noreferrer">{a.title}</a>} meta={`${shortDate(a.date)} · ${agoLabel(a.date)}`} />)}</List>
      </Section>
      <Section title="Your pitches">
        {history.length ? <List>{history.map(({ x, m }) => (
          <Row key={x.id} href={`/pr/pitches/${x.id}?j=${j.id}`} icon={<Glyph icon="send" tint="var(--ag-pr)" />} title={x.title} meta={m.sentAt ? `Sent ${shortDate(m.sentAt)}${m.followUp?.state === "sent" ? ` · followed up ${shortDate(m.followUp.at)}` : ""}${m.reply ? ` · “${m.reply.slice(0, 60)}…”` : ""}` : "Not sent"}
            right={<Status tone={STATE[m.state]![1]}>{STATE[m.state]![0]}</Status>} />
        ))}</List> : <Empty icon="send" title="Not pitched yet" />}
      </Section>
      <Section title="Notes">
        <textarea className="input" rows={3} aria-label="Notes" placeholder="What they like, what to avoid. Shown beside the pitch editor." value={j.notes} onChange={(e) => pr.setNote(j.id, e.target.value)} />
      </Section>
    </div>
  );
}
