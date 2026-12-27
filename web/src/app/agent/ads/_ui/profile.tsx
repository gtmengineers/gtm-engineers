"use client";
import { t } from "@/lib/i18n";

// Ads' agent profile: what it does by itself, what always asks, Google Ads accounts, Meta (ad account, Page, Pixel, cap),
// media buyer rules, conversions to Meta (CRM stage → Meta event), pause. ?state=not-set-up shows it unconnected.
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { Quiet } from "@/components/agent-search/ui";
import { Group, Pill, Primary, ProfileHead, Row, Toggle } from "../../linkedin/_shared/panels";
import { ToolMark } from "../../linkedin/_shared/cards";
import { runFlow } from "../../linkedin/_shared/patterns";

export function AdsProfile() {
  const st = useSearchParams()?.get("state");
  const off = st === "not-set-up" || st === "gads-not-connected";
  const [paused, setPaused] = useState(false);
  const [buyer, setBuyer] = useState(st !== "buyer-off");
  const [auto, setAuto] = useState(false);
  const [capi, setCapi] = useState(true);
  return (
    <div className="flex flex-col gap-4">
      <ProfileHead agent="ads" line={paused ? t("Paused") : off ? t("Not set up") : t("1 waiting on you")} />
      <Group title={t("What it does by itself")}>
        <Row label={t("Reads Google Ads campaigns")} sub={t("Every 15 minutes · read-only")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Checks Meta ads against your rules")} sub={t("Every hour")} value={<Pill>{t("Runs itself")}</Pill>} />
      </Group>
      <Group title={t("Asks you first")}>
        <Row label={t("Any spend")} sub={t("Keyword plans, with the price")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Creating campaigns")} sub={t("Always paused")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Every budget, turning ads on, budget raises")} value={<Pill>{t("Always asks")}</Pill>} />
      </Group>
      <Group title="Google Ads">
        {off ? <Row label={<span className="flex items-center gap-2"><ToolMark name="Google Ads" size={20} />{t("Not connected")}</span>} sub={t("Free keyword ideas and Google's forecast")} value={<Primary label={t("Connect Google Ads")} variant="secondary" onClick={runFlow("ads", "gads")} />} />
          : <><Row label={<span className="flex items-center gap-2"><ToolMark name="Google Ads" size={20} />ads@fernway.io</span>} sub={t("Connected · read 4 min ago")} value={<Status size="sm">{t("Connected")}</Status>} />
            <Row label={t("Accounts I read")} sub="Fernway US (123-456-7890)" value={<Quiet onClick={runFlow("ads", "gads")}>{t("Change")}</Quiet>} /></>}
      </Group>
      <Group title="Meta">
        <Row label={<span className="flex items-center gap-2"><ToolMark name="Meta" size={20} />{"Fernway Business"}</span>} sub={t("Key …8c1d · admins only")} value={<Status size="sm">{t("Connected")}</Status>} />
        <Row label={t("Ad account · Page · Pixel")} sub="Fernway Ads (act_2219) · Fernway · Fernway site pixel" value={<Quiet onClick={runFlow("ads", "metaconnect")}>{t("Change")}</Quiet>} />
        <Row label={t("Daily cap")} sub={t("Nothing goes over it without asking")} value="$100/day" />
      </Group>
      <Group title={t("Media buyer rules")}>
        <Row label={t("Media buyer")} sub={t("Hourly check against your target")}><Toggle label={t("Media buyer")} on={buyer} onChange={setBuyer} /></Row>
        <Row label={t("Target cost per lead")} value="$60" />
        <Row label={t("Pause losers without asking")} sub={t("Off: every pause is a card first")}><Toggle label={t("Pause losers without asking")} on={auto} onChange={setAuto} /></Row>
        <Row label={t("Budget raises")} sub={t("Always wait for a person")} value={<Pill>{t("Always asks")}</Pill>} />
      </Group>
      <Group title={t("Conversions to Meta")}>
        <Row label={t("Send CRM stages to Meta")} sub={t("From HubSpot · needs the Pixel")}><Toggle label={t("Send CRM stages to Meta")} on={capi} onChange={setCapi} /></Row>
        <Row label={t("Marketing qualified")} value={<span className="text-body-2-regular text-text-secondary">{t("Lead")}</span>} />
        <Row label={t("Meeting booked")} value={<span className="text-body-2-regular text-text-secondary">{t("Schedule")}</span>} />
        <Row label={t("Opportunity")} value={<span className="text-body-2-regular text-text-secondary">{t("Submit application")}</span>} />
        <Row label={t("Closed won")} value={<span className="text-body-2-regular text-text-secondary">{t("Purchase")}</span>} />
      </Group>
      <Group><Row label={t("Pause Ads")} sub={t("Nothing new is created or started; live ads keep running")}><Toggle label={t("Pause Ads")} on={paused} onChange={setPaused} /></Row></Group>
    </div>
  );
}
