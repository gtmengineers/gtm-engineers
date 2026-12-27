"use client";
import { tx, t } from "@/lib/i18n";

// PR settings on a real company, in LinkedIn's panel pattern. Every
// setting the old live screen had (components/pr-live.tsx LiveSettings + pr-outreach.tsx OutreachSettings), on the same
// routes: /api/pr/settings (topics, spokesperson, pitches a day, follow-up, G2 and Capterra pages, category),
// /api/pr/dont-pitch, /api/pr/desk (the press desk, hidden while PRESS_DESK_ON is off), plus what the overview says is
// still missing (what you sell) and the company's competitors. Saved as you type; "Find story ideas" is the next step.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { CopyButton } from "@/components/agent-frame/ui";
import { cx } from "@/components/agent-ui/utils/cx";
import { OPT_OUT, PRESS_DESK_ON } from "@/lib/pr-rules";
import { Done, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Warn } from "../../linkedin/_shared/cards";
import { SuggestedCategory, SuggestedTopics } from "./suggest";

type Sp = { name: string; title: string; email: string; bio: string };
type Settings = { spokesperson: Sp; topics: string[]; dailyCap: number; minFit: number; sources: Record<string, boolean>; pitchCap: number; followUpDays: number; g2Url: string; capterraUrl: string; category: string };
type Desk = { address: string | null; paused: boolean; ready: boolean; sources: { source: string; signup: string }[] };
type Ov = { setup?: { id: string; label: string; done: boolean; why: string }[] };
type Dp = { list: { value: string; kind: string; reason: string }[] };

async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}

const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";

/** Any whole number, saved when you leave the box (Enter too). */
function NumberBox({ label, value, unit, min = 1, max, save }: { label: string; value: number; unit?: string; min?: number; max?: number; save: (n: number) => void }) {
  const [v, setV] = useState(String(value));
  useEffect(() => setV(String(value)), [value]);
  const go = () => { const n = Math.round(Number(v)); if (!v.trim() || !Number.isFinite(n) || n < min) { setV(String(value)); return; } const m = max === undefined ? n : Math.min(n, max); setV(String(m)); if (m !== value) save(m); };
  return (
    <span className="flex items-center gap-2 text-body-2-regular text-text-secondary">
      <input type="number" min={min} max={max} step={1} aria-label={tx(label)} value={v} onChange={(e) => setV(e.target.value)} onBlur={go} onKeyDown={(e) => { if (e.key === "Enter") go(); }} className={cx(input, "w-24 text-end")} />
      {unit && tx(unit)}
    </span>
  );
}

/** Removable chips and an "Add" box (topics, Don't pitch). */
function Chips({ label, items, add, remove, ph, titleOf }: { label: string; items: string[]; add: (v: string) => void; remove: (v: string) => void; ph: string; titleOf?: (v: string) => string | undefined }) {
  const [v, setV] = useState("");
  const go = () => { if (v.trim()) { add(v.trim()); setV(""); } };
  return (
    <div className="flex flex-wrap gap-1.5 py-3 pe-3">
      {items.map((p) => <button key={p} type="button" title={titleOf?.(p) ?? t("Remove")} aria-label={t("Remove {p}", { p })} onClick={() => remove(p)} className="flex min-h-9 cursor-pointer items-center gap-1 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary ring-1 ring-border-button-default hover:bg-background-secondary-hover">{p}<span className="text-text-tertiary">✕</span></button>)}
      <input aria-label={tx(label)} placeholder={ph} value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") go(); }} onBlur={go}
        className="h-9 w-48 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />
    </div>
  );
}

/** A labelled box in a Group row that saves when you leave it. */
function Field({ label, value, onChange, onBlur, ph, type = "text", area, hint }: { label: string; value: string; onChange: (v: string) => void; onBlur: () => void; ph?: string; type?: string; area?: boolean; hint?: string }) {
  return (
    area
      ? <Row label={<span title={(hint ? (hint ? (hint ? (hint ? tx(hint) : hint) : hint) : hint) : hint)}>{tx(label)}</span>}><textarea aria-label={tx(label)} rows={3} placeholder={ph} value={value} onChange={(e) => onChange(e.target.value)} onBlur={onBlur} className={cx(input, "h-auto w-full py-2")} /></Row>
      : <Row label={<span title={(hint ? (hint ? (hint ? (hint ? tx(hint) : hint) : hint) : hint) : hint)}>{tx(label)}</span>} value={<input aria-label={tx(label)} type={type} placeholder={ph} value={value} onChange={(e) => onChange(e.target.value)} onBlur={onBlur} className={cx(input, "w-60 text-start font-normal")} />} />
  );
}

export function LivePrSettings() {
  const { openArtifact } = useFrame();
  const [st, setSt] = useState<Settings | null>(null); const [desk, setDesk] = useState<Desk | null>(null);
  const [ov, setOv] = useState<Ov | null>(null); const [dp, setDp] = useState<Dp | null>(null);
  const [err, setErrAt] = useState<{ at: string; msg: string }>({ at: "", msg: "" });
  const setErr = (msg: string, at = "top") => setErrAt({ at, msg });
  const errAt = (at: string) => (err.at === at && err.msg ? <Warn>{err.msg}</Warn> : null); const [loadErr, setLoadErr] = useState(""); const [spErr, setSpErr] = useState(""); const [busy, setBusy] = useState(false);
  const [sp, setSp] = useState<Sp | null>(null);
  const [links, setLinks] = useState<{ g2Url: string; capterraUrl: string; category: string } | null>(null);
  const comps = useView("frame.competitors").data?.rows as { name: string; domain: string }[] | undefined;
  const load = useCallback(() => {
    setLoadErr("");
    Promise.all([api<Settings>("/api/pr/settings"), api<Desk>("/api/pr/desk"), api<Dp>("/api/pr/dont-pitch")])
      .then(([s, d, x]) => { setSt(s); setSp(s.spokesperson); setLinks({ g2Url: s.g2Url, capterraUrl: s.capterraUrl, category: s.category }); setDesk(d); setDp(x); })
      .catch((e) => setLoadErr((e as Error).message));
    api<Ov>("/api/pr/overview").then(setOv).catch(() => {});
  }, []);
  useEffect(load, [load]);
  if (!st || !sp || !links) return loadErr ? <LoadFailed what={t("PR settings")} onRetry={load} /> : <Skeleton rows={5} />;

  // Each section shows its own refusal under it (one at a time), so a scrolled panel never hides it.
  const save = async (patch: Partial<Settings>, at = "top") => {
    setErr("", at);
    try { const next = await api<Settings>("/api/pr/settings", patch); setSt(next); if (patch.topics) void api<Ov>("/api/pr/overview").then(setOv).catch(() => {}); }
    catch (e) { setErr((e as Error).message, at); }
  };
  const saveSp = async () => {
    const s = st.spokesperson;
    if (s.name === sp.name && s.title === sp.title && s.email === sp.email && s.bio === sp.bio) return;
    setSpErr("");
    try { const next = await api<Settings>("/api/pr/settings", { spokesperson: sp }); setSt(next); setSp(next.spokesperson); }
    catch (e) { setSpErr((e as Error).message); }
  };
  const saveLink = (k: "g2Url" | "capterraUrl" | "category") => { if (links[k] !== st[k]) void save({ [k]: links[k] }, "links"); };
  const dontPitch = async (body: { add?: string; remove?: string }) => { setErr("", "dp"); try { setDp(await api<Dp>("/api/pr/dont-pitch", body)); } catch (e) { setErr((e as Error).message, "dp"); } };

  const missing = (ov?.setup ?? []).filter((x) => !x.done && x.id !== "topics" && x.id !== "desk");
  const ready = st.topics.length > 0;
  const done = ready && !!ov && missing.length === 0;
  const spLine = (k: keyof Sp, label: string, o: { ph?: string; type?: string; area?: boolean; hint?: string } = {}) =>
    <Field label={tx(label)} value={sp[k]} onChange={(v) => { setSp({ ...sp, [k]: v }); setSpErr(""); }} onBlur={() => void saveSp()} {...o} />;

  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={done ? t("PR settings") : t("Set up PR")} sub={done ? t("Saved as you type") : t("Your topics and who talks to journalists · then today's story ideas")}
        right={!done ? <Primary label={t("Find story ideas")} disabled={!ready} title={ready ? undefined : t("Add a topic first")} onClick={() => openArtifact("ideas")} /> : undefined} />
      {errAt("top")}

      {missing.length > 0 && (
        <Group>
          {missing.map((m) => <Row key={m.id} label={tx(m.label)} sub={m.why} value={<Primary label={m.id === "sell" ? t("Add what you sell") : t("Open")} variant="secondary" onClick={() => openArtifact(m.id === "sell" ? "company:brain" : "setup")} />} />)}
        </Group>
      )}

      {!st.topics.length && <SuggestedTopics onSaved={load} />}
      <Group title={t("Topics{value1}", { value1: st.topics.length ? ` · ${st.topics.length}` : "" })}>
        <Chips label={t("Add a topic")} ph={t("Add a topic")} items={st.topics} add={(t) => void save({ topics: [...st.topics, t] }, "topics")} remove={(t) => void save({ topics: st.topics.filter((x) => x !== t) }, "topics")} />
      </Group>
      {errAt("topics")}

      <Group title={t("Competitors")} action={<Primary label={t("Edit competitors")} variant="ghost" onClick={() => openArtifact("company:competitors")} />}>
        <Row label={comps === undefined ? t("Reading…") : comps.length ? comps.map((c) => c.name || c.domain).join(", ") : t("None yet")} sub={t("Story ideas also watch the news on these")} />
      </Group>

      <Group title={t("Spokesperson")}>
        {spLine("name", "Name", { ph: t("Their name") })}
        {spLine("title", "Title", { ph: t("Their job title") })}
        {spLine("email", "Email", { ph: "you@company.com", type: "email", hint: t("Journalists reply here") })}
        {spLine("bio", "Bio", { area: true, hint: t("Used in pitches and the podcast guest sheet") })}
      </Group>
      {spErr && <Warn>{spErr}</Warn>}

      <Group title={t("Pitches")}>
        <Row label={<span title={t("Approved pitches over the limit go out the next morning")}>{t("Daily limit")}</span>} value={<NumberBox label={t("Daily limit")} unit={t("a day")} value={st.pitchCap} save={(n) => void save({ pitchCap: n }, "pitches")} />} />
        <Row label={<span title={t("One follow-up, only if they haven't replied")}>{t("Follow-up after")}</span>} value={<NumberBox label={t("Follow-up after")} unit={t("working days")} max={365} value={st.followUpDays} save={(n) => void save({ followUpDays: n }, "pitches")} />} />
        <Row label={t("Approval")} sub={t("Every pitch is approved one by one")} />
      </Group>
      {errAt("pitches")}

      {PRESS_DESK_ON && desk && <PressDesk desk={desk} st={st} save={save} setDesk={setDesk} busy={busy} setBusy={setBusy} setErr={setErr} />}

      <Group title={t("Listings")}>
        <Field label={t("G2 page")} ph={t("https://www.g2.com/products/…")} value={links.g2Url} onChange={(v) => setLinks({ ...links, g2Url: v })} onBlur={() => saveLink("g2Url")} />
        <Field label={t("Capterra page")} ph={t("https://www.capterra.com/p/…")} value={links.capterraUrl} onChange={(v) => setLinks({ ...links, capterraUrl: v })} onBlur={() => saveLink("capterraUrl")} />
        <Field label={t("Category")} hint={t('For "best X software" lists')} ph={t("Contract management")} value={links.category} onChange={(v) => setLinks({ ...links, category: v })} onBlur={() => saveLink("category")} />
      </Group>
      {!links.category && <SuggestedCategory onSaved={load} />}
      {errAt("links")}

      <Group title={t("Don't pitch{value1}", { value1: dp?.list.length ? ` · ${dp.list.length}` : "" })}>
        <Chips label={t("Email or domain")} ph={t("Email or domain")} items={(dp?.list ?? []).map((x) => x.value)} titleOf={(v) => dp?.list.find((x) => x.value === v)?.reason || "Remove"}
          add={(v) => void dontPitch({ add: v })} remove={(v) => void dontPitch({ remove: v })} />
      </Group>
      {errAt("dp")}
    </div>
  );
}

/** The press desk (an address that receives journalist request digests) and its answer rules. Hidden while
 *  PRESS_DESK_ON is off; kept so it comes back as it was. */
function PressDesk({ desk, st, save, setDesk, busy, setBusy, setErr }: { desk: Desk; st: Settings; save: (p: Partial<Settings>) => Promise<void>; setDesk: (d: Desk) => void; busy: boolean; setBusy: (b: boolean) => void; setErr: (e: string) => void }) {
  const make = async () => { setBusy(true); try { setDesk(await api<Desk>("/api/pr/desk", {})); } catch (e) { setErr((e as Error).message); } finally { setBusy(false); } };
  const rows: ReactNode = desk.address ? <>
    <Row label={<span className="font-mono">{desk.address}</span>} sub={t("Request digests arrive here")} value={<CopyButton text={desk.address} />} />
    {desk.paused && <Row label={t("Sending is paused")} sub={t("Ask your GTM Engineers team")} />}
    {desk.sources.map((s) => <Row key={s.source} label={s.source} sub={t("Sign up as a source with this address")} value={<Primary label={t("Sign up")} variant="secondary" href={s.signup} />} />)}
  </> : <Row label={t("Your press desk")} sub={t("An email address that receives request digests for you")} value={<Primary busy={!!busy} label={busy ? t("Setting up…") : t("Set up press desk")} disabled={busy || !desk.ready} title={desk.ready ? undefined : t("Not available yet · ask your GTM Engineers team")} onClick={() => void make()} />} />;
  return (
    <>
      <Group title={t("Press desk")}>{rows}</Group>
      <Group title={t("Answers")}>
        <Row label={t("Daily limit")} value={<NumberBox label={t("Answers a day")} unit={t("a day")} value={st.dailyCap} save={(n) => void save({ dailyCap: n })} />} />
        <Row label={<span title={t("Requests below this fit are hidden")}>{t("Fit bar")}</span>} value={<NumberBox label={t("Fit bar")} min={0} max={100} value={st.minFit} save={(n) => void save({ minFit: n })} />} />
        <Row label={t("Sources")} value={<span className="flex flex-wrap gap-1.5">{Object.keys(st.sources).map((k) => <Primary key={k} label={`${st.sources[k] ? "✓ " : ""}${k}`} variant={st.sources[k] ? "secondary" : "ghost"} onClick={() => void save({ sources: { ...st.sources, [k]: !st.sources[k] } })} />)}</span>} />
        <Row label={t("Every email")} sub={<span title={t("Added to every answer; can't be removed")}>“{OPT_OUT}”</span>} />
      </Group>
      {desk.address && <Done>{t("Replies: BCC {value1} when you reply, so it's tracked", { value1: desk.address })}</Done>}
    </>
  );
}
