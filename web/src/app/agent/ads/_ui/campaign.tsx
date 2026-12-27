"use client";
import { t, tx } from "@/lib/i18n";

// One ad campaign as a thing's page: every section as a tab and an Overview at a glance under BoardUI
// section headers ("View all ›"). Google: Overview · Ad groups · Keywords · Search terms · Ads · Changes. Meta (one ad
// set): Overview · Ad sets · Ads · Results. Every total adds up to the numbers on the campaign's card.
import { ClayTable, Loaded, ThingLine, ThingPage, ThingSection, ToolLogoMark, useThing, type TableSpec } from "@/components/agent-ui/kit";
import type { AdsGoogleCampaignThing, AdsMetaSetThing } from "@/contracts/ads";
import { col, table } from "../../linkedin/_shared/patterns";
import { num, pct, usd } from "./format";

const box = (s: TableSpec) => <ClayTable spec={{ ...s, fit: true, phoneKeep: false }} />;
const grid = (children: React.ReactNode) => <div className="@container"><div className="grid grid-cols-1 gap-x-3 gap-y-4 @2xl:grid-cols-2">{children}</div></div>;

export function GoogleCampaignThing({ id }: { id: string }) {
  return <Loaded q={useThing("ads.campaign", id)}>{(d) => <GoogleCampaignBody d={d} />}</Loaded>;
}
function GoogleCampaignBody({ d }: { d: AdsGoogleCampaignThing }) {
  const { campaign: c, changes, goodTerms, badTerms } = d.summary;
  const p = { groups: d.summary.groups, kws: d.summary.keywords, terms: d.summary.terms, ads: d.summary.ads };
  const bestKw = [...p.kws].sort((a, b) => b.conv - a.conv || b.clicks - a.clicks);
  const groups = table(t("Ad groups"), ["ad group", "ad groups"], [col("name", t("Ad group"), "text", 240), col("status", t("Status"), "pick", 100), col("clicks", t("Clicks"), "number", 90, true), col("cost", t("Cost"), "number", 110, true), col("conv", t("Conv."), "number", 80, true)],
    p.groups.map((a) => ({ name: a.name, status: a.status, clicks: a.clicks, cost: usd(a.cost), conv: a.conv })));
  const kws = table(t("Keywords"), ["keyword", "keywords"], [col("kw", t("Keyword"), "text", 280), col("match", t("Match type"), "pick", 110), col("qs", t("Quality Score"), "number", 110, true), col("clicks", t("Clicks"), "number", 90, true), col("cpc", t("Avg. CPC"), "number", 100, true), col("conv", t("Conv."), "number", 80, true)],
    p.kws.map((k) => ({ kw: k.kw, match: k.match, qs: `${k.qs}/10`, clicks: k.clicks, cpc: usd(k.cpc), conv: k.conv })));
  const terms = table(t("Search terms"), ["search term", "search terms"], [col("term", t("What people searched"), "text", 320), col("clicks", t("Clicks"), "number", 90, true), col("cost", t("Cost"), "number", 100, true), col("conv", t("Conv."), "number", 80, true), col("kind", t("Suggest"), "pick", 140)],
    p.terms.map((t) => ({ term: t.term, clicks: t.clicks, cost: usd(t.cost), conv: t.conv, kind: t.kind === "good" ? "Add as keyword" : "Add as negative" })));
  const ads = table(t("Ads"), ["ad", "ads"], [col("h", t("Headline"), "text", 280), col("d", t("Description"), "text", 380), col("status", t("Status"), "pick", 100)], p.ads.map(([h, d]) => ({ h, d, status: c.status === "Enabled" ? "Eligible" : "Paused" })));
  const chg = table(t("Changes"), ["change", "changes"], [col("t", t("Change"), "text", 340), col("when", t("When"), "date", 90)], changes.map((x) => ({ t: x.t, when: x.when })));
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("Ad groups")} count={`${p.groups.length} · ${num(c.clicks)} clicks · ${usd(c.cost)}`} onAll={() => to("groups")}>
      {p.groups.slice(0, 3).map((g) => <ThingLine key={g.name} value={`${g.clicks} clicks · ${g.conv} conv.`}>{g.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Keywords")} count={`${p.kws.length} · ${c.conv} conv. · ${c.conv ? usd(c.cost / c.conv) : "—"} each`} onAll={() => to("kw")}>
      {bestKw.slice(0, 3).map((k) => <ThingLine key={k.kw} value={`${k.conv} conv. · QS ${k.qs}/10`}>{k.kw}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Search terms")} count={p.terms.length ? `${goodTerms} to add as keywords · ${badTerms} as negatives` : "show up after the campaign runs a day"} onAll={() => to("terms")}>
      {p.terms.slice(0, 2).map((t) => <ThingLine key={t.term} value={t.kind === "good" ? "add as keyword" : "add as negative"}>{t.term}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Ads")} count={`${p.ads.length} · CTR ${pct(c.clicks, c.impr)}`} onAll={() => to("ads")}>
      {p.ads.slice(0, 2).map(([h]) => <ThingLine key={h} value={c.status === "Enabled" ? "eligible" : "paused"}>{h}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Changes")} count={changes.length ? `latest ${changes[0]!.when}` : "none this month"} onAll={() => to("changes")}>
      {changes.slice(0, 2).map((x) => <ThingLine key={tx(x.t)} value={x.when}>{tx(x.t)}</ThingLine>)}
    </ThingSection>
  </>);
  return (
    <ThingPage title={c.name} sub={t("Google Ads · {status} · {value1}/day · {value2} last 30 days · {conv} conv.", { status: c.status, value1: usd(c.budget, 0), value2: usd(c.cost), conv: c.conv })} mark={<ToolLogoMark name="Google Ads" size={36} />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "groups", label: t("Ad groups"), content: box(groups) },
        { id: "kw", label: t("Keywords"), content: box(kws) },
        { id: "terms", label: t("Search terms"), content: p.terms.length ? box(terms) : <p className="rounded-xl bg-background-primary-default px-3 py-3 text-[14px] leading-5 text-text-secondary ring-1 ring-inset ring-black/5">{t("Search terms show up after the campaign runs a day.")}</p> },
        { id: "ads", label: t("Ads"), content: box(ads) },
        { id: "changes", label: t("Changes"), content: box(chg) },
      ]} />
  );
}

export function MetaSetThing({ id }: { id: string }) {
  return <Loaded q={useThing("ads.metaSet", id)}>{(d) => <MetaSetBody d={d} />}</Loaded>;
}
function MetaSetBody({ d }: { d: AdsMetaSetThing }) {
  const { name, ads, spend, leads, daily, sets, weeks, changes, shareOfSpend, activeCount } = d.summary;
  const best = [...ads].sort((a, b) => a.spend / Math.max(1, a.leads) - b.spend / Math.max(1, b.leads));
  const setT = table(t("Ad sets"), ["ad set", "ad sets"], [col("s", t("Ad set"), "text", 220), col("ads", t("Ads"), "number", 70, true), col("sp", t("Spend"), "number", 100, true), col("l", t("Leads"), "number", 80, true), col("each", t("Per lead"), "number", 100, true)],
    sets.map((x) => ({ s: x.s === name ? `${x.s} (this one)` : x.s, ads: x.ads, sp: usd(x.sp, 0), l: x.l, each: usd(x.sp / Math.max(1, x.l)) })));
  const adT = table(t("Ads"), ["ad", "ads"], [col("name", t("Ad"), "text", 240), col("status", t("Status"), "pick", 90), col("budget", t("Budget a day"), "number", 110, true), col("spend", t("Spend"), "number", 90, true), col("leads", t("Leads"), "number", 80, true), col("each", t("Per lead"), "number", 100, true)],
    ads.map((a) => ({ name: a.name, status: a.status, budget: usd(a.budget, 0), spend: usd(a.spend, 0), leads: a.leads, each: usd(a.spend / Math.max(1, a.leads)) })));
  const resT = table(t("Results"), ["week", "weeks"], [col("w", t("Week of"), "date", 100), col("spend", t("Spend"), "number", 100, true), col("leads", t("Leads"), "number", 80, true), col("each", t("Per lead"), "number", 100, true)],
    weeks.map((w) => ({ w: w.w, spend: usd(w.spend, 0), leads: w.leads, each: usd(w.spend / Math.max(1, w.leads)) })));
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("Ads")} count={`${activeCount} of ${ads.length} running · ${usd(daily, 0)}/day`} onAll={() => to("ads")}>
      {best.slice(0, 3).map((a) => <ThingLine key={a.name} value={`${a.leads} leads · ${usd(a.spend / Math.max(1, a.leads))} each`}>{a.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Results")} count={`${usd(spend, 0)} · ${leads} leads · ${usd(spend / Math.max(1, leads))} each`} onAll={() => to("results")}>
      {weeks.slice(-2).reverse().map((w) => <ThingLine key={w.w} value={`${usd(w.spend, 0)} · ${w.leads} leads`}>{t("Week of {value1}", { value1: w.w })}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Ad sets")} count={`${sets.length} · this one is ${shareOfSpend}% of spend`} onAll={() => to("sets")}>
      {sets.map((x) => <ThingLine key={tx(x.s)} value={`${usd(x.sp, 0)} · ${x.l} leads`}>{tx(x.s)}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Changes")} count={changes.length ? `latest ${changes[0]!.when.split(" ")[0]}` : "none this month"}>
      {changes.slice(0, 2).map((c) => <ThingLine key={c.t} value={c.st === "Failed" ? "failed" : c.by}>{c.t}</ThingLine>)}
    </ThingSection>
  </>);
  return (
    <ThingPage title={name} sub={t("Meta · {activeCount} of {length} ads running · {value1}/day · {value2} last 4 weeks · {leads} leads", { activeCount, length: ads.length, value1: usd(daily, 0), value2: usd(spend, 0), leads })} mark={<ToolLogoMark name="Meta" size={36} />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "sets", label: t("Ad sets"), content: box(setT) },
        { id: "ads", label: t("Ads"), content: box(adT) },
        { id: "results", label: t("Results"), content: box(resT) },
      ]} />
  );
}
