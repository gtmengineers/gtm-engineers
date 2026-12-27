"use client";
import { t, tn } from "@/lib/i18n";
// Outbound's campaign pages: Carriers Q1 (sent),
// Legal ops Q1 (drafted, waiting for approval) and the hiring-signal play. Overview sections are the kit's
// ThingSection (BoardUI section header + View all ›); the numbers are the same ones the campaign card shows.
import { Skeleton } from "@/components/agent-frame/ui";
import { RiFileEditLine, RiMailSendLine, RiPlayList2Line } from "@remixicon/react";
import { ClayTable, Loaded, ThingLine, ThingPage, ThingSection, useFrame, useThing, type TableSpec, type TCol, type TRow } from "@/components/agent-ui/kit";
import type { Draft, Lead, ObCampaignThing, Reply } from "@/contracts/outbound";

const textValue = (id: string, label: string, kind: TCol["kind"] = "text", width = 160, num = false, extra: Partial<TCol> = {}): TCol => ({ id, label, kind, width, num, ...extra });
function table(name: string, noun: [string, string], cols: TCol[], rows: Record<string, string | number>[], extra: Partial<TableSpec> = {}): TableSpec {
  const r: TRow[] = rows.map((x, i) => ({ id: String(x.id ?? `r${i + 1}`), cells: Object.fromEntries(Object.entries(x).filter(([k]) => k !== "id").map(([k, v]) => [k, String(v)])) }));
  return { name, noun, total: r.length, columns: cols, rows: r, views: [{ id: "all", label: t("All {value}", { value: noun[1] }) }], title: (row) => ({ title: String(row.cells[cols[0]!.id] ?? "") }), fit: true, ...extra };
}
const plural = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;
const grid = (children: React.ReactNode) => <div className="@container"><div className="grid grid-cols-1 gap-x-3 gap-y-4 @2xl:grid-cols-2">{children}</div></div>;
const Mark = ({ icon: I }: { icon: typeof RiMailSendLine }) => <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-background-secondary-default ring-1 ring-inset ring-black/5"><I className="size-5 text-foreground-icon-secondary" aria-hidden /></span>;
/** Panel tab labels for the campaign pages (the page itself reads its name from the data). */
export const CAMPAIGN_NAMES: Record<string, string> = { "carriers-q1": "Carriers Q1", "legal-q1": "Legal ops Q1", hiring: "Hiring-signal outbound" }; // data-ok: tab labels

const repliesSpec = (onOpen: () => void, replies: Reply[]) => table(t("Replies"), ["reply", "replies"], [textValue("name", t("Person"), "person", 160, false, { panel: true }), textValue("company", t("Company"), "text", 180, false, { logo: true }), textValue("intent", t("Reply"), "pick", 130, false, { panel: true }), textValue("age", t("When"), "text", 90, false, { panel: true })],
  replies.map((r) => ({ id: r.id, name: r.name, company: r.company, intent: r.intent, age: r.age })), { onRecord: onOpen });
const draftsSpec = (onOpen: () => void, list: Draft[]) => table(t("Drafts"), ["draft", "drafts"], [textValue("to", t("To"), "person", 160, false, { panel: true }), textValue("company", t("Company"), "text", 180, false, { logo: true }), textValue("subject", t("Subject"), "text", 220, false, { panel: true }), textValue("state", t("Check"), "pick", 130, false, { panel: true })],
  list.map((d) => ({ id: d.id, to: d.to, company: d.company, subject: d.subject, state: d.state === "red" ? "Needs a fix" : "Ready" })), { onRecord: onOpen });
const peopleSpec = (people: Lead[]) => table(t("People"), ["person", "people"], [textValue("person", t("Person"), "person", 170, false, { panel: true }), textValue("title", t("Title"), "text", 210, false, { panel: true }), textValue("company", t("Company"), "text", 190, false, { logo: true, panel: true }), textValue("email", t("Email"), "email", 200)],
  people.map((l) => ({ id: l.id, person: l.name, title: l.title, company: l.company, email: l.email || "—" })));

export function CampaignThing({ id }: { id: string }) {
  return <Loaded q={useThing("outbound.campaign", id)} skeleton={<Skeleton rows={4} />}>{(d) => id === "legal-q1" ? <LegalThing d={d} /> : id === "hiring" ? <HiringThing d={d} /> : <CarriersThing d={d} />}</Loaded>;
}

function CarriersThing({ d }: { d: ObCampaignThing }) {
  const { openArtifact } = useFrame();
  const { campaign: c, people, replies, upcoming, weeks: byWeek, byCampaign } = d.summary;
  const sent = c.emailed, pos = c.positive, rate = c.replyRate ?? "";
  const replyCount = byWeek.reduce((s, w) => s + w.rep, 0); // not-a-count: weekly series total, shown as "N replies"
  const versions = table(t("Versions"), ["version", "versions"], [textValue("name", t("Version"), "text", 320, false, { panel: true }), textValue("sent", t("Sent"), "number", 80, true, { panel: true }), textValue("reply", t("Reply rate"), "text", 100, true, { panel: true }), textValue("pos", t("Positive"), "number", 90, true, { panel: true })],
    byCampaign.map((x, i) => ({ id: `v${i}`, name: x.name.replace("Carriers Q1 · ", ""), sent: x.sent, reply: x.reply, pos: x.pos })));
  const weeks = table(t("By week"), ["week", "weeks"], [textValue("w", t("Week"), "text", 120, false, { panel: true }), textValue("sent", t("Emailed"), "number", 100, true, { panel: true }), textValue("rep", t("Replies"), "number", 100, true, { panel: true })], byWeek.map((w) => ({ id: w.w, w: w.w, sent: w.sent, rep: w.rep })));
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("People")} count={t("{value1} emailed", { value1: tn(sent, "{count} person", "{count} people") })} onAll={() => to("people")}>
      {people.slice(0, 3).map((l) => <ThingLine key={l.id} value={l.company}>{l.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Emails")} count={tn(byCampaign.length, "{count} version", "{count} versions")} onAll={() => to("emails")}>
      {byCampaign.map((x) => <ThingLine key={x.name} value={t("{value1} reply", { value1: x.reply })}>{x.name.replace("Carriers Q1 · ", "")}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Replies")} count={t("{replyCount} replies · {rate} · {pos} positive", { replyCount, rate, pos })} onAll={() => to("replies")}>
      {replies.slice(0, 2).map((r) => <ThingLine key={r.id} value={r.intent}>{`${r.name} · ${r.company}`}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Meetings")} count={t("{value1} held · {value2} booked", { value1: c.held, value2: c.booked })} onAll={() => to("results")}>
      {upcoming.slice(0, 2).map((m) => <ThingLine key={m.id} value={m.when}>{`${m.who} · ${m.company}`}</ThingLine>)}
    </ThingSection>
  </>);
  return (
    <ThingPage title={"Carriers Q1"} sub="Mid-size carriers · 2 versions · sending" mark={<Mark icon={RiMailSendLine} />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "people", label: t("People"), content: <ClayTable spec={{ ...peopleSpec(people), total: sent }} /> },
        { id: "emails", label: t("Emails"), content: <ClayTable spec={versions} /> },
        { id: "replies", label: t("Replies"), content: <ClayTable spec={repliesSpec(() => openArtifact("replies"), replies)} /> },
        { id: "results", label: t("Results"), content: <ClayTable spec={weeks} /> },
      ]} />
  );
}

function LegalThing({ d }: { d: ObCampaignThing }) {
  const { openArtifact } = useFrame();
  const { campaign: c, drafts, people } = d.summary;
  const list = d.summary.list!;
  const ready = drafts.filter((x) => x.state === "ready"), red = drafts.filter((x) => x.state === "red");
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("Drafts")} count={t("{value1} written · {value2} ready, {value3} need a fix", { value1: c.drafts, value2: c.ready, value3: c.red })} onAll={() => to("drafts")}
      note={red.length ? t("Needs a fix: {value}", { value: red.map((x) => `${x.to} (${x.checks[0]})`).join(" · ") }) : undefined}>
      {ready.slice(0, 3).map((x) => <ThingLine key={x.id} value={x.company}>{x.subject}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("People")} count={t("{value1} on {value2}", { value1: list.rows, value2: list.name })} onAll={() => to("people")}>
      {people.slice(0, 3).map((l) => <ThingLine key={l.id} value={l.company}>{l.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Sending")} count="waits for your approval" onAll={() => to("drafts")}>
      <ThingLine value="first send">{t("Nothing sent yet")}</ThingLine>
    </ThingSection>
  </>);
  return (
    <ThingPage title="Legal ops Q1" sub={t("{name} list · first send · waiting for you", { name: list.name })} mark={<Mark icon={RiFileEditLine} />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "drafts", label: t("Drafts"), content: <ClayTable spec={draftsSpec(() => openArtifact("drafts"), drafts)} /> },
        { id: "people", label: t("People"), content: <ClayTable spec={{ ...peopleSpec(people), total: list.rows }} /> },
      ]} />
  );
}

function HiringThing({ d }: { d: ObCampaignThing }) {
  const { openArtifact } = useFrame();
  const { found, toReview } = d.summary;
  const p = d.summary.play!;
  const list = d.summary.list!;
  const runs = table(t("Runs"), ["run", "runs"], [textValue("when", t("Run"), "text", 140, false, { panel: true }), textValue("found", t("Found"), "number", 90, true, { panel: true }), textValue("emails", t("Emails written"), "number", 130, true, { panel: true }), textValue("cost", t("Cost"), "text", 90, true, { panel: true })],
    [["Mon Dec 7", p.found, p.review, "$1.10"], ["Mon Nov 30", 7, 7, "$1.10"], ["Mon Nov 23", 11, 11, "$1.10"], ["Mon Nov 16", 11, 11, "$1.10"]].map(([when, f, e, c]) => ({ id: String(when), when, found: f, emails: e, cost: c })));
  const foundSpec = table(t("Found this week"), ["person", "people"], [textValue("company", t("Company"), "text", 220, false, { logo: true, panel: true }), textValue("person", t("Person"), "person", 170, false, { panel: true }), textValue("hiring", t("Hiring for"), "text", 180), textValue("title", t("Title"), "text", 200)],
    found.map((l) => ({ id: l.id, person: l.name, company: l.company, hiring: l.hiring, title: l.title })));
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("Found this week")} count={`${tn(p.found, "{count} person", "{count} people")} · ${p.last}`} onAll={() => to("found")}>
      {found.slice(0, 3).map((l) => <ThingLine key={l.id} value={t("hiring {value1}", { value1: l.hiring })}>{`${l.name} · ${l.company}`}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Emails to review")} count={tn(p.review, "{count} email", "{count} emails")} onAll={() => to("emails")}>
      {toReview.slice(0, 2).map((d) => <ThingLine key={d.id} value={d.company}>{d.subject}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Runs")} count={`${p.when} · ${p.version}`} onAll={() => to("runs")}>
      <ThingLine value="$1.10">{t("Last run · {value1}", { value1: p.last })}</ThingLine>
    </ThingSection>
    <ThingSection title={t("List")} count={t("{value1} · {value2} people", { value1: list.name, value2: list.rows })} onAll={() => openArtifact("list")}>
      <ThingLine value={list.lastRun}>{t("Kept up to date by this play")}</ThingLine>
    </ThingSection>
  </>);
  return (
    <ThingPage title={p.name} sub={t("Play · {when} · {status}", { when: p.when, status: p.status })} mark={<Mark icon={RiPlayList2Line} />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "found", label: t("Found"), content: <ClayTable spec={foundSpec} /> },
        { id: "emails", label: t("Emails to review"), content: <ClayTable spec={draftsSpec(() => openArtifact("drafts"), toReview)} /> },
        { id: "runs", label: t("Runs"), content: <ClayTable spec={runs} /> },
      ]} />
  );
}
