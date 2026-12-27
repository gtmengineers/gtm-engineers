"use client";
import { t, msg } from "@/lib/i18n";

// Ads' own decision cards: Change a live ad (pause / resume / add keyword / add negative / Meta pause or raise, each with
// Undo), Create paused campaigns (dry run inside the card, budget its own decision), Start at $X/day, Upload paused to
// Meta, and Google's own ad preview (RSA).
import { RiCheckLine, RiLoader4Line } from "@remixicon/react";
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { Ask, Card, Done, Line, Primary, Warn } from "../../linkedin/_shared/cards";
import { postMsgs } from "../../linkedin/_shared/chat";
import { Ad, useSamples } from "../../linkedin/_shared/visuals";
import { useFrame, useView } from "@/components/agent-ui/kit";

type Kind = "pause" | "resume" | "keyword" | "negative" | "meta-pause" | "meta-raise";
const CHANGE: Record<Kind, (n: string) => { title: string; line: string; label: string; result: string }> = {
  pause: (n) => ({ title: t("Pause “{n}”", { n }), line: t("Nothing spends while it's paused. Its keywords and ads stay."), label: t("Pause campaign"), result: t("Paused “{n}” in Google Ads", { n }) }),
  resume: (n) => ({ title: t("Resume “{n}”", { n }), line: t("It starts spending again at $15/day."), label: t("Resume at $15/day"), result: t("Resumed “{n}”", { n }) }),
  keyword: (n) => ({ title: t("Add “{n}” as a keyword", { n }), line: t("Phrase match, in the ad group CLM for small teams."), label: t("Add keyword"), result: t("Added “{n}” · phrase match", { n }) }),
  negative: (n) => ({ title: t("Add “{n}” as a negative", { n }), line: t("Your ads stop showing for searches with it, in every campaign."), label: t("Add negative"), result: t("Added “{n}” as a negative", { n }) }),
  "meta-pause": (n) => ({ title: t("Pause “{n}” on Meta", { n }), line: t("It's at $142 per lead (target $60) after $284."), label: t("Pause it"), result: t("Paused “{n}” on Meta", { n }) }),
  "meta-raise": (n) => ({ title: t("Raise “{n}” from $30 to $45/day?", { n }), line: t("It's at $41 per lead (target $60). Budget raises always ask."), label: t("Raise to $45/day"), result: t("“{n}” now $45/day", { n }) }),
};

/** Change a live ad: one change, one yes, Undo after. */
export function ChangeCard({ kind, name, state }: { kind: Kind; name: string; state?: "open" | "done" | "readonly" }) {
  const c = CHANGE[kind](name);
  return <Ask title={t("Change a live ad: {title}", { title: c.title })} line={c.line} state={state} result={c.result} primary={{ label: c.label, result: c.result }} secondary={{ label: t("Not now") }} />;
}

const CREATE_ROWS: [string, string][] = [["Account", "Fernway US (123-456-7890)"], ["Budget", "$120/day total · $40 each"], ["Campaigns", "3 · 9 ad groups · 186 keywords · 42 negatives"], ["Type", "Search only · phrase and exact match"]];

/** Create N paused campaigns. The dry run ("Check with Google") runs inside the card before the button turns on. */
export function CreateCard({ st = "ready", teammate }: { st?: "ready" | "checking" | "problems" | "no-ads" | "pages" | "role" | "running" | "failed" | "done"; teammate?: boolean }) {
  const [s, setS] = useState(st);
  const [later, setLater] = useState(false);
  const { openArtifact } = useFrame();
  const checkLine = s === "checking" ? <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Checking with Google…")}</p>
    : s === "problems" ? <Warn>{"Google found 2 problems: 2 headlines over 30 characters in “Ironclad pricing”."} <b className="font-medium">{t("Fix")}</b></Warn>
    : s === "failed" ? <Warn>{t("Google refused the whole request (nothing created): “Keyword text too long” in Clause library.")}</Warn>
    : s === "pages" ? <Warn>{"2 landing pages aren't live yet (LinkSquares pricing, Clause library). Ads pointing to a missing page waste money."}</Warn>
    : s === "no-ads" ? <Warn>{t("Write ads for every ad group first (4 of 9 have ads).")}</Warn>
    : <p className="flex items-center gap-1.5 text-body-2-regular text-text-secondary"><RiCheckLine className="size-4" aria-hidden />{t("Checked with Google: no problems")}</p>;
  if (s === "running") return <Card title={t("Creating 3 campaigns in Google Ads…")}><p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("One request, all or nothing. Usually under a minute.")}</p></Card>;
  if (s === "done") return <StartCard />;
  if (later) return <Card title="Create 3 paused campaigns in Fernway US"><Done onUndo={() => setLater(false)}>{t("Not now · nothing was created")}</Done></Card>;
  return (
    <Card title="Create 3 paused campaigns in Fernway US" meta="$120/day total">
      <div className="flex flex-col gap-2">
        <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2">{CREATE_ROWS.map(([k, v]) => <div key={k} className="flex gap-3 text-body-2-regular"><dt className="w-24 shrink-0 text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 text-text-primary">{v}</dd></div>)}</dl>
        <Line>{t("Nothing spends until you turn them on.")}</Line>
        {checkLine}
        <div className="flex flex-wrap items-center gap-2 pt-1">
          {s === "role" || teammate
            ? <><Primary label="Ask Sarah to create these" onClick={() => setS("done")} /><p className="text-body-2-regular text-text-tertiary">{t("Only people who can approve Ads create campaigns.")}</p></>
            : <>
              <Primary label={t("Create 3 paused campaigns")} price="$120/day total · paused" disabled={s !== "ready"} title={s === "pages" ? t("Publish the 2 draft pages first") : s === "no-ads" ? t("Write ads for every ad group first") : s === "checking" ? t("Checking with Google") : s === "problems" || s === "failed" ? t("Fix and check again") : undefined} onClick={() => setS("running")} />
              {s === "problems" || s === "failed" ? <Primary label={t("Fix and check again")} variant="secondary" onClick={() => setS("ready")} /> : s === "pages" ? <Primary label={t("Open the 2 draft pages")} variant="secondary" onClick={() => openArtifact("planner:ads")} /> : <Primary label={t("Edit budget")} variant="secondary" onClick={() => openArtifact("planner:forecast")} />}
              <Primary label={t("Not now")} variant="ghost" onClick={() => setLater(true)} />
            </>}
        </div>
      </div>
    </Card>
  );
}

/** After create: starting is its own decision with the daily total (questions/ads Q1). */
export function StartCard({ state }: { state?: "open" | "done" }) {
  return (
    <Ask title={t("Created, paused. Start campaigns at $120/day?")} line="3 campaigns in Fernway US. Google's forecast: about 630 clicks and 24 conversions a month at this budget." state={state} result={t("Started · $120/day · Pause any time from here")}
      rows={[["Ironclad alternatives", "$40/day"], ["LinkSquares alternatives", "$40/day"], ["Contract management software", "$40/day"]]}
      primary={{ label: t("Start at $120/day"), price: msg("$120/day total") }} secondary={{ label: t("Keep paused") }} third={{ label: t("Open Google Ads") }} />
  );
}

/** Upload an approved creative to Meta, paused. */
export function UploadMetaCard({ state }: { state?: "open" | "done" }) {
  const { ads: DEMO_ADS } = useSamples();
  return (
    <Ask title="Upload paused to Meta: SOC 2 in a day" state={state} result={t("Uploaded paused · Start is its own decision")}
      rows={[["Ad set", "Legal ops US"], ["Button", "Book a demo"], ["Primary text", "Every contract and clause your auditor asks for, in one place."], ["Landing page", "fernway.io/lp/soc2"]]}
      primary={{ label: t("Upload paused to Meta"), then: [{ from: "ads", say: "Uploaded paused. Start it when you're ready.", node: <MetaStartCard /> }] }} secondary={{ label: t("Edit") }}>
      <div className="flex gap-2">{(["1:1", "4:5"] as const).map((r) => <div key={r} className="w-24"><Ad ad={DEMO_ADS[0]!} ratio={r} /></div>)}<div className="w-[54px]"><Ad ad={DEMO_ADS[0]!} ratio="9:16" /></div></div>
    </Ask>
  );
}

export function MetaStartCard({ state }: { state?: "open" | "done" }) {
  return <Ask title="Start “SOC 2 in a day” in Legal ops US at $30/day?" line={t("Meta daily cap $100 · today $70 in use.")} state={state} result={t("Live on Meta at $30/day")} primary={{ label: t("Start at $30/day"), price: msg("$30/day") }} secondary={{ label: t("Keep paused") }} />;
}

/** Google's own search ad preview: Sponsored, favicon + URL, blue headline, description. */
export function RsaPreview({ h = [0, 1, 2], d = [0, 1], dark }: { h?: number[]; d?: number[]; dark?: boolean }) {
  const RSA = useView("ads.variants").data?.summary.rsa;
  if (!RSA) return null;
  return (
    <div className="rounded-xl bg-white p-4 shadow-xs ring-1 ring-black/10" style={{ fontFamily: "arial, sans-serif" }}>
      <p className="pb-1.5 text-[14px] font-bold text-[#202124]">{t("Sponsored")}</p>
      <div className="flex items-center gap-2.5">
        <span className="flex size-7 items-center justify-center rounded-full bg-[#f1f3f4]"><span className="flex size-[18px] items-center justify-center rounded-[4px] bg-[#1e2a5a] text-[10px] font-bold text-white">{t("F")}</span></span>
        <span className="flex min-w-0 flex-col leading-tight"><span className="text-[14px] text-[#202124]">Fernway</span><span className="truncate text-[12px] text-[#4d5156]">https://www.{RSA.url.split("/")[0]} › {RSA.path.join(" › ")}</span></span>
      </div>
      <p className="pt-1.5 text-[20px] leading-[26px] text-[#1a0dab]">{h.map((i) => RSA.headlines[i]).join(" | ")}</p>
      <p className="pt-1 text-[14px] leading-[22px] text-[#4d5156]">{d.map((i) => RSA.descriptions[i]).join(" ")}</p>
      {dark && null}
    </div>
  );
}

export function Pages9({ drafts = 2 }: { drafts?: number }) {
  return <Status size="sm">{drafts ? t("{drafts} pages are drafts", { drafts }) : t("9 pages live")}</Status>;
}

export { Done, postMsgs };
