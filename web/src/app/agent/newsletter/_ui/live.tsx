"use client";
import { t, tn } from "@/lib/i18n";
// Newsletter on a real company's own newsletter, in the new look. Same store and routes as the old
// screens: the company's saved agents' store (GET /api/state?key=gtm, read here only; the old screens write it), issues
// written by the company's own AI, sent through its own Mailchimp or Kit (pipeline/newsletter/send.ts, /api/newsletter).
// The issue editor, report, subscribers, set-up and settings open the old screen whole (live-resolve.tsx). The demo never
// reaches these: live-resolve.tsx answers only for a signed-in company.
import { useCallback, useEffect, useState } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { everyVisible } from "@/lib/poll";
import { issueDay, planItems } from "@/lib/gtm/issue";
import type { Gtm, Issue } from "@/lib/gtm/types";
import { Empty, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Ask } from "../../linkedin/_shared/cards";
import { AgentDrafts, useAgentDrafts } from "@/components/agent-frame/agent-drafts";

type Nl = Gtm["newsletter"];
/** The company's newsletter as last saved (null while loading; `err` when it couldn't be read). */
function useNl(): { nl: Nl | null; err: string; load: () => void } {
  const [nl, setNl] = useState<Nl | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => {
    fetch("/api/state?key=gtm", { cache: "no-store" }).then(async (r) => {
      const j = await r.json().catch(() => null);
      if (!r.ok) { setErr(j?.error ?? t("Couldn't read the newsletter")); return; }
      const d = (j?.doc as Gtm | null)?.newsletter;
      setErr(""); setNl(d ?? { setup: "connect", tool: null, cadence: "every 2 weeks", day: 2, time: "09:00", sections: "", fromName: "", fromEmail: "", draftOnly: false, issues: [], ideas: [], lists: [], active: "main" });
    }).catch(() => setErr(t("Couldn't read the newsletter")));
  }, []);
  useEffect(() => { load(); return everyVisible(load, 30_000); }, [load]);
  return { nl, err, load };
}

const day = (i: Issue) => (issueDay(i) ? new Date(`${issueDay(i)}T12:00:00`).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) : t("No send day yet"));
const people = (n: number) => (n ? tn(n, "{count} person", "{count} people") : "");
/** An issue's state in words, as the old screens say it (copy and paste: approved, nothing scheduled). */
function stateOf(i: Issue, nl: Nl): string {
  const tool = nl.tool?.name ?? t("your tool"); const copy = nl.tool?.key === "copy";
  switch (i.state) {
    case "plan": return t("Needs your plan");
    case "writing": return t("Your AI is writing");
    case "waiting_claude": return t("Waiting for your AI");
    case "review": return t("Needs your review");
    case "scheduled": return copy ? t("Approved") : i.pushed?.state === "draft" || nl.draftOnly ? t("Draft in {tool}", { tool }) : t("Scheduled in {tool}", { tool });
    case "sent": return t("Sent");
  }
}
const mine = (nl: Nl) => nl.issues.filter((i) => (i.nl ?? "main") === (nl.lists.some((x) => x.id === nl.active) ? nl.active : "main"));
const nextOf = (nl: Nl) => mine(nl).filter((i) => i.state !== "sent").sort((a, b) => a.sendAt.localeCompare(b.sendAt))[0];
const rhythm = (nl: Nl) => [nl.tool?.name, nl.tool?.audience, nl.cadence].filter(Boolean).join(" · ");

/** Issues: coming up (each opens the issue editor), then sent (each opens its report). */
export function LiveIssues() {
  const { nl, err, load } = useNl(); const { openArtifact } = useFrame(); const drafts = useAgentDrafts("newsletter");
  if (!nl) return err ? <LoadFailed what={t("the newsletter")} onRetry={load} /> : <Skeleton rows={4} />;
  // Set-up never hides an issue that exists: issues and drafts written in a chat show, with set-up as
  // one line above them; only with nothing written is set-up the whole page.
  const list = mine(nl);
  const notSet = nl.setup !== "done";
  if (notSet && !list.length && !drafts.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Issues")} right={<Primary label={t("Set up the newsletter")} onClick={() => openArtifact("setup")} />} /><Empty agent="newsletter" title={t("Set up the newsletter")} line={t("Your tool, your list and how often · two minutes. Or ask in the chat for the first issue and it shows here.")} /></div>;
  const open = list.filter((i) => i.state !== "sent").sort((a, b) => a.sendAt.localeCompare(b.sendAt));
  const sent = list.filter((i) => i.state === "sent").sort((a, b) => b.sendAt.localeCompare(a.sendAt));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Issues")} sub={rhythm(nl) || undefined}
        right={<span className="flex gap-1"><Primary label={t("Plan the next issue")} onClick={() => openArtifact("issue:new")} /><Primary label={notSet ? t("Set up the newsletter") : t("Settings")} variant="ghost" onClick={() => openArtifact(notSet ? "setup" : "settings")} /></span>} />
      {notSet && <Group><Row label={t("Finish setting up the newsletter")} sub={t("Your tool, your list and how often · two minutes. Nothing is sent without your yes.")} value={<Primary label={t("Set up the newsletter")} variant="secondary" onClick={() => openArtifact("setup")} />} /></Group>}
      <AgentDrafts agent="newsletter" />
      {open.length > 0 && <Group title={t("Coming up · {value1}", { value1: open.length })}>
        {open.map((i) => <Row key={i.id} label={`#${i.no} ${i.subject || planItems(i)[0] || t("No subject yet")}`} sub={[stateOf(i, nl), day(i), people(i.to.count)].filter(Boolean).join(" · ")} onClick={() => openArtifact(`issue:${i.id}`)} />)}
      </Group>}
      {sent.length > 0 && <Group title={t("Sent · {value1}", { value1: sent.length })} action={<Primary label={t("Open subscribers")} variant="ghost" onClick={() => openArtifact("subscribers")} />}>
        {sent.slice(0, 20).map((i) => <Row key={i.id} label={`#${i.no} ${i.subject || t("No subject")}`} sub={[day(i), people(i.to.count)].filter(Boolean).join(" · ")}
          value={i.stats?.delivered ? <span title={t("Clicks are reliable; opens are inflated by Apple Mail")}>{t("{value1}% clicked", { value1: ((i.stats.clicks / i.stats.delivered) * 100).toFixed(1) })}</span> : "–"} onClick={() => openArtifact(`report:${i.id}`)} />)}
      </Group>}
      {!list.length && !drafts.length && <Empty agent="newsletter" title={t("No issues yet")} line={t("Plan the first one: you pick what goes in, your AI writes it.")} />}
    </div>
  );
}

/** The chat's card for a first job, from the company's saved newsletter (set up or not, the next issue). */
export function NlCard({ job }: { job: string }) {
  const { nl } = useNl();
  if (!nl) return null;
  if (nl.setup !== "done") return <Ask title={t("Set up the newsletter")} line={t("Your tool, who it goes to and how often · two minutes. Issues then go into your own Mailchimp or Kit, never sent without your yes.")} primary={{ label: t("Set up the newsletter"), open: "setup" }} />;
  if (job === "report") return <Ask title={t("How your issues did")} line={t("Clicks per issue and per link, from your tool.")} primary={{ label: t("Open the report"), open: "report" }} />;
  if (job === "subscribers") return <Ask title={t("Subscribers")} line={nl.tool?.audience ? t("{value1} in {value2}.", { value1: nl.tool.audience, value2: nl.tool.name }) : t("Your list, read from your tool.")} primary={{ label: t("Open subscribers"), open: "subscribers" }} />;
  if (job === "another") return <Ask title={t("Start another newsletter")} line={t("Its own list, rhythm and sections.")} primary={{ label: t("Start another newsletter"), open: "another" }} />;
  const next = nextOf(nl);
  if (!next) return <Ask title={t("Plan the next issue")} line={t("{value1}. You pick what goes in; your AI writes it.", { value1: rhythm(nl) })} primary={{ label: t("Plan the next issue"), open: "issue:new" }} secondary={{ label: t("Open issues"), open: "issues" }} />;
  return <Ask title={t("Issue #{value1} · {value2}", { value1: next.no, value2: stateOf(next, nl).toLowerCase() })} line={[day(next), people(next.to.count), nl.tool?.name].filter(Boolean).join(" · ")} primary={{ label: t("Open issue #{value1}", { value1: next.no }), open: `issue:${next.id}` }} secondary={{ label: t("Open issues"), open: "issues" }} />;
}
