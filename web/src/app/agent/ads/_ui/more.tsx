"use client";
import { t, tx } from "@/lib/i18n";

// Ads: Ad variants (Google's own search ad preview + 15 headlines / 4 descriptions with live length checks), Meta results
// (by week, ads, change log with Undo), Past plans, and the brand-name campaign.
import { RiLoader4Line } from "@remixicon/react";
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, Tabs } from "../../linkedin/_shared/panels";
import { Warn } from "../../linkedin/_shared/cards";
import { Ad, useSamples } from "../../linkedin/_shared/visuals";
import { Grid } from "./campaigns";
import { RsaPreview } from "./cards";
import type { AdsMetaView, AdsRsa } from "@/contracts/ads";
import { usd } from "./format";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { runFlow } from "../../linkedin/_shared/patterns";

function Count({ n, max }: { n: number; max: number }) {
  return <span className={cx("shrink-0 text-body-2-regular tabular-nums", n > max ? "text-red-600" : "text-text-tertiary")}>{n}/{max}</span>;
}

export function VariantsView({ variant }: { variant?: string }) {
  const d = useView("ads.variants").data;
  if (!d) return <Skeleton rows={4} />;
  return <Variants variant={variant} RSA={d.summary.rsa} groups={d.summary.groups} />;
}
function Variants({ variant, RSA, groups }: { variant?: string; RSA: AdsRsa; groups: string[] }) {
  const [heads, setHeads] = useState(variant === "edit" ? RSA.headlines.map((h, i) => (i === 1 ? "Contract Software Built for Teams of 50 to 500 People" : h)) : RSA.headlines);
  const [group, setGroup] = useState(RSA.group);
  const { openArtifact } = useFrame();
  if (variant === "empty") return <><PanelTitle title={t("Ad variants")} /><Empty agent="ads" title={t("Ads aren't written yet")} line={t("Your AI writes 15 headlines and 4 descriptions for each ad group.")} action={<Primary label={t("Write ads for 9 ad groups")} onClick={() => openArtifact("variants:writing")} />} /></>;
  if (variant === "writing") return <><PanelTitle title={t("Ad variants")} sub={t("Writing ads · 4 of 9 · your AI (Claude)")} /><Skeleton rows={4} /></>;
  const over = heads.filter((h) => h.length > 30).length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Ad variants")} sub={t("{group} · goes to {url}", { group, url: RSA.url })} right={<Status size="sm">{t("Page live")}</Status>} />
      <Tabs items={groups.map((g) => [g, g] as [string, string])} value={group} onChange={setGroup} />
      {variant === "failed" && <Warn>{t("Ads for “Clause library” didn't write.")} <b className="font-medium">{t("Write again")}</b></Warn>}
      <div className="flex flex-col gap-2"><p className="px-1 text-body-2-medium text-text-secondary">{t("As Google shows it")}</p><RsaPreview /><RsaPreview h={[3, 6, 11]} d={[2, 3]} /></div>
      {over > 0 && <Warn>{t("{over} headline over 30 characters. Google won't take it; shorten it or let your AI fix it.", { over })}</Warn>}
      <Group title={<span>{t("Headlines")} <span className="text-text-tertiary">{t("15 of 15 · up to 30 characters")}</span></span>} action={<Quiet onClick={() => openArtifact("variants:writing")}>{t("Write again")}</Quiet>}>
        {heads.map((h, i) => (
          <div key={i} className="flex min-h-11 items-center gap-2 border-b border-separator-border py-1.5 pe-3 last:border-b-0">
            <span className="w-5 shrink-0 text-body-2-regular text-text-tertiary tabular-nums">{i + 1}</span>
            <input aria-label={t("Headline {value1}", { value1: i + 1 })} value={h} onChange={(e) => setHeads(heads.map((x, j) => (j === i ? e.target.value : x)))} className={cx("h-9 min-w-0 flex-1 rounded-lg bg-transparent px-2 text-body-regular text-text-primary outline-none focus:bg-background-primary-default focus:ring-2 focus:ring-border-focus-ring", h.length > 30 && "text-red-600")} />
            <Count n={h.length} max={30} />
          </div>
        ))}
      </Group>
      <Group title={<span>{t("Descriptions")} <span className="text-text-tertiary">{t("4 of 4 · up to 90 characters")}</span></span>}>
        {RSA.descriptions.map((d, i) => <div key={i} className="flex min-h-11 items-start gap-2 border-b border-separator-border py-2 pe-3 last:border-b-0"><span className="w-5 shrink-0 pt-0.5 text-body-2-regular text-text-tertiary tabular-nums">{i + 1}</span><span className="min-w-0 flex-1 text-body-regular text-text-primary">{d}</span><Count n={d.length} max={90} /></div>)}
      </Group>
      <Group><Row label={t("Display path")} value={<span className="text-body-2-regular text-text-secondary">/{RSA.path.join("/")}</span>} /><Row label={t("Landing page")} sub={t("Kept off search · made in Pages")} value={<span className="text-body-2-regular text-text-secondary">{RSA.url}</span>} /></Group>
    </div>
  );
}

export function MetaView({ variant }: { variant?: string }) {
  const d = useView("ads.meta").data;
  if (variant !== "empty" && variant !== "loading" && !d) return <Skeleton rows={4} />;
  return <Meta variant={variant} d={d!} />;
}
function Meta({ variant, d }: { variant?: string; d: AdsMetaView }) {
  const { ads: DEMO_ADS } = useSamples();
  const M = d?.summary;
  const [tab, setTab] = useState(variant === "changes" ? "changes" : "weeks");
  const [undone, setUndone] = useState<Set<number>>(new Set());
  if (variant === "empty") return <><PanelTitle title={t("Meta results")} /><Empty agent="ads" title={t("No Meta ads yet")} line={t("Approve a creative in Creatives, then upload it paused.")} action={<Primary label={t("Upload paused to Meta")} variant="secondary" onClick={runFlow("ads", "meta")} />} /></>;
  if (variant === "loading") return <><PanelTitle title={t("Meta results")} sub={t("Checking your Meta key…")} /><Skeleton rows={4} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Meta results")} sub="Fernway ads · Legal ops US, Ops leads at agencies · last 4 weeks" />
      <Group>
        <Row label={t("Spend")} value={usd(M.spend, 0)} />
        <Row label={t("Leads")} value={String(M.leads)} />
        <Row label={t("Cost per lead")} sub={t("Target {value1}", { value1: usd(M.target, 0) })} value={usd(M.cpl)} />
      </Group>
      <Tabs items={[["weeks", t("By week")], ["ads", `Ads · ${M.adsCount}`], ["changes", `Changes · ${M.changesCount}`]]} value={tab} onChange={setTab} />
      {tab === "weeks" && <Grid rows={d.rows} cols={[{ key: "w", label: t("Week of"), cell: (r) => r.w }, { key: "s", label: t("Spend"), right: true, cell: (r) => usd(r.spend, 0) }, { key: "l", label: t("Leads"), right: true, cell: (r) => r.leads }, { key: "c", label: t("Cost per lead"), right: true, cell: (r) => usd(r.spend / r.leads) }, { key: "b", label: t("Best ad"), wide: true, cell: (r) => r.best }, { key: "x", label: t("Worst ad"), wide: true, cell: (r) => r.worst }]} />}
      {tab === "ads" && (
        <Group>
          {M.ads.map((a, i) => (
            <Row key={a.name} label={<span className="flex items-center gap-3"><span className="w-10 shrink-0"><Ad ad={DEMO_ADS[i % DEMO_ADS.length]!} ratio="1:1" /></span><span className="flex min-w-0 flex-col"><span className="truncate">{a.name}</span><span className="text-body-2-regular text-text-tertiary">{a.set} · ${a.budget}/day · {tx(a.status)}</span></span></span>}
              value={<span className={cx("tabular-nums", a.spend / a.leads > 100 && "text-red-600")}>{usd(a.spend / a.leads)}<span className="block text-body-2-regular text-text-tertiary">{t("per lead")}</span></span>} />
          ))}
        </Group>
      )}
      {tab === "changes" && (
        <Group title={t("Change log · runs every minute")}>
          {M.changes.map((c, i) => (
            <Row key={c.t} label={c.t} sub={c.why ? t("{when} · Failed: {why}", { when: c.when, why: c.why }) : `${c.when} · ${c.by}`}>
              {c.st === "Failed" ? <Status size="sm">{t("Failed")}</Status> : undone.has(i) ? <Done onUndo={() => setUndone(new Set([...undone].filter((x) => x !== i)))}>{t("Undone")}</Done> : <><Status size="sm">{t("Done")}</Status><Quiet onClick={() => setUndone(new Set([...undone, i]))}>{t("Undo")}</Quiet></>}
            </Row>
          ))}
        </Group>
      )}
    </div>
  );
}

export function PastPlansView() {
  const d = useView("ads.pastPlans").data;
  if (!d) return <Skeleton rows={3} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Keyword plans")} sub={t("Every plan you built, newest first")} right={<Primary label={t("New plan")} variant="secondary" price="$0.90" onClick={runFlow("ads", "keywords")} />} />
      <Group>{d.rows.map((p) => <Row key={p.name} label={p.name} sub={`${p.sum} · ${p.cost}`}><Status size="sm">{p.st}</Status></Row>)}</Group>
    </div>
  );
}

export function BrandView({ variant }: { variant?: string }) {
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Protect my brand name")} sub={t("From Competitors: ironclad.com bids on “fernway” (seen 4 times this month)")} />
      {variant === "running" ? <p className="flex items-center gap-2 px-1 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Writing brand ads · your AI")}</p> : null}
      <Group title="Brand · Fernway (exists, $20/day)">
        <Row label={t("fernway")} sub={t("Exact · Quality Score 10/10")} value={t("168 clicks")} />
        <Row label={t("fernway clm")} sub={t("Phrase · 9/10")} value={t("22 clicks")} />
        <Row label={t("fernway pricing")} sub={t("Phrase · 9/10")} value={t("14 clicks")} />
      </Group>
      <Group title={t("Add to it")}>
        <Row label={t("fernway reviews")} sub={t("Phrase · 90 searches a month")} />
        <Row label={t("fernway vs ironclad")} sub={t("Phrase · 40 searches a month")} />
      </Group>
      <RsaPreview h={[0, 6, 13]} d={[0, 1]} />
    </div>
  );
}
