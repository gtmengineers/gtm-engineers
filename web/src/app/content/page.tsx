"use client";
// Content list: every piece of content with its title, main keyword, Content Score, status and next step; folders;
// Mark as done; "+ New content" opens the 4-step wizard. List · Board · Calendar.
import Link from "next/link";
import { PlanImportButton } from "@/components/plan-import";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { NewContent } from "@/components/new-content";
import { byOrder, fmtDate, nextStep, pageLabel, paceLabel, Shell, stageCls, stageLabel, stageOf, STAGES, Who, type Stage } from "@/components/shell";
import { Score } from "@/components/table";
import { demoFacts, demoSitePages } from "@/lib/demo-lazy";
import { pageKind } from "@/lib/search-kit";
import { liveScore } from "@/lib/score";
import { isLive } from "@/lib/mode";
import { helpers, REPURPOSE_KINDS, REPURPOSE_LABEL } from "@/lib/store";
import { act, useStore } from "@/lib/store";
import type { Page } from "@/lib/types";
import { Icon } from "@/components/icons";
import { PlanControls } from "@/components/plan-controls";
import { keywordTitle } from "@/lib/keyword-title";
import { Empty, List, PageHeader, Row as LRow, Section } from "@/components/ui";
import { useMyEmail } from "@/components/first-name";

export default function ContentPage() { return <Shell><Suspense><Content /></Suspense></Shell>; }

function Content() {
  const s = useStore(); const router = useRouter(); const me = useMyEmail();
  const params = useSearchParams();
  const [view, setView] = useState<"list" | "board" | "calendar">("list");
  const [wizard, setWizard] = useState(params.get("new") === "1"); const [folder, setFolder] = useState("All");
  const folders = [...new Set(s.pages.map((p) => p.folder).filter(Boolean))] as string[];
  const [stage, setStage] = useState<Stage | "All" | "Needs you" | "Repurpose">((params.get("stage") as Stage) ?? (params.get("tab") === "repurpose" ? "Repurpose" : "All"));
  const all = byOrder(s.pages.filter((p) => stageOf(p)));
  const suggested = all.filter((p) => p.state === "proposed");
  const plan = all.filter((p) => p.state !== "proposed" && (folder === "All" || p.folder === folder));
  // Repurpose: every approved or live page with its LinkedIn post, LinkedIn carousel, Instagram carousel and X thread.
  const repurposable = plan.filter((p) => !!p.repurpose?.length || ["approved", "pr", "published"].includes(p.state));
  const shown = stage === "Repurpose" ? repurposable : stage === "All" ? plan : stage === "Needs you" ? plan.filter((p) => nextStep(s, p, me).you) : stage === "Suggested" ? suggested : plan.filter((p) => stageOf(p) === stage);
  const youCount = plan.filter((p) => nextStep(s, p, me).you).length;
  return (
    <>
      <PageHeader title="Content" sub={<span title={`At your pace a new one starts ${s.cadence <= 4 ? "on Thursdays" : "through the week"}, earlier if a slot is free; at most 2 are researched or written at once.`}>{plan.length} {plan.length === 1 ? "piece" : "pieces"} · <Link href="/search/settings?tab=pause" title="Change the pace">{paceLabel(s.cadence).toLowerCase()}</Link></span>}
        actions={<><div className="chips">{(["list", "board", "calendar"] as const).map((v) => <button key={v} className={view === v ? "on" : ""} onClick={() => setView(v)}>{v[0]!.toUpperCase() + v.slice(1)}</button>)}</div><PlanImportButton /><button className="btn primary" onClick={() => setWizard(true)}>New content</button></>} />

      {suggested.length > 0 && stage !== "Suggested" && (
        <div className="cnote"><List><LRow icon={<Icon name="sparkles" size={16} />} title={<>Suggested: {suggested.map((p) => `“${p.keyword}”`).join(", ")}</>} meta={<span title={`${suggested[0]?.why ?? ""} Nothing is added without your yes.`}>{suggested[0]?.why?.split(".")[0]}</span>} right={<button className="btn small primary" onClick={() => setStage("Suggested")}>Review</button>} /></List></div>
      )}

      {plan.length === 0 && suggested.length === 0 ? (
        <Empty icon="pen" title="No content yet" text="Start one, or pick from Recommendations." action={<button className="btn" onClick={() => setWizard(true)}>New content</button>} />
      ) : view === "list" ? (
        <>
          <div className="rbar"><div className="chips">
            {(["All", "Needs you", ...STAGES, ...(suggested.length ? ["Suggested" as const] : []), "Repurpose"] as const).map((st) => {
              const n = st === "All" ? plan.length : st === "Needs you" ? youCount : st === "Suggested" ? suggested.length : st === "Repurpose" ? repurposable.length : plan.filter((p) => stageOf(p) === st).length;
              // Only stages with something in them, plus All and the one you're on.
              if (!n && st !== "All" && stage !== st) return null;
              return <button key={st} className={stage === st ? "on" : ""} onClick={() => setStage(st)}>{st} <span className="dim">{n}</span></button>;
            })}
          </div>
          <div className="row">
            {folders.length > 0 && <select aria-label="Folder" className="input" style={{ width: 160 }} value={folder} onChange={(e) => setFolder(e.target.value)}><option value="All">All folders</option>{folders.map((f) => <option key={f}>{f}</option>)}</select>}
          </div></div>
          {shown.length === 0 ? (stage === "Repurpose"
            ? <Empty icon="share" title="Nothing to repurpose yet" text="Approve a page and it turns into a LinkedIn post, a LinkedIn carousel, an Instagram carousel and an X thread." action={<Link className="btn" href="/content?stage=In%20review">See pages in review</Link>} />
            : <Empty icon="list" title={`No ${stage === "All" ? "" : stage.toLowerCase() + " "}pages`} text="Pick another tab, or start a new one." />) : <div className="tcard">
            <table className="dt">
              <thead><tr><th>Title</th><th className="num">Score</th><th>Status</th><th>Next step</th><th>Date</th><th className="num">Position</th><th /></tr></thead>
              <tbody>
                {shown.map((p) => <Row key={p.id} p={p} repurpose={stage === "Repurpose"} onOpen={() => router.push(`/content/${p.id}${stage === "Repurpose" ? "?tab=repurpose" : ""}`)} />)}
              </tbody>
            </table>
          </div>}
        </>
      ) : view === "board" ? (
        <div style={{ display: "grid", gridTemplateColumns: `repeat(${STAGES.length}, minmax(0, 1fr))`, gap: 12 }}>
          {STAGES.map((st) => {
            const cards = plan.filter((p) => stageOf(p) === st);
            return (
              <div key={st} className="lane" style={{ minHeight: 360 }}>
                <h3 style={{ margin: 0 }}><span>{st}</span><span className="dim">{cards.length}</span></h3>
                {cards.map((p) => { const n = nextStep(s, p); return (
                  <Link key={p.id} href={`/content/${p.id}`} className="kcard">
                    <b>{p.keyword}</b>
                    <span className="tiny"><Who you={n.you} hold={n.hold} done={p.state === "published" || p.state === "queued" && !n.hold} /> <span className="sub">{n.button ?? n.text.split(".")[0]}</span></span>
                  </Link>); })}
              </div>
            );
          })}
        </div>
      ) : <Calendar pages={plan} />}
      {wizard && <NewContent onClose={() => setWizard(false)} />}
    </>
  );
}

function Row({ p, onOpen, repurpose }: { p: Page; onOpen: () => void; repurpose?: boolean }) {
  const s = useStore();
  const n = nextStep(s, p, useMyEmail());
  const held = !s.connections.claude && ["queued", "waiting_claude"].includes(p.state);
  const date = p.state === "published" ? `Live ${p.publish?.publishedAt?.split(",")[0] ?? ""}` : p.startedOn ? `Started ${fmtDate(p.startedOn + "T12:00:00")}` : held ? `Starts ${fmtDate(p.due + "T12:00:00")}` : p.state === "queued" || p.state === "paused" ? `Starts ${fmtDate(p.due + "T12:00:00")}` : "";
  return (
    <tr className="click" onClick={onOpen}>
      <td><div className="rowtitle" title={p.outline?.title ?? p.planTitle ?? keywordTitle(p.keyword)}>{p.done ? <Icon name="check" size={13} /> : null} {p.outline?.title ?? p.planTitle ?? keywordTitle(p.keyword)}</div><div className="tiny dim"><span>{p.keyword}</span> · {p.action === "improve" ? `Improve ${pageLabel(p.url)}` : "New page"}{p.folder ? ` · ${p.folder}` : ""}{p.auto ? <span className="tag acc" style={{ marginLeft: 8 }} title="Joined your plan when you said yes to a suggestion">Added for you</span> : null}</div></td>
      <td className="num">{(() => { if (!p.versions.length || !p.research) return <span className="dim">–</span>; const L = isLive() ? liveScore(p, helpers.current(p).blocks, [], p.basisTop ?? 5) : liveScore(p, helpers.current(p).blocks, demoFacts(p.keyword, pageKind(p.keyword, p.action, p.url)), p.basisTop ?? 5, demoSitePages().find((x) => x.keyword === p.keyword)?.topAvg); return L ? <Score n={L.total} /> : "—"; })()}</td>
      <td><span className={`tag ${stageCls(stageLabel(s, p))}`}>{stageLabel(s, p)}</span>{p.repurpose?.length ? <div className="tiny dim" title="LinkedIn post, LinkedIn carousel, Instagram carousel, X thread">{p.repurpose.filter((r) => r.state !== "draft").length} of 4 repurposed</div> : null}</td>
      <td className="small" style={{ maxWidth: 420 }}>
        {repurpose ? <span className="row" style={{ gap: 8 }}>{REPURPOSE_KINDS.map((k) => { const l = REPURPOSE_LABEL[k]; const r = p.repurpose?.find((x) => x.kind === k); return <span key={k} className={`tag ${r && r.state !== "draft" ? "good" : "mute"}`} title={r ? (r.state === "sent" ? "In LinkedIn drafts" : r.state === "copied" ? "Copied" : "Draft ready") : "Not started"}>{l}</span>; })}</span>
        : p.state === "proposed"
          ? <span className="row" onClick={(e) => e.stopPropagation()}><button className="btn small" onClick={() => act.approveProposed(p.id)}>Add to plan</button><button className="btn small" onClick={() => act.rejectProposed(p.id)}>Skip</button><span className="dim" title={p.why}>{p.why?.split(".")[0]}</span></span>
          : ["queued", "paused"].includes(p.state) && s.mode !== "auto" ? <span onClick={(e) => e.stopPropagation()}><PlanControls p={p} /></span> : <><Who you={n.you} hold={n.hold} done={p.state === "queued" && !n.hold} /> {n.you ? <span className="nextyou">{n.button}</span> : n.hold ? "Waits for Claude" : p.state === "queued" ? "Waiting its turn" : n.text.split(".")[0]}{["researching", "writing", "changes"].includes(p.state) && !n.you && !n.hold ? <> <span className="spin" style={{ verticalAlign: -2 }} /></> : null}</>}
      </td>
      <td className="small dim">{date}</td>
      <td className="num">{p.results?.weeks.at(-1)?.position ? `#${p.results.weeks.at(-1)!.position}` : p.position ? `#${p.position}` : "–"}</td>
      <td onClick={(e) => e.stopPropagation()}>{p.state === "published" && <button className="btn ghost small" title="Mark as done" onClick={() => act.markDone(p.id)}>{p.done ? "Done" : "Mark as done"}</button>}</td>
    </tr>
  );
}

function Calendar({ pages }: { pages: Page[] }) {
  const byMonth = new Map<string, Page[]>();
  [...pages].sort((a, b) => a.due.localeCompare(b.due)).forEach((p) => { const m = new Date(p.due).toLocaleString("en-US", { month: "long", year: "numeric" }); byMonth.set(m, [...(byMonth.get(m) ?? []), p]); });
  return (
    <>
      {[...byMonth.entries()].map(([m, ps]) => (
        <Section key={m} title={m}>
          <List>{ps.map((p) => <LRow key={p.id} href={`/content/${p.id}`} title={p.outline?.title ?? p.planTitle ?? p.keyword} meta={p.keyword} right={<><span>{fmtDate(p.due)}</span><span className="tag mute">{stageOf(p)}</span></>} />)}</List>
        </Section>
      ))}
    </>
  );
}
