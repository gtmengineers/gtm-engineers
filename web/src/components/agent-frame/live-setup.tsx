"use client";
// A real company's set-up forms (live adapter): each agent's set-up part saves with frame.saveSetup and reads back from
// frame.setup; the company's facts, brand, products and ICPs with frame.saveCompany / frame.company; competitors with
// frame.saveCompetitors (Company › Competitors: agent-search/live-competitors.tsx); connections and API keys with their own actions (a key is sealed on the server and only its
// last 4 come back). Same kit look as the demo panels: groups of rows, one blue button, a quiet Saved.
import { ComposioKey, useSignInsOn } from "./flows-modal";
import { toast } from "@/components/agent-ui/base/toast/toast";
import dynamic from "next/dynamic";
import { useEffect, useState, type ReactNode } from "react";
import { runAction, useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import type { Icp } from "@/contracts/frame";
import { ConfirmButton, useUndo } from "@/components/agent-ui/kit/a11y";
import { Done, Group, Line, LoadFailed, Primary, Row, Skeleton, ToolLogo, Warn } from "./ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { flowById } from "./registry";
import { runFlowAnywhere } from "./flows-library";
import { ConnectButton } from "./live-jobs";
import { AdApps } from "./live-onboard";
import { VisitorTools } from "./visitor-tools";
import { AddedTools } from "./added-tools";
import { MemoryPanel } from "./memory";
import { MissingToolRow } from "./always-on";
import { knownTopics, useCompanyProfile, type CompanyProfile } from "./suggest";
import { LANG_CODES, LANGS, t, type Lang, tn, tx, msg } from "@/lib/i18n";

/* ------------------------------------------------------------------ fields */

type F = { k: string; label: string; kind?: "text" | "area" | "list" | "number" | "pick" | "colors"; options?: string[]; ph?: string };
type Spec = { title: string; line: string; fields?: F[]; rows?: { noun: string; fields: F[] }; next?: { label: string; flow?: string; open?: string } };
type Obj = Record<string, unknown>;

const ICP_FIELDS: F[] = [ // data-ok: form fields, not records
  { k: "name", label: msg("Name"), ph: msg("A name for this group of buyers") },
  { k: "titles", label: msg("Job titles"), ph: msg("Job titles, with commas between") },
  { k: "industry", label: msg("Industry"), ph: msg("Their industry") },
  { k: "size", label: msg("Company size"), ph: msg("Number of people") },
  { k: "where", label: msg("Countries"), ph: msg("Where they are") },
];
export const SPECS: Record<string, Spec> = {
  "outbound.icps": { title: "ICPs", line: msg("Who you sell to. Outbound finds people from these."), rows: { noun: "ICP", fields: ICP_FIELDS }, next: { label: msg("Find leads"), flow: "outbound.find" } },
  "outbound.never": { title: msg("Never contact"), line: msg("Customers, partners and anyone you must never email."), fields: [{ k: "list", label: msg("Domains or emails"), kind: "list", ph: "customer.com\nperson@partner.com" }] },
  "outbound.offers": { title: msg("Offers & proof"), line: msg("What a first email offers, and why someone should believe it."), fields: [{ k: "offer", label: msg("Offer (one line)"), ph: msg("What you offer, in one line") }, { k: "link", label: msg("Link"), ph: "yourcompany.com/demo" }, { k: "proof", label: msg("Proof"), kind: "area", ph: msg("A customer result, a number, a quote") }] },
  "outbound.sending": { title: msg("Sending"), line: msg("Where emails go out from. Nothing sends without your yes."), fields: [{ k: "tool", label: msg("Sending tool"), kind: "pick", options: ["Instantly", "Smartlead", "Gmail"] }, { k: "from", label: msg("From name"), ph: "Alex at Acme" }, { k: "cap", label: msg("Emails a day per inbox"), kind: "number", ph: "40" }] },
  "abm.icp": { title: msg("ICPs for ABM"), line: msg("Who your target accounts are. ABM picks accounts from these."), rows: { noun: "ICP", fields: [{ k: "name", label: msg("Name"), ph: msg("A name for these accounts") }, { k: "who", label: msg("Who they are"), ph: msg("Industry, size and where they are") }, { k: "titles", label: msg("Buying group titles"), ph: msg("Job titles, with commas between") }, { k: "pains", label: msg("What hurts"), kind: "area", ph: msg("What makes them buy") }] }, next: { label: msg("Set up ABM"), flow: "abm.setup" } },
  "abm.scoring": { title: msg("Scoring & stages"), line: msg("Points that move an account to Sales ready."), fields: [{ k: "readyAt", label: msg("Sales ready at (points)"), kind: "number", ph: "60" }, { k: "visit", label: msg("Points for a site visit"), kind: "number", ph: "5" }, { k: "reply", label: msg("Points for a reply"), kind: "number", ph: "20" }, { k: "ad", label: msg("Points for an ad click"), kind: "number", ph: "3" }] },
  "abm.visits": { title: msg("Website visits"), line: msg("Connect the visitor tool you already use. Its visits count toward each account's score."), fields: [{ k: "match", label: msg("How sure we must be (%)"), kind: "number", ph: "70" }, { k: "cap", label: msg("Monthly limit ($)"), kind: "number", ph: "100" }] },
  "abm.goal": { title: msg("Goal"), line: msg("What ABM is for this quarter."), fields: [{ k: "goal", label: msg("Goal"), ph: msg("8 opportunities from Tier 1") }, { k: "accounts", label: msg("Target accounts"), kind: "number", ph: "60" }, { k: "by", label: msg("By"), ph: msg("March 31") }] },
  "linkedin.voice": { title: msg("Voice"), line: msg("How your posts sound. Your AI learns it from posts you like."), fields: [{ k: "samples", label: msg("3 posts you wrote or like"), kind: "area", ph: msg("Paste them here, one after another") }, { k: "tone", label: msg("In a few words"), ph: msg("Plain, calm, practical") }, { k: "topics", label: msg("Topics"), kind: "list", ph: msg("One a line") }], next: { label: msg("Plan my week"), flow: "linkedin.plan" } },
  "linkedin.week": { title: msg("Posting days"), line: msg("When posts go out. You approve each one."), fields: [{ k: "days", label: msg("Days"), kind: "list", ph: msg("Tue\nThu") }, { k: "time", label: msg("Time"), ph: msg("8:30 AM") }, { k: "who", label: msg("Posts as"), ph: msg("Your name") }] },
  "newsletter.setup": { title: msg("Newsletter"), line: msg("Your tool, who it goes to and how often."), fields: [{ k: "tool", label: msg("Tool"), kind: "pick", options: ["Mailchimp", "Kit", msg("Something else")] }, { k: "audience", label: msg("Audience or list"), ph: msg("Customers") }, { k: "rhythm", label: msg("How often"), kind: "pick", options: [msg("Weekly"), msg("Every 2 weeks"), msg("Monthly")] }], next: { label: msg("Plan the next issue"), flow: "newsletter.plan" } },
  "creatives.styles": { title: msg("Styles"), line: msg("The looks your pictures use. The first is your main style."), rows: { noun: "style", fields: [{ k: "name", label: msg("Name"), ph: msg("Main") }, { k: "colours", label: msg("Colors"), ph: "#1E2A5A, #F4B400" }, { k: "font", label: msg("Font"), ph: "Inter" }] }, next: { label: msg("Make a carousel"), flow: "creatives.carousel" } },
  "pr.topics": { title: msg("PR topics"), line: msg("What you want to be known for. Story ideas and journalists come from these."), fields: [{ k: "topics", label: msg("Topics"), kind: "list", ph: msg("One a line: the problems you solve") }], next: { label: msg("Find story ideas"), flow: "pr.ideas" } },
};
// Panel kinds (the id before ":") that open a set-up part.
export const SETUP_PANELS: Record<string, Record<string, string>> = {
  outbound: { icps: "outbound.icps", never: "outbound.never", offers: "outbound.offers", sending: "outbound.sending" },
  abm: { icp: "abm.icp", scoring: "abm.scoring", visits: "abm.visits", goal: "abm.goal" },
  linkedin: { voice: "linkedin.voice" },
  newsletter: { setup: "newsletter.setup" },
  creatives: { styles: "creatives.styles" },
};

const inputCls = "h-11 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
const HEX = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;
function Field({ f, value, onChange }: { f: F; value: unknown; onChange: (v: unknown) => void }) {
  const text = Array.isArray(value) ? value.join("\n") : value == null ? "" : String(value);
  return (
    <label className="flex flex-col gap-1.5">
      <span className="text-body-2-medium text-text-secondary">{tx(f.label)}</span>
      {f.kind === "pick" ? (
        <span className="flex flex-wrap gap-2">{f.options!.map((o) => <button key={o} type="button" aria-pressed={text === o} onClick={() => onChange(o)} className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset", text === o ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-secondary-default text-text-secondary ring-transparent")}>{tx(o)}</button>)}</span>
      ) : f.kind === "colors" ? (
        <span className="flex flex-col gap-2">
          {(Array.isArray(value) ? value : []).some((c) => HEX.test(String(c))) && <span className="flex flex-wrap gap-2" aria-hidden>{(value as unknown[]).filter((c) => HEX.test(String(c))).map((c, i) => <span key={i} className="size-8 rounded-lg ring-1 ring-inset ring-black/10" style={{ background: String(c) }} title={String(c)} />)}</span>}
          <textarea rows={2} value={text} placeholder={tx(f.ph ?? "")} spellCheck={false} autoCorrect="off" onChange={(e) => onChange(e.target.value.split(/\n|,/).map((x) => x.trim()))} className={cx(inputCls, "h-auto py-2.5 font-mono")} />
        </span>
      ) : f.kind === "area" || f.kind === "list" ? (
        <textarea rows={f.kind === "area" ? 4 : 3} value={text} placeholder={tx(f.ph ?? "")} onChange={(e) => onChange(f.kind === "list" ? e.target.value.split(/\n|,/).map((x) => x.trim()) : e.target.value)} className={cx(inputCls, "h-auto py-2.5")} />
      ) : (
        <input type={f.kind === "number" ? "number" : "text"} value={text} placeholder={tx(f.ph ?? "")} onChange={(e) => onChange(f.kind === "number" ? (e.target.value === "" ? "" : Number(e.target.value)) : e.target.value)} className={inputCls} />
      )}
    </label>
  );
}
const clean = (v: unknown): unknown => (Array.isArray(v) ? v.map(clean).filter((x) => x !== "" && x != null) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, clean(x)])) : v);
const filled = (o: Obj) => Object.entries(o).some(([k, v]) => k !== "id" && (Array.isArray(v) ? v.length : v !== "" && v != null));

function Fields({ fields, value, set }: { fields: F[]; value: Obj; set: (o: Obj) => void }) {
  return <>{fields.map((f) => <Field key={f.k} f={f} value={value[f.k]} onChange={(v) => set({ ...value, [f.k]: v })} />)}</>;
}
/** "Save brand", "Save ICPs": verb + object, acronyms kept. */
const saveLabel = (translationValue: string) => t("Save {value1}", { value1: tx(/^[A-Z]{2}/.test(translationValue) ? translationValue : translationValue.charAt(0).toLowerCase() + translationValue.slice(1)) });
function RowsEditor({ noun, fields, rows, set }: { noun: string; fields: F[]; rows: Obj[]; set: (r: Obj[]) => void }) {
  const undoable = useUndo();
  return (
    <div className="flex flex-col gap-3">
      {rows.map((r, i) => (
        <Group key={String(r.id ?? i)} title={String(r.name || `${noun.charAt(0).toUpperCase()}${noun.slice(1)} ${i + 1}`)} action={<Primary label={t("Remove {noun}", { noun })} variant="ghost" onClick={() => { const before = rows; set(rows.filter((_, j) => j !== i)); undoable({ message: t("Removed {value1}", { value1: String(r.name || noun) }), run: () => {}, onUndo: () => set(before) }); }} />}>
          <div className="flex flex-col gap-3 py-3"><Fields fields={fields} value={r} set={(o) => set(rows.map((x, j) => (j === i ? o : x)))} /></div>
        </Group>
      ))}
      <div><Primary label={rows.length ? t("Add another {noun}", { noun }) : /^[aeiouAEIOU]/.test(noun) ? t("Add an {noun}", { noun: tx(noun) }) : t("Add a {noun}", { noun: tx(noun) })} variant="secondary" onClick={() => set([...rows, { id: `${noun}-${Date.now().toString(36)}` }])} /></div> {/* not-a-count: whether the form has rows yet */}
    </div>
  );
}

/* ------------------------------------------------------------------ an agent's set-up part */

/** PR's competitors (read only when PR's set-up form is open). */
function Rivals({ value, set }: { value: string[] | undefined; set: (v: string[]) => void }) {
  const comps = useView("frame.competitors").data?.rows;
  useEffect(() => { if (comps && value === undefined) set(comps.map((c) => c.domain)); }, [comps, value, set]);
  return <Field f={{ k: "rivals", label: t("Competitors (their websites)"), kind: "list", ph: "rival.com\nother.com" }} value={value ?? []} onChange={(v) => set(v as string[])} />;
}

/** A set-up part nobody saved yet starts from what the company profile already knows. */
function knownValue(id: string, p: CompanyProfile): unknown {
  const rid = (n: string, i: number) => `${n}-known-${i}`;
  switch (id) {
    case "pr.topics": return { topics: knownTopics(p) };
    case "linkedin.voice": return { tone: p.tone, topics: knownTopics(p) };
    case "outbound.offers": return { offer: p.pitch, link: p.site, proof: p.proof.join("\n") };
    case "outbound.icps": return p.buyers.filter((b) => b.titles).map((b, i) => ({ id: rid("ICP", i), name: b.name, titles: b.titles, industry: b.industry ?? "", size: b.size ?? "" }));
    case "abm.icp": return p.buyers.filter((b) => b.titles).map((b, i) => ({ id: rid("ICP", i), name: b.name, who: [b.industry, b.size].filter(Boolean).join(", "), titles: b.titles }));
    case "creatives.styles": return p.colours.length || p.font ? [{ id: rid("style", 0), name: t("Main"), colours: p.colours.join(", "), font: p.font }] : [];
    default: return undefined;
  }
}

const hasKnown = (v: unknown) => (Array.isArray(v) ? v.length > 0 : !!v && typeof v === "object" && filled(v as Obj));

/** A chat card that depends on a saved set-up part: reads it when the card shows (never on opening the page). */
export function SetupSwitch<T = Record<string, unknown>>({ agent, part, ready, missing }: { agent: string; part: string; ready: (v: T) => ReactNode; missing: ReactNode }) {
  const d = useView("frame.setup", { agent, part }).data?.summary;
  if (!d) return null;
  const v = d.value as T;
  const has = d.saved && v != null && (!Array.isArray(v) || v.length > 0);
  return <>{has ? ready(v) : missing}</>;
}

// The next step after a save: that flow, in this page's chat or on its agent's page.
const runNext = (flow: string) => { const f = flowById(flow); if (f) runFlowAnywhere(f, /^\/agent\/([a-z]+)/.exec(window.location.pathname)?.[1] ?? "chief"); };

export function LiveSetup({ id, onNext = runNext }: { id: string; onNext?: (flow: string) => void }) {
  const [agent, part] = id.split(".") as [string, string];
  // On a phone the panel covers the chat: close it so the next step shows where it runs.
  const { state, closeArtifact } = useFrame();
  const next = (flow: string) => { if (window.innerWidth < 1024) state.open.forEach(closeArtifact); onNext(flow); };
  const spec = SPECS[id]!;
  const savedQ = useView("frame.setup", { agent, part }); const saved = savedQ.data?.summary;
  const [value, setValue] = useState<unknown>(undefined);
  const [rivals, setRivals] = useState<string[] | undefined>(undefined);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [done, setDone] = useState(false);
  const known = useCompanyProfile();
  useEffect(() => {
    if (!saved || value !== undefined) return;
    if (saved.value != null) { setValue(saved.value); return; }
    if (!known.ready) return;
    setValue(knownValue(id, known) ?? (spec.rows ? [] : {}));
  }, [saved, value, spec.rows, known.ready]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!saved && savedQ.error) return <LoadFailed what={spec.title} onRetry={savedQ.refetch} />;
  if (!saved || value === undefined) return <Skeleton rows={3} />;
  const rows = spec.rows ? ((value as Obj[]) ?? []) : null;
  const save = async () => {
    setBusy(true); setErr("");
    try {
      const v = rows ? rows.filter(filled).map((r) => clean(r)) : clean(value);
      // ICPs keep the shape each agent's views read.
      const shaped = id === "outbound.icps" ? (v as Obj[]).map((r) => ({ count: "", ...r }) as unknown as Icp)
        : id === "abm.icp" ? (v as Obj[]).map((r) => ({ tam: 0, crm: 0, win: "", deal: "", cycle: "", share: "", signals: "", samples: [], ...r }))
        : v;
      await runAction("frame.saveSetup", { agent: agent as never, part, value: shaped });
      if (id === "pr.topics" && rivals) await runAction("frame.saveCompetitors", { competitors: rivals.filter(Boolean).map((d) => ({ name: d.replace(/\..*$/, "").replace(/^./, (c) => c.toUpperCase()), domain: d.toLowerCase() })) });
      setDone(true);
    } catch (e) { setErr(e instanceof Error ? e.message : t("Couldn't save · try again")); }
    setBusy(false);
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={tx(spec.title)} sub={saved.saved ? t("Saved for your company") : hasKnown(knownValue(id, known)) ? t("Filled in from what I know · check and save") : t("Not set up yet")} />
      <Line>{tx(spec.line ?? "")}</Line>
      {id === "abm.visits" && <VisitorTools />}
      {rows ? <RowsEditor noun={spec.rows!.noun} fields={spec.rows!.fields} rows={rows} set={(r) => { setValue(r); setDone(false); }} />
        : <div className="flex flex-col gap-3"><Fields fields={spec.fields!} value={(value as Obj) ?? {}} set={(o) => { setValue(o); setDone(false); }} /></div>}
      {id === "pr.topics" && <Rivals value={rivals} set={(v) => { setRivals(v); setDone(false); }} />}
      {err && <Warn>{tx(err)}</Warn>}
      {done ? (
        <div className="flex flex-col gap-2"><Done>{t("Saved")}</Done>{spec.next && <div><Primary label={tx(spec.next.label)} onClick={() => next(spec.next!.flow!)} /></div>}</div>
      ) : <div><Primary label={saveLabel(spec.title)} busy={busy} disabled={busy} onClick={() => void save()} /></div>}
    </div>
  );
}

/* ------------------------------------------------------------------ Company (facts, brand, products, ICPs) */

// Company › Competitors: the list, add, tracking, research and compare on the company's own data.
const LiveCompetitors = dynamic(() => import("@/components/agent-search/live-competitors").then((m) => m.LiveCompetitors), { loading: () => <Skeleton rows={3} /> });

export function LiveCompany({ section = "brain", variant }: { section?: string; variant?: string }) {
  return section === "competitors" ? <LiveCompetitors variant={variant} /> : section === "memory" ? <MemoryPanel /> : <LiveCompanyForm section={section} />;
}

function LiveCompanyForm({ section }: { section: string }) {
  const q = useView("frame.company"); const d = q.data?.summary;
  const [v, setV] = useState<Obj | null>(null);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [done, setDone] = useState(false);
  useEffect(() => { if (d && !v) setV({ ...d.company, colours: d.brand.colours, heading: d.brand.heading, body: d.brand.body, voice: d.brand.voice, products: d.products, icps: d.icps, styles: d.styles }); }, [d, v]);
  if (!d && q.error) return <LoadFailed what={t("your company")} onRetry={q.refetch} />;
  if (!d || !v) return <Skeleton rows={4} />;
  const set = (o: Obj) => { setV(o); setDone(false); };
  const save = async () => {
    setBusy(true); setErr("");
    try {
      const body: Record<string, unknown> = {};
      if (section === "brain" || section === "basics") { body.company = { name: String(v.name ?? ""), site: String(v.site ?? ""), pitch: String(v.pitch ?? ""), audience: String(v.audience ?? ""), market: String(v.market ?? "") }; body.products = ((v.products as Obj[]) ?? []).filter(filled) as never; }
      if (section === "brand") body.brand = { colours: (clean(v.colours) as string[]) ?? [], heading: String(v.heading ?? ""), body: String(v.body ?? ""), voice: String(v.voice ?? "") };
      if (section === "icps") body.icps = ((v.icps as Obj[]) ?? []).filter(filled).map((r) => ({ usedBy: t("Every agent"), ...r })) as never;
      if (section === "style") body.styles = ((v.styles as Obj[]) ?? []).filter(filled).map((r, i) => ({ kind: "Picture", main: i === 0, ...r })) as never;
      await runAction("frame.saveCompany", body as never);
      setDone(true);
    } catch (e) { setErr(e instanceof Error ? e.message : t("Couldn't save · try again")); }
    setBusy(false);
  };
  const title = { brain: t("Company brain"), basics: t("Company brain"), brand: t("Brand"), icps: "ICPs", style: t("Style"), knowledge: t("Knowledge") }[section] ?? t("Company");
  let body: ReactNode;
  if (section === "brand") body = <Fields fields={[{ k: "colours", label: msg("Colors"), kind: "colors", ph: "#1E2A5A\n#F4B400" }, { k: "heading", label: msg("Heading font"), ph: "Inter" }, { k: "body", label: msg("Body font"), ph: "Inter" }, { k: "voice", label: msg("Voice"), kind: "area", ph: msg("Plain, calm, practical") }]} value={v} set={set} />;
  else if (section === "icps") body = <RowsEditor noun="ICP" fields={ICP_FIELDS} rows={(v.icps as Obj[]) ?? []} set={(r) => set({ ...v, icps: r })} />;
  else if (section === "style") body = <RowsEditor noun="style" fields={SPECS["creatives.styles"]!.rows!.fields} rows={(v.styles as Obj[]) ?? []} set={(r) => set({ ...v, styles: r })} />;
  else if (section === "knowledge") body = <Line>{t("Nothing here yet. Your agents add facts as they read your site and the files you add.")}</Line>;
  else body = <>
    <Fields fields={[{ k: "name", label: msg("Company name") }, { k: "site", label: msg("Website"), ph: "yourcompany.com" }, { k: "pitch", label: msg("What you sell, in one line"), ph: msg("What you sell and who it's for") }, { k: "audience", label: msg("Who you sell to"), ph: msg("Job titles and the kind of company") }, { k: "market", label: msg("Where you sell"), ph: msg("Country or region") }]} value={v} set={set} />
    <Group title={t("What you sell")}><div className="flex flex-col gap-3 py-3"><RowsEditor noun="product" fields={[{ k: "name", label: msg("Name") }, { k: "line", label: msg("One line") }, { k: "url", label: msg("Link") }, { k: "price", label: msg("Price") }]} rows={(v.products as Obj[]) ?? []} set={(r) => set({ ...v, products: r })} /></div></Group>
  </>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={tx(title)} sub={section === "brain" || section === "basics" ? t("What every agent knows about your company") : t("Every agent reads this")} />
      {(section === "brain" || section === "basics") && <ReadSite v={v} set={set} />}
      <div className="flex flex-col gap-3">{body}</div>
      {(section === "brain" || section === "basics") && <WriteIn w={d.writeIn} />}
      {err && <Warn>{tx(err)}</Warn>}
      {section !== "knowledge" && (done ? <Done>{t("Saved")}</Done> : <div><Primary label={saveLabel(title)} busy={busy} disabled={busy} onClick={() => void save()} /></div>)}
      {(section === "brain" || section === "basics") && <BrainParts d={d} />}
    </div>
  );
}

/** Regions and more languages beside the app's own twelve; any other language or tone is typed. */
const MORE_LANGS = ["en-GB", "en-AU", "en-CA", "en-IN", "de-AT", "de-CH", "fr-CA", "es-MX", "nl-BE", "pt-BR", "ar", "bg", "cs", "el", "et", "he", "hi", "hr", "hu", "id", "ko", "lt", "lv", "pl", "ro", "ru", "sk", "sl", "sr", "th", "tr", "uk", "vi", "zh-CN", "zh-TW"];
/** A code in its own language ("pt-BR" → "português (Brasil)"); the person's own words as they are. */
const langName = (c: string) => { if (LANGS[c as Lang]) return LANGS[c as Lang].name; if (!/^[a-z]{2}(-[A-Z]{2})?$/.test(c)) return c; try { return new Intl.DisplayNames([c], { type: "language" }).of(c) ?? c; } catch { return c; } };
/** Write in: the language agents write the company's content in, separate from each person's app
 *  language. Per company; the market's language until someone picks one. Saves on pick. */
function WriteIn({ w }: { w?: { lang: string; saved: boolean; market: string } }) {
  const [say, setSay] = useState(""); const [own, setOwn] = useState<string | null>(null);
  if (!w) return null;
  const pick = async (code: string) => {
    setSay("");
    try { await runAction("frame.saveCompany", { writeIn: code || null }); setSay(t("Saved")); }
    catch (e) { setSay(e instanceof Error ? e.message : t("Couldn't save · try again")); }
  };
  return (
    <Group>
      <Row label={<span title={t("The language your agents write emails, posts, pages and ads in. Your own screens keep your language.")}>{t("Write in")}</span>} sub={say || (w.saved ? undefined : t("Your market's language"))}>
        <select aria-label={t("Write in")} value={own !== null ? "own" : w.saved ? w.lang : ""} onChange={(e) => { if (e.target.value === "own") { setOwn(""); return; } setOwn(null); void pick(e.target.value); }}
          className="h-9 w-52 max-w-full rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500">
          <option value="">{t("Market's ({lang})", { lang: langName(w.market) })}</option>
          {LANG_CODES.map((c) => <option key={c} value={c} lang={c}>{LANGS[c].name}</option>)}
          {MORE_LANGS.map((c) => <option key={c} value={c} lang={c}>{langName(c)}</option>)}
          {w.saved && !LANG_CODES.includes(w.lang as Lang) && !MORE_LANGS.includes(w.lang) && <option value={w.lang}>{w.lang}</option>}
          <option value="own">{t("Another language or tone…")}</option>
        </select>
      </Row>
      {own !== null && <Row label={<input autoFocus aria-label={t("Language and tone")} value={own} maxLength={200} onChange={(e) => setOwn(e.target.value)} placeholder={t("e.g. German, informal du")} className="h-9 w-full rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />}
        value={<Primary label={t("Save")} disabled={!own.trim()} onClick={() => void pick(own.trim()).then(() => setOwn(null))} />} />}
    </Group>
  );
}

/** Company brain, when the agents know nothing yet: read the company's site to fill in its name and what it sells. */
function ReadSite({ v, set }: { v: Obj; set: (o: Obj) => void }) {
  const known = [v.pitch, v.audience, v.market].some((x) => String(x ?? "").trim()) || ((v.products as Obj[]) ?? []).some(filled);
  const [url, setUrl] = useState(String(v.site ?? "")); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  if (known) return null;
  const read = async () => {
    setBusy(true); setErr("");
    try {
      const r = await runAction("frame.peekSite", { url: url.trim() });
      if (!r.ok) setErr(r.error || t("Couldn't read that site · check the address"));
      else set({ ...v, site: r.site || url.trim(), name: String(v.name ?? "").trim() && v.name !== "My company" ? v.name : r.name || v.name, pitch: r.pitch || v.pitch });
    } catch (e) { setErr(e instanceof Error ? e.message : t("Couldn't read that site · try again")); }
    setBusy(false);
  };
  return (
    <Group>
      <Row label={t("Your agents don't know your company yet")} sub={err || t("Read your site to fill this in, then check it and save")}>
        <span className="flex items-center gap-2">
          <input aria-label={t("Your website")} value={url} placeholder={"yourcompany.com"} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && url.trim()) void read(); }}
            className="h-9 w-44 rounded-lg bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />
          <Primary label={t("Read my site")} busy={busy} disabled={busy || !url.trim()} onClick={() => void read()} />
        </span>
      </Row>
    </Group>
  );
}

/** The rest of the company brain, one row each: what's saved, and the button that opens it. */
function BrainParts({ d }: { d: NonNullable<ReturnType<typeof useView<"frame.company">>["data"]>["summary"] }) {
  const { openArtifact } = useFrame();
  const n = (x: unknown[] | undefined, one: string, many: string) => (x?.length ? `${x.length} ${x.length === 1 ? one : many}` : t("None yet"));
  const parts: [string, string, string][] = [
    [msg("Brand"), d.brand.voice || d.brand.colours?.length ? msg("Colors, fonts and voice saved") : msg("None yet"), "company:brand"],
    ["ICPs", d.icps?.length ? tn(d.icps.length, "{count} ICP", "{count} ICPs") : t("None yet"), "company:icps"],
    [msg("Competitors"), msg("Who you're up against"), "company:competitors"],
    [msg("Style"), d.styles?.length ? tn(d.styles.length, "{count} style", "{count} styles") : t("None yet"), "company:style"],
    [msg("Knowledge"), msg("Facts your agents pick up from your site and files"), "company:knowledge"],
    [msg("Memory"), msg("What your agents remember from your chats"), "company:memory"],
  ];
  return (
    <Group title={t("Also in your company brain")}>
      {parts.map(([label, sub, open]) => <Row key={open} label={tx(label)} sub={tx(sub)}><Primary label={t("Open {value1}", { value1: label === "ICPs" ? "ICPs" : tx(label).toLowerCase() })} variant="ghost" onClick={() => openArtifact(open)} /></Row>)}
    </Group>
  );
}

/* ------------------------------------------------------------------ Connections and keys */

const AI_ROW = /^(claude|chatgpt|codex|openai)\b/i;
/** Settings › Connections: one list of tools (logo, name, status, one button); keys and added tools open only when asked. */
export function LiveConnections() {
  const { openSettings } = useFrame();
  const signIns = useSignInsOn();
  const q = useView("frame.connections"); const d = q.data;
  const keys = useView("frame.keys").data?.rows ?? [];
  const [busy, setBusy] = useState<string | null>(null);
  const [manage, setManage] = useState<string | null>(null);
  const [addKey, setAddKey] = useState(false); const [addTool, setAddTool] = useState(false);
  if (!d) return q.error ? <LoadFailed what={t("connections")} onRetry={q.refetch} /> : <Skeleton rows={4} />;
  const off = async (id: string) => { setBusy(id); await runAction("frame.removeConnection", { id }).catch((e: Error) => toast(t("Couldn't disconnect: {value1}", { value1: e.message || "try again" }))); setBusy(null); setManage(null); };
  const status = (c: (typeof d.rows)[number]) => {
    if (AI_ROW.test(c.tool)) return t("Set up in Your AI");
    const st = c.state === "on" ? t("Connected") : c.state === "soon" ? t("Coming soon") : c.state === "failing" || c.state === "signedout" ? t("Needs a new sign-in") : t("Not connected");
    return [st, c.used ? tx(c.used) : "", keys.some((k) => k.tool === c.tool) ? t("key saved") : ""].filter(Boolean).join(" · ");
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Connections")} sub={t("{value1} of {value2} on", { value1: d.summary.on, value2: d.summary.total })}
        right={<span className="flex flex-wrap gap-1">
          <Primary compact label={t("Add a key")} variant="ghost" onClick={() => setAddKey(!addKey)} />
          <Primary compact label={t("Add a tool")} variant="ghost" onClick={() => setAddTool(!addTool)} />
        </span>} />
      {!signIns && <ComposioKey />}
      <Group>
        {d.rows.map((c) => (c.id === "gads" || c.id === "lads") ? (
          // Google Ads and LinkedIn Ads: the company's own app (how-to, sign-in address, scopes), never a broken consent page.
          <div key={c.id} className="border-b border-separator-border last:border-b-0"><AdApps only={c.id === "gads" ? "google-ads" : "linkedin"} /></div>
        ) : (
          <div key={c.id} className="flex flex-col border-b border-separator-border last:border-b-0">
            <Row className="border-b-0" label={<span className="flex items-center gap-2"><ToolLogo name={c.tool} size={24} />{c.tool}</span>} sub={status(c)}>
              {AI_ROW.test(c.tool) ? <Primary label={t("Open Your AI")} variant="ghost" onClick={() => openSettings("ai")} />
                : c.state === "on" ? <Primary label={manage === c.id ? t("Close") : t("Manage")} variant="ghost" onClick={() => setManage(manage === c.id ? null : c.id)} />
                : c.state !== "soon" ? <ConnectButton id={c.id} /> : null}
            </Row>
            {manage === c.id && c.state === "on" && (
              <div className="flex flex-wrap gap-2 pb-3 pe-3">
                <ConfirmButton label={t("Disconnect")} question={t("Disconnect {value1}?", { value1: c.tool })} disabled={busy === c.id} onConfirm={() => void off(c.id)} />
              </div>
            )}
          </div>
        ))}
        {!d.rows.length && <Row label={t("No tools to connect yet")} />}
        {/* Everywhere, desktop and server: a tool we don't list, we connect on a call. */}
        <MissingToolRow />
      </Group>
      {signIns && <ComposioKey />}
      <LiveKeys inConnections open={addKey} onOpen={setAddKey} />
      <AddedTools adding={addTool} onAdding={setAddTool} />
    </div>
  );
}

/** Keys for tools billed to the company directly. In Connections it shows only once a key exists or Add a key is pressed. */
export function LiveKeys({ inConnections = false, open: openProp, onOpen }: { inConnections?: boolean; open?: boolean; onOpen?: (v: boolean) => void } = {}) {
  const rows = useView("frame.keys").data?.rows;
  const [openSelf, setOpenSelf] = useState(false);
  const open = openProp ?? openSelf; const setOpen = onOpen ?? setOpenSelf;
  const [tool, setTool] = useState(""); const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [saved, setSaved] = useState("");
  const add = async () => {
    setBusy(true); setErr("");
    try { const r = await runAction("frame.saveKey", { tool: tool.trim(), key: key.trim() }); setSaved(t("{value1} key saved · {value2}", { value1: tool.trim(), value2: r.masked })); setTool(""); setKey(""); setOpen(false); }
    catch (e) { setErr(e instanceof Error ? e.message : t("Couldn't save · try again")); }
    setBusy(false);
  };
  const masked = (k: string) => (k.startsWith("•") ? k : `••••${k.replace(/[^A-Za-z0-9]/g, "").slice(-4)}`);
  const any = !!rows?.length;
  if (inConnections && !any && !open && !saved) return null;
  return (
    <Group title={t("Keys")} action={open ? <Primary compact label={t("Cancel")} variant="ghost" onClick={() => { setOpen(false); setErr(""); }} /> : !inConnections ? <Primary compact label={t("Add a key")} variant="ghost" onClick={() => { setOpen(true); setSaved(""); }} /> : undefined}>
      {any && <p className="py-2 pe-3 text-body-2-regular text-text-tertiary">{t("Billed to you directly · only the last 4 show")}</p>}
      {(rows ?? []).map((k) => <Row key={k.tool} label={k.tool} sub={`${masked(k.key)}${k.by ? t(" · added by {name}", { name: k.by }) : ""}`}><ConfirmButton label={t("Remove key")} question={t("Remove the {value1} key?", { value1: k.tool })} onConfirm={() => void runAction("frame.removeKey", { tool: k.tool })} /></Row>)}
      {rows && !any && !open && <Row label={t("No keys yet.")} />} {/* not-a-count: empty or not */}
      {saved && !open && <div className="py-2 pe-3"><Done>{saved}</Done></div>}
      {open && (
        <div className="flex flex-col gap-3 py-3 pe-3">
          <Field f={{ k: "tool", label: t("Tool"), ph: t("e.g. Slack") }} value={tool} onChange={(v) => setTool(String(v))} />
          <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("API key")}</span><input type="password" autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} className={inputCls} placeholder={t("Paste the key")} /></label>
          {err && <Warn>{tx(err)}</Warn>}
          {!any && <span className="text-body-2-regular text-text-tertiary">{t("Billed to you directly · only the last 4 show")}</span>}
          <div><Primary label={t("Save key")} busy={busy} disabled={busy || !tool.trim() || !key.trim()} onClick={() => void add()} /></div>
        </div>
      )}
    </Group>
  );
}
