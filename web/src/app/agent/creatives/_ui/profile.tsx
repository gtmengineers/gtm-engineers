"use client";
import { t } from "@/lib/i18n";

// Creatives' agent profile: what it does by itself, what it asks first, brand, our styles, who pays, connections.
// ?state=who-pays-empty shows the wallet-only line.
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { Quiet } from "@/components/agent-search/ui";
import { Group, Pill, Primary, ProfileHead, Row, Toggle } from "../../linkedin/_shared/panels";
import { LOOKS, Slide, useSamples, type LookId } from "../../linkedin/_shared/visuals";
import { walletOn } from "@/lib/mode";

const settings = (tab: string) => () => window.dispatchEvent(new CustomEvent("media:settings", { detail: tab }));
const go = (id: string) => () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: id }));

export function CreativesProfile() {
  const { deck: RENEWAL_DECK } = useSamples();
  const st = useSearchParams()?.get("state");
  const [paused, setPaused] = useState(false);
  const noKey = st === "who-pays-empty";
  return (
    <div className="flex flex-col gap-4">
      <ProfileHead agent="creatives" line={paused ? t("Paused") : t("2 waiting on you · 1 running")} />
      <Group title={t("What it does by itself")}>
        <Row label={t("Checks every picture")} sub={t("Spelling, brand colors and logo")} value={<Pill>{t("Runs itself")}</Pill>} />
        <Row label={t("Keeps every version")} sub={t("Delete always has Undo")} value={<Pill>{t("Runs itself")}</Pill>} />
      </Group>
      <Group title={t("Asks you first")}>
        <Row label={t("Any paid picture or video")} sub={t("With its price and the model (GPT Image, Hailuo, Seedance, ElevenLabs)")} value={<Pill>{t("Always asks")}</Pill>} />
        <Row label={t("Approving creatives")} sub={t("Then they go to Approved creatives; audience and budget live in Ads")} value={<Pill>{t("Always asks")}</Pill>} />
      </Group>
      <Group title={t("Products")}><Row label="Fernway CLM · Clause Library" sub={t("What you sell lives in Settings › Company › Products; every agent reads it")} value={<Quiet onClick={() => window.dispatchEvent(new CustomEvent("media:settings", { detail: "products" }))}>{t("Open")}</Quiet>} /></Group>
      <Group title={t("Brand")} action={<Quiet onClick={go("company:brand")}>{t("Edit brand")}</Quiet>}>
        <Row label="Fernway" sub={t("Logo · navy #1e2a5a, coral #ff6b57, cream · Inter")} value={<span className="flex gap-1">{["#1e2a5a", "#ff6b57", "#f7f3ec"].map((c) => <span key={c} className="size-5 rounded-md ring-1 ring-black/10" style={{ background: c }} />)}</span>} />
      </Group>
      <Group title={t("Our styles")}>
        {(Object.keys(LOOKS) as LookId[]).map((k, i) => <Row key={k} label={LOOKS[k].name} sub={i === 0 ? t("Main style · picked on every new picture") : undefined} value={<span className="block w-8"><Slide s={RENEWAL_DECK[0]!} n={1} of={10} look={k} /></span>} />)}
      </Group>
      <Group title={t("Who pays")}>
        {walletOn() && <Row label={t("Wallet")} sub={noKey ? t("Default · use your own fal or Higgsfield key to pay $0 from the wallet") : t("Backup when your key fails")} value={noKey ? <Status size="sm">{t("Default")}</Status> : undefined} />}
        <Row label={t("Your fal key")} sub={noKey ? t("Not added") : walletOn() ? t("…3f9a · pictures cost $0 from your wallet") : t("…3f9a · billed by fal")} value={noKey ? <Primary label={t("Paste a key")} variant="secondary" onClick={settings("keys")} /> : <Status size="sm">{t("Default")}</Status>} />
        <Row label={t("Your Higgsfield key")} sub={t("Not added")} value={<Quiet onClick={settings("keys")}>{t("Paste a key")}</Quiet>} />
      </Group>
      <Group><Row label={t("Pause Creatives")} sub={t("Nothing new is made; running jobs finish")}><Toggle label={t("Pause Creatives")} on={paused} onChange={setPaused} /></Row></Group>
    </div>
  );
}
