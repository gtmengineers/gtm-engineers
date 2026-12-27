"use client";
// Requests: journalists asking for sources, read from the HARO, Source of Sources and Help a B2B Writer digests in
// your inbox. Each has a fit score, a deadline and, for the ones that fit, a drafted answer.
import { redirect, useRouter, useSearchParams } from "next/navigation";
import { PRESS_DESK_ON } from "@/lib/pr-rules";
import { Suspense, useState } from "react";
import { ClaudeGate } from "@/components/gtm-ui";
import { Fit, PrPage, SendButton } from "@/components/pr-ui";
import { LiveRequests } from "@/components/pr-live";
import { Empty, List, PageHeader, Row, Status, Working } from "@/components/ui";
import { useStore } from "@/lib/store";
import { PLACEHOLDER } from "@/lib/search-kit";
import { dueLabel, pr, shortDate, usePr, words, type PrRequest } from "@/lib/pr";

// Hidden while the press desk is off: old links go to Story ideas.
export default function Requests() { if (!PRESS_DESK_ON) redirect("/pr/story-ideas"); return <PrPage title="Requests" live={<Suspense><LiveRequests /></Suspense>}><Suspense><Body /></Suspense></PrPage>; }

const open = (r: PrRequest) => (r.state === "new" || r.state === "drafted" || r.state === "writing") && new Date(r.deadline).getTime() > Date.now();

function Body() {
  const p = usePr(); const s = useStore(); const router = useRouter(); const qs = useSearchParams();
  const [tab, setTab] = useState<"open" | "sent" | "skipped">("open");
  const on = Object.entries(p.settings.sources).filter(([, v]) => v).map(([k]) => k);
  const rows = p.requests.filter((r) => on.includes(r.source) && (tab === "open" ? r.state !== "sent" && r.state !== "skipped" : r.state === tab))
    .sort((a, b) => Number(open(b)) - Number(open(a)) || b.fit - a.fit);
  const sel = rows.find((r) => r.id === qs.get("r")) ?? rows.find(open) ?? rows[0];
  return (
    <div>
      <PageHeader title="Requests" sub={<span title="Read from the request digests in your inbox; change sources in Settings">From {on.join(", ") || "no sources"}</span>}
        actions={<div className="chips" role="group" aria-label="Show">{(["open", "sent", "skipped"] as const).map((k) => <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{k === "open" ? "Open" : k === "sent" ? "Answered" : "Skipped"}</button>)}</div>} />
      {!rows.length ? <Empty icon="inbox" title={tab === "open" ? "No open requests" : "Nothing here"} text="New requests arrive with each digest." /> : (
        <div className="prpane">
          <List>{rows.map((r) => (
              <Row key={r.id} onClick={() => router.replace(`/pr/requests?r=${r.id}`)} muted={!open(r) && r.state !== "sent"}
                title={<span className="small" style={{ fontWeight: sel?.id === r.id ? 600 : 500 }}>{r.query.length > 90 ? `${r.query.slice(0, 88)}…` : r.query}</span>}
                meta={`${r.source} · ${r.outlet} · ${r.state === "sent" ? `Answered ${shortDate(r.sentAt)}` : dueLabel(r.deadline)}`}
                right={<Fit n={r.fit} />} />
          ))}</List>
          {sel && <Detail r={sel} proofOk={s.proof.length > 0} claude={s.connections.claude} />}
        </div>
      )}
    </div>
  );
}

function Detail({ r, proofOk, claude }: { r: PrRequest; proofOk: boolean; claude: boolean }) {
  const due = dueLabel(r.deadline); const closed = due === "Closed";
  const hasPlaceholder = (r.answer ?? "").includes(PLACEHOLDER);
  return (
    <div className="card col" style={{ gap: 12 }}>
      <div className="col" style={{ gap: 4 }}>
        <span className="tiny dim">{r.source} · {r.outlet}{r.by ? ` · ${r.by}` : ""}</span>
        <b>{r.query}</b>
        <span className="row small" style={{ gap: 12 }}>
          <Status tone={closed ? "mute" : due.startsWith("Today") ? "warn" : "acc"}>{closed ? "Closed" : `Due ${due.toLowerCase()}`}</Status>
          <span title={r.why}><Fit n={r.fit} /> <span className="dim">{r.why}</span></span>
        </span>
      </div>
      {r.state === "sent" ? <><span className="small dim">Answered {shortDate(r.sentAt)}</span><div className="prquote">{r.answer}</div></>
        : r.state === "writing" ? <Working>Your Claude is drafting an answer from your Brain</Working>
        : r.answer ? <>
          <textarea className="input" rows={8} aria-label="Answer" disabled={closed} value={r.answer} onChange={(e) => pr.editAnswer(r.id, e.target.value)} />
          <span className="small dim">{words(r.answer)} words{!proofOk && " · no customer results in your Brain yet"}</span>
          {hasPlaceholder && <div className="flag red small">Needs a real customer result · add one in Brain</div>}
          <div className="row" style={{ justifyContent: "flex-end" }}>
            <button className="btn ghost small" onClick={() => pr.skipRequest(r.id)}>Skip</button>
            <SendButton label={(b) => `Send answer from ${b}`} disabled={closed || hasPlaceholder} onClick={() => pr.sendAnswer(r.id)} />
          </div>
        </> : <>
          {!claude && <ClaudeGate what="Answers are" />}
          <div className="row" style={{ justifyContent: "flex-end" }}>
            <button className="btn ghost small" onClick={() => pr.skipRequest(r.id)}>{r.state === "skipped" ? "Bring back" : "Skip"}</button>
            {r.state !== "skipped" && <button className="btn primary" disabled={closed || !claude} onClick={() => pr.draftAnswer(r.id)}>Draft answer</button>}
          </div>
        </>}
    </div>
  );
}
