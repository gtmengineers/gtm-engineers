"use client";
import { tx, t } from "@/lib/i18n";

// Ads › Protect my brand name for a real company. Who bids on your name, from competitors' Google
// keywords (competitor research, already read) and a Google search for your name (weekly once you run the first, about
// $0.01, every source tried shown with its cost); your own brand campaign if Google Ads has one; then a brand keyword plan
// in the keyword planner: ads by your AI, created in Google Ads paused. Nothing here starts spending (pipeline/ads/brand.ts).
import { useCallback, useEffect, useState } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { everyVisible } from "@/lib/poll";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Warn } from "../../linkedin/_shared/cards";
import { useCompanyProfile } from "@/components/agent-frame/suggest";

type SeenAd = { domain: string; title: string; link: string };
type Data = {
  brand: string; site: string; competitors: string[]; paidRead: boolean;
  bidders: { domain: string; keywords: { keyword: string; cpc: number | null; cost: number | null }[] }[];
  last: { at: string; query: string; ads: SeenAd[]; tried: { source: string; ok: boolean; usd: number; note?: string }[]; usd: number } | null;
  history: { at: string; n: number }[]; weekly: string | null;
  gads: { state: string; brandCampaigns: string[] };
};
const day = (iso: string) => new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" });
const usd = (n: number) => (n < 0.01 ? t("under $0.01") : `$${n.toFixed(2)}`);
const connectGoogle = () => { window.top!.location.href = "/api/connections/google-ads/start"; };

async function post<T>(body: unknown): Promise<T> {
  const r = await fetch("/api/ads/brand", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}

export function LiveBrand() {
  const { openArtifact } = useFrame();
  const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState(""); const [note, setNote] = useState("");
  const load = useCallback(() => fetch("/api/ads/brand", { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(tx(j.error ?? t("Couldn't load"))); else { setErr(""); setD(j); } }).catch(() => setErr(t("Couldn't load"))), []);
  useEffect(() => { void load(); return everyVisible(() => void load(), 5 * 60_000); }, [load]);
  const run = async (what: string, f: () => Promise<unknown>) => { setBusy(what); setErr(""); setNote(""); try { await f(); } catch (e) { setErr((e as Error).message); } finally { setBusy(""); } };
  const known = useCompanyProfile();
  if (!d) return err ? <LoadFailed what={t("your brand name check")} onRetry={() => void load()} /> : <Skeleton rows={4} />;
  if (!d.brand && known.name) d.brand = known.name;
  if (!d.brand) return <div className="flex flex-col gap-4"><PanelTitle title={t("Protect my brand name")} right={<Primary label={t("Set up Search")} href="/agent?settings=setup" />} /><Empty agent="ads" title={t("Add your company name first")} line={t("We search Google for your name to see who bids on it.")} /></div>;
  const seen = d.last?.ads ?? [];
  const anyone = d.bidders.length > 0 || seen.length > 0;
  const check = <Primary busy={busy === "check"} label={busy === "check" ? t("Searching Google…") : d.last ? t("Check again now") : t("Check who bids on “{brand}”", { brand: d.brand })} price="under 1¢" variant={d.last ? "secondary" : "primary"} disabled={!!busy}
    onClick={() => run("check", async () => { await post({ action: "check", brand: d.brand }); await load(); })} />;
  // One blue: checking comes first; once checked, building the brand campaign is the main step.
  const build = <Primary busy={busy === "plan"} label={busy === "plan" ? t("Starting the plan…") : t("Build the brand campaign")} price="$0.17" variant={d.last ? "primary" : "secondary"} disabled={!!busy}
    title={t("Your name, its reviews, pricing and demo searches{value1}. Budget and start stay yours: it goes up paused.", { value1: anyone ? ", and “vs” each company bidding on it" : "" })}
    onClick={() => run("plan", async () => { await post({ action: "plan", brand: d.brand }); setNote("Brand keyword plan started. It opens in the keyword planner: group, your AI writes the ads, create in Google Ads paused."); openArtifact("planner"); })} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Protect my brand name")} sub={t("Who bids on “{brand}” in Google, and a brand campaign that goes up paused", { brand: d.brand })} right={<span className="flex flex-wrap gap-2">{check}{build}</span>} />
      {err && <Warn>{tx(err)}</Warn>}
      {note && <Done>{note}</Done>}

      <Group title={t("On a Google search for your name")}>
        {!d.last ? <Row label={t("Not checked yet")} sub={t("One search for your name shows whose ads sit above you. Then weekly, Mondays.")} />
          : seen.length ? seen.map((a) => <Row key={a.domain} label={a.domain} sub={a.title || t("An ad above your results")} />)
          : <Row label={t("No ads on your name")} sub={t("Searched {value1}", { value1: day(d.last.at) })} />}
        {d.last && <Row label={<span className="text-body-2-regular text-text-tertiary">{t("Searched")} {day(d.last.at)} · {d.last.tried.map((localText) => `${localText.source} ${localText.ok ? usd(localText.usd) : t("({value1}, not charged)", { value1: localText.note ?? "failed" })}`).join(" · ")}{d.weekly ? t(" · next {value1}", { value1: day(d.weekly) }) : ""}</span>} />}
      </Group>

      <Group title={t("Competitors paying for your name")}>
        {!d.competitors.length ? <Row label={t("No competitors yet")} sub={t("Add them in Settings › Company profile › Competitors")} />
          : !d.paidRead ? <Row label={t("Their Google keywords aren't read yet")} sub={t("Competitor research reads what each one pays for, at cost.")} value={<Primary label={t("Open competitor research")} variant="ghost" href="/agent/search?open=changes" />} />
          : d.bidders.length ? d.bidders.map((b) => <Row key={b.domain} label={b.domain} sub={b.keywords.slice(0, 4).map((k) => `${k.keyword}${k.cpc ? t(" · ${value1} a click", { value1: k.cpc.toFixed(2) }) : ""}`).join(" · ")} />)
          : <Row label={t("None of {value1} pays for “{brand}”", { value1: d.competitors.length, brand: d.brand })} sub={t("From their Google keywords this month")} />}
      </Group>

      <Group title={t("Your brand campaign")}>
        {d.gads.state === "not_connected" ? <Row label={t("Google Ads isn't connected")} sub={t("Connect it to see your campaigns and create the brand campaign there, paused.")} value={<Primary label={t("Connect Google Ads")} variant="secondary" onClick={connectGoogle} />} />
          : d.gads.state !== "ready" ? <Row label={t("Google Ads needs a look")} sub={t("Sign in again or pick your accounts.")} value={<Primary label={t("Open Google Ads")} variant="secondary" onClick={() => openArtifact("accounts")} />} />
          : d.gads.brandCampaigns.length ? d.gads.brandCampaigns.map((c) => <Row key={c} label={c} />)
          : <Row label={t("No brand campaign")} value={anyone ? <Status size="sm" tone="neutral">{t("Competitors show on your name")}</Status> : undefined} />}
      </Group>

    </div>
  );
}
