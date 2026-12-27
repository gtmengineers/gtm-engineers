"use client";
import { tx, t } from "@/lib/i18n";

// PR & Media's agent profile: what it does by itself, what it asks first, spokespeople, topics, sending rules, Don't pitch,
// reviews pages, press requests (not on yet), connections, pause. ?state=locked shows the locked workspace.
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { Quiet } from "@/components/agent-search/ui";
import { Group, Pill, Primary, ProfileHead, Row, Toggle, Done } from "../../linkedin/_shared/panels";
import { ToolMark } from "../../linkedin/_shared/cards";
import { useView } from "@/components/agent-ui/kit";
import { ScheduleEditor, scheduleFrom } from "@/components/agent-ui/kit";

/** A setting row edited in place: the value, Edit (or Add), then a field with Save. */
function EditRow({ label, sub, add, placeholder, verb }: { label: string; sub: string; add?: boolean; placeholder?: string; verb?: string }) {
  const [value, setValue] = useState(sub);
  const [draft, setDraft] = useState<string | null>(null);
  const save = () => { const v = draft?.trim(); if (v) setValue(add ? `${value} · ${v}` : v); setDraft(null); };
  if (draft === null) return <Row label={tx(label)} sub={value} value={<Quiet onClick={() => setDraft(add || verb ? "" : value)}>{verb ?? (add ? t("Add") : t("Edit"))}</Quiet>} />;
  return (
    <form className="flex flex-col gap-2 py-2.5 pe-3" onSubmit={(e) => { e.preventDefault(); save(); }}>
      <span className="text-body-regular text-text-primary">{tx(label)}</span>
      <input aria-label={tx(label)} autoFocus placeholder={placeholder} value={draft} onChange={(e) => setDraft(e.target.value)} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-9" />
      <span className="flex gap-2"><Primary label={add ? t("Add") : t("Save")} variant="secondary" onClick={save} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setDraft(null)} /></span>
    </form>
  );
}

export function PrProfile() {
  const spokes = useView("pr.spokes").data?.rows ?? [];
  const st = useSearchParams()?.get("state");
  const [paused, setPaused] = useState(false);
  const [asked, setAsked] = useState(false);
  const [adding, setAdding] = useState<string | null>(null);
  const [added, setAdded] = useState<string[]>([]);
  const addSpoke = () => { const n = adding?.trim(); if (n) setAdded((a) => [...a, n]); setAdding(null); };
  if (st === "locked") return (
    <div className="flex flex-col gap-4">
      <ProfileHead agent="pr" line={t("Locked")} />
      <Group title={t("What it does")}><Row label={t("Finds journalists who cover your space")} /><Row label={t("Your AI writes pitches")} /><Row label={t("Tracks replies and coverage")} /></Group>
      <Group><Row label={t("PR & Media is locked for your workspace")} sub={t("From $0.05 a contact. Your GTM Engineers team unlocks it.")}>{asked ? <Done>{t("Asked")}</Done> : <Primary label={t("Ask for access")} onClick={() => setAsked(true)} />}</Row></Group>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <ProfileHead agent="pr" line={paused ? t("Paused") : t("2 waiting on you")} />
      <Group title={t("What it does by itself")}>
        <Row label={t("Reads the news every morning")} sub={t("6:40 AM · $0.01 a day")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Drafts one follow-up")} sub={t("After 4 working days with no reply")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Checks coverage")} sub={t("Mondays 8:00 AM · $0.02")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Re-checks guest-post links")} sub={t("Weekly · $0.003 a link")} value={<Pill>{t("Runs itself")}</Pill>} />
      </Group>
      <Group title={t("Asks you first")}>
        <Row label={t("Each pitch, per journalist")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Every follow-up send")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Naming a competitor")} value={<Pill>{t("Always asks")}</Pill>} />
      </Group>
      <Group title={t("Spokespeople")} action={<Primary label={t("Add")} variant="ghost" onClick={() => setAdding("")} />}>
        {spokes.map((s) => <Row key={s.id} label={<span className="flex items-center gap-2">{/* eslint-disable-next-line @next/next/no-img-element */}<img src={s.photo} alt="" className="size-6 rounded-full object-cover" />{s.name}, {s.title.split(" and")[0]}</span>} sub={s.for} />)}
        {added.map((n) => <Row key={n} label={n} sub={t("Added by you · picked per pitch")} />)}
        {adding !== null && (
          <form className="flex items-center gap-2 py-2 pe-3" onSubmit={(e) => { e.preventDefault(); addSpoke(); }}>
            <input aria-label={t("Name and title")} autoFocus placeholder={t("Name, title")} value={adding} onChange={(e) => setAdding(e.target.value)} className="h-11 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-9" />
            <Primary label={t("Add")} variant="secondary" onClick={addSpoke} />
            <Primary label={t("Cancel")} variant="ghost" onClick={() => setAdding(null)} />
          </form>
        )}
      </Group>
      <Group title={t("Topics")}><EditRow label={t("Topics")} sub="contract AI · legal ops · procurement" placeholder={t("Topics, split by ·")} /></Group>
      <Group title={t("Sending")}>
        <Row label={t("From")} value={<span className="text-body-2-regular text-text-secondary">sarah@fernway.io</span>} />
        <Row label={t("Pitches a day")} sub={t("20 for Google Workspace mailboxes, 10 for new ones")} value="20" />
        <Row label={t("Follow-up after")} value={t("4 working days")} />
        <Row label={t("Cool-down per journalist")} value={t("30 days")} />
      </Group>
      <Group title={t("Don't pitch")}><EditRow label={t("3 people, 1 domain")} sub="competitor.com · Tom Nguyen asked not to be pitched" add placeholder={t("A name or a domain")} /></Group>
      <Group title={t("Reviews")}><EditRow label={t("G2 and Capterra pages")} sub={t("Asked when the first review check runs")} verb="Add" placeholder={t("g2.com/products/…")} /></Group>
      <Group title={t("Press requests")}><Row label={<span className="text-text-tertiary">{t("Press requests")}</span>} sub={t("Not on yet: answering HARO-style requests needs the press desk mailbox")} value={<Status size="sm">{t("Not on yet")}</Status>} /></Group>
      <Group title={t("Connections")}>
        <Row label={<span className="flex items-center gap-2"><ToolMark name="Gmail" size={20} />sarah@fernway.io</span>} sub={t("Sends pitches · reads replies to pitches only")} value={<Status size="sm">{t("Connected")}</Status>} />
      </Group>
      <Group title={t("Schedules")}><div className="pe-3"><ScheduleEditor name={t("Today's story ideas")} price="$0.01" value={scheduleFrom("Every morning 6:40")} /></div><div className="pe-3"><ScheduleEditor name={t("Coverage check")} price="$0.02" value={scheduleFrom("Mondays 8:00")} /></div><div className="pe-3"><ScheduleEditor name={t("Guest-post link check")} price="$0.003" value={scheduleFrom("Fridays 9:00")} /></div></Group>
      <Group><Row label={t("Pause PR & Media")} sub={t("Nothing sends; the morning scan stops")}><Toggle label={t("Pause PR & Media")} on={paused} onChange={setPaused} /></Row></Group>
    </div>
  );
}
