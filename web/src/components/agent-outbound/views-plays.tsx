"use client";
import { t, tx } from "@/lib/i18n";
// Plays (your plays + the 16 ready plays as picture cards; large = all of them), one Play (what it does, where results
// go, last test with why, runs, trace, versions, limits; large = the canvas, steps read-only with "Ask for a change"),
// and Saved AI columns & recipes (large = the prompt editor). flows.md §3, F8, F9, F17.
import { RiArrowDownLine, RiCheckLine, RiFlashlightLine, RiSlackLine, RiWebhookLine } from "@remixicon/react";
import { useContext, useState } from "react";
import { scheduleFrom, ScheduleEditor, useFrame, useView } from "@/components/agent-ui/kit";
import type { PlayStep } from "@/contracts/outbound";
import { Done, Group, Line, Row, Toggle, Warn, Skeleton } from "@/components/agent-frame/ui";
import { ChatCtx } from "./cards";
import { Act, Blank, CopyButton, ForLine, Money, PanelTitle, PhoneNote, Primary, Status, Tabs } from "./ui";

const statusTone = (s: string) => (s === "Live" ? "good" : s === "Paused" || s === "Needs a tool" ? "amber" : s === "Failed" ? "red" : "neutral") as "good" | "amber" | "red" | "neutral";

export function PlaysView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const { openArtifact } = useFrame();
  const { start } = useContext(ChatCtx);
  const empty = variant === "empty";
  const d = useView("outbound.plays").data;
  if (!d) return <Skeleton rows={4} />;
  const TEMPLATES = d.summary.templates;
  const groups = d.summary.groups;
  const tpls = expanded ? TEMPLATES : TEMPLATES.filter((t) => ["hiring", "funding_news", "champions", "linkedin_engagers", "lookalikes", "inbound"].includes(t.id));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plays")} sub={empty ? t("Ready plays run every week and send results to your Review") : t("4 plays · 2 live · 8 to review")} />
      {empty ? <Blank title={t("No plays yet.")} line={t("Pick one or tell me what should happen every week.")} /> : (
        <Group title={t("Your plays")}>
          {d.rows.map((p) => (
            <Row key={p.id} onClick={() => openArtifact(p.status === "Needs a tool" ? "play:cl" : p.status === "Paused" ? "play:paused" : "play")} label={p.name}
              sub={<span className="tabular-nums">{p.when} · {p.last}{p.review ? t(" · {review} to review", { review: p.review }) : ""}</span>}
              value={<Status tone={statusTone(p.status)} size="sm">{p.status === "Needs a tool" ? t("Waiting for Slack") : p.status}</Status>} />
          ))}
        </Group>
      )}
      {(expanded ? groups : ["Ready plays"]).map((g) => (
        <Group key={g} title={tx(g)}>
          {(expanded ? TEMPLATES.filter((t) => t.group === g) : tpls).map((textValue) => (
            <Row key={textValue.id} onClick={() => start("play")} label={textValue.name} sub={expanded && textValue.needs !== "—" ? t("{trigger} · needs {needs}", { trigger: textValue.trigger, needs: textValue.needs }) : textValue.trigger} />
          ))}
        </Group>
      ))}
      {!expanded && <button type="button" onClick={() => openArtifact("plays", { expand: true })} className="min-h-11 self-start px-1 text-body-regular text-text-tertiary hover:text-text-secondary hover:underline lg:min-h-0">{t("All 16 ready plays")}</button>}
    </div>
  );
}


export function PlayView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const v = variant ?? "live";
  const [tab, setTab] = useState(v === "versions" ? "versions" : v === "why" ? "why" : v === "test" ? "test" : "about");
  const [on, setOn] = useState(v !== "paused" && v !== "draft");
  const draft = v === "draft" || v === "test";
  const d = useView("outbound.play").data;
  if (!d) return <Skeleton rows={4} />;
  const STEPS = d.summary.steps;
  const head = draft ? "Draft · not on yet" : v === "paused" ? "Paused since Dec 4 · limit reached" : v === "webhook" ? "Live v1 · runs on each new lead" : v === "new" ? "Live v1 · Mondays 8:00 · next run Monday" : "Live v3 · Mondays 8:00";
  if (expanded) return <Canvas steps={STEPS} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={v === "webhook" ? "Inbound lead: enrich, score, route" : "Hiring-signal outbound"} sub={head} right={!draft ? <Toggle label={t("Play on")} on={on} onChange={setOn} /> : undefined} />
      <ForLine icp="Legal ops" extra={v === "webhook" ? "Runs on each new lead" : "Mondays 8:00"} />
      {v === "cl" && <Warn>{t("Slack posts are coming soon. Hot accounts wait in this chat until then · 12 rows waiting for Slack.")}</Warn>}
      <Tabs items={[["about", t("What it does")], ["test", t("Last test")], ["runs", t("Runs")], ["why", t("Why")], ["versions", t("Versions")], ["limits", t("Limits")]]} value={tab} onChange={setTab} />
      {tab === "about" && (
        <>
          {v !== "webhook" && <Group title={t("When it runs")}><div className="py-1 pe-3"><ScheduleEditor name="Hiring-signal outbound" price="$1.10 a run" value={scheduleFrom("Mondays 8:00", v === "paused")} readOnly={draft} /></div></Group>}
          {v === "webhook" && (
            <Group title={t("Trigger")}>
              <Row icon={RiWebhookLine} label={t("Send leads to this address")} sub={<code className="break-all">https://in.example.com/p/fw-inbound-3qa8</code>} value={<CopyButton text="https://in.example.com/p/fw-inbound-3qa8" />} />
              <Row label={t("Waiting for the first lead")} sub={t("Send a test from your form tool")} />
            </Group>
          )}
          <Group title={t("Steps")}>{STEPS.map((s, i) => <Row key={s.name} label={<span className="flex gap-2"><span className="w-4 shrink-0 text-text-tertiary tabular-nums">{i + 1}</span><span>{s.name}</span></span>} sub={<span className="ps-6">{s.tool}</span>} />)}</Group>
          <Group title={t("Where results go")}>
            <Row icon={RiCheckLine} label={t("Your Review in Outbound")} value={<Status tone="good" size="sm">{t("On")}</Status>} />
            <Row icon={RiSlackLine} label={t("Slack · #hot-accounts")} sub={t("Coming soon: rows wait here and post once Slack is connected")} value={<Status size="sm">{t("Coming soon")}</Status>} />
            <Row label="HubSpot" sub={t("Coming soon")} value={<Status size="sm">{t("Coming soon")}</Status>} />
          </Group>
          <Line>{t("Steps are built by our team. Change who, where and when by asking (\"skip banks\", \"only VPs\").")}</Line>
        </>
      )}
      {tab === "test" && (
        <Group title={t("Last test · 10 rows · nothing was sent · $0.58")}>
          {d.rows.map((l, i) => <Row key={l.id} label={`${l.company} · ${l.name}`} sub={i === 4 ? t("Doesn't fit: biotech, legal team of 3") : t("Fits: hiring {value}, {value2} people · email verified", { value: l.hiring === "—" ? t("Contract Manager") : l.hiring, value2: l.employees.toLocaleString("en-US") })} value={<Status tone={i === 4 ? "neutral" : "good"} size="sm">{i === 4 ? t("Drop") : t("Keep")}</Status>} />)}
        </Group>
      )}
      {tab === "runs" && (
        <Group title={t("Runs")}>
          {[["Mon Dec 1", "9 found · 6 drafts", "$1.04"], ["Mon Nov 24", "11 found · 8 drafts", "$1.21"], ["Mon Nov 17", "Didn't run: the hiring data tool timed out", "Not charged"], ["Mon Nov 10", "7 found · 5 drafts", "$0.88"]].map(([d, w, c]) => <Row key={d} label={d} sub={w} value={<Money>{c}</Money>} />)}
        </Group>
      )}
      {tab === "why" && (
        <Group title={t("Why each row is here")}>
          <Row label="Northwind Freight" sub={t("Fit ✓ (hiring Contract Manager, 1,980 people) → Elena Park found → email verified (Blitz) → in Review")} />
          <Row label="Kestrel Logistics" sub={t("Fit ✓ (hiring Legal Ops Analyst, 860 people) → Dana Ruiz found → email verified (Findymail) → in Review")} />
          <Row label="Halcyon Bio" sub={t("Fit ✗ (biotech, not logistics) → stopped before finding people · $0.04")} />
        </Group>
      )}
      {tab === "versions" && (
        <Group title={t("Versions")}>
          <Row label={t("v4 · draft")} sub={t("Skips banks and credit unions · asked Dec 6")} value={<Act label={t("Publish v4")} done={t("v4 is live")} />} />
          <Row label={t("v3 · live since Nov 30")} sub={t("Adds Contract Manager to the roles")} />
          <Row label={t("v2")} sub={t("Nov 12")} value={<Act label={t("Go back to v2")} variant="ghost" done={t("v2 is live again")} />} />
          <Row label={t("v1")} sub={t("Nov 3")} />
        </Group>
      )}
      {tab === "limits" && (
        <Group title={t("Limits")}><Row label={t("Rows a run")} value="Up to 5,000" /><Row label={t("Spend a run")} value="Up to $550" /><Row label={t("Pause if bounce rate passes")} value="10%" /></Group>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {draft ? <><Primary label={t("Test on 10")} price="up to $0.62" onClick={() => setTab("test")} /><Act label={t("Turn on")} price="$1.10 a run" variant="secondary" done={t("Turned on · runs Mondays 8:00")} /></> : v === "paused" ? <Act label={t("Resume")} price="$1.10 a run" done={t("Resumed · next run Monday 8:00")} onClick={() => setOn(true)} /> : <><Act label={t("Run now")} price="$1.10" variant="secondary" done={t("Running now · drafts land in Review")} /><Act label={t("Skip next")} variant="ghost" done={t("Skipping Monday's run")} /></>}
      </div>
    </div>
  );
}

/** The canvas: Start (the customer's inputs) → steps (read-only) → destinations. */
function Canvas({ steps: STEPS }: { steps: PlayStep[] }) {
  const { push } = useContext(ChatCtx);
  const [asked, setAsked] = useState(false);
  const node = "w-full max-w-[420px] rounded-2xl bg-background-primary-default px-4 py-3 shadow-xs ring-1 ring-inset ring-black/5";
  return (
    <div className="flex flex-col items-center gap-2 py-4">
      <p className="mb-2 text-headline-medium text-text-primary">{t("{play} · Live v3", { play: "Hiring-signal outbound" })}</p>
      <div className={node}>
        <p className="flex items-center gap-2 text-body-medium text-text-primary"><RiFlashlightLine className="size-4 text-foreground-icon-secondary" aria-hidden />{t("Start · Mondays 8:00")}</p>
        <p className="text-body-2-regular text-text-secondary">{t("For: Legal ops · roles: Legal Operations Manager, Contract Manager · US · 200–2,000")}</p>
        <p className="pt-1 text-body-2-regular text-text-tertiary">{t("You can change this")}</p>
      </div>
      {STEPS.map((s) => (
        <div key={s.name} className="flex w-full flex-col items-center gap-2">
          <RiArrowDownLine className="size-4 text-foreground-icon-tertiary" aria-hidden />
          <div className={node}>
            <p className="text-body-regular text-text-primary">{s.name}</p>
            <p className="flex justify-between gap-2 text-body-2-regular text-text-tertiary"><span>{s.tool}</span><span className="tabular-nums">{s.price}</span></p>
          </div>
        </div>
      ))}
      <div className="mt-3 flex flex-col items-center gap-2">
        {asked ? <Done>{t("Sent to our team. They reply in this chat.")}</Done> : <Primary label={t("Ask for a change")} variant="secondary" onClick={() => { setAsked(true); push([{ you: "Change a step in Hiring-signal outbound" }, { say: t("Steps are built by our team. I sent your change to them; they reply here, usually in 2 working days.") }]); }} />}
      </div>
      <PhoneNote what={t("see the play's canvas")} />
    </div>
  );
}

export function SavedView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const [tab, setTab] = useState("columns");
  const { openArtifact } = useFrame();
  const d = useView("outbound.saved").data;
  if (!d) return <Skeleton rows={4} />;
  if (expanded || variant === "editor") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("First line from recent news")} sub="Saved AI column · Live v2 · used in 3 lists · Sarah owns it" right={<span className="flex flex-wrap items-center gap-2"><Act label={t("Publish v3")} done={t("v3 is live in 3 lists")} /><Act label={t("Test on 3 rows")} variant="secondary" done={t("Testing on 3 rows")} /></span>} />
      <div className="grid gap-4 @3xl:grid-cols-[minmax(0,1fr)_320px]">
        <Group title={t("Prompt")}><div className="py-2.5 pe-3"><textarea aria-label={t("Prompt")} defaultValue={"Read {Company}'s last 90 days of news.\nWrite one opening line under 25 words that ties it to contract volume.\nNo flattery. No questions. Plain words."} className="min-h-56 w-full resize-y rounded-xl bg-background-primary-default p-3 font-mono text-body-2-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" /></div></Group>
        <div className="flex flex-col gap-4">
          <Group title={t("Inputs")}><Row label={t("Company")} /><Row label={t("Recent news")} sub={t("From Google News · $0.002")} /></Group>
          <Group title={t("Output")}><Row label={t("First line")} value="Text" /></Group>
          <Group title={t("Test on 3 rows")}>{d.summary.test.map((l) => <Row key={l.id} label={l.company} sub={l.firstLine} />)}</Group>
        </div>
      </div>
      {variant === "fail" && <Warn>{t("The test failed on row 2: your AI didn't answer in 90 seconds. Try again.")}</Warn>}
      <PhoneNote what={t("edit the prompt")} />
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Saved AI columns")} sub={t("Reused across lists; publishing updates every list that uses one")} right={<span className="flex flex-wrap items-center gap-2"><Primary label={t("New saved AI column")} variant="secondary" onClick={() => openArtifact("saved:editor")} /></span>} />
      <Tabs items={[["columns", t("Saved AI columns")], ["recipes", t("Recipes")]]} value={tab} onChange={setTab} />
      {tab === "columns" ? (
        <Group>{d.rows.map((s) => <Row key={s.id} label={s.name} sub={t("Used in {used} · updated {updated}", { used: s.used, updated: s.updated })} value={<span className="flex items-center gap-2"><Status tone={s.state === "Live" ? "good" : "neutral"} size="sm">{s.state}</Status></span>} />)}</Group>
      ) : (
        <Group>{d.summary.recipes.map((s) => <Row key={s.id} label={s.name} sub={t("Used in {used}", { used: s.used })} value={<span className="flex items-center gap-2"><Status tone={s.state === "Live" ? "good" : "neutral"} size="sm">{s.state}</Status></span>} />)}</Group>
      )}
      {variant === "used" && <Warn>{t("Used in 3 lists. Remove it there first, or keep it.")}</Warn>}
    </div>
  );
}
