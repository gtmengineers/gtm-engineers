"use client";
// Competitor tracking. The owner picked D + E with the grid behind Customize:
//   · Off: pick how closely to follow competitors (Light / Standard / Full, each with its price a month), then one
//     confirm that says it runs on its own, when, and what it costs. Nothing runs before that yes.
//   · On: one line (preset, cost a month, next check) and each competitor with what's tracked, in their own words
//     (the pricing page, the LinkedIn page, the advertiser each ad library matched). "Check accounts" shows exactly what
//     each one reads, with links and an example, and "Not this one? Paste the right link".
//   · Customize: the grid. Columns are what's tracked, each with its own How often (that is its schedule); rows are
//     competitors. Turning a column on asks first, with its cost; off is immediate.
//   · Add competitor: website → we find their accounts → "Is this them?" → track with the current setup → read now.
import { useCallback, useEffect, useState } from "react";
import { Modal } from "@/components/shell";
import { Favicon } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import { Icon } from "@/components/icons";
import { act } from "@/lib/store";
import { money } from "@/lib/money";
import { walletOn } from "@/lib/mode";
import { canonTz, describeCadence, localTz, runsWhen, tzLabel, validCad, WhenFields, type Cadence } from "@/components/schedules";
import { ADS, EVERY_LABEL, EVERY_OF, KIND_LABEL, KINDS, PLATFORM_OF, PRESET_KEYS, PRESETS, RUNS, SCHEDULE_OF, type Every, type PresetKey, type TrackKind } from "@/lib/competitor-presets";

// ---- Data ---------------------------------------------------------------------------------------------------------------
type Who = { n: number | null; name: string | null; id: string | null; picture: string | null; set: boolean; link: string; page: string | null } | null;
type Show = {
  search: { site: string; keywords: number | null; market: string | null; example: { k: string; pos: number; url: string | null } | null };
  changes: { home: string; pricing: string | null; headline: string | null; checkedAt: string | null };
  linkedin: { url: string | null; set: boolean; followers: number | null; post: { text: string; url: string | null } | null };
  li_ads: Who; g_ads: Who; meta_ads: Who; tt_ads?: Who;
};
type AdEx = { platform: string; headline: string | null; body: string | null; picture: string | null; url: string | null; running: boolean };
type PersonV = { url: string; name: string; title: string | null; on: boolean; source: string };
export type Comp = { domain: string; paused: boolean; track: Record<TrackKind, boolean>; show: Show; lookedAt: string | null; ads: AdEx[]; adsRunning?: Record<string, number>; people: PersonV[]; name?: string | null; latest?: { text: string; at: string; kind: string } | null };
type Sched = { key: string; on: boolean; locked: boolean; cadence: Cadence; describe: string; nextAt: string | null; maxPerMonth: number | null } | null;
export type TrackData = { competitors: Comp[]; perCheck: Record<TrackKind, number>; schedules: Record<string, Sched>; tz: string | null; site: string | null;
  /** What the paid checks cost a month now, and with one more competitor. */ addMonth?: { now: number; next: number } };

export function useTracking() {
  const [d, setD] = useState<TrackData | null>(null);
  const load = useCallback(async () => { const r = await fetch("/api/competitors/track", { cache: "no-store" }).catch(() => null); if (r?.ok) setD(await r.json()); }, []);
  useEffect(() => { void load(); }, [load]);
  return { d, load };
}
export const post = async (body: Record<string, unknown>, url = "/api/competitors/track") => {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = await r?.json().catch(() => null);
  return r?.ok ? { ok: true as const, j } : { ok: false as const, error: (j?.error as string) ?? "That didn't work. Try again." };
};

// ---- Prices -------------------------------------------------------------------------------------------------------------
const hasAds = (c: Comp, k: TrackKind) => (c.show[k as "li_ads"]?.n ?? 0) > 0;
/** A month of one kind for one competitor at a given frequency. LinkedIn is read in the Google search run. */
const kindMonth = (d: TrackData, k: TrackKind, every: Every | null | undefined) => (every ? (d.perCheck[k] ?? 0) * RUNS[every] : 0);
/** What a preset costs a month for these competitors (ads only where they run ads), plus your own site's Google read. */
export function presetMonth(d: TrackData, key: PresetKey, comps = d.competitors.filter((c) => !c.paused)) {
  const P = PRESETS[key]; const e = (k: TrackKind) => P.every[SCHEDULE_OF[k]] as Every | null;
  let n = 0;
  for (const c of comps) {
    n += kindMonth(d, "changes", e("changes")) + kindMonth(d, "search", e("search")) + kindMonth(d, "linkedin", e("search"));
    if (P.ads) for (const k of ADS) if (hasAds(c, k)) n += kindMonth(d, k, e(k));
    n += (c.people ?? []).filter((p) => p.on).length * kindMonth(d, "people", e("people"));
  }
  return n + kindMonth(d, "search", e("search"));   // your own site, unless Search Console covers it
}
/** What's running now costs a month: every switched-on kind × its schedule's frequency. */
export function currentMonth(d: TrackData) {
  const ev = (k: TrackKind) => { const s = d.schedules[SCHEDULE_OF[k]]; return s?.on ? s.cadence.every as Every : null; };
  let n = ev("search") ? kindMonth(d, "search", ev("search")) : 0;
  for (const c of d.competitors) if (!c.paused) for (const k of KINDS) if (c.track[k]) n += kindMonth(d, k, ev(k)) * (k === "people" ? (c.people ?? []).filter((p) => p.on).length : 1);
  return n;
}
/** The preset that matches what's set now, "custom" when it's been changed by hand, "off" when nothing runs. */
export function presetNow(d: TrackData): PresetKey | "custom" | "off" {
  const optional: TrackKind[] = [...ADS, "people"];
  const keys = ["competitors.watch_daily", "search.competitor_refresh", ...optional.map((k) => SCHEDULE_OF[k])];
  if (!keys.some((k) => d.schedules[k]?.on)) return "off";
  for (const p of PRESET_KEYS) {
    const P = PRESETS[p];
    const ok = keys.every((k) => { const s = d.schedules[k]; const want = P.every[k]; return want ? s?.on && s.cadence.every === want : !s?.on || optional.some((a) => SCHEDULE_OF[a] === k) && !d.competitors.some((c) => c.track[optional.find((a) => SCHEDULE_OF[a] === k)!]); });
    if (ok && !!d.schedules["search.triggered"]?.on === P.triggered) return p;
  }
  return "custom";
}
const nextLine = (d: TrackData) => {
  const n = Object.values(d.schedules).filter((s) => s?.on && s.nextAt).map((s) => s!.nextAt!).sort()[0];
  return n ? new Date(n).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) : null;
};

// ---- The section on Competitors: one line ------------------------------------------------------------------------------
// "This is an absolute mess. What should be super clean and neat has become a visual overload". So the page
// shows one line: off with a starting price and Set up tracking, or on with its setup, cost and next check, and Manage.
// Presets, the confirm and the grid live in one window; each competitor's accounts open from the table.
export function Tracking({ data, reload }: { data: TrackData; reload: () => Promise<void> }) {
  const now = presetNow(data); const [open, setOpen] = useState(false);
  if (!data.competitors.length) return null;
  const from = Math.min(...PRESET_KEYS.map((k) => presetMonth(data, k)));
  return (
    <section className="ct-bar" id="tracking" aria-label="Tracking">
      {now === "off" ? <>
        <span className="ct-dot" aria-hidden="true" />
        <span className="col" style={{ gap: 2, minWidth: 0 }}><b>Automatic tracking is off</b><span className="small dim">Watch their websites, Google rankings, LinkedIn and ads · from about {money(from)} a month</span></span>
        <span className="grow" /><button className="btn" onClick={() => setOpen(true)}>Set up tracking</button>
      </> : <>
        <span className="ct-dot on" aria-hidden="true" />
        <span className="col" style={{ gap: 2, minWidth: 0 }}><b>Tracking is on · {now === "custom" ? "Custom" : PRESETS[now].label}</b><span className="small dim">About {money(currentMonth(data))} a month{nextLine(data) ? ` · next check ${nextLine(data)}` : ""}</span></span>
        <span className="grow" /><button className="btn" onClick={() => setOpen(true)}>Manage</button>
      </>}
      {open && <TrackingWindow data={data} reload={reload} onClose={() => setOpen(false)} />}
    </section>
  );
}

function TrackingWindow({ data, reload, onClose }: { data: TrackData; reload: () => Promise<void>; onClose: () => void }) {
  const now = presetNow(data);
  const [tab, setTab] = useState<"setup" | "custom">("setup");
  const [pick, setPick] = useState<PresetKey>(now === "off" || now === "custom" ? "standard" : now);
  const [confirm, setConfirm] = useState(false); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const zone = canonTz(data.tz) || localTz() || "America/New_York";
  const n = data.competitors.filter((c) => !c.paused).length;
  const apply = async (key: PresetKey | "off") => {
    setBusy(true); setErr("");
    const r = await post({ preset: key, tz: data.tz ? undefined : localTz() });
    await reload(); setBusy(false);
    if (!r.ok) setErr(r.error); else onClose();
  };
  return <Modal onClose={onClose} wide>
    <div className="ct-win">
      <div className="spread"><b style={{ fontSize: 17 }}>Tracking</b><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <div className="tabs"><button className={tab === "setup" ? "on" : ""} onClick={() => setTab("setup")}>Setup</button><button className={tab === "custom" ? "on" : ""} onClick={() => setTab("custom")}>Each check</button></div>
      {tab === "setup" ? <>
        <span className="small dim">How closely should we follow your {n} competitor{n === 1 ? "" : "s"}? Prices are for all of them.</span>
        <div className="ct-presets" role="radiogroup" aria-label="How closely to track">{PRESET_KEYS.map((k) => (
          <button key={k} type="button" role="radio" aria-checked={pick === k} className={`ct-preset${pick === k ? " on" : ""}`} onClick={() => { setPick(k); setConfirm(false); }}>
            <span className="row" style={{ gap: 8 }}><i className="ct-radio" /><b>{PRESETS[k].label}</b>{now === k && <span className="tag mute">Current</span>}</span>
            <span className="ct-price">{money(presetMonth(data, k))} <span className="dim">a month</span></span>
            <span className="small dim">{PRESETS[k].line}</span>
          </button>))}</div>
        {confirm ? <Confirm busy={busy} onYes={() => void apply(pick)} onNo={() => setConfirm(false)} yes={now === "off" ? "Start tracking" : `Switch to ${PRESETS[pick].label}`}
            title="This runs on its own" lines={runsLines(pick, zone)} cost={`about ${money(presetMonth(data, pick))} a month`} />
          : <div className="row" style={{ gap: 10 }}>
            <button className="btn primary" disabled={now === pick} onClick={() => setConfirm(true)}>{now === "off" ? `Start ${PRESETS[pick].label} tracking` : now === pick ? `${PRESETS[pick].label} is on` : `Switch to ${PRESETS[pick].label}`}</button>
            <span className="grow" />{now !== "off" && <button className="btn ghost" disabled={busy} onClick={() => void apply("off")}>Turn tracking off</button>}</div>}
      </> : <Grid data={data} reload={reload} zone={zone} onCheck={() => {}} />}
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
    </div>
  </Modal>;
}

/** Each competitor's tracked kinds in their own words: what we actually read. */
function chipText(c: Comp, k: TrackKind) {
  const s = c.show;
  if (k === "changes") return s.changes.pricing ? `Website · ${s.changes.pricing.replace(/^https?:\/\/(www\.)?/, "").replace(c.domain, "") || "/"}` : "Website";
  if (k === "search") return s.search.keywords ? `Google · ${s.search.keywords.toLocaleString("en-US")} keywords` : "Google search";
  if (k === "linkedin") return s.linkedin.url ? `LinkedIn · ${s.linkedin.url.replace(/^https?:\/\/(www\.)?linkedin\.com\/company\//, "in/")}` : "LinkedIn page";
  const w = s[k as "li_ads"]; const label = KIND_LABEL[k];
  return w?.name ? `${label} · ${w.name}${w.n ? ` (${w.n})` : ""}` : label;
}
/** "Website every Monday at 9:00 AM", one line per kind, for the confirm. */
function runsLines(key: PresetKey, zone: string): string[] {
  const P = PRESETS[key]; const cad = (every: Every, dflt: Partial<Cadence>) => ({ every, weekday: 1, nth: 1, time: "09:00", ...dflt }) as Cadence;
  const out = [
    `Website checks ${runsWhen(cad(P.every["competitors.watch_daily"]!, { time: "07:00" }))}`,
    `Google search data and LinkedIn pages ${runsWhen(cad(P.every["search.competitor_refresh"]!, { time: "10:30" }))}`,
  ];
  if (P.ads) out.push(`Ads, where they run ads, ${runsWhen(cad("week", { time: "09:00" }))}`);
  if (P.triggered) out.push("A competitor is re-read when it passes you on a search you track (up to 5 a month)");
  return [...out, `Times are ${tzLabel(zone)}.`];
}

function Confirm({ title, lines, cost, yes, busy, onYes, onNo }: { title: string; lines: string[]; cost: string; yes: string; busy: boolean; onYes: () => void; onNo: () => void }) {
  return <div className="ct-confirm" role="alertdialog" aria-label={title}>
    <b>{title}</b>
    <ul>{lines.map((l) => <li key={l} className="small">{l}</li>)}</ul>
    <span className="small">Costs <b>{cost}</b>{walletOn() ? ", paid from your wallet" : " on your own account"}. Turn it off here any time.</span>
    <div className="row" style={{ gap: 8 }}><button className="btn primary" disabled={busy} onClick={onYes}>{busy ? "Starting…" : yes}</button><button className="btn ghost" onClick={onNo}>Cancel</button></div>
  </div>;
}

// ---- Customize: the grid ----------------------------------------------------------------------------------------------
const COLUMNS: TrackKind[] = ["changes", "search", "linkedin", "li_ads", "g_ads", "meta_ads", "tt_ads", "people"];
function Grid({ data, reload, zone, onCheck }: { data: TrackData; reload: () => Promise<void>; zone: string; onCheck: (d: string) => void }) {
  const [busy, setBusy] = useState(""); const [ask, setAsk] = useState<{ k: TrackKind; every: Every } | null>(null); const [when, setWhen] = useState<TrackKind | null>(null);
  const [cad, setCad] = useState<Cadence | null>(null); const [tzE, setTzE] = useState(zone); const [err, setErr] = useState("");
  const sched = (k: TrackKind) => data.schedules[SCHEDULE_OF[k]];
  const comps = data.competitors.filter((c) => !c.paused);
  const colMonth = (k: TrackKind, every?: Every | null) => { const e = every ?? (sched(k)?.on ? sched(k)!.cadence.every as Every : null); const n = k === "people" ? comps.filter((c) => c.track.people).reduce((x, c) => x + (c.people ?? []).filter((p) => p.on).length, 0) : comps.filter((c) => c.track[k]).length; return n * kindMonth(data, k, e); };
  const setSched = async (k: TrackKind, body: Record<string, unknown>) => { setBusy(k); setErr(""); const r = await post({ key: SCHEDULE_OF[k], ...body }, "/api/schedules"); if (!r.ok) setErr(r.error); setAsk(null); setWhen(null); await reload(); setBusy(""); };
  const pickEvery = (k: TrackKind, v: string) => { if (v === "off") void setSched(k, { enabled: false }); else if (sched(k)?.on) void setSched(k, { cadence: { every: v } }); else setAsk({ k, every: v as Every }); };
  const toggle = async (c: Comp, k: TrackKind) => { setBusy(`${c.domain}:${k}`); await post({ domain: c.domain, kind: k, on: !c.track[k] }); await reload(); setBusy(""); };
  const total = currentMonth(data);
  const own = sched("search")?.on ? kindMonth(data, "search", sched("search")!.cadence.every as Every) : 0;
  return <div className="col" style={{ gap: 10 }}>
    <div className="ct-gridwrap"><table className="ct-grid">
      <thead>
        <tr><th />{COLUMNS.map((k) => <th key={k}>{KIND_LABEL[k]}</th>)}</tr>
        <tr className="ct-often"><td className="small dim">How often</td>{COLUMNS.map((k) => {
          const s = sched(k);
          if (k === "linkedin") return <td key={k} className="tiny dim">With Google search</td>;
          return <td key={k}>
            <select className="input" aria-label={`${KIND_LABEL[k]}: how often`} value={s?.on ? s.cadence.every : "off"} disabled={busy === k || s?.locked} onChange={(e) => pickEvery(k, e.target.value)}>
              <option value="off">Off</option>{(EVERY_OF[SCHEDULE_OF[k]] ?? []).map((e) => <option key={e} value={e}>{EVERY_LABEL[e]}</option>)}</select>
            {s?.on && <button className="linkbtn tiny" title="Day and time" onClick={() => { setWhen(k); setCad({ ...s.cadence }); setTzE(zone); }}>{describeCadence(s.cadence).replace(/^Every (week · )?/, "").replace(/ of every month/, "")}</button>}
          </td>; })}</tr>
      </thead>
      <tbody>{data.competitors.map((c) => <tr key={c.domain} className={c.paused ? "off" : ""}>
        <th scope="row"><button className="linkbtn ct-site" onClick={() => onCheck(c.domain)} title="Check accounts"><Favicon domain={c.domain} size={14} />{c.domain}</button>{c.paused && <span className="tiny dim"> · paused</span>}</th>
        {COLUMNS.map((k) => { const none = !!PLATFORM_OF[k] && c.show[k as "li_ads"]?.n === 0; return <td key={k}>
          <label className="ct-cell"><input type="checkbox" checked={c.track[k]} disabled={c.paused || busy === `${c.domain}:${k}`} onChange={() => void toggle(c, k)} />
            <span className="tiny">{none ? <span className="dim">no ads</span> : cellText(c, k)}</span></label>
        </td>; })}
      </tr>)}</tbody>
      <tfoot><tr><td className="small dim">A month</td>{COLUMNS.map((k) => { const v = colMonth(k, k === "linkedin" ? (sched("search")?.on ? sched("search")!.cadence.every as Every : null) : undefined); return <td key={k} className="small">{v > 0 ? (v < 0.01 ? "under $0.01" : money(v)) : <span className="dim">–</span>}</td>; })}</tr></tfoot>
    </table></div>
    <span className="small">About <b>{money(total)}</b> a month in all{own > 0 ? <span className="dim"> · includes {money(own)} to read your own site in Google (free when Search Console is connected)</span> : null}</span>
    {ask && <Confirm busy={busy === ask.k} title={`${KIND_LABEL[ask.k]} runs on its own`} yes="Turn on" onNo={() => setAsk(null)}
      lines={[`${EVERY_LABEL[ask.every]}: ${runsWhen({ ...(sched(ask.k)?.cadence ?? { weekday: 1, time: "09:00" }), every: ask.every } as Cadence)}, ${tzLabel(zone)}`, `For ${comps.filter((c) => c.track[ask.k]).length} competitor${comps.filter((c) => c.track[ask.k]).length === 1 ? "" : "s"} ticked in this column`]}
      cost={`about ${colMonth(ask.k, ask.every) < 0.01 ? "under $0.01" : money(colMonth(ask.k, ask.every))} a month`} onYes={() => void setSched(ask.k, { enabled: true, cadence: { every: ask.every }, ...(data.tz ? {} : { tz: localTz() }) })} />}
    {when && cad && <div className="ct-confirm"><b>{KIND_LABEL[when]}: day and time</b>
      <WhenFields cad={cad} setCad={setCad} every={EVERY_OF[SCHEDULE_OF[when]] ?? []} tz={tzE} setTz={setTzE} />
      <div className="row" style={{ gap: 8 }}><button className="btn primary small" disabled={!validCad(cad, EVERY_OF[SCHEDULE_OF[when]] ?? [])} onClick={() => void setSched(when, { cadence: cad, tz: tzE })}>Save</button><button className="btn ghost small" onClick={() => setWhen(null)}>Cancel</button></div></div>}
    {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
    <ReRead data={data} reload={reload} />
    <span className="tiny dim">Ticks choose which competitors are read. How often starts or stops each column for all of them.</span>
  </div>;
}
function cellText(c: Comp, k: TrackKind) {
  if (k === "people") { const on = (c.people ?? []).filter((p) => p.on).length; return c.people?.length ? `${on} of ${c.people.length}` : "none found"; }
  const t = chipText(c, k); const i = t.indexOf(" · ");
  return i > 0 ? t.slice(i + 3) : k === "linkedin" ? "not found" : k === "changes" ? "home, pricing" : k === "search" ? "not read" : "–";
}
function ReRead({ data, reload }: { data: TrackData; reload: () => Promise<void> }) {
  const s = data.schedules["search.triggered"]; const [busy, setBusy] = useState(false);
  if (!s) return null;
  return <label className="row small" style={{ gap: 10 }}>
    <span className="sched-sw"><input type="checkbox" role="switch" checked={s.on} disabled={busy || s.locked} aria-label="Re-read a competitor when it passes you"
      onChange={async () => { setBusy(true); await post({ key: "search.triggered", enabled: !s.on }, "/api/schedules"); await reload(); setBusy(false); }} /></span>
    <span>Also re-read a competitor&apos;s Google data when it passes you on a search you track <span className="dim">· {money(data.perCheck.search)} each, up to {s.maxPerMonth ?? 5} a month</span></span>
  </label>;
}

// ---- A competitor's accounts and people -------------------------------------------------------------------------------
const host = (u: string) => u.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/$/, "");
const Out = ({ href, children }: { href: string; children: React.ReactNode }) => <a className="trk-out" href={href} target="_blank" rel="noreferrer">{children}<Icon name="out" size={11} /></a>;
const nads = (n: number | null | undefined) => (n === null || n === undefined ? null : n ? `${n.toLocaleString("en-US")} ad${n === 1 ? "" : "s"} running` : "no ads running");

/** The accounts we follow for a competitor, one line each, with a link to check and Change. */
export function AccountLines({ c, onChanged, busy = {}, readOnly }: { c: Comp; onChanged: (next: Partial<Comp>) => void; busy?: Partial<Record<Step, boolean>>; readOnly?: boolean }) {
  const sh = c.show; const li = sh.li_ads, g = sh.g_ads, m = sh.meta_ads;
  const wait = (s: Step) => busy[s] ? <span className="ct-finding"><i className="ct-spin" />{STEP_HOW[s]}</span> : null;
  return <div className="ct-accs">
    <Line logo={<Favicon domain={c.domain} size={18} />} label="Website">
      {wait("home") ?? <><Out href={sh.changes.home}>{c.domain}</Out>{sh.changes.pricing && <> · <Out href={sh.changes.pricing}>{host(sh.changes.pricing).replace(c.domain, "")}</Out></>}</>}
    </Line>
    <Line logo={<ToolLogo name="linkedin" size={18} />} label="LinkedIn" fix={!readOnly && !busy.home && !busy.linkedin ? <Fix c={c} platform="linkedin" has={!!sh.linkedin.url} onSaved={onChanged} /> : undefined}>
      {wait("home") ?? wait("linkedin") ?? (sh.linkedin.url ? <><Out href={sh.linkedin.url}>{host(sh.linkedin.url).replace("linkedin.com/company/", "in/")}</Out>{sh.linkedin.followers ? <span className="dim"> · {sh.linkedin.followers.toLocaleString("en-US")} followers</span> : null}{li && nads(li.n) ? <span className="dim"> · <a href={li.link} target="_blank" rel="noreferrer">{nads(li.n)}</a></span> : null}</> : <span className="dim">Not found</span>)}
    </Line>
    <Line logo={<ToolLogo name="google" size={18} />} label="Google Ads" fix={!readOnly && !busy.google ? <Fix c={c} platform="google" has={!!g?.name} onSaved={onChanged} /> : undefined}>
      {wait("google") ?? (g?.name ? <><Out href={g.link}>{g.name}</Out><span className="dim"> · {nads(g.n)}</span></> : <span className="dim">{g ? "No ads running" : "Not found"}</span>)}
    </Line>
    <Line logo={<ToolLogo name="meta" size={18} />} label="Facebook, Instagram" fix={!readOnly && !busy.home && !busy.meta ? <Fix c={c} platform="meta" has={!!(m?.name || m?.page)} onSaved={onChanged} /> : undefined}>
      {wait("home") ?? wait("meta") ?? (m?.page || m?.name ? <>{m.page ? <Out href={m.page}>{host(m.page).replace("facebook.com/", "fb/")}</Out> : <b>{m.name}</b>}<span className="dim"> · <a href={m.link} target="_blank" rel="noreferrer">{nads(m.n) ?? "see ads"}</a></span></> : <span className="dim">Not found</span>)}
    </Line>
    {!readOnly && <People c={c} onChanged={onChanged} finding={!!busy.people} />}
  </div>;
}
function Line({ logo, label, children, fix }: { logo: React.ReactNode; label: string; children: React.ReactNode; fix?: React.ReactNode }) {
  return <div className="ct-acc-line"><span className="ct-acc-logo" aria-hidden="true">{logo}</span><span className="ct-acc-label">{label}</span><span className="ct-acc-what">{children}</span>{fix}</div>;
}

/** People at the competitor whose LinkedIn posts can be followed: pick with a switch, or add a profile link. */
export function People({ c, onChanged, finding }: { c: Comp; onChanged: (next: Partial<Comp>) => void; finding: boolean }) {
  const [add, setAdd] = useState(false); const [v, setV] = useState(""); const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const set = async (body: Record<string, unknown>, key: string) => { setBusy(key); setErr(""); const r = await post({ domain: c.domain, ...body }); if (!r.ok) setErr(r.error); else { onChanged({ people: r.j.people, track: r.j.track }); setAdd(false); setV(""); } setBusy(""); };
  const people = c.people ?? [];
  return <div className="ct-people">
    <div className="ct-acc-line" style={{ borderBottom: people.length || add ? "1px solid var(--line)" : 0 }}>
      <span className="ct-acc-logo" aria-hidden="true"><Icon name="users" size={16} /></span><span className="ct-acc-label">People</span>
      <span className="ct-acc-what">{finding ? <span className="ct-finding"><i className="ct-spin" />{STEP_HOW.people}</span> : people.length ? <span className="dim">Follow the LinkedIn posts of anyone here</span> : <span className="dim">No one found yet</span>}</span>
      {!finding && !add && <button className="linkbtn tiny ct-acc-fix" onClick={() => setAdd(true)}>Add a profile</button>}
    </div>
    {people.map((p) => <label key={p.url} className="ct-person">
      <span className="sched-sw"><input type="checkbox" role="switch" aria-label={`Follow ${p.name}'s posts`} checked={p.on} disabled={busy === p.url} onChange={(e) => void set({ person: p.url, on: e.target.checked }, p.url)} /></span>
      <span className="col" style={{ gap: 0, minWidth: 0 }}><span className="small"><Out href={p.url}>{p.name}</Out></span><span className="tiny dim">{p.title ?? (p.source === "site" ? "On their website" : p.source === "you" ? "Added by you" : "")}</span></span>
    </label>)}
    {add && <div className="ct-acc-edit" style={{ padding: "10px 14px" }}>
      <input className="input" autoFocus placeholder="linkedin.com/in/…" aria-label={`A LinkedIn profile at ${c.domain}`} value={v} onChange={(e) => { setV(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter" && v.trim()) void set({ addPerson: v }, "add"); if (e.key === "Escape") setAdd(false); }} />
      <button className="btn small" disabled={!v.trim() || busy === "add"} onClick={() => void set({ addPerson: v }, "add")}>Add</button><button className="btn ghost small" onClick={() => setAdd(false)}>Cancel</button>
    </div>}
    {err && <span className="tiny" style={{ color: "var(--er)", padding: "0 14px 10px" }}>{err}</span>}
  </div>;
}

function Fix({ c, platform, has, onSaved }: { c: Comp; platform: "linkedin" | "google" | "meta"; has: boolean; onSaved: (next: Partial<Comp>) => void }) {
  const [open, setOpen] = useState(false); const [v, setV] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const hint = platform === "linkedin" ? "linkedin.com/company/…" : platform === "google" ? "adstransparency.google.com/…" : "facebook.com/…";
  const save = async () => { setBusy(true); setErr(""); const r = await post({ domain: c.domain, source: platform, link: v }); if (!r.ok) setErr(r.error); else { setOpen(false); setV(""); if (r.j?.show) onSaved({ show: r.j.show, ads: r.j.ads, track: r.j.track }); } setBusy(false); };
  if (!open) return <button className="linkbtn tiny ct-acc-fix" onClick={() => setOpen(true)}>{has ? "Change" : "Add link"}</button>;
  return <div className="ct-acc-edit">
    <input className="input" autoFocus placeholder={hint} aria-label={`${platform} link for ${c.domain}`} value={v} onChange={(e) => { setV(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter" && v.trim()) void save(); if (e.key === "Escape") setOpen(false); }} />
    <button className="btn small" disabled={!v.trim() || busy} onClick={() => void save()}>{busy ? "Checking…" : "Save"}</button><button className="btn ghost small" onClick={() => setOpen(false)}>Cancel</button>
    {err && <span className="tiny" style={{ color: "var(--er)", flexBasis: "100%" }}>{err}</span>}
  </div>;
}

/** A competitor's accounts, opened from the table. */
export function Accounts({ c, onClose, reload }: { c: Comp; onClose: () => void; reload: () => Promise<void> }) {
  const [cur, setCur] = useState(c);
  return <Modal onClose={onClose} wide>
    <div className="ct-win">
      <div className="spread"><span className="row" style={{ gap: 10 }}><Favicon domain={cur.domain} size={20} /><b style={{ fontSize: 17 }}>{cur.domain}</b></span><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <AccountLines c={cur} onChanged={(n) => { setCur({ ...cur, ...n }); void reload(); }} />
      <div className="row" style={{ gap: 8 }}><HowWeFind /><span className="grow" /><button className="btn ghost small" onClick={() => { act.toggleCompetitor(cur.domain); setTimeout(() => void reload(), 1500); onClose(); }}>{cur.paused ? "Resume tracking it" : "Pause tracking it"}</button></div>
    </div>
  </Modal>;
}

// ---- Add competitor: added at once, then each account searched where you can see it ----------------------------------
type Step = "home" | "linkedin" | "google" | "meta" | "people";
/** What each step does, in the words shown while it runs. */
const STEP_HOW: Record<Step, string> = {
  home: "Reading their website…",
  linkedin: "Searching LinkedIn's Ad Library…",
  google: "Searching Google's Ads Transparency…",
  meta: "Searching Meta's Ad Library…",
  people: "Finding their leaders…",
};
function HowWeFind() {
  return <details className="ct-how"><summary className="tiny">How we find these</summary>
    <ol className="tiny">
      <li><b>LinkedIn and Facebook pages:</b> the links on their website&apos;s footer, then their About and Contact pages, then the site as a browser shows it. If they link none, a web search, kept only when the page carries their own name.</li>
      <li><b>LinkedIn ads:</b> LinkedIn&apos;s Ad Library, by their LinkedIn company page.</li>
      <li><b>Google ads:</b> Google&apos;s Ads Transparency Center, by their website, which is exact.</li>
      <li><b>Facebook and Instagram ads:</b> Meta&apos;s Ad Library, by their Facebook Page.</li>
      <li><b>People:</b> LinkedIn profiles their About and Team pages link to, then a search at their company for founders, the CEO and the head of marketing.</li>
    </ol>
    <span className="tiny dim">Finding these is free for you. Wrong one? Change it and we use yours.</span>
  </details>;
}
const blank = (d: string): Comp => ({ domain: d, paused: false, track: { search: true, changes: true, linkedin: true, li_ads: false, g_ads: false, meta_ads: false, tt_ads: false, people: false }, people: [],
  show: { search: { site: `https://${d}`, keywords: null, market: null, example: null }, changes: { home: `https://${d}/`, pricing: null, headline: null, checkedAt: null }, linkedin: { url: null, set: false, followers: null, post: null }, li_ads: null, g_ads: null, meta_ads: null }, lookedAt: null, ads: [] });

export function AddCompetitor({ data, reload, onClose }: { data: TrackData; reload: () => Promise<void>; onClose: (added?: string) => void }) {
  const [v, setV] = useState(""); const [err, setErr] = useState(""); const [ask, setAsk] = useState(false);
  const [c, setC] = useState<Comp | null>(null);
  const [busy, setBusy] = useState<Partial<Record<Step, boolean>>>({});
  const now = presetNow(data); const preset = now === "off" || now === "custom" ? null : now;
  const finding = Object.values(busy).some(Boolean);
  // Its Google data is the one paid read when it's added (about $0.23): asked first, with the price.
  const first = data.perCheck.search;
  const tracking = now === "off" ? "Tracking is off · nothing runs on a schedule" : `Tracking is on · ${now === "custom" ? "Custom" : PRESETS[now].label} · about ${money(currentMonth(data))} a month`;
  const check = () => {
    const d = v.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
    if (!/^([a-z0-9-]+\.)+[a-z]{2,}$/.test(d)) { setErr("That doesn't look like a website"); return; }
    setErr(""); setAsk(true);
  };
  const start = async () => {
    const e0 = v.trim(); if (!e0) return; setErr("");
    const e = act.addCompetitor(e0, data.addMonth?.next ?? 0); if (e) { setErr(e); setAsk(false); return; }
    const d = e0.toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
    setC(blank(d)); setBusy({ home: true, linkedin: true, google: true, meta: true, people: true });
    // It's on the list now; its Google data is read in the background so it's in the table today.
    void post({ domains: [d] }, "/api/search/competitors");
    const run = async (step: Step) => { const r = await post({ identify: d, step }); if (r.ok) setC((x) => ({ ...(x ?? blank(d)), ...(r.j as Comp) })); setBusy((b) => ({ ...b, [step]: false })); };
    await run("home");
    await Promise.all((["linkedin", "google", "meta", "people"] as Step[]).map(run));
    if (preset) await post({ preset, domains: [d] });
    await reload();
  };
  return <Modal onClose={() => onClose(c?.domain)} wide={!!c}>
    <div className="ct-win">
      <div className="spread"><b style={{ fontSize: 17 }}>{c ? c.domain : "Add a competitor"}</b><button className="btn ghost small" aria-label="Close" onClick={() => onClose(c?.domain)}><Icon name="x" size={14} /></button></div>
      {!c ? <>
        <div className="row" style={{ gap: 8 }}><input className="input" style={{ flex: 1, minWidth: 0 }} autoFocus placeholder="competitor.com" aria-label="Competitor's website" value={v} onChange={(e) => { setV(e.target.value); setErr(""); setAsk(false); }} onKeyDown={(e) => { if (e.key === "Enter") { if (ask) void start(); else check(); } }} />
          {!ask && <button className="btn primary" disabled={!v.trim()} onClick={check}>Add</button>}</div>
        {ask ? <div className="col" style={{ gap: 8 }}>
          <span className="small">Adding it reads its Google rankings now <span className="dim">· about {money(first)}{walletOn() ? " from your wallet" : " on your own account"}</span></span>
          {(data.addMonth?.next ?? 0) > (data.addMonth?.now ?? 0) && <span className="small">Your checks go from about {money(data.addMonth!.now)} to about {money(data.addMonth!.next)} a month</span>}
          <span className="tiny dim" title="Their LinkedIn page, ads and people">Finding their accounts is free · {tracking}</span>
          <div className="row" style={{ gap: 8 }}><button className="btn primary" onClick={() => void start()}>Add and read its rankings</button><button className="btn ghost" onClick={() => setAsk(false)}>Cancel</button></div>
        </div> : <span className="tiny dim">We find their LinkedIn, ads and people for you, then ask before anything costs money.</span>}
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      </> : <>
        <span className="small ct-added"><Icon name="check2" size={14} /> Added to your competitors{finding ? ". Finding their accounts…" : ". Check these are them, and pick anyone whose posts to follow."}</span>
        <AccountLines c={c} busy={busy} onChanged={(n) => setC({ ...c, ...n })} />
        <span className="tiny dim">{tracking} · its Google rankings are being read now (about {money(first)})</span>
        <div className="row" style={{ gap: 8 }}><HowWeFind /><span className="grow" /><button className="btn primary" onClick={() => onClose(c.domain)}>{finding ? "Close · we'll keep looking" : "Done"}</button></div>
      </>}
    </div>
  </Modal>;
}

/** Small logos of the accounts found, for the competitor's row in the table. */
export function AccountMarks({ c }: { c: Comp }) {
  const has = { li: !!c.show.linkedin.url, g: (c.show.g_ads?.n ?? 0) > 0, m: !!(c.show.meta_ads?.page || (c.show.meta_ads?.n ?? 0) > 0), p: (c.people ?? []).some((p) => p.on) };
  return <span className="ct-marks" aria-label="Accounts found">{has.li && <ToolLogo name="linkedin" size={14} />}{has.g && <ToolLogo name="google" size={14} />}{has.m && <ToolLogo name="meta" size={14} />}{has.p && <Icon name="users" size={13} />}</span>;
}
