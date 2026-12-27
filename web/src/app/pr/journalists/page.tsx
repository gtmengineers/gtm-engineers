"use client";
// Journalists: type a topic, see who wrote about it recently, their outlet and beat, their latest article, and
// whether you can pitch them now (30-day cool-down, Don't pitch). Tick some → Add to list or Pitch.
// Lists are a filter at the top, with their notes.
import { LiveJournalists } from "@/components/pr-outreach";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { Avatar } from "@/components/gtm-ui";
import { PrPage } from "@/components/pr-ui";
import { Empty, PageHeader, Status } from "@/components/ui";
import { agoLabel, blockedWhy, lastPitched, pr, shortDate, usePr, type Journalist } from "@/lib/pr";

export default function Journalists() { return <PrPage title="Journalists" live={<Suspense><LiveJournalists /></Suspense>}><Suspense><Body /></Suspense></PrPage>; }

function Body() {
  const p = usePr(); const router = useRouter(); const qs = useSearchParams();
  const listId = qs.get("list") ?? "all"; const list = p.lists.find((l) => l.id === listId);
  const [q, setQ] = useState(qs.get("q") ?? "");
  const [picked, setPicked] = useState<string[]>([]);
  const [to, setTo] = useState(""); const [newName, setNewName] = useState("");
  const match = (j: Journalist) => { const t = q.trim().toLowerCase(); if (!t) return true; return [j.name, j.outlet, j.beat, ...j.topics, ...j.articles.map((a) => a.title)].some((x) => x.toLowerCase().includes(t)); };
  const onTopic = (j: Journalist) => { const t = q.trim().toLowerCase(); return t ? j.articles.filter((a) => a.title.toLowerCase().includes(t) || j.topics.some((x) => x.includes(t))).length : j.articles.length; };
  const rows = p.journalists.filter((j) => (!list || list.ids.includes(j.id)) && match(j)).sort((a, b) => onTopic(b) - onTopic(a) || a.articles[0]!.date.localeCompare(b.articles[0]!.date) * -1);
  const all = rows.length > 0 && rows.every((j) => picked.includes(j.id));
  const pitchable = picked.filter((id) => !blockedWhy(p, id));
  const pitch = (jids: string[]) => router.push(`/pr/pitches/${pr.newPitch({ jids, listId: list?.id, title: jids.length === 1 ? `Pitch to ${p.journalists.find((j) => j.id === jids[0])?.name}` : list ? `Pitch to ${list.name}` : "New pitch" })}`);
  const addTo = () => { const id = pr.addToList(to === "new" ? null : to, newName, picked); setPicked([]); setTo(""); setNewName(""); router.replace(`/pr/journalists?list=${id}`); };
  return (
    <div>
      <PageHeader title="Journalists" sub={list ? `${list.name} · ${list.ids.length} journalists` : `${p.journalists.length} who wrote about your topics in the last 30 days`}
        actions={<span className="row" style={{ gap: 8 }}><select className="input" aria-label="List" style={{ width: "auto" }} value={listId} onChange={(e) => router.replace(e.target.value === "all" ? "/pr/journalists" : `/pr/journalists?list=${e.target.value}`)}>
          <option value="all">All journalists</option>{p.lists.map((l) => <option key={l.id} value={l.id}>{l.name} ({l.ids.length})</option>)}</select>
          <button className="btn primary" disabled={!pitchable.length} title={!picked.length ? "Tick the journalists to pitch" : pitchable.length < picked.length ? `${picked.length - pitchable.length} can't be pitched now (pitched recently or Don't pitch)` : undefined} onClick={() => pitch(pitchable)}>{pitchable.length ? `Pitch ${pitchable.length} selected` : "Pitch selected"}</button></span>} />
      <div className="row" style={{ marginBottom: 12, gap: 8 }}>
        <input className="input" style={{ maxWidth: 360 }} aria-label="Topic or keyword" placeholder="Topic or keyword" value={q} onChange={(e) => setQ(e.target.value)} />
        <div className="row" style={{ gap: 4 }}>{p.settings.topics.slice(0, 5).map((t) => <button key={t} className={`btn small${q === t ? " on" : " ghost"}`} onClick={() => setQ(q === t ? "" : t)}>{t}</button>)}</div>
      </div>
      {list && <div className="row" style={{ marginBottom: 12 }}><span className="small dim" style={{ flex: "none" }}>List notes</span><input className="input grow" aria-label="List notes" placeholder="What works with this list, shown beside the pitch editor" value={list.notes ?? ""} onChange={(e) => pr.setListNotes(list.id, e.target.value)} /></div>}
      {picked.length > 0 && (
        <div className="bulk row" style={{ padding: "8px 12px", marginBottom: 12, gap: 8 }}>
          <b className="small">{picked.length} picked</b><span className="grow" />
          <select className="input" aria-label="Add to list" style={{ width: "auto" }} value={to} onChange={(e) => setTo(e.target.value)}><option value="">Add to list…</option>{p.lists.filter((l) => l.id !== list?.id).map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}<option value="new">New list…</option></select>
          {to === "new" && <input className="input" style={{ width: 180 }} aria-label="List name" placeholder="List name" value={newName} onChange={(e) => setNewName(e.target.value)} />}
          {to && <button className="btn small" disabled={to === "new" && !newName.trim()} onClick={addTo}>Add to list</button>}
        </div>
      )}
      {!rows.length ? <Empty icon="users" title="Nobody matches" text="Try a broader topic." /> : (
        <div className="tcard"><table className="dt ah">
          <thead><tr>
            <th style={{ width: 28 }}><input type="checkbox" aria-label="Pick all" checked={all} onChange={() => setPicked(all ? [] : rows.map((j) => j.id))} /></th>
            <th>Journalist</th><th>Beat</th><th>Latest article</th>{q.trim() && <th className="num" title="Of their last 3 articles, how many are on this topic">On topic</th>}<th className="num" title="How often they reply to pitches, from everyone's sends">Reply rate</th><th>Last pitched</th>{list && <th />}
          </tr></thead>
          <tbody>{rows.map((j) => { const why = blockedWhy(p, j.id); const last = lastPitched(p, j.id); return (
            <tr key={j.id} className="click" onClick={() => router.push(`/pr/journalists/${j.id}`)}>
              <td onClick={(e) => e.stopPropagation()}><input type="checkbox" aria-label={`Pick ${j.name}`} checked={picked.includes(j.id)} onChange={() => setPicked(picked.includes(j.id) ? picked.filter((x) => x !== j.id) : [...picked, j.id])} /></td>
              <td style={{ maxWidth: 240 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Avatar name={j.name} size={22} /><span style={{ overflow: "hidden", textOverflow: "ellipsis" }}><Link href={`/pr/journalists/${j.id}`}><b>{j.name}</b></Link><span className="dim"> · {j.outlet}</span></span></span></td>
              <td className="dim" title={j.beat} style={{ maxWidth: 170 }}>{j.beat}</td>
              <td title={j.articles[0]!.title} style={{ maxWidth: 280 }}>{j.articles[0]!.title} <span className="dim">· {agoLabel(j.articles[0]!.date)}</span></td>
              {q.trim() && <td className="num">{Math.min(3, onTopic(j))}</td>}
              <td className="num">{j.replyRate}%</td>
              <td>{why ? <span title={why}><Status tone={why.startsWith("On your") ? "bad" : "warn"}>{why.startsWith("On your") ? "Don't pitch" : `Pitched recently · ${shortDate(last)}`}</Status></span> : last ? <span className="dim">{shortDate(last)}</span> : <span className="dim">Never</span>}</td>
              {list && <td onClick={(e) => e.stopPropagation()}><button className="btn ghost small" title="Remove from this list" onClick={() => pr.removeFromList(list.id, j.id)}>Remove</button></td>}
            </tr>); })}</tbody>
        </table></div>
      )}
    </div>
  );
}
