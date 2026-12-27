"use client";
// A content record: stage bar, the next step, then Brief · Draft · Performance · History. The draft is reviewed
// like a shared doc: comment in the margin → Request changes → Claude replies in each thread → Resolve.
import Link from "next/link";
import { keywordTitle } from "@/lib/keyword-title";
import { useParams, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { byOrder, fmt, FIT, nextStep, pageLabel, Shell, stageOf, STAGES } from "@/components/shell";
import { act, useLoaded, useStore } from "@/lib/store";
import { newSearchOn } from "@/lib/new-search";
import type { Page } from "@/lib/types";
import { Brief } from "@/components/content-page/brief";
import { Draft } from "@/components/content-page/draft";
import { PageActions, StatusLine, Stepper } from "@/components/content-page/header";
import { ReviewBar } from "@/components/content-page/reviews";
import { ExportChecklist, PublishFirst, SiteConnected, toSite } from "@/components/content-page/publish";
import { repurposed, RepurposeTab } from "@/components/content-page/repurpose";
import { History, Performance } from "@/components/content-page/results";
import { listMarkdown } from "@/lib/markdown";
import { TAB_LABEL, tabsFor, type Tab } from "@/components/content-page/tabs";

export default function Record() {
  const { id } = useParams<{ id: string }>();
  const s = useStore(); const loaded = useLoaded(); const router = useRouter();
  // New Search on: a page opens in the new frame (teammate email links land here too). A full load, so the two looks
  // never share a document; only once the saved state is in.
  // ?full=1: the new Search's "All page actions" link keeps this page.
  const goNew = loaded && newSearchOn(s) && !(typeof window !== "undefined" && /(^|[?&])full=1(&|$)/.test(window.location.search));
  useEffect(() => { if (goNew) window.location.replace(`/agent/search?open=page:${encodeURIComponent(id)}`); }, [goNew, id]);
  const p = s.pages.find((x) => x.id === id);
  const n = p ? nextStep(s, p) : null;
  // Opened from Content › Repurpose (/content/<id>?tab=repurpose): that tab wins over the stage's default.
  const askedRp = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("tab") === "repurpose";
  const [tab, setTab] = useState<Tab>(askedRp ? "repurpose" : n?.tab ?? "brief");
  // The stage picks the tab, unless the address asked for Repurpose (the Repurpose list links straight there).
  useEffect(() => { if (n?.tab && !askedRp) setTab(n.tab); }, [p?.state]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (askedRp && p) { act.startRepurpose(p.id); setTab("repurpose"); } }, [p?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!loaded) return null;
  if (!p || !n) return <Shell><div className="card"><h2>This page isn't in your content plan</h2><Link className="btn" href="/content">Back to content</Link></div></Shell>;
  const st = stageOf(p);
  const idx = STAGES.indexOf(st as (typeof STAGES)[number]);
  const queue = byOrder(s.pages.filter((x) => x.state === "review"));
  const qi = queue.findIndex((x) => x.id === p.id);
  // A draft under review opens full screen (top bar, the page, the guidelines on the right).
  if (tab === "draft" && (p.state === "review" || p.state === "changes")) return <Draft p={p} full onTab={setTab} nav={qi >= 0 ? { i: qi, n: queue.length, prev: queue[qi - 1]?.id, next: queue[qi + 1]?.id } : undefined} />;
  const tabs = tabsFor(p);
  const shown = tabs.includes(tab) ? tab : tabs[0]!;
  const title = p.outline?.title ?? p.planTitle ?? sentence(p.keyword);
  return (
    <Shell>
      <div className="col" style={{ gap: 16 }}>
        <div className="spread">
          <div className="small dim"><Link href="/content">Content</Link> › {title}{p.versions.length > 0 && (p.state === "review" || p.state === "changes") && <> · <button className="linkbtn" onClick={() => setTab("draft")}>Back to the editor</button></>}</div>
          {qi >= 0 && queue.length > 1 && <div className="row small">Draft {qi + 1} of {queue.length} to review <button className="btn small" disabled={qi === 0} onClick={() => router.push(`/content/${queue[qi - 1]!.id}`)}>← Previous</button><button className="btn small" disabled={qi === queue.length - 1} onClick={() => router.push(`/content/${queue[qi + 1]!.id}`)}>Next →</button></div>}
        </div>
        {/* One header: title, one quiet line of numbers, where it is in the process, and what you can do. */}
        <div className="cphead">
          <div className="col" style={{ gap: 8, minWidth: 0 }}>
            <h1 style={{ margin: 0 }}>{title}</h1>
            <div className="small sub">{p.state === "published" ? `Live since ${p.publish?.publishedAt?.split(",")[0]}${p.results?.weeks.at(-1)?.position ? ` · #${p.results.weeks.at(-1)!.position} this week` : ""}${p.action === "improve" ? ` (was #${p.position})` : ""}` : p.action === "improve" ? `Improving ${pageLabel(p.url)} · #${p.position} today` : "New page"} · SV {fmt(p.volume)} · KD {p.kd} · {FIT[p.bp].split(":")[0]}</div>
            {st !== "Suggested" && <Stepper idx={idx} p={p} />}
          </div>
          <PageActions p={p} tab={shown} onTab={setTab} />
        </div>
        <StatusLine p={p} />
        <ReviewBar p={p} />
        {(p.needs?.length ?? 0) > 0 && <div className="nudge small col" style={{ gap: 6, alignItems: "flex-start" }}>
          <b>{p.template ?? "From your plan"} · needs from you</b>
          {p.needs!.map((x) => <label key={x} className="row" style={{ gap: 8 }}><input type="checkbox" onChange={() => act.doneNeed(p.id, x)} />{x}</label>)}
          {p.needs!.some((x) => /customer notes|source material/i.test(x)) && <NeedNotes id={p.id} what={p.needs!.find((x) => /customer notes|source material/i.test(x))!} />}
        </div>}
        {p.kind === "white paper" && p.versions.length > 0 && <MakeDownload p={p} />}
        {p.state === "approved" && p.kind === "case study" && !p.customerOk ? <div className="nudge small">Publishing waits for the customer&apos;s yes. Tick it above once they&apos;ve approved this case study.</div>
          : p.state === "approved" && p.publish?.kind === "export" && !p.publish.checking && (toSite(s, p) ? <SiteConnected p={p} /> : p.publish?.chose ? <ExportChecklist p={p} /> : <PublishFirst p={p} />)}
        {tabs.length > 1 && <div className="tabs" style={{ alignSelf: "flex-start" }}>
          {tabs.map((k) => <button key={k} className={shown === k ? "on" : ""} onClick={() => { if (k === "repurpose") act.startRepurpose(p.id); setTab(k); }}>{TAB_LABEL[k]}{k === "draft" && p.versions.length ? ` · v${p.versions.length}` : ""}{k === "repurpose" && repurposed(p) ? ` · ${repurposed(p)} sent` : ""}</button>)}
        </div>}
        {shown === "brief" && <Brief p={p} />}
        {shown === "draft" && <Draft p={p} />}
        {shown === "repurpose" && <RepurposeTab p={p} />}
        {shown === "performance" && <Performance p={p} />}
        {shown === "history" && <History p={p} />}
      </div>
    </Shell>
  );
}

/** A written white paper → its PDF (an ebook) and a sign-up page that sends it. Both open as drafts. */
function MakeDownload({ p }: { p: Page }) {
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const md = () => (p.versions.at(-1)?.blocks ?? []).map((b) => b.kind === "h1" ? `# ${b.text}` : b.kind === "h2" ? `## ${b.text}` : b.kind === "list" ? listMarkdown(b.text) : b.kind === "p" || b.kind === "faq" || b.kind === "table" ? b.text : "").filter(Boolean).join("\n\n");
  const make = async () => {
    setBusy(true); setErr("");
    const r = await fetch("/api/search/white-paper", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ title: p.outline?.title ?? p.planTitle ?? p.keyword, text: md() }) }).catch(() => null);
    const j = await r?.json().catch(() => null); setBusy(false);
    if (!r?.ok) { setErr(j?.error ?? "Couldn't make the download. Try again."); return; }
    act.setDownload(p.id, { pdf: j.pdf, page: j.page });
  };
  return <div className="nudge small row" style={{ gap: 10, flexWrap: "wrap" }}>
    {p.download ? <><b>White paper download</b><span className="grow" /><Link className="btn small" href={p.download.pdf}>Open the PDF</Link><Link className="btn small" href={p.download.page}>Open the sign-up page</Link></>
      : <><span className="grow"><b>Offer it as a download?</b> <span className="dim">A branded PDF, and a sign-up page that sends it. Both stay drafts until you publish.</span></span><button className="btn small primary" disabled={busy} onClick={() => void make()}>{busy ? "Making…" : "Make the PDF and sign-up page"}</button></>}
    {err && <span className="tiny" style={{ color: "var(--er)", flexBasis: "100%" }}>{err}</span>}
  </div>;
}

/** Paste the customer notes or source material a case study or white paper needs; it rides with the writer's notes. */
function NeedNotes({ id, what }: { id: string; what: string }) {
  const [v, setV] = useState("");
  return <div className="col" style={{ gap: 6, width: "100%" }}>
    <textarea className="input" rows={4} aria-label={what} placeholder={/customer/i.test(what) ? "Call notes, the customer's numbers, a quote and who said it…" : "Your data, survey results, sources…"} value={v} onChange={(e) => setV(e.target.value)} />
    <button className="btn small" style={{ alignSelf: "flex-start" }} disabled={!v.trim()} onClick={() => { act.addPageNotes(id, v); act.doneNeed(id, what); setV(""); }}>Add notes for the writer</button>
  </div>;
}

const sentence = (k: string) => keywordTitle(k);   // acronyms kept, e.g. "DPDP act 2023"
