"use client";
// PR & Media settings: topics, spokespeople, the mailbox pitches go from, the sending rules (daily limit,
// one follow-up, 30-day cool-down, opt-out line), the Don't pitch list and which request digests to read.
import { useState } from "react";
import Link from "next/link";
import { PrPage, useMailbox } from "@/components/pr-ui";
import { LiveSettings } from "@/components/pr-live";
import { CheckChips, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { ToolLogo } from "@/components/tool-logo";
import { useStore } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import { COOL_DOWN_DAYS, OPT_OUT, pr, usePr, type Source } from "@/lib/pr";

export default function PrSettings() { return <PrPage title="PR & Media settings" live={<LiveSettings />}><Body /></PrPage>; }

function Body() {
  const p = usePr(); const s = useStore(); useGtm(); const box = useMailbox(); const st = p.settings;
  const [topic, setTopic] = useState("");
  const tools = s.connections.tools ?? {};
  const sp = st.spokespeople;
  const setSp = (i: number, patch: Partial<(typeof sp)[number]>) => pr.editSettings({ spokespeople: sp.map((x, k) => (k === i ? { ...x, ...patch } : x)) });
  return (
    <div className="pgnarrow">
      <PageHeader title="PR & Media settings" sub={box ? `Pitches go from ${box.name} · ${box.as}` : "No mailbox connected"} />
      {/* The mailbox is connected in Connections; Settings keeps topics, spokespeople and sending rules. */}
      <Section title={<span id="mailbox">Send from</span>}>
        <List><Row icon={<ToolLogo name={box?.name ?? "Gmail"} size={28} />} title={box ? box.name : "No mailbox yet"} meta={box ? `${box.as} · pitches, follow-ups and answers go from here` : "Your own Gmail or Outlook; we never send from ours"}
          right={<>{box && <Status tone="good">Connected</Status>}<Link className="btn small" href={`/pr/connections#${box ? (tools.outlook ? "outlook" : "gmail") : "gmail"}`}>{box ? "Manage in Connections" : "Connect a mailbox"}</Link></>} /></List>
      </Section>

      <Section title="Topics">
        <div className="formbox">
          <div className="row" style={{ gap: 6 }}>{st.topics.map((t) => <span key={t} className="tag mute">{t}<button className="btn ghost small" style={{ padding: "0 2px", minHeight: 0 }} aria-label={`Remove ${t}`} onClick={() => pr.editSettings({ topics: st.topics.filter((x) => x !== t) })}>✕</button></span>)}</div>
          <div className="row"><input className="input grow" aria-label="Add a topic" placeholder="Add a topic" value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim()) { pr.editSettings({ topics: [...st.topics, topic.trim().toLowerCase()] }); setTopic(""); } }} />
            <button className="btn small" disabled={!topic.trim()} onClick={() => { pr.editSettings({ topics: [...st.topics, topic.trim().toLowerCase()] }); setTopic(""); }}>Add topic</button></div>
        </div>
      </Section>

      <Section title="Spokespeople" action={<button className="btn small" onClick={() => pr.editSettings({ spokespeople: [...sp, { name: "", title: "", about: "" }] })}>Add spokesperson</button>}>
        <div className="col" style={{ gap: 12 }}>{sp.map((x, i) => (
          <div key={i} className="formbox">
            <label className="sxrow"><span>Name</span><input className="input" aria-label="Name" value={x.name} onChange={(e) => setSp(i, { name: e.target.value })} /></label>
            <label className="sxrow"><span>Title</span><input className="input" aria-label="Title" value={x.title} onChange={(e) => setSp(i, { title: e.target.value })} /></label>
            <label className="sxrow"><span title="Used in pitches and the podcast guest sheet">Bio</span><textarea className="input" rows={2} aria-label="Bio" value={x.about} onChange={(e) => setSp(i, { about: e.target.value })} /></label>
            {sp.length > 1 && <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn ghost small" onClick={() => pr.editSettings({ spokespeople: sp.filter((_, k) => k !== i) })}>Remove</button></div>}
          </div>
        ))}</div>
      </Section>

      <Section title="Sending rules">
        <div className="formbox">
          <div className="sxrow"><span title="Approved pitches over the limit go the next day">Daily limit</span><div className="chips">{[5, 10, 20, 30].map((n) => <button key={n} className={st.dailyCap === n ? "on" : ""} onClick={() => pr.editSettings({ dailyCap: n })}>{n} a day</button>)}</div></div>
          <div className="sxrow"><span title="One follow-up only, and only if they haven't replied">Follow-up</span><div className="chips">{[3, 4, 5].map((n) => <button key={n} className={st.followUpDays === n ? "on" : ""} onClick={() => pr.editSettings({ followUpDays: n })}>After {n} working days</button>)}</div></div>
          <div className="sxrow"><span>Pitched recently</span><span className="small" title="Nobody gets a new pitch within 30 days of the last one">{COOL_DOWN_DAYS} days per journalist</span></div>
          <div className="sxrow"><span>Every email</span><span className="small dim" title="Added to every pitch and follow-up; can't be removed">“{OPT_OUT}”</span></div>
          <div className="sxrow"><span>Approval</span><span className="small" title="Never sent in bulk">Every pitch is approved one by one</span></div>
        </div>
      </Section>

      <Section title={<>Don&apos;t pitch <span className="dim" style={{ fontWeight: 400 }}>{st.dontPitch.length}</span></>}>
        <textarea className="input" rows={3} aria-label="Don't pitch" placeholder="One email or domain per line" value={st.dontPitch.join("\n")} onChange={(e) => pr.editSettings({ dontPitch: e.target.value.split("\n").map((x) => x.trim().toLowerCase()) })} onBlur={() => pr.editSettings({ dontPitch: st.dontPitch.filter(Boolean) })} />
      </Section>

      <Section title="Request sources">
        <div className="formbox">
          <span className="small dim">Read from the digests that arrive in {box ? `your ${box.name}` : "your inbox"}</span>
          <CheckChips<Source> label="Request sources" value={(Object.keys(st.sources) as Source[]).filter((k) => st.sources[k])} onChange={(v) => pr.editSettings({ sources: { "HARO": v.includes("HARO"), "Source of Sources": v.includes("Source of Sources"), "Help a B2B Writer": v.includes("Help a B2B Writer") } })}
            options={(["HARO", "Source of Sources", "Help a B2B Writer"] as const).map((k) => ({ value: k, label: k }))} />
        </div>
      </Section>
    </div>
  );
}
