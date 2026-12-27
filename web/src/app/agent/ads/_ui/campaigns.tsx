"use client";
import { tx, msg, t } from "@/lib/i18n";

// Ads: the Campaigns artifact in Google Ads' own columns (Campaign, Status, Type, Budget, Impr., Clicks, CTR, Avg. CPC,
// Cost, Conversions, Cost/conv.), 7/30/90 days, and one campaign's Ad groups · Keywords · Search terms. Numbers are
// tabular and right-aligned; columns that don't fit the panel (or a phone) show at full width.
import { Loaded, useFrame, useView } from "@/components/agent-ui/kit";
import { useWide } from "../../linkedin/_shared/wide";
import { RiArrowLeftSLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Status } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Empty, Group, PanelTitle, Primary, Row, Skeleton, Tabs } from "../../linkedin/_shared/panels";
import { Warn } from "../../linkedin/_shared/cards";
import { postMsgs } from "../../linkedin/_shared/chat";
import { runFlow } from "../../linkedin/_shared/patterns";
import { num, pct, usd } from "./format";
import type { AdsAdGroup, AdsKeyword } from "@/contracts/ads";
import { ChangeCard } from "./cards";

export type Col<T> = { key: string; label: string; right?: boolean; wide?: boolean; cell: (r: T) => ReactNode };

/** A Google-style table: first column left, numbers right and tabular; `wide` columns only when there's room. */
export function Grid<T>({ cols, rows, total, onRow }: { cols: Col<T>[]; rows: T[]; total?: ReactNode[]; onRow?: (r: T) => void }) {
  const { state } = useFrame();
  const wide = useWide();
  // Calm pass: tables only in full-screen views; the panel and phones get grey label-value rows.
  if (!(state.expanded && wide)) {
    const rest = cols.slice(1).filter((c) => !c.wide);
    const last = rest.at(-1);
    return (
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {rows.map((r, ri) => {
          const inner = (
            <>
              <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-regular text-text-primary">{cols[0]!.cell(r)}</span>
                {rest.length > 1 && <span className="truncate text-body-2-regular text-text-tertiary">{rest.slice(0, -1).map((c, i) => <span key={c.key}>{i > 0 && " · "}{tx(c.label)} {c.cell(r)}</span>)}</span>}</span>
              {last && <span className="shrink-0 text-end text-body-medium text-text-primary tabular-nums">{last.cell(r)}</span>}
            </>
          );
          const cls = "flex min-h-[52px] w-full items-center gap-3 border-b border-separator-border py-2.5 pe-3 text-start last:border-b-0";
          return onRow ? <button key={ri} type="button" onClick={() => onRow(r)} className={cx(cls, "cursor-pointer")}>{inner}</button> : <div key={ri} className={cls}>{inner}</div>;
        })}
      </div>
    );
  }
  return (
    <div className="overflow-hidden rounded-2xl bg-background-secondary-default">
      <table className="w-full table-fixed border-collapse text-body-2-regular">
        <thead>
          <tr className="border-b border-separator-border text-text-tertiary">
            {cols.map((c, i) => <th key={c.key} scope="col" className={cx("px-3 py-2.5 font-medium", c.right ? "text-end" : "text-start", i === 0 ? "w-[42%] @3xl:w-[26%]" : "", c.wide && "hidden @3xl:table-cell")}>{tx(c.label)}</th>)}
          </tr>
        </thead>
        <tbody>
          {total && (
            <tr className="border-b border-separator-border bg-background-tertiary-default/50 text-body-2-medium text-text-primary">
              {cols.map((c, i) => <td key={c.key} className={cx("px-3 py-2.5 tabular-nums", c.right ? "text-end" : "text-start", c.wide && "hidden @3xl:table-cell")}>{total[i]}</td>)}
            </tr>
          )}
          {rows.map((r, ri) => (
            <tr key={ri} onClick={onRow ? () => onRow(r) : undefined} className={cx("border-b border-separator-border last:border-b-0", onRow && "cursor-pointer hover:bg-background-secondary-hover/60")}>
              {cols.map((c, i) => <td key={c.key} className={cx("px-3 py-2.5 align-middle tabular-nums text-text-primary", c.right ? "text-end" : "text-start", i === 0 && "truncate", c.wide && "hidden @3xl:table-cell")}>{c.cell(r)}</td>)}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const RANGES: [string, string][] = [["7", msg("Last 7 days")], ["30", msg("Last 30 days")], ["90", msg("Last 90 days")]];

export function CampaignsView({ variant }: { variant?: string }) {
  const [range, setRange] = useState("30");
  const [open, setOpen] = useState<string | null>(variant === "detail" || variant === "keywords" || variant === "terms" ? "c2" : null);
  const [tab, setTab] = useState(variant === "keywords" ? "kw" : variant === "terms" ? "terms" : "groups");
  if (variant === "loading") return <><PanelTitle title={t("Campaigns")} sub="Reading Fernway US from Google Ads…" /><Skeleton rows={5} /></>;
  if (variant === "empty") return <><PanelTitle title={t("Campaigns")} sub="Fernway US · 123-456-7890" /><Empty agent="ads" title="No campaigns in Fernway US yet" line={t("Plan keywords from what competitors bid on; campaigns go up paused.")} action={<Primary label={t("Plan Google Ads keywords")} price="$0.90" onClick={runFlow("ads", "keywords")} />} /></>;
  return <Report range={range} setRange={setRange} open={open} setOpen={setOpen} tab={tab} setTab={setTab} variant={variant} />;
}

function Report({ range, setRange, open, setOpen, tab, setTab, variant }: { range: string; setRange: (r: string) => void; open: string | null; setOpen: (o: string | null) => void; tab: string; setTab: (t: string) => void; variant?: string }) {
  const q = useView("ads.report", { range });
  if (!q.data) return <Loaded q={q}>{() => null}</Loaded>;
  const d = q.data;
  const rows = d.rows, T = d.summary, D = d.summary.drill;
  const c = rows.find((x) => x.id === open);

  if (c) return (
    <div className="flex flex-col gap-4">
      <button type="button" onClick={() => setOpen(null)} className="flex min-h-11 cursor-pointer items-center gap-1 self-start px-1 text-body-2-medium text-text-secondary hover:text-text-primary lg:min-h-8"><RiArrowLeftSLine className="size-4" aria-hidden />{t("All campaigns")}</button>
      <PanelTitle title={c.name} sub={t("{status} · Search · {value1}/day · {rangeLabel}", { status: c.status, value1: usd(c.budget, 0), rangeLabel: T.rangeLabel })} right={<Primary label={c.status === "Paused" ? t("Resume campaign") : t("Pause campaign")} variant="secondary" onClick={() => postMsgs([{ from: "ads", node: <ChangeCard kind={c.status === "Paused" ? "resume" : "pause"} name={c.name} /> }])} />} />
      <Group>
        <Row label={t("Cost")} value={usd(c.cost)} />
        <Row label={t("Clicks")} sub={t("CTR {value1}", { value1: pct(c.clicks, c.impr) })} value={num(c.clicks)} />
        <Row label={t("Conversions")} sub={t("Cost/conv. {value1}", { value1: c.conv >= 1 ? usd(c.cost / c.conv) : "—" })} value={num(c.conv)} />
      </Group>
      <Tabs items={[["groups", t("Ad groups")], ["kw", t("Keywords")], ["terms", t("Search terms")]]} value={tab} onChange={setTab} />
      {tab === "groups" && <Grid cols={[{ key: "n", label: t("Ad group"), cell: (r: AdsAdGroup) => r.name }, { key: "s", label: t("Status"), wide: true, cell: (r) => r.status }, { key: "i", label: t("Impr."), right: true, wide: true, cell: (r) => num(r.impr ?? 0) }, { key: "c", label: t("Clicks"), right: true, cell: (r) => num(r.clicks) }, { key: "co", label: t("Cost"), right: true, cell: (r) => usd(r.cost) }, { key: "cv", label: t("Conv."), right: true, cell: (r) => r.conv }]} rows={D.groups} />}
      {tab === "kw" && <Grid cols={[{ key: "k", label: t("Keyword"), cell: (r: AdsKeyword) => r.kw }, { key: "m", label: t("Match type"), wide: true, cell: (r) => r.match }, { key: "q", label: t("Quality Score"), right: true, cell: (r) => <span title={t("Google's 1–10 score")}>{r.qs}/10</span> }, { key: "c", label: t("Clicks"), right: true, cell: (r) => r.clicks }, { key: "p", label: t("Avg. CPC"), right: true, wide: true, cell: (r) => usd(r.cpc) }, { key: "cv", label: t("Conv."), right: true, cell: (r) => r.conv }]} rows={D.keywords} />}
      {tab === "terms" && (
        <Group title={t("What people searched · last 30 days")}>
          {D.terms.map((localText) => (
            <Row key={localText.term} label={localText.term} sub={t("{clicks} clicks · {value1} · {conv} conv.", { clicks: localText.clicks, value1: usd(localText.cost), conv: localText.conv })}>
              {localText.kind === "good"
                ? <Primary label={t("Add as keyword")} variant="secondary" onClick={() => postMsgs([{ from: "ads", node: <ChangeCard kind="keyword" name={localText.term} /> }])} />
                : <Primary label={t("Add as negative")} variant="secondary" onClick={() => postMsgs([{ from: "ads", node: <ChangeCard kind="negative" name={localText.term} /> }])} />}
            </Row>
          ))}
        </Group>
      )}
    </div>
  );

  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Campaigns")} sub="Fernway US · 123-456-7890 · read 4 min ago" right={<Quiet title={t("Open Google Ads")} onClick={() => window.open("https://ads.google.com/aw/campaigns", "_blank", "noopener")}>{t("Open Google Ads")}</Quiet>} />
      {variant === "failed" && <Warn>{t("Google Ads didn't answer (quota). Numbers from 9:10 AM shown.")} <b className="font-medium">{t("Read again")}</b></Warn>}
      {variant === "signedout" && <Warn>{t("Google Ads signed us out (Dec 3). Campaign numbers stopped.")} <b className="font-medium">{t("Reconnect Google Ads")}</b></Warn>}
      <Tabs items={RANGES} value={range} onChange={setRange} />
      <Group>
        <Row label={t("Cost")} value={usd(T.cost)} />
        <Row label={t("Clicks")} sub={t("CTR {value1}", { value1: pct(T.clicks, T.impr) })} value={num(T.clicks)} />
        <Row label={t("Conversions")} value={num(T.conv)} />
        <Row label={t("Cost/conv.")} value={usd(T.cost / T.conv)} />
      </Group>
      <Grid onRow={(r) => setOpen(r.id)} rows={rows}
        total={[`Total: ${T.count} campaigns`, "", "", usd(T.budget, 0) + "/day", num(T.impr), num(T.clicks), pct(T.clicks, T.impr), usd(T.cost / T.clicks), usd(T.cost), num(T.conv), usd(T.cost / T.conv)]}
        cols={[
          { key: "n", label: t("Campaign"), cell: (r) => <span className="text-accent-600">{r.name}</span> },
          { key: "s", label: t("Status"), wide: true, cell: (r) => <Status size="sm">{tx(r.status)}</Status> },
          { key: "t", label: t("Type"), wide: true, cell: (r) => r.type },
          { key: "b", label: t("Budget"), right: true, wide: true, cell: (r) => `${usd(r.budget, 0)}/day` },
          { key: "i", label: t("Impr."), right: true, wide: true, cell: (r) => num(r.impr) },
          { key: "c", label: t("Clicks"), right: true, cell: (r) => num(r.clicks) },
          { key: "ctr", label: "CTR", right: true, wide: true, cell: (r) => pct(r.clicks, r.impr) },
          { key: "cpc", label: t("Avg. CPC"), right: true, wide: true, cell: (r) => usd(r.cpc) },
          { key: "co", label: t("Cost"), right: true, cell: (r) => usd(r.cost) },
          { key: "cv", label: t("Conv."), right: true, cell: (r) => num(r.conv) },
          { key: "cpa", label: t("Cost/conv."), right: true, wide: true, cell: (r) => (r.conv >= 1 ? usd(r.cost / r.conv) : "—") },
        ]} />
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("From Google Ads, read every 15 minutes. Open a campaign for ad groups, keywords and search terms.")}</p>
    </div>
  );
}
