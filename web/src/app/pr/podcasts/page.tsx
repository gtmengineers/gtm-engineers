"use client";
import Link from "next/link";
import { PLACEHOLDER } from "@/lib/search-kit";
// Podcasts: shows whose guests and topics fit, a short pitch to the host, and a one-page guest sheet built from
// your spokesperson, topics and Brain proof (nothing made up).
import { LivePodcasts } from "@/components/pr-outreach";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useRef, useState } from "react";
import { ClaudeGate } from "@/components/gtm-ui";
import { Fit, PrPage, SendButton } from "@/components/pr-ui";
import { Empty, PageHeader, Section, Status, Working } from "@/components/ui";
import { useStore } from "@/lib/store";
import { agoLabel, pr, proofLine, shortDate, usePr, type Podcast } from "@/lib/pr";

export default function Podcasts() { return <PrPage title="Podcasts" live={<LivePodcasts />}><Suspense><Body /></Suspense></PrPage>; }

const STATE: Record<Podcast["state"], [string, "good" | "warn" | "acc" | "mute"]> = { idea: ["Not pitched", "mute"], writing: ["Claude is writing", "acc"], drafted: ["Pitch ready", "warn"], pitched: ["Pitched", "acc"], booked: ["Booked", "good"] };

function Body() {
  const p = usePr(); const router = useRouter(); const qs = useSearchParams();
  // From More tools: /pr/podcasts?q=<show> adds that show as one to pitch and opens it.
  const took = useRef(false);
  useEffect(() => { const q = qs.get("q"); if (!q || took.current) return; took.current = true; const id = pr.addPodcastIdea(q); router.replace(`/pr/podcasts?s=${id}`); }, [qs, router]);
  const rows = [...p.podcasts].sort((a, b) => b.fit - a.fit);
  const sel = rows.find((x) => x.id === qs.get("s")) ?? rows[0];
  return (
    <div>
      <PageHeader title="Podcasts" sub={`${rows.filter((x) => x.fit >= 70).length} shows that fit your topics`} />
      {!rows.length ? <Empty icon="agent-pr" title="No shows yet" /> : <>
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>Show</th><th>Host</th><th title="Estimated listeners per episode">Audience</th><th>Last episode</th><th className="num">Fit</th><th>Status</th></tr></thead>
          <tbody>{rows.map((x) => (
            <tr key={x.id} className={`click${sel?.id === x.id ? " on" : ""}`} onClick={() => router.replace(`/pr/podcasts?s=${x.id}`)}>
              <td><b>{x.name}</b> <span className="dim" title={x.about}>· {x.about.slice(0, 40)}{x.about.length > 40 ? "…" : ""}</span></td>
              <td>{x.host}</td><td className="dim">{x.listeners}</td><td className="dim">{agoLabel(x.lastEpisode)} · {x.every.toLowerCase()}</td>
              <td className="num" title={x.why}><Fit n={x.fit} /></td>
              <td><Status tone={STATE[x.state][1]}>{STATE[x.state][0]}</Status></td>
            </tr>))}</tbody>
        </table></div>
        {sel && <Show x={sel} />}
      </>}
    </div>
  );
}

function Show({ x }: { x: Podcast }) {
  const p = usePr(); const s = useStore(); const [copied, setCopied] = useState(false);
  const who = p.settings.spokespeople[0]; const proof = proofLine(s.proof);
  const sheet = [`${who?.name ?? "Your spokesperson"}, ${who?.title ?? ""} at ${s.context?.company ?? "your company"}`, who?.about ?? "", `Talks about: ${p.settings.topics.slice(0, 3).join(", ")}`, `Proof: ${proof}`, `Site: ${s.context?.site ?? ""}`].join("\n");
  return (
    <div className="grid2 ob-pair" style={{ marginTop: 24 }}>
      <Section title={<>Pitch to {x.host.split(" ")[0]} <span className="dim" style={{ fontWeight: 400 }}>{x.name}</span></>}>
        <div className="card col" style={{ gap: 12 }}>
          <span className="small dim" title="Why it fits">{x.why}</span>
          {x.state === "idea" && <>{!s.connections.claude && <ClaudeGate what="Pitches are" />}<div className="row" style={{ justifyContent: "flex-end" }}><button className="btn primary" disabled={!s.connections.claude} onClick={() => pr.draftPodcast(x.id)}>Draft pitch</button></div></>}
          {x.state === "writing" && <Working>Your Claude is writing the pitch from their latest episode</Working>}
          {x.state === "drafted" && <>
            <textarea className="input" rows={8} aria-label="Pitch" value={x.pitch ?? ""} onChange={(e) => pr.editPodcast(x.id, e.target.value)} />
            <div className="row" style={{ justifyContent: "flex-end" }}><SendButton label={() => "Pitch the host"} title="Sends from your own mailbox" onClick={() => pr.pitchHost(x.id)} /></div>
          </>}
          {(x.state === "pitched" || x.state === "booked") && <>
            <span className="small">{x.state === "booked" ? "Booked" : `Pitched ${shortDate(x.pitchedAt)}`}</span>
            {x.pitch && <div className="prquote">{x.pitch}</div>}
            {x.state === "pitched" && <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small" onClick={() => pr.markBooked(x.id)}>Mark as booked</button></div>}
          </>}
        </div>
      </Section>
      <Section title="Guest sheet" action={<button className="btn small" onClick={() => { navigator.clipboard?.writeText(sheet); setCopied(true); }}>{copied ? "Copied" : "Copy guest sheet"}</button>}>
        <div className="card prsheet">
          <b>{who?.name ?? "Add a spokesperson in Settings"}</b>
          <dl>
            <dt>Role</dt><dd>{who?.title ?? "–"}, {s.context?.company ?? "your company"}</dd>
            <dt>Bio</dt><dd>{who?.about || "–"}</dd>
            <dt>Talks about</dt><dd>{p.settings.topics.slice(0, 3).join(" · ")}</dd>
            <dt title="From your Brain; never made up">Proof</dt><dd>{proof === PLACEHOLDER ? <Link className="lnk" href="/company/brain">Add a customer result</Link> : proof}</dd>
            <dt>Site</dt><dd>{s.context?.site ?? "–"}</dd>
          </dl>
        </div>
      </Section>
    </div>
  );
}
