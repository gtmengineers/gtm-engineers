"use client";
import { t } from "@/lib/i18n";
// LinkedIn's agent profile (right panel): what it does by itself, what it asks first, who posts, posting days, voice,
// connections per person, schedules, pause. Variants follow ?state= (unfinished sign-in, only you post).
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { ScheduleEditor, scheduleFrom, Status, useFrame, type ScheduleValue } from "@/components/agent-ui/kit";
import { Quiet } from "@/components/agent-search/ui";
import { Group, Pill, Primary, ProfileHead, Row, Toggle } from "../_shared/panels";
import { ToolMark } from "../_shared/cards";
import { runFlow } from "../_shared/patterns";

export function LinkedInProfile() {
  const st = useSearchParams()?.get("state");
  const [paused, setPaused] = useState(false);
  const [trend, setTrend] = useState<ScheduleValue>({ ...scheduleFrom("Every morning 7:00"), on: false });
  const [plan, setPlan] = useState<ScheduleValue>(scheduleFrom("Fridays 8:00"));
  const solo = st === "who-posts-empty";
  const { openArtifact, openSettings } = useFrame();
  return (
    <div className="flex flex-col gap-4">
      <ProfileHead agent="linkedin" line={paused ? t("Paused") : t("3 waiting on you · 1 running")} />
      <Group title={t("What it does by itself")}>
        <Row label={t("Plans next week every Friday")} sub={t("After you approved one week")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Writes the week after you approve the plan")} sub={t("On your AI (Claude)")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Posts at the time you approved")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Checks LinkedIn every hour")} sub={t("Sign-ins, held posts, failed posts")} value={<Pill>{t("Runs itself")}</Pill>} />
      </Group>
      <Group title={t("Asks you first")}>
        <Row label={t("Next week's plan")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Each post")} sub={t("The person it posts as approves it")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Posting now")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Naming a competitor")} value={<Pill>{t("Always asks")}</Pill>} />
      </Group>
      <Group title={t("Who posts")} action={<Primary label={t("Invite a teammate")} variant="ghost" onClick={runFlow("linkedin", "invite")} />}>
        <Row label={t("Sarah Kim (you)")} sub={t("Tue and Thu, 8:30 AM")} />
        {solo ? <Row label={t("Only you post.")} sub={t("Teammates connect their own LinkedIn from a link")} /> : <Row label="Marcus Reed" sub={t("Thu, 10:00 AM · short, plain, numbers")} />}
        <Row label="Fernway page" sub={t("You post these (LinkedIn doesn't let apps post on company pages)")} />
      </Group>
      <Group title={t("Voice and topics")}>
        <Row label={t("Plain, calm, practical. Numbers over adjectives.")} sub={t("6 themes · per person")} value={<Quiet onClick={() => openArtifact("voice")}>{t("Edit")}</Quiet>} />
      </Group>
      <Group title={t("Connections")}>
        <Row label={<span className="flex items-center gap-2"><ToolMark name="LinkedIn" size={20} />Sarah Kim</span>} sub={st === "unfinished-signin" ? t("You didn't finish signing in · the working connection keeps working") : t("Signed out Dec 4 · 2 posts held")} value={st === "unfinished-signin" ? <Primary label={t("Connect again")} variant="secondary" onClick={() => openSettings("connections")} /> : <Primary label={t("Reconnect LinkedIn")} variant="secondary" onClick={() => openSettings("connections")} />} />
        {!solo && <Row label={<span className="flex items-center gap-2"><ToolMark name="LinkedIn" size={20} />Marcus Reed</span>} sub={t("Connected · checked 12 min ago")} value={<Status size="sm">{t("Connected")}</Status>} />}
      </Group>
      <Group title={t("Schedules")}>
        <div className="pe-3"><ScheduleEditor name={t("Trending posts")} price="$0.003 a topic" value={trend} onChange={setTrend} /></div>
        <div className="pe-3"><ScheduleEditor name={t("Plan next week")} value={plan} onChange={setPlan} /></div>
      </Group>
      <Group><Row label={t("Pause LinkedIn")} sub={t("Nothing posts; held posts stay held")}><Toggle label={t("Pause LinkedIn")} on={paused} onChange={setPaused} /></Row></Group>
    </div>
  );
}
