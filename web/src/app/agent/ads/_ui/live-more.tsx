"use client";
import { t, tx, msg, tn } from "@/lib/i18n";

// Ads panels on a real company, in LinkedIn's panel pattern. Same routes
// as the old screens: Google Ads accounts (app/ads/page.tsx + connections/google-ads-accounts.tsx: GET/POST
// /api/connections/google-ads, state from /api/ads/overview), Meta ads (connections/meta-publish.tsx part "work": the
// media buyer, CRM results, every change with Undo, what won; GET/POST /api/meta) and one Google Ads campaign
// (app/ads/campaigns/…: GET /api/ads/campaign, read-only).
import { useCallback, useEffect, useState } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { everyVisible } from "@/lib/poll";
import { money, n0, pct, RANGES } from "@/lib/ads-format";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, Tabs, Toggle } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Warn } from "../../linkedin/_shared/cards";

const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
/** Google's consent page can't open inside a panel: the whole tab goes, and comes back to Connections. */
const connectGoogle = () => { window.top!.location.href = "/api/connections/google-ads/start"; };
const fmtId = (id: string) => id.replace(/^(\d{3})(\d{3})(\d{4})$/, "$1-$2-$3");

async function getJson<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}

/* ================================================================ Google Ads accounts */

type GAccount = { id: string; name: string; via: string; manager: boolean; currency: string; test: boolean };
type GData = { state: string; picked: GAccount[]; accounts?: GAccount[]; error: string | null };

export function LiveAdsAccounts() {
  const { openArtifact } = useFrame();
  const [ov, setOv] = useState<{ state: string; error: string | null } | null>(null);
  const [d, setD] = useState<GData | null>(null); const [err, setErr] = useState("");
  const [sel, setSel] = useState<Set<string>>(new Set()); const [edit, setEdit] = useState(false); const [busy, setBusy] = useState(false); const [note, setNote] = useState("");
  const load = useCallback(() => {
    setErr("");
    getJson<{ state: string; error: string | null }>("/api/ads/overview?range=30").then(setOv).catch((e) => setErr((e as Error).message));
    getJson<GData>("/api/connections/google-ads").then((j) => { setD(j); setSel(new Set(j.picked.map((a) => a.id))); if (j.state === "pick_accounts") setEdit(true); })
      .catch(() => setErr(t("Couldn't load your ad accounts")));
  }, []);
  useEffect(load, [load]);

  if (!ov || !d) return err ? <LoadFailed what={t("your Google Ads accounts")} onRetry={load} /> : <Skeleton rows={3} />;

  if (ov.state === "not_connected" || ov.state === "reconnect") {
    const re = ov.state === "reconnect";
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Google Ads accounts")} sub={t("We only read · campaigns you build go up paused")} />
        <Group><Row label="Google Ads" sub={re ? tx(ov.error ?? t("Google signed us out")) : t("Not connected")} value={<Primary label={re ? t("Reconnect Google Ads") : t("Connect Google Ads")} onClick={connectGoogle} />} /></Group>
      </div>
    );
  }

  const all = d.accounts ?? [];
  const ads = all.filter((a) => !a.manager);
  const managers = new Map(all.filter((a) => a.manager).map((a) => [a.id, a.name]));
  const save = async () => {
    setBusy(true); setErr(""); setNote("");
    try { await getJson("/api/connections/google-ads", { accounts: [...sel] }); setEdit(false); setNote(t("Saved · numbers from these accounts start loading")); load(); }
    catch (e) { setErr((e as Error).message); }
    setBusy(false);
  };
  const subOf = (a: GAccount) => [fmtId(a.id), a.currency, a.via !== a.id && managers.get(a.via) ? t("under {value1}", { value1: managers.get(a.via) }) : "", a.test ? t("Test") : ""].filter(Boolean).join(" · ");

  if (!edit) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Google Ads accounts")} sub={t("Read live · we never change ads here")} right={<Primary label={t("Open campaigns")} onClick={() => openArtifact("campaigns")} />} />
      {err && <Warn>{tx(err)}</Warn>}
      {note && <Done>{note}</Done>}
      <Group title={t("Reading · {value1}", { value1: d.picked.length })} action={<Primary label={t("Change accounts")} variant="ghost" onClick={() => setEdit(true)} />}>
        {d.picked.length ? d.picked.map((a) => <Row key={a.id} label={a.name} sub={subOf(a)} />) : <Row label={t("No accounts picked yet")} />}
      </Group>
    </div>
  );

  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Google Ads accounts")} sub={t("Pick the accounts we read")}
        right={ads.length ? <Primary busy={!!busy} label={busy ? t("Saving…") : sel.size > 1 ? t("Read {size} accounts", { size: sel.size }) : t("Read this account")} disabled={busy || !sel.size} onClick={() => void save()} /> : undefined} />
      {(err || d.error) && <Warn>{tx(err) || (d.error ? (d.error ? (d.error ? (d.error ? tx(d.error) : d.error) : d.error) : d.error) : d.error)}</Warn>}
      {ads.length ? (
        <Group action={d.picked.length ? <Primary label={t("Cancel")} variant="ghost" disabled={busy} onClick={() => { setEdit(false); setSel(new Set(d.picked.map((a) => a.id))); }} /> : undefined}>
          {ads.map((a) => <Row key={a.id} label={a.name} sub={<span title={a.test ? t("A Google Ads test account: no real ads or spend") : undefined}>{subOf(a)}</span>}
            value={<Toggle label={t("Read {name}", { name: a.name })} on={sel.has(a.id)} onChange={(v) => setSel((s) => { const n = new Set(s); if (v) n.add(a.id); else n.delete(a.id); return n; })} />} />)}
        </Group>
      ) : <Group><Row label={t("No ad accounts on this Google login")} sub={t("Sign in with the login that runs your ads")} value={<Primary label={t("Connect Google Ads")} variant="secondary" onClick={connectGoogle} />} /></Group>}
    </div>
  );
}

/* ================================================================ Meta ads */

type W = { id: string; kind: string; payload: any; status: string; result: any; error: string | null; requested_by: string; via: string; decided_by: string | null; created_at: string }; // eslint-disable-line @typescript-eslint/no-explicit-any
type Rules = { enabled: boolean; target_cpl_usd: number | null; pause_after_x: number; pause_cpl_x: number; min_spend_usd: number; raise_min_leads: number; raise_pct: number; auto_pause: boolean };
type WRow = { ad_id: string; headline: string | null; spend: number; leads: number; cpl: number | null };
type Week = { week: string; ads: number; spend: number; leads: number; cpl: number | null; best: WRow | null; worst: WRow | null };
type V = {
  connected: boolean; status?: string; writes: W[]; admin: boolean; canDecide: boolean; rules?: Rules; error?: string;
  capi?: { enabled: boolean; map: Record<string, string>; pixel: { id: string; name: string | null } | null } | null;
  conversions?: { event_name: string; status: string; sent_at: string }[]; won?: Week[];
};
const ago = (iso: string) => { const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? t("just now") : m < 60 ? t("{m} min ago", { m }) : m < 1440 ? t("{value1} h ago", { value1: Math.round(m / 60) }) : t("{value1} d ago", { value1: Math.round(m / 1440) }); };
const usd = (x: number) => `$${x >= 100 ? Math.round(x) : x.toFixed(2).replace(/\.00$/, "")}`;
const what = (w: W) => w.kind === "upload_paused_ad" ? t("Upload “{value1}” paused", { value1: w.payload?.name ?? w.payload?.headline ?? "ad" })
  : w.kind === "set_status" ? t("{value1} ad {value2}", { value1: w.payload?.status === "ACTIVE" ? "Turn on" : "Pause", value2: w.payload?.adId })
  : w.kind === "set_budget" ? t("Set {value1} to {value2} a day", { value1: w.payload?.name ? `“${w.payload.name}”` : `ad set ${w.payload?.adSetId}`, value2: usd(Number(w.payload?.dailyBudgetUsd)) }) : w.kind;
const approveLabel = (w: W) => w.kind === "set_budget" ? t("Raise budget") : w.kind === "set_status" && w.payload?.status === "PAUSED" ? t("Pause ad") : w.kind === "upload_paused_ad" ? t("Upload paused") : t("Turn on ad");
const STAGES: Record<string, string> = { marketingqualifiedlead: "MQL", salesqualifiedlead: "SQL", opportunity: msg("Opportunity"), customer: msg("Customer") };
const STATE: Record<string, string> = { needs_approval: msg("Waiting on you"), queued: msg("Queued"), running: msg("Running"), done: msg("Done"), failed: msg("Failed"), declined: msg("Declined"), unknown: msg("Check first") };
const BUYER_HOVER = msg("Every hour after the ad numbers come in, it checks the ads you uploaded. Pauses an ad that spent 2× your target with no lead, or whose cost per lead is 2× target. Suggests 20% more budget for an ad set under target with 5+ leads, never above your daily cap. Budget raises always wait for you; every change can be undone.");
const CAPI_HOVER = msg("When a HubSpot contact becomes one of these stages, Meta gets the event for your Pixel with the email hashed, so it can find more people like your real buyers. Each contact and stage is sent once.");

export function LiveMetaAds() {
  const { openArtifact } = useFrame();
  const [v, setV] = useState<V | null>(null); const [rules, setRules] = useState<Rules | null>(null);
  const [err, setErr] = useState(""); const [note, setNote] = useState(""); const [busy, setBusy] = useState(false);
  const load = useCallback(() => {
    fetch("/api/meta?options=1", { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j && !j.error) { setV(j); if (j.rules) setRules(j.rules); setErr(""); } else setErr(tx(j?.error) ?? t("Couldn't load Meta")); })
      .catch(() => setErr(t("Couldn't load Meta")));
  }, []);
  useEffect(() => { load(); return everyVisible(load, 5 * 60_000); }, [load]);
  const post = async (body: object): Promise<{ ok: boolean; j: any }> => { // eslint-disable-line @typescript-eslint/no-explicit-any
    setBusy(true); setErr(""); setNote("");
    const r = await fetch("/api/meta", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy(false);
    if (!r?.ok) setErr(tx(j.error ?? t("Couldn't save · try again")));
    return { ok: !!r?.ok, j };
  };

  if (!v) return err ? <LoadFailed what="Meta" onRetry={load} /> : <Skeleton rows={4} />;
  if (!(v.connected && v.status === "ok")) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Meta ads")} sub={t("Ads you upload from Approved creatives, with the media buyer")} />
      <Group><Row label={t("Meta Ads")} sub={v.status === "choose" ? t("Key checked · pick the ad account and Page") : v.status === "failing" ? t("Needs a new key") : t("Your own Meta key · ads go up paused")}
        value={<Primary label={v.status === "choose" ? t("Pick the account") : t("Connect Meta")} onClick={() => openArtifact("metaconnect")} />} /></Group>
    </div>
  );

  const checkNow = async () => { const r = await post({ action: "buyer_run" }); if (r.ok) { const n = r.j.suggested?.length ?? 0; setNote(n ? tn(n, "{count} suggestion in Changes", "{count} suggestions in Changes") : t("Nothing to change right now")); load(); } };
  const saveRules = async () => { if (!rules) return; const r = await post({ action: "rules", rules }); if (r.ok) { setNote(t("Rules saved")); load(); } };
  const rulesChanged = !!rules && !!v.rules && JSON.stringify(rules) !== JSON.stringify(v.rules);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Meta ads")} sub={t("Every change with Undo · what won")}
        right={v.admin && v.rules?.enabled ? <Primary busy={!!busy} label={busy ? t("Checking…") : t("Check ads now")} disabled={busy} onClick={() => void checkNow()} /> : undefined} />
      {err && <Warn>{tx(err)}</Warn>}
      {note && <Done>{note}</Done>}

      {rules && (
        <Group title={<span title={BUYER_HOVER}>{t("Media buyer")}</span>} action={v.admin && rulesChanged ? <Primary label={t("Save rules")} variant="secondary" disabled={busy} onClick={() => void saveRules()} /> : undefined}>
          <Row label={t("On")} sub={<span title={BUYER_HOVER}>{t("Checks your uploaded ads every hour")}</span>} value={<Toggle label={t("Media buyer on")} on={rules.enabled} disabled={!v.admin} onChange={(x) => setRules({ ...rules, enabled: x })} />} />
          <Row label={<span title={t("What a lead is worth to you")}>{t("Target cost per lead")}</span>} value={<span className="flex items-center gap-1 text-body-2-regular text-text-secondary">$<input aria-label={t("Target cost per lead")} inputMode="decimal" className={cx(input, "w-24")} disabled={!v.admin} value={rules.target_cpl_usd ?? ""} placeholder="80"
            onChange={(e) => { const x = e.target.value.replace(/[^\d.]/g, ""); setRules({ ...rules, target_cpl_usd: x ? Number(x) : null }); }} /></span>} />
          <Row label={t("Pause losers without asking")} sub={t("Off: pauses wait for you too")} value={<Toggle label={t("Pause losers without asking")} on={rules.auto_pause} disabled={!v.admin} onChange={(x) => setRules({ ...rules, auto_pause: x })} />} />
        </Group>
      )}

      {v.capi && (
        <Group title={<span title={CAPI_HOVER}>{t("CRM results to Meta")}</span>}>
          <Row label={t("Send stages to Meta")} sub={v.capi.pixel ? Object.entries(v.capi.map).map(([k, e]) => `${STAGES[k] ?? k} → ${e}`).join(" · ") : t("Pick a Pixel first")}
            value={<Toggle label={t("Send CRM results to Meta")} on={v.capi.enabled} disabled={!v.admin || busy || !v.capi.pixel} onChange={async (x) => { if ((await post({ action: "capi", enabled: x })).ok) load(); }} />} />
          {(v.conversions?.length ?? 0) > 0 && <Row label={t("Last sent")} sub={v.conversions!.some((c) => c.status === "failed") ? t("Some failed") : undefined}
            value={<span title={v.conversions!.map((c) => `${c.event_name} · ${c.status} · ${ago(c.sent_at)}`).join("\n")}>{ago(v.conversions![0]!.sent_at)}</span>} />}
        </Group>
      )}

      <Group title={t("Changes{value1}", { value1: v.writes.length ? ` · ${v.writes.length}` : "" })}>
        {!v.writes.length ? <Row label={t("No changes yet")} sub={t("Upload an approved creative from Creatives and it shows here")} />
          : v.writes.map((w) => {
            const reason = w.payload?.reason && w.payload.reason !== "Undo" ? w.payload.reason : "";
            const canUndo = w.status === "done" && v.canDecide && (w.kind === "set_budget" ? w.result?.prev_usd != null : w.kind === "set_status") && w.payload?.reason !== "Undo";
            return <Row key={w.id} label={<>{what(w)}{w.result?.ad_id && w.kind === "upload_paused_ad" ? <span className="text-text-tertiary">{t("· ad {value1}", { value1: w.result.ad_id })}</span> : null}</>}
              sub={<>{reason && <span title={t("Why the media buyer suggested it")}>{reason} · </span>}{w.requested_by} · {ago(w.created_at)}{w.error ? ` · ${w.error}` : ""}</>}
              value={w.status === "needs_approval" && v.canDecide
                ? <span className="flex gap-1"><Primary label={t("Decline")} variant="ghost" disabled={busy} onClick={async () => { if ((await post({ action: "decide", id: w.id, approve: false })).ok) load(); }} /><Primary label={approveLabel(w)} variant="secondary" disabled={busy} onClick={async () => { if ((await post({ action: "decide", id: w.id, approve: true })).ok) load(); }} /></span>
                : <span className="flex items-center gap-2"><span className={w.status === "failed" ? "text-text-error-primary" : undefined}>{STATE[w.status] ?? tx(w.status)}</span>
                  {canUndo && <Primary label={t("Undo")} variant="ghost" disabled={busy} title={w.kind === "set_budget" ? t("Back to {value1} a day", { value1: usd(Number(w.result.prev_usd)) }) : w.payload?.status === "PAUSED" ? t("Turn the ad back on") : t("Pause it again")} onClick={async () => { if ((await post({ action: "undo", id: w.id })).ok) load(); }} />}</span>} />;
          })}
      </Group>

      {(v.won?.length ?? 0) > 0 && (
        <Group title={<span title={t("Ads uploaded here, by week")}>{t("What won")}</span>}>
          {v.won!.map((w) => <Row key={w.week} label={t("Week of {value1}", { value1: new Date(w.week + "T00:00:00Z").toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" }) })}
            sub={[w.best ? t("Best: “{value1}”{value2}", { value1: w.best.headline ?? w.best.ad_id, value2: w.best.cpl != null ? ` ${usd(w.best.cpl)} a lead` : "" }) : "", w.worst ? t("Worst: “{value1}” {value2}", { value1: w.worst.headline ?? w.worst.ad_id, value2: w.worst.cpl != null ? `${usd(w.worst.cpl)} a lead` : "no leads" }) : ""].filter(Boolean).join(" · ") || undefined}
            value={t("{value1} ads · {value2} · {value3} leads{value4}", { value1: w.ads, value2: usd(w.spend), value3: w.leads, value4: w.cpl != null ? ` · ${usd(w.cpl)} a lead` : "" })} />)}
        </Group>
      )}
    </div>
  );
}

/* ================================================================ one Google Ads campaign */

type Nums = { impressions: number; clicks: number; cost: number; conversions: number };
type CData = { adGroups: (Nums & { id: string; name: string; status: string })[]; keywords: (Nums & { id: string; adGroup: string; text: string; match: string; status: string; qs: number | null })[]; searchTerms: (Nums & { term: string; adGroup: string; status: string })[]; currency: string };

export function LiveCampaign({ account, id, days }: { account: string; id: string; days: string }) {
  const [range, setRange] = useState(Number(days) || 30); const [tab, setTab] = useState("groups");
  const [d, setD] = useState<CData | null>(null); const [err, setErr] = useState(""); const [name, setName] = useState("");
  const load = useCallback(() => {
    setD(null); setErr("");
    fetch(`/api/ads/campaign?account=${encodeURIComponent(account)}&id=${encodeURIComponent(id)}&range=${range}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(tx(j.error ?? t("Couldn't read that campaign"))); else setD(j); }).catch(() => setErr(t("Couldn't read that campaign")));
    fetch(`/api/ads/overview?range=${range}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setName(j.campaigns?.find((c: { id: string }) => c.id === id)?.name ?? "")).catch(() => {});
  }, [account, id, range]);
  useEffect(load, [load]);
  const cur = d?.currency ?? "USD"; const groupName = new Map((d?.adGroups ?? []).map((g) => [g.id, g.name]));
  const value = (x: Nums) => <span title={t("{value1} impressions · {value2} CTR · {value3} avg. CPC · {value4} per conversion", { value1: n0(x.impressions), value2: pct(x.clicks, x.impressions), value3: x.clicks ? money(x.cost / x.clicks, cur) : "–", value4: x.conversions ? money(x.cost / x.conversions, cur) : "–" })}>{t("{value1} clicks · {value2} · {value3} conv.", { value1: n0(x.clicks), value2: money(x.cost, cur), value3: n0(x.conversions || 0) })}</span>;
  const list = !d ? [] : tab === "groups" ? d.adGroups : tab === "keywords" ? d.keywords : d.searchTerms;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={name || t("Campaign")} sub={t("Read live from Google Ads")}
        right={<span className="flex flex-wrap gap-1">{RANGES.map(([v, l]) => <Primary key={v} label={tx(l)} variant={range === v ? "secondary" : "ghost"} onClick={() => setRange(v)} />)}</span>} />
      {err && <LoadFailed what={t("this campaign")} onRetry={load} />}
      {!d ? (err ? null : <Skeleton rows={5} />) : <>
        <Tabs items={[["groups", t("Ad groups {value1}", { value1: d.adGroups.length })], ["keywords", t("Keywords {value1}", { value1: d.keywords.length })], ["terms", t("Search terms")]]} value={tab} onChange={setTab} />
        {!list.length ? <Empty agent="ads" title={t("Nothing in this range")} line={range < 90 ? t("Try a longer range.") : undefined} action={range < 90 ? <Primary label={t("Show 90 days")} variant="secondary" onClick={() => setRange(90)} /> : undefined} />
          : <Group>
            {tab === "groups" && d.adGroups.map((g) => <Row key={g.id} label={g.name} sub={tx(g.status)} value={value(g)} />)}
            {tab === "keywords" && d.keywords.map((k) => <Row key={`${k.adGroup}:${k.id}`} label={k.text}
              sub={[k.match, groupName.get(k.adGroup) ?? "", k.qs !== null ? <span key="qs" title={t("Google's 1–10 score for expected clicks, ad relevance and landing page")}>{t("Quality Score {value1}/10", { value1: k.qs })}</span> : null].filter(Boolean).reduce<React.ReactNode[]>((a, x, i) => (i ? [...a, " · ", x] : [x]), [])} value={value(k)} />)}
            {tab === "terms" && d.searchTerms.map((localText) => <Row key={`${localText.adGroup}:${localText.term}`} label={localText.term}
              sub={[localText.adGroup, localText.status === "added" ? t("Added as keyword") : localText.status === "excluded" ? t("Added as negative") : ""].filter(Boolean).join(" · ")} value={value(localText)} />)}
          </Group>}
      </>}
    </div>
  );
}
