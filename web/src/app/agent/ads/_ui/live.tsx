"use client";
import { tx, t, tn } from "@/lib/i18n";

// Ads on a real company's own ad accounts, in the new look. Same routes as the old screens:
// Google Ads campaigns read live from the company's own account (GET /api/ads/overview, read-only; app/ads/page.tsx),
// the keyword plan copying Google Keyword Planner (app/ads/keywords, shown whole: build at cost, pick, group with your AI,
// write ads, a page per ad group, create in Google Ads paused; budget and start stay the company's own decisions),
// a campaign's ad groups and keywords (app/ads/campaigns/…), Meta (the company's own key; uploads go up paused).
// The demo never reaches these: live-resolve.tsx answers only for a signed-in company.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { everyVisible } from "@/lib/poll";
import { money, n0, pct, RANGES } from "@/lib/ads-format";
import { Empty, Group, PanelTitle, Primary, Row, Skeleton, Stat, Tabs } from "../../linkedin/_shared/panels";
import { Ask, Warn } from "../../linkedin/_shared/cards";
import { LoadFailed } from "@/components/agent-frame/ui";

type Nums = { impressions: number; clicks: number; cost: number; conversions: number; value: number };
type Campaign = Nums & { id: string; account: string; accountName: string; name: string; status: string; type: string; budget: number | null; bidding: string };
type Data = { state: string; error: string | null; accounts: { id: string; name: string }[]; campaigns: Campaign[]; total: Nums; currency: string };

function useOverview(range: number) {
  const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(`/api/ads/overview?range=${range}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(tx(j.error ?? t("Couldn't read Google Ads"))); else { setErr(""); setD(j); } }).catch(() => setErr(t("Couldn't read Google Ads"))), [range]);
  useEffect(() => { setD(null); void load(); return everyVisible(() => void load(), 15 * 60_000); }, [load]);
  return { d, err, load };
}
/** A panel that can't show its numbers yet: the name once, the one next step top right, then why. */
const Gate = ({ right, children }: { right: ReactNode; children: ReactNode }) => <div className="flex flex-col gap-4"><PanelTitle title={t("Campaigns")} right={right} />{children}</div>;
/** Google's consent page can't open inside a panel: the whole tab goes, and comes back to Connections. */
const connectGoogle = () => { window.top!.location.href = "/api/connections/google-ads/start"; };

/** Campaigns on each platform the company connected: Google Ads, or Meta. */
export function LiveCampaigns() {
  const [p, setP] = useState<"google" | "meta">("google");
  return (
    <div className="flex flex-col gap-3">
      <Tabs items={[["google", "Google Ads"], ["meta", "Meta"]]} value={p} onChange={(v) => setP(v as "google" | "meta")} />
      {p === "google" ? <GoogleCampaigns /> : <MetaCampaigns />}
    </div>
  );
}

type MetaData = { state: string; error?: string; account?: { id: string; name: string | null; currency: string }; total?: { cost: number; clicks: number; impressions: number; conversions: number };
  campaigns?: { id: string; name: string; status: string; objective: string | null; budget: number | null; cost: number; clicks: number; impressions: number; conversions: number }[] };
/** Meta campaigns read live from the company's own ad account: totals for the range, then every campaign. */
function MetaCampaigns() {
  const { openArtifact } = useFrame();
  const [range, setRange] = useState(30); const [d, setD] = useState<MetaData | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(`/api/ads/meta?range=${range}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(tx(j.error ?? t("Couldn't read Meta Ads"))); else { setErr(""); setD(j); } }).catch(() => setErr(t("Couldn't read Meta Ads"))), [range]);
  useEffect(() => { setD(null); void load(); return everyVisible(() => void load(), 15 * 60_000); }, [load]);
  if (!d) return err ? <LoadFailed what={t("your Meta campaigns")} onRetry={() => void load()} /> : <Skeleton rows={4} />;
  if (d.state === "not_connected" || d.state === "pick_account" || d.state === "reconnect")
    return <Gate right={<Primary label={d.state === "pick_account" ? t("Pick the account") : t("Connect Meta")} onClick={() => openArtifact("metaconnect")} />}><Empty agent="ads" title={d.state === "pick_account" ? t("Pick your Meta ad account") : d.state === "reconnect" ? t("Reconnect Meta") : t("Connect Meta")} line={d.state === "reconnect" ? tx(d.error ?? t("Meta signed us out")) : t("Paste a key from your own Meta Business account, then pick the ad account and Page. Ads go up paused.")} /></Gate>;
  const cur = d.account!.currency; const totals = d.total!;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Campaigns")} sub={t("{value1} · read live from Meta", { value1: d.account!.name ?? d.account!.id })} right={<span className="flex flex-wrap gap-1">{RANGES.map(([v, l]) => <Primary key={v} label={tx(l)} variant={range === v ? "secondary" : "ghost"} onClick={() => setRange(v)} />)}</span>} />
      {err && <Warn>{tx(err)}</Warn>}
      <Group>
        <Stat label={t("Cost")} value={money(totals.cost, cur)} />
        <Stat label={t("Clicks")} value={n0(totals.clicks)} sub={t("{value1} CTR", { value1: pct(totals.clicks, totals.impressions) })} />
        <Stat label={t("Conversions")} value={n0(totals.conversions)} />
        <Stat label={t("Cost / conv.")} value={totals.conversions ? money(totals.cost / totals.conversions, cur) : "–"} />
      </Group>
      {!d.campaigns!.length ? <Empty agent="ads" title={t("No campaigns in this account yet")} line={t("Approved creatives upload paused from Creatives › Approved.")} action={<Primary label={t("Open Meta ads")} variant="secondary" onClick={() => openArtifact("meta")} />} />
        : <Group title={tn(d.campaigns!.length, "{count} campaign", "{count} campaigns")}>{d.campaigns!.map((c) => (
          <Row key={c.id} label={c.name} sub={[c.status, c.objective?.replace(/^OUTCOME_/, "").toLowerCase(), c.budget !== null ? `${money(c.budget, cur)}/day` : "", t("{value1} clicks · {value2} CTR", { value1: n0(c.clicks), value2: pct(c.clicks, c.impressions) })].filter(Boolean).join(" · ")}
            value={<span title={c.conversions ? t("{value1} per conversion", { value1: money(c.cost / c.conversions, cur) }) : t("No conversions")}>{t("{value1} · {value2} conv.", { value1: money(c.cost, cur), value2: n0(c.conversions) })}</span>} />
        ))}</Group>}
    </div>
  );
}

/** Google Ads campaigns, as Google Ads' own campaigns table: the totals for the range, then every campaign. */
function GoogleCampaigns() {
  const { openArtifact } = useFrame();
  const [range, setRange] = useState(30); const { d, err, load } = useOverview(range);
  if (!d) return err ? <LoadFailed what={t("your Google Ads campaigns")} onRetry={() => void load()} /> : <Skeleton rows={4} />;
  if (d.state === "not_connected") return <Gate right={<span className="flex flex-wrap gap-2"><Primary label={t("Plan keywords first")} variant="secondary" onClick={() => openArtifact("planner")} /><Primary label={t("Connect Google Ads")} onClick={connectGoogle} /></span>}><Empty agent="ads" title={t("Connect Google Ads")} line={t("See every campaign with its numbers. We only read; campaigns you build here go up paused.")} /></Gate>;
  if (d.state === "reconnect") return <Gate right={<Primary label={t("Reconnect Google Ads")} onClick={connectGoogle} />}><Empty agent="ads" title={t("Reconnect Google Ads")} line={tx(d.error ?? t("Google signed us out"))} /></Gate>;
  if (d.state === "pick_accounts") return <Gate right={<Primary label={t("Pick accounts")} onClick={() => openArtifact("accounts")} />}><Empty agent="ads" title={t("Pick your Google Ads accounts")} line={t("Signed in. Pick which accounts to read.")} /></Gate>;
  const cur = d.currency || "USD"; const totals = d.total;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Campaigns")} sub={t("{value1} · read live from Google Ads", { value1: d.accounts.map((a) => a.name).join(", ") })}
        right={<span className="flex flex-wrap gap-1">{RANGES.map(([v, l]) => <Primary key={v} label={tx(l)} variant={range === v ? "secondary" : "ghost"} onClick={() => setRange(v)} />)}<Primary label={t("Plan new keywords")} onClick={() => openArtifact("planner")} /></span>} />
      {err && <Warn>{tx(err)}</Warn>}
      <Group>
        <Stat label={t("Cost")} value={money(totals.cost, cur)} />
        <Stat label={t("Clicks")} value={n0(totals.clicks)} sub={t("{value1} CTR", { value1: pct(totals.clicks, totals.impressions) })} />
        <Stat label={t("Conversions")} value={n0(totals.conversions)} />
        <Stat label={t("Cost / conv.")} value={totals.conversions ? money(totals.cost / totals.conversions, cur) : "–"} />
      </Group>
      {!d.campaigns.length ? <Empty agent="ads" title={t("No campaigns in this account yet")} line={t("Build them from what your competitors bid on.")} />
        : <Group title={tn(d.campaigns.length, "{count} campaign", "{count} campaigns")}>{d.campaigns.map((c) => (
          <Row key={`${c.account}:${c.id}`} label={c.name}
            sub={[c.status, c.type, c.budget !== null ? `${money(c.budget, cur)}/day` : "", t("{value1} clicks · {value2} CTR", { value1: n0(c.clicks), value2: pct(c.clicks, c.impressions) }), d.accounts.length > 1 ? c.accountName : ""].filter(Boolean).join(" · ")}
            value={<span title={c.conversions ? t("{value1} per conversion", { value1: money(c.cost / c.conversions, cur) }) : t("No conversions")}>{t("{value1} · {value2} conv.", { value1: money(c.cost, cur), value2: n0(c.conversions) })}</span>}
            onClick={() => openArtifact(`campaign:${c.account}/${c.id}/${range}`)} />
        ))}</Group>}
    </div>
  );
}

/** The chat's card for a first job, from the company's own Google Ads connection. */
export function AdsCard({ job }: { job: string }) {
  const { d } = useOverview(30);
  if (job === "keywords" || job === "ads" || job === "create" || job === "brand") {
    const line = job === "keywords" ? t("From what your competitors bid on: their keywords, volumes and fit, grouped into campaigns and ad groups. You see the price before it's built.")
      : job === "brand" ? t("Add your brand name as its own ad group in the keyword plan; ads go up paused.")
      : job === "ads" ? t("In the keyword plan: your AI writes ads for every ad group, and a page for each.")
      : t("In the keyword plan: check with Google, then create everything paused. Budget and start are your decisions.");
    return <Ask title={job === "keywords" ? t("Plan Google Ads keywords") : job === "brand" ? t("Protect your brand name") : job === "ads" ? t("Ads and pages for your plan") : t("Create paused campaigns")} line={tx(line)} primary={{ label: t("Open the keyword plan"), open: "planner" }} />;
  }
  if (job === "metaconnect" || job === "meta") return <Ask title={job === "meta" ? t("Put approved ads on Meta") : t("Connect Meta")} line={job === "meta" ? t("Approved creatives upload paused from Creatives › Approved; you turn them on with a daily budget.") : t("Paste a key from your own Meta Business account, then pick the ad account, Page and Pixel.")} primary={{ label: t("Connect Meta"), open: "metaconnect" }} secondary={job === "meta" ? { label: t("Open Meta ads"), open: "meta" } : undefined} />;
  if (job === "metaresults" || job === "buyer") return <Ask title={job === "buyer" ? t("Media buyer") : t("Meta results")} line={t("Spend, leads and cost per lead for the ads you uploaded, each change with Undo, and what won.")} primary={{ label: t("Open Meta ads"), open: "meta" }} />;
  if (!d) return null;
  if (d.state === "not_connected" || d.state === "reconnect") return <Ask title={d.state === "reconnect" ? t("Reconnect Google Ads") : t("Connect Google Ads")} line={t("Read-only until you create campaigns. Campaigns go up paused.")} secondary={{ label: t("Plan keywords first"), open: "planner" }}><div><Primary label={d.state === "reconnect" ? t("Reconnect Google Ads") : t("Connect Google Ads")} onClick={connectGoogle} /></div></Ask>;
  if (d.state === "pick_accounts") return <Ask title={t("Pick your Google Ads accounts")} line={t("Signed in. Pick which accounts to read.")} primary={{ label: t("Pick accounts"), open: "accounts" }} />;
  return <Ask title={tn(d.campaigns.length, "{count} Google Ads campaign", "{count} Google Ads campaigns")} line={t("Last 30 days: {value1} spent · {value2} clicks · {value3} conversions.", { value1: money(d.total.cost, d.currency), value2: n0(d.total.clicks), value3: n0(d.total.conversions) })} primary={{ label: t("Open campaigns"), open: "campaigns" }} secondary={{ label: t("Plan new keywords"), open: "planner" }} />;
}
