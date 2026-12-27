"use client";
import { t } from "@/lib/i18n";

// One journalist as a thing's page: face, outlet and beat on top; every section as a tab (Overview ·
// Articles · Pitches · Coverage · Contact); the Overview shows each at a glance under BoardUI section headers with
// "View all ›". Every number reads the same data as the journalist's card in PR › Journalists.
import { useState } from "react";
import { ClayTable, Loaded, ThingLine, ThingPage, ThingSection, useFrame, useThing, type TableSpec } from "@/components/agent-ui/kit";
import type { PrJournalist, PrJournalistThing } from "@/contracts/pr";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Group, Primary, Row, Toggle } from "../../linkedin/_shared/panels";
import { Ask, Warn } from "../../linkedin/_shared/cards";
import { col, table } from "../../linkedin/_shared/patterns";

const firstName = (j: PrJournalist) => j.name.split(" ")[0]!;

export function JournalistThing({ id = "j1", variant }: { id?: string; variant?: string }) {
  return <Loaded q={useThing("pr.journalist", id)}>{(d) => <JournalistBody key={d.summary.journalist.id} d={d} variant={variant} />}</Loaded>;
}
function JournalistBody({ d, variant }: { d: PrJournalistThing; variant?: string }) {
  const j = d.summary.journalist;
  const [dont, setDont] = useState(!!j.dont);
  const [del, setDel] = useState(variant === "delete");
  const { openArtifact } = useFrame();
  const [looking, setLooking] = useState(false);
  const [notes, setNotes] = useState("Prefers data with a named customer. Don't pitch on Fridays.");
  const [editNotes, setEditNotes] = useState(false);
  const arts = d.summary.articles, pitches = d.summary.pitches, cov = d.summary.coverage;
  const o = d.summary.opening;
  const box = (s: TableSpec) => <ClayTable spec={{ ...s, fit: true, phoneKeep: false }} />;
  const artT = table(`${j.name} · articles`, ["article", "articles"], [col("t", t("Article"), "text", 320), col("date", t("Date"), "date", 90)], arts.map((a) => ({ t: a.t, date: a.date })));
  const pitchT = table(`${j.name} · pitches`, ["pitch", "pitches"], [col("title", t("Pitch"), "text", 260), col("sent", t("Sent"), "text", 90), col("status", t("Where it is"), "text", 200)], pitches.map((p) => ({ title: p.title, sent: p.sent, status: p.status })));
  const covT = table(`${j.name} · coverage`, ["mention", "mentions"], [col("t", t("Headline"), "text", 300), col("outlet", t("Outlet"), "text", 150), col("date", t("Date"), "date", 80)], cov.map((c) => ({ t: c.t, outlet: c.outlet, date: c.date })));
  const emailLine = d.summary.email;
  const contact = (
    <Group>
      <Row label={t("Email")} value={j.email === "none" ? <span className="text-body-2-regular text-text-tertiary">{t("None found · not charged")}</span> : j.email === "found" ? <span className="text-body-2-regular text-text-secondary">{d.summary.email}</span> : looking ? <Done onUndo={() => setLooking(false)}>{t("Looking · refunded if none is found")}</Done> : <Primary label={t("Find email")} price="$0.01" variant="secondary" onClick={() => setLooking(true)} />} sub={j.email === "found" ? t("Checked Dec 5") : j.email === "none" ? t("Looked Dec 6") : t("Refunded if none is found")} />
      <Row label={t("Lists")} sub={j.lists.length ? j.lists.join(", ") : t("Not on a list")} />
      {editNotes ? (
        <div className="flex flex-col gap-2 py-2.5 pe-3">
          <span className="text-body-regular text-text-primary">{t("Notes")}</span>
          <textarea aria-label={t("Notes")} autoFocus rows={2} value={notes} onChange={(e) => setNotes(e.target.value)} className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
          <span className="flex gap-2"><Primary label={t("Save notes")} variant="secondary" onClick={() => setEditNotes(false)} /></span>
        </div>
      ) : <Row label={t("Notes")} sub={notes || t("No notes")} value={<Quiet onClick={() => setEditNotes(true)}>{t("Edit")}</Quiet>} />}
      <Row label={t("Don't pitch")} sub={t("Never pitched again, by anyone on the team")}><Toggle label={t("Don't pitch")} on={dont} onChange={setDont} /></Row>
    </Group>
  );
  const overview = (to: (tab: string) => void) => (
    <div className="@container"><div className="grid grid-cols-1 gap-x-3 gap-y-4 @2xl:grid-cols-2">
      <ThingSection title={t("Articles")} count={`latest ${j.latestDate}`} onAll={() => to("articles")}>
        {arts.slice(0, 2).map((a) => <ThingLine key={a.id} value={a.date}>{a.t}</ThingLine>)}
      </ThingSection>
      <ThingSection title={t("Pitches")} count={pitches.length ? `${pitches.length}${o ? " · in the EU AI Act pitch" : ""}` : j.cool ? `cool-down until ${j.cool}` : "not pitched yet"} onAll={() => to("pitches")}>
        {pitches.slice(0, 2).map((p) => <ThingLine key={p.id} value={p.status}>{p.title}</ThingLine>)}
      </ThingSection>
      <ThingSection title={t("Coverage")} count={cov.length ? `${cov.length} from our pitches` : "none yet"} onAll={() => to("coverage")}>
        {cov.slice(0, 2).map((c) => <ThingLine key={c.t} value={c.date}>{c.t}</ThingLine>)}
      </ThingSection>
      <ThingSection title={t("Contact")} count={`email ${emailLine}`} onAll={() => to("contact")}>
        {j.lists.length > 0 && <ThingLine value="list">{j.lists.join(", ")}</ThingLine>}
      </ThingSection>
    </div></div>
  );
  return (
    <div className="flex flex-col gap-4">
      {del && <Ask title={t("Delete {name}'s data?", { name: j.name })} line={t("This can't be undone. We keep only a hash so we never contact them again. Owners and admins only.")} primary={{ label: t("Delete"), result: t("Deleted {value1}'s data · hash kept", { value1: j.name }) }} secondary={{ label: t("Cancel") }} />}
      {variant === "noemail" && <Warn>{t("No email for {value1} · not charged. Try again in a month, or pitch through {value2}'s tips page.", { value1: j.name, value2: j.outlet })}</Warn>}
      <ThingPage title={j.name} sub={`${j.outlet} · ${j.beat}`}
        // eslint-disable-next-line @next/next/no-img-element
        mark={<img src={j.photo} alt="" className="size-10 shrink-0 rounded-full object-cover" />}
        actions={!del ? <Primary label={t("Pitch {value1}", { value1: firstName(j) })} disabled={dont || !!j.cool} title={j.cool ? t("30-day cool-down until {cool}", { cool: j.cool }) : dont ? t("On Don't pitch") : undefined} onClick={() => openArtifact("pitch:writing")} /> : undefined}
        tabs={[
          { id: "overview", label: t("Overview"), content: overview },
          { id: "articles", label: t("Articles"), content: box(artT) },
          { id: "pitches", label: t("Pitches"), content: box(pitchT) },
          { id: "coverage", label: t("Coverage"), content: box(covT) },
          { id: "contact", label: t("Contact"), content: contact },
        ]} />
      {!del && <div className="px-1"><Quiet onClick={() => setDel(true)}>{t("Delete their data")}</Quiet></div>}
    </div>
  );
}
