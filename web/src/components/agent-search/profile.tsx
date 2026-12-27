"use client";
import { t, msg, tx } from "@/lib/i18n";

// The Search agent's profile (the agent chip): what it does by itself, the connections it uses, its schedules, and the
// "New Search" switch. Every control is a real setting from the Search store.
import { SettingsCard, SettingsRow, SettingsSectionLabel } from "@/components/agent-ui/application/settings/settings-rows";
import { Select, SelectItem } from "@/components/agent-ui/base/select/select";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { AgentAvatar, Status, useFrame } from "@/components/agent-ui/kit";
import { PACE } from "./page-model";
import { outlineCheckOn } from "@/lib/page-review";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { newSearchOn } from "@/lib/new-search";
import { SchedulesList } from "./schedules";
import { publishWord } from "./publish-setup";
import { BrandMark, SiteLogo, aiNameOf, publishMarkOf } from "./logos";
import { useAI } from "@/lib/ai-connections";
import { isLive } from "@/lib/mode";

/** The larger views Search opens beside the chat (they replace the old screens' Recommendations, Topical map, tools,
 *  Performance, AI visibility, Content audit and Competitors). */
const MORE_VIEWS: [string, string, string][] = [
  ["ideas", msg("Ideas"), msg("What to write next, by buying stage; gaps; link outreach")],
  ["rankings:large", msg("Rankings"), msg("Queries, pages, keyword bands, Bing, your goal")],
  ["ai", msg("AI answers"), msg("Who AI names, the sites it cites, each question")],
  ["audit", msg("Content audit"), msg("Every page's score and what to fix")],
  ["competitors", msg("Competitors"), msg("Each one's keywords, pages, links and changes")],
  ["tool:keywords", msg("Keyword research"), msg("Around a topic, with SV and KD")],
  ["tool:serp", msg("SERP analysis"), msg("A search's top 10, page by page")],
  ["aisite", msg("AI site check"), msg("Can AI search read your site")],
];

export function SearchProfile() {
  const s = useStore(); const { openArtifact } = useFrame();
  const aiName = aiNameOf(useAI().view?.writer) || (!isLive() && s.connections.claude ? "Claude" : "");
  const pubMark = publishMarkOf(s.connections.publish?.kind);
  const conns: [string, string, boolean, string, string][] = [
    ["Search Console", msg("Clicks, impressions and positions"), s.connections.searchConsole, "/agent?open=connections", "Search Console"],
    [aiName ? t("Your AI · {aiName}", { aiName }) : msg("Your AI"), msg("Writes your pages on your own plan"), s.connections.claude, "/agent/search?open=ai-connect", aiName],
    [msg("Where pages go"), publishWord(s).text, publishWord(s).on, "/agent/search?open=setup", pubMark],
    [msg("Bing Webmaster Tools"), msg("Bing clicks and pages"), !!s.connections.tools?.["bing-webmaster"], "/agent?open=connections", "Bing"],
  ];
  return (
    <>
      <div className="flex flex-col items-center gap-2 py-2">
        <AgentAvatar tint="sky" size="lg" />
        {s.context?.site && <p className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary"><SiteLogo domain={s.context.site} size={16} />{s.context.site}</p>}
      </div>
      <SettingsSectionLabel>{t("What it does by itself")}</SettingsSectionLabel>
      <SettingsCard>
        <SettingsRow label={t("Research and checks")} description={t("Anything that costs money asks you first, with its price")}>
          <Status size="sm">{t("Asks first")}</Status>
        </SettingsRow>
        <SettingsRow label={t("Approve outlines before writing")} description={t("Your AI writes only after you approve the outline")}>
          <Switch aria-label={t("Approve outlines before writing")} isSelected={outlineCheckOn(s)} onChange={(v) => act.setCheck("outline", v)} />
        </SettingsRow>
        <SettingsRow label={t("Publishing")} description={t("Every draft waits for your approval")}>
          <Status size="sm">{t("Always asks")}</Status>
        </SettingsRow>
        <SettingsRow label={t("Naming a competitor")} description={t("Never in published copy without your yes")}>
          <Status size="sm">{t("Always asks")}</Status>
        </SettingsRow>
        <SettingsRow label={t("Pace")} description={t("New pages: {value1} a month", { value1: s.cadence })}>
          <Select aria-label={t("Pace")} size="sm" selectedKey={String(s.cadence)} onSelectionChange={(k) => act.setCadence(Number(k))} popoverClassName="min-w-48" className="max-w-[170px]">
            {[...PACE, ...(PACE.some(([n]) => n === s.cadence) ? [] : [[s.cadence, t("{value1} a month", { value1: s.cadence })] as [number, string]])].map(([n, l]) => <SelectItem key={n} id={String(n)}>{tx(l)}</SelectItem>)}
          </Select>
        </SettingsRow>
        <SettingsRow label={t("Pause Search")} description={t("Nothing new starts; tracking keeps running")}>
          <Switch aria-label={t("Pause Search")} isSelected={s.paused} onChange={(v) => act.pauseAll(v)} />
        </SettingsRow>
      </SettingsCard>
      <SettingsSectionLabel>{t("Connections it uses")}</SettingsSectionLabel>
      <SettingsCard>
        {conns.map(([name, what, on, href, mark]) => (
          <div key={name} className="flex min-h-[52px] w-full items-center gap-3 border-b border-separator-border py-2.5 pe-2.5 last:border-b-0">
            {mark ? <BrandMark name={mark} size={20} /> : <span className="size-5 shrink-0" aria-hidden />}
            <div className="flex min-w-0 flex-1 flex-col"><p className="text-body-regular text-text-primary">{tx(name)}</p><p className="truncate text-body-2-regular text-text-secondary">{tx(what)}</p></div>
            {on ? <Status size="sm" tone="good">{t("Connected")}</Status>
              : <a href={href} className="inline-flex min-h-9 items-center rounded-lg px-2.5 text-body-2-medium text-accent-600 ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover">{t("Connect")}</a>}
          </div>
        ))}
      </SettingsCard>
      <SettingsSectionLabel>{t("Schedules")}</SettingsSectionLabel>
      <SchedulesList />
      <SettingsCard>
        <SettingsRow label={t("New Search")} description={t("Search in the menu opens this chat. Off: the current Search screens.")}>
          <Switch aria-label={t("New Search")} isSelected={newSearchOn(s)} onChange={(v) => act.setNewSearch(v)} />
        </SettingsRow>
      </SettingsCard>
      {/* Every larger Search view, inside the frame (coordinator, 7 Dec: nothing opens the old screens). */}
      <SettingsSectionLabel>{t("Larger views")}</SettingsSectionLabel>
      <SettingsCard>
        {MORE_VIEWS.map(([id, label, sub]) => (
          <button key={id} type="button" onClick={() => openArtifact(id, { expand: true })} className="flex min-h-[52px] w-full cursor-pointer items-center gap-3 border-b border-separator-border py-2.5 pe-2.5 text-start last:border-b-0 hover:bg-background-secondary-hover/50">
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{tx(label)}</span><span className="truncate text-body-2-regular text-text-secondary">{tx(sub)}</span></span>
          </button>
        ))}
      </SettingsCard>
    </>
  );
}
