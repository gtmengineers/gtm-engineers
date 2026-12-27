"use client";
import { t } from "@/lib/i18n";
// Newsletter's agent profile: what it does by itself, what it asks first, newsletters, send for me, connections, pause.
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { Quiet } from "@/components/agent-search/ui";
import { ToolMark } from "../../linkedin/_shared/cards";
import { runFlow } from "../../linkedin/_shared/patterns";
import { Group, Pill, ProfileHead, Row, Toggle } from "../../linkedin/_shared/panels";
import { ScheduleEditor, scheduleFrom } from "@/components/agent-ui/kit";

export function NewsletterProfile() {
  const [paused, setPaused] = useState(false);
  const [send, setSend] = useState(true);
  return (
    <div className="flex flex-col gap-4">
      <ProfileHead agent="newsletter" line={paused ? t("Paused") : t("Issue #8 · approve the plan")} />
      <Group title={t("What it does by itself")}>
        <Row label={t("Plans each issue 6 days before it goes out")} sub={t("Reads what you shipped, wrote and got covered · $0.015")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Gets results from Mailchimp")} sub={t("The day after a send, then at 7 days")} value={<Pill>{t("Runs itself")}</Pill>} />
      </Group>
      <Group title={t("Asks you first")}>
        <Row label={t("The plan")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("The issue")} sub={t("Your AI writes; you approve")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Sending")} value={<Pill>{t("Always asks")}</Pill>} />
      </Group>
      <Group title={t("Newsletters")} action={<Quiet onClick={runFlow("newsletter", "another")}>{t("Start another")}</Quiet>}>
        <Row label="The Clause" sub={t("Every other Tuesday, 9:00 AM · from Sarah at Fernway · lead story, 3 reads, product news")} value="4,212" />
      </Group>
      <Group><Row label={t("Send it for me on schedule")} sub={send ? t("Scheduled in Mailchimp after you approve") : t("Draft only: you send it in Mailchimp")}><Toggle label={t("Send it for me on schedule")} on={send} onChange={setSend} /></Row></Group>
      <Group title={t("Connections")}>
        <Row label={<span className="flex items-center gap-2"><ToolMark name="Mailchimp" size={20} />Mailchimp</span>} sub={t("Connected as sarah@fernway.io · audience The Clause (4,212)")} value={<Status size="sm">{t("Connected")}</Status>} />
        <Row label={<span className="flex items-center gap-2"><ToolMark name="Claude" size={20} />{t("Your AI · Claude")}</span>} sub={t("Writes each issue on your plan")} value={<Status size="sm">{t("Connected")}</Status>} />
      </Group>
      <Group title={t("Schedules")}><div className="pe-3"><ScheduleEditor name={t("Plan the next issue")} price="$0.015" value={scheduleFrom("Tuesdays 9:00")} /></div><div className="pe-3"><ScheduleEditor name={t("Results from Mailchimp")} value={scheduleFrom("Wednesdays 9:00")} /></div></Group>
      <Group><Row label={t("Pause the newsletter")} sub={t("Nothing is planned or sent; scheduled issues stay in Mailchimp")}><Toggle label={t("Pause the newsletter")} on={paused} onChange={setPaused} /></Row></Group>
    </div>
  );
}
