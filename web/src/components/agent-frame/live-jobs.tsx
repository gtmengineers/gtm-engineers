"use client";
import { t, tx, msg } from "@/lib/i18n";
// A real company's next steps (live adapter): each runs as a server job (on Work while it runs) and its results show
// here from the view it fills. Opened by id from any agent's chat: run:outbound.find, run:abm.accounts,
// run:linkedin.week, run:pr.ideas, run:pr.journalists, run:pr.podcasts, run:newsletter.plan. Same kit look as the
// set-up forms: a title, one quiet line, one blue button, plain rows.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { RiLoader4Line } from "@remixicon/react";
import { runAction, useThing, useView, type DataResult } from "@/components/agent-ui/kit";
import dynamic from "next/dynamic";
import { Done, Group, Line, LoadFailed, Primary, Row, Skeleton, Warn } from "./ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";

const AbmTargetAccounts = dynamic(() => import("@/components/agent-abm/live-abm").then((m) => m.LiveTargetAccounts), { loading: () => <Skeleton rows={3} /> });

/** Whether a list has anything in it (not a count: counts come from the summary). */
const some = (a: readonly unknown[]) => a.length > 0; // not-a-count: empty or not

export const RUNS: Record<string, string> = {
  "outbound.find": msg("Find leads"), "abm.accounts": msg("Target accounts"), "linkedin.week": msg("This week's posts"), "pr.ideas": msg("Story ideas"),
  "pr.journalists": msg("Journalists"), "pr.podcasts": msg("Podcasts"), "newsletter.plan": msg("Next issue"),
};

/** Runs a job; "running" until the view it fills changes (its version moves on). The job signals its area on the
 *  live channel when it lands (/api/live), which refreshes the view: no re-fetch timers. */
function useJob(view: DataResult<{ version: number } | undefined>) {
  const version = view.data?.version;
  const [state, setState] = useState<{ running: boolean; err: string; say: string }>({ running: false, err: "", say: "" });
  const from = useRef<number | undefined>(undefined);
  const run = async (go: () => Promise<{ jobId?: string | null; say?: string } | unknown>) => {
    from.current = version; setState({ running: true, err: "", say: "" });
    try { const r = (await go()) as { jobId?: string | null; say?: string }; if (!r?.jobId) setState({ running: false, err: "", say: r?.say ?? "" }); }
    catch (e) { setState({ running: false, err: e instanceof Error ? e.message : t("That didn't work. Please try again."), say: "" }); }
  };
  const running = state.running && version === from.current;
  return { run, running, err: state.err, say: state.say };
}
const Working = ({ what }: { what: string }) => <p className="flex items-center gap-2 text-body-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("{what} · it's on Work while it runs", { what })}</p>;
const Shell = ({ title, sub, right, children }: { title: string; sub?: ReactNode; right?: ReactNode; children: ReactNode }) => <div className="flex flex-col gap-4"><PanelTitle title={title} sub={sub} right={right} />{children}</div>;

function FindLeads() {
  const found = useView("outbound.find"); const d = found.data;
  const icps = useView("outbound.icps").data?.rows;
  const job = useJob(found);
  const [saved, setSaved] = useState<string>("");
  const icp = icps?.[0];
  if (!d || !icps) return found.error ? <LoadFailed what={t("leads")} onRetry={found.refetch} /> : <Skeleton rows={3} />;
  const rows = d.rows;
  const save = async () => { const name = `${icp?.name ?? t("Leads")} · ${new Date().toLocaleDateString("en-US", { month: "short", day: "numeric" })}`; const r = await runAction("outbound.saveFound", { name }); setSaved(t("Saved {value1} to {name}", { value1: r.rows, name })); };
  return (
    <Shell title={t("Find leads")} sub={icp ? t("For {value1}", { value1: icp.name }) : t("Who do you sell to?")} right={job.running || !icp ? undefined : <span className="flex flex-wrap gap-2"><Primary label={some(rows) ? t("Find again") : t("Find leads")} variant={some(rows) ? "secondary" : "primary"} onClick={() => void job.run(() => runAction("outbound.findLeads", { limit: 25, mode: "people" }))} />{some(rows) && !saved && <Primary label={t("Save to a new list")} onClick={() => void save()} />}</span>}>
      {!icp ? <Line>{t("Tell us who you sell to, and we'll find them.")}</Line> : <Line>{[icp.titles, icp.size, icp.industry, icp.where].filter(Boolean).join(" · ")}</Line>}
      {job.err && <Warn>{job.err}</Warn>}
      {job.running && <Working what={t("Finding people")} />}
      {some(rows) && ( // not-a-count: whether there are results
        <>
          <Group title={t("{value1} found", { value1: d.summary.shown })}>{rows.map((l) => <Row key={l.id} label={l.name || l.company} sub={[l.title, l.company, l.city].filter(Boolean).join(" · ")} />)}</Group>
          {saved && <Done>{saved}</Done>}
        </>
      )}
    </Shell>
  );
}

function Post({ id }: { id: string }) {
  const t = useThing("linkedin.post", id).data?.summary.text;
  return t ? <p className="whitespace-pre-line rounded-xl bg-background-secondary-default p-3 text-body-regular text-text-primary">{t}</p> : null;
}
function WeekPlan() {
  const week = useView("linkedin.week"); const d = week.data;
  const job = useJob(week);
  const write = useJob(week);
  const [about, setAbout] = useState(""); const [open, setOpen] = useState<string | null>(null);
  if (!d) return week.error ? <LoadFailed what={t("this week's posts")} onRetry={week.refetch} /> : <Skeleton rows={3} />;
  return (
    <Shell title={t("This week's posts")} sub={some(d.rows) ? t("{value1} planned · you approve each one", { value1: d.summary.total }) : t("Nothing planned yet")} right={job.running ? undefined : <Primary label={some(d.rows) ? t("Plan again") : t("Plan my week")} variant={some(d.rows) ? "secondary" : "primary"} onClick={() => void job.run(() => runAction("linkedin.planWeek", {}))} />}>
      {job.err && <Warn>{job.err}</Warn>}
      {job.running && <Working what={t("Planning your week")} />}
      {some(d.rows) && ( // not-a-count: any planned
        <Group title={t("Planned")}>{d.rows.map((p) => (
          <div key={p.id} className="flex flex-col gap-2 py-2">
            <Row label={p.title} sub={`${p.day} ${p.date} · ${p.time}${p.why ? ` · ${p.why}` : ""}`}><Primary label={open === p.id ? t("Hide") : t("Write it")} variant="ghost" onClick={() => { if (open === p.id) { setOpen(null); return; } setOpen(p.id); void write.run(() => runAction("linkedin.writePost", { id: p.id })); }} /></Row>
            {open === p.id && (write.running ? <Working what={t("Your AI is writing it")} /> : <Post id={p.id} />)}
          </div>
        ))}</Group>
      )}
      <div className="flex flex-col gap-2">
        <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Or write a post about")}</span><input value={about} onChange={(e) => setAbout(e.target.value)} placeholder={t("What you shipped this week")} className="h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring" /></label>
        <div><Primary label={t("Write a post")} variant="secondary" disabled={!about.trim()} onClick={() => void write.run(() => runAction("linkedin.writePost", { about: about.trim() }))} /></div>
        {write.running && !open && <Working what={t("Your AI is writing it")} />}
      </div>
    </Shell>
  );
}

function PrRun({ kind }: { kind: "ideas" | "journalists" | "podcasts" }) {
  const res = useView(kind === "ideas" ? "pr.ideas" : kind === "journalists" ? "pr.journalists" : "pr.find"); const ideas = res.data;
  const job = useJob(res as DataResult<{ version: number } | undefined>);
  if (!ideas) return res.error ? <LoadFailed what={t("results")} onRetry={res.refetch} /> : <Skeleton rows={3} />;
  const title = kind === "ideas" ? t("Story ideas") : kind === "journalists" ? t("Journalists") : t("Podcasts");
  const action = kind === "ideas" ? "pr.findIdeas" : kind === "journalists" ? "pr.findJournalists" : "pr.findPodcasts";
  const rows: { id: string; label: string; sub: string }[] = kind === "podcasts"
    ? ((ideas.summary as { podcasts?: { id: string; show: string; host: string; fit: string }[] }).podcasts ?? []).map((p) => ({ id: p.id, label: p.show, sub: [p.host, p.fit].filter(Boolean).join(" · ") }))
    : (ideas.rows as { id: string; headline?: string; why?: string; name?: string; outlet?: string; beat?: string }[]).map((r) => ({ id: r.id, label: r.headline ?? r.name ?? "", sub: [r.outlet, r.beat ?? r.why].filter(Boolean).join(" · ") }));
  return (
    <Shell title={title} sub={t("On your PR topics")} right={job.running ? undefined : <Primary label={t("Find {value1}", { value1: title.toLowerCase() })} variant={some(rows) ? "secondary" : "primary"} onClick={() => void job.run(() => runAction(action, {}))} />}>
      {job.err && <Warn>{job.err}</Warn>}
      {job.running && <Working what={t("Finding {value1}", { value1: title.toLowerCase() })} />}
      {some(rows) && <Group>{rows.map((r) => <Row key={r.id} label={r.label} sub={r.sub} />)}</Group>} {/* not-a-count: any yet */}
    </Shell>
  );
}

function NextIssue() {
  const issue = useView("newsletter.issue"); const d = issue.data;
  const job = useJob(issue);
  if (!d) return issue.error ? <LoadFailed what={t("the next issue")} onRetry={issue.refetch} /> : <Skeleton rows={3} />;
  const subject = d.summary.subjects?.[0]?.s;
  return (
    <Shell title={t("Next issue")} sub={some(d.rows) ? t("{value1} of {value2} items in", { value1: d.summary.itemsIn, value2: d.summary.itemsTotal }) : t("Not planned yet")} right={job.running ? undefined : <Primary label={some(d.rows) ? t("Plan again") : t("Plan the next issue")} variant={some(d.rows) ? "secondary" : "primary"} onClick={() => void job.run(() => runAction("newsletter.plan", {}))} />}>
      {job.err && <Warn>{job.err}</Warn>}
      {job.running && <Working what={t("Planning the issue")} />}
      {subject && <Row label={t("Subject")} sub={subject} />}
      {some(d.rows) && <Group title={t("In this issue")}>{d.rows.map((i) => <Row key={i.id} label={i.t} sub={i.src} />)}</Group>} {/* not-a-count: any items */}
    </Shell>
  );
}

export function LiveRun({ id }: { id: string }) {
  switch (id) {
    case "outbound.find": return <FindLeads />;
    // ABM's own set-up or account planning: the list ABM's screens and worker read (never a second one).
    case "abm.accounts": return <AbmTargetAccounts />;
    case "linkedin.week": return <WeekPlan />;
    case "pr.ideas": return <PrRun kind="ideas" />;
    case "pr.journalists": return <PrRun kind="journalists" />;
    case "pr.podcasts": return <PrRun kind="podcasts" />;
    case "newsletter.plan": return <NextIssue />;
    default: return null;
  }
}

/** Tool sign-ins (ComposioKey) opens its key step when this fires. */
export const OPEN_SIGNINS = "gtm:open-signins";

/** The tool whose Connect was pressed before Composio was connected: it goes on by itself once it is. */
let waiting: string | null = null;

/** Connections › Connect: the tool's own sign-in page (state "link"), or what's missing / why not here. */
export function useConnect() {
  const [say, setSay] = useState(""); const [busy, setBusy] = useState(false);
  // With no tool sign-ins yet, the first Connect opens that step itself instead of failing quietly.
  const signIns = (useView("frame.keys").data?.rows ?? []).some((k) => String(k.tool).toLowerCase() === "composio");
  const go = async (id: string) => {
    setBusy(true); setSay(""); mine.current = null;
    try {
      const r = await runAction("frame.connectTool", { id });
      if (r.state === "link" && r.url) window.open(r.url, "_blank", "noopener");
      else if (!signIns) { waiting = mine.current = id; window.dispatchEvent(new Event(OPEN_SIGNINS)); setSay(t("Connect Composio first, then this opens by itself.")); }
      else setSay(r.say ?? t("This one can't be connected in this version yet."));
    }
    catch (e) { setSay(e instanceof Error && e.message ? tx(e.message) : t("That didn't work. Please try again.")); }
    setBusy(false);
  };
  const mine = useRef<string | null>(null); const goRef = useRef(go); goRef.current = go;
  useEffect(() => { const id = mine.current; if (!signIns || !id || waiting !== id) return; waiting = mine.current = null; void goRef.current(id); }, [signIns]);
  return { go, say, busy };
}

export function ConnectButton({ id, variant = "ghost" }: { id: string; variant?: "ghost" | "secondary" }) {
  const { go: start, say, busy } = useConnect();
  const go = () => start(id);
  return <span className="flex flex-col items-end gap-1"><Primary label={t("Connect")} busy={busy} variant={variant} disabled={busy} onClick={() => void go()} />{say && <span className="max-w-[260px] text-end text-body-2-regular text-text-tertiary">{tx(say)}</span>}</span>;
}
