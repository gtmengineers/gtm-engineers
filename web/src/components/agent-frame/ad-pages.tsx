"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Ads › Pages for ad groups. Two steps on the keyword plan's ad groups:
//   1 Agree the structure once: a layout (a real page of that kind as the picture), the sections kept, the button, what
//     the headline says; one line per ad group shows what each page will say. Make N pages (free: your AI writes).
//   2 Every page as a picture: Approve (or approve all), Edit opens the editor, one box changes all of them, Publish the
//     approved ones. Published addresses are what the ads link to when the plan is created in Google Ads (paused).
// Server: /api/ads/keyword-plan actions page_look, make_pages {all, redo}, approve_pages, publish_pages, change_pages.
import { RiCheckLine, RiLayoutLine, RiLoader4Line, RiSendPlane2Line } from "@remixicon/react";
import { useEffect, useMemo, useState } from "react";
import { EmptyState, Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { LpCanvas } from "@/components/lp-pages/paint";
import { PagePicture } from "@/components/page-picture";
import { EXAMPLES, TYPES } from "@/lib/lp-examples";
import { baseInput } from "@/lib/lp-gallery";
import { TEMPLATES, type Kind, type LpPage } from "@/lib/lp";
import type { Brand } from "@/lib/lp-render";
import { everyVisible } from "@/lib/poll";
import { Primary } from "./ui";

type Look = { template: string; drop: string[]; button: string; headline: "keyword" | "promise" };
type Grp = { name: string; promise: string; keywords: string[] };
type PageRef = { id: string; url: string; status: string; approved?: boolean };
type PlanRow = { id: string; result: { campaigns: { name: string; adGroups: Grp[] }[]; pages?: Record<string, PageRef>; pageLook?: Look; busy?: { what: string } | null; jobError?: string } | null } | null;

const SECTION: Partial<Record<Kind, string>> = { hero: msg("Top (headline, button)"), logos: msg("Customer logos"), benefits: msg("Benefits"), steps: msg("How it works"), case: msg("Customer story"), quote: msg("Customer quote"), compare: msg("Comparison table"), numbers: msg("Numbers"), speakers: msg("Speakers"), takeaways: msg("What's inside"), form: msg("Form"), calendar: msg("Booking calendar"), tour: msg("Product tour"), cta: msg("Closing button"), faq: msg("Questions"), video: msg("Video"), pricing: msg("Pricing"), problem: msg("The problem"), asset: msg("Cover") };
const LAYOUTS = ["demo", "try", "report", "switch", "roi", "story", "webinar"];

async function post<T>(body: object): Promise<T> {
  const r = await fetch("/api/ads/keyword-plan", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? t("Didn't work"));
  return j as T;
}
const sectionsOf = (t: string) => (TEMPLATES.find((x) => x.key === t)?.build({ you: "", offer: "", buyer: "" }).sections ?? []).map((s) => s.kind);
const ctaOf = (translationValue: string) => (TEMPLATES.find((x) => x.key === translationValue)?.cta ?? t("Book a demo")).split(/ ·| or /)[0]!.trim();
const pictureOf = (t: string) => EXAMPLES.find((x) => TYPES.find((y) => y.key === x.type)?.base === t)?.img;

export function AdPages() {
  const { openArtifact } = useFrame();
  const [plan, setPlan] = useState<PlanRow | undefined>(undefined);
  const [docs, setDocs] = useState<{ pages: LpPage[]; brand: Brand } | null>(null);
  const [editing, setEditing] = useState(false);
  const load = () => {
    void fetch("/api/ads/keyword-plan", { cache: "no-store" }).then((r) => r.json()).then((j) => setPlan(j.plan ?? null)).catch(() => setPlan(null));
    void fetch("/api/abm/lp/pages", { cache: "no-store" }).then((r) => r.json()).then((j) => setDocs({ pages: j.pages ?? [], brand: j.brand })).catch(() => {});
  };
  useEffect(load, []);
  const busy = plan?.result?.busy?.what === "pages";
  useEffect(() => (busy ? everyVisible(load, 4000) : undefined), [busy]);
  if (plan === undefined) return <p className="flex items-center gap-2 py-8 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Opening…")}</p>;
  const groups = (plan?.result?.campaigns ?? []).flatMap((c) => c.adGroups.map((g) => ({ ...g, campaign: c.name })));
  if (!plan || !groups.length) return <EmptyState icon={RiLayoutLine} title={t("No ad groups yet")} hint={t("A keyword plan groups your keywords into ad groups; each one gets its own page here.")} action={<Primary label={t("Open the keyword plan")} variant="secondary" onClick={() => openArtifact("planner")} />} />;
  const pages = plan.result!.pages ?? {};
  const made = groups.filter((g) => pages[g.name]);
  return (
    <div className="@container flex flex-col gap-4" data-ad-pages>
      {plan.result!.jobError && <p role="alert" className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{tx(plan.result!.jobError)}</p>}
      {(!made.length || editing) && !busy
        ? <Structure planId={plan.id} groups={groups} look={plan.result!.pageLook} redo={made.length > 0} onMade={() => { setEditing(false); load(); }} onCancel={made.length ? () => setEditing(false) : undefined} />
        : <Made planId={plan.id} groups={groups} pages={pages} docs={docs} busy={busy} reload={load} onStructure={() => setEditing(true)} />}
    </div>
  );
}

/* ------------------------------------------------------------------ 1 the structure */

function Structure({ planId, groups, look, redo, onMade, onCancel }: { planId: string; groups: (Grp & { campaign: string })[]; look?: Look; redo: boolean; onMade: () => void; onCancel?: () => void }) {
  const [translationValue, setT] = useState(look?.template ?? "demo");
  const [drop, setDrop] = useState<string[]>(look?.drop ?? []);
  const [button, setButton] = useState(look?.button ?? ctaOf(look?.template ?? "demo"));
  const [headline, setHeadline] = useState<Look["headline"]>(look?.headline ?? "keyword");
  const [saving, setSaving] = useState(false);
  const kinds = useMemo(() => [...new Set(sectionsOf(translationValue))], [translationValue]);
  const pick = (k: string) => { setT(k); setDrop([]); setButton(ctaOf(k)); };
  const go = async () => {
    setSaving(true);
    try {
      await post({ id: planId, action: "page_look", look: { template: translationValue, drop, button, headline } });
      await post({ id: planId, action: "make_pages", all: true, redo });
      toast(tn(groups.length, "Making {count} page", "Making {count} pages"), { description: t("Your AI writes each one; they show here as they're ready.") });
      onMade();
    } catch (e) { toast(t("Couldn't start"), { description: (e as Error).message, status: "error" }); } finally { setSaving(false); }
  };
  const chip = (on: boolean) => cx("inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-medium whitespace-nowrap max-lg:h-11", on ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover");
  return (
    <div className="flex flex-col gap-5" data-ad-structure>
      <div><h2 className="text-title-3-medium text-text-primary">{t("One page per ad group")}</h2><p className="text-body-2-regular text-text-tertiary">{t("Agree the structure once; every ad group's page is built from it with its own words")}</p></div>

      <section className="flex flex-col gap-2">
        <h3 className="text-body-medium text-text-primary">{t("Layout")}</h3>
        <div className="grid grid-cols-2 gap-3 @2xl:grid-cols-4">
          {LAYOUTS.map((k) => { const tp = TEMPLATES.find((x) => x.key === k)!; const img = pictureOf(k); return (
            <button key={k} type="button" aria-pressed={translationValue === k} onClick={() => pick(k)} className={cx("flex cursor-pointer flex-col gap-1.5 rounded-2xl p-1.5 text-start", translationValue === k ? "bg-background-secondary-hover ring-2 ring-accent-500" : "hover:bg-background-secondary-default")}>
              <span className="block aspect-[4/3] overflow-hidden rounded-xl bg-background-secondary-default ring-1 ring-black/5">{img && <PagePicture src={img} alt="" loading="lazy" className="w-full object-cover object-top" />}</span>
              <span className="px-1 text-body-2-medium text-text-primary">{tx(tp.name)}</span>
            </button>
          ); })}
        </div>
      </section>

      <section className="flex flex-col gap-2">
        <h3 className="text-body-medium text-text-primary">{t("Sections")}</h3>
        <div className="flex flex-wrap gap-1">{kinds.map((k) => { const on = !drop.includes(k); return (
          <button key={k} type="button" aria-pressed={on} disabled={k === "hero"} onClick={() => setDrop(on ? [...drop, k] : drop.filter((x) => x !== k))} className={cx(chip(on), "disabled:cursor-default")}>{on && <RiCheckLine className="size-4" aria-hidden />}{tx(SECTION[k] ?? k)}</button>
        ); })}</div>
      </section>

      <section className="grid grid-cols-1 gap-3 @2xl:grid-cols-2">
        <label className="flex flex-col gap-1"><span className="text-body-medium text-text-primary">{t("Button")}</span>
          <input value={button} onChange={(e) => setButton(e.target.value.slice(0, 40))} className="h-10 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" /></label>
        <div className="flex flex-col gap-1"><span className="text-body-medium text-text-primary">{t("Headline")}</span>
          <span className="flex gap-1"><button type="button" aria-pressed={headline === "keyword"} onClick={() => setHeadline("keyword")} className={chip(headline === "keyword")} data-hint={msg("Message match: the page repeats what they searched")}>{t("Matches the search")}</button><button type="button" aria-pressed={headline === "promise"} onClick={() => setHeadline("promise")} className={chip(headline === "promise")}>{t("The ad group's promise")}</button></span></div>
      </section>

      <section className="flex flex-col gap-1">
        <h3 className="text-body-medium text-text-primary">{tn(groups.length, "{count} page", "{count} pages")}</h3>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3">
          {groups.slice(0, 25).map((g) => (
            <div key={g.name} className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 border-b border-separator-border py-2.5 last:border-0">
              <span className="w-44 shrink-0 truncate text-body-2-medium text-text-primary" title={g.campaign}>{g.name}</span>
              <span className="min-w-0 flex-1 truncate text-body-2-regular text-text-secondary">“{headline === "keyword" ? (g.keywords[0] ?? g.name) : g.promise}”</span>
              <span className="shrink-0 text-body-2-regular text-text-tertiary">{button || t("No button")}</span>
            </div>
          ))}
        </div>
        {groups.length > 25 && <p className="text-body-2-regular text-text-tertiary">{t("The first 25 ad groups get pages")}</p>}
      </section>

      <div className="flex flex-wrap items-center gap-2">
        <Primary label={redo ? tn(Math.min(groups.length, 25), "Remake {count} page", "Remake {count} pages") : tn(Math.min(groups.length, 25), "Make {count} page", "Make {count} pages")} busy={saving} disabled={saving} onClick={() => void go()} />
        {onCancel && <Primary label={t("Keep the pages I have")} variant="ghost" onClick={onCancel} />}
        <span className="text-body-2-regular text-text-tertiary">{t("Free · your AI writes the words · nothing goes live until you publish")}{redo ? t(" · live pages stay as they are") : ""}</span>
      </div>
    </div>
  );
}

/* ------------------------------------------------------------------ 2 the pages */

function Made({ planId, groups, pages, docs, busy, reload, onStructure }: { planId: string; groups: (Grp & { campaign: string })[]; pages: Record<string, PageRef>; docs: { pages: LpPage[]; brand: Brand } | null; busy: boolean; reload: () => void; onStructure: () => void }) {
  const { openArtifact } = useFrame();
  const [ask, setAsk] = useState(""); const [working, setWorking] = useState("");
  // Sample words left in brackets ("[year]", "[Customer 1]") can't be published: Approve says so instead of failing later.
  const sampleOf = (doc?: LpPage) => (doc ? (JSON.stringify(doc.sections).match(/\[[A-Za-z][^\]"]{0,40}\]/g) ?? []).length : 0);
  const rows = groups.filter((g) => pages[g.name]).map((g) => { const doc = docs?.pages.find((p) => p.id === pages[g.name]!.id); return { g, ref: pages[g.name]!, doc, samples: sampleOf(doc) }; });
  const approved = rows.filter((r) => r.ref.approved && r.ref.status !== "live");
  const toApprove = rows.filter((r) => !r.ref.approved && r.ref.status !== "live" && r.doc && !r.samples);
  const unfinished = rows.filter((r) => r.ref.status !== "live" && r.samples).length;
  const live = rows.filter((r) => r.ref.status === "live").length;
  const act = async (what: string, body: object, done?: (j: any) => void) => {
    setWorking(what);
    try { const j = await post<any>({ id: planId, ...body }); done?.(j); reload(); } catch (e) { toast(t("Didn't work"), { description: (e as Error).message, status: "error" }); } finally { setWorking(""); }
  };
  const change = () => void act("change", { action: "change_pages", instruction: ask }, (j) => { setAsk(""); toast(tn(j.started, "Changing {count} page", "Changing {count} pages"), { description: t("Your AI rewrites each; every change can be undone in the editor.") }); window.setTimeout(reload, 15_000); });
  return (
    <div className="flex flex-col gap-4" data-ad-made>
      <div className="flex flex-wrap items-center gap-2">
        <div className="min-w-0 flex-1"><h2 className="text-title-3-medium text-text-primary">{t("Pages for ad groups")}</h2>
          <p className="text-body-2-regular text-text-tertiary">{[t("{made} of {total} made", { made: rows.length, total: groups.length }), busy ? t("your AI is writing the rest") : "", live ? t("{count} live", { count: live }) : "", approved.length ? t("{count} approved", { count: approved.length }) : "", unfinished ? t("{unfinished} still have sample words", { unfinished }) : ""].filter(Boolean).join(" · ")}</p></div>
        <Primary label={t("Change the structure")} variant="ghost" onClick={onStructure} />
        {toApprove.length > 1 && <Primary label={toApprove.length === rows.length ? t("Approve all {count}", { count: toApprove.length }) : t("Approve {count}", { count: toApprove.length })} variant="secondary" disabled={!!working} onClick={() => void act("approve", { action: "approve_pages", groups: toApprove.map((r) => r.g.name), on: true })} />}
        {(approved.length > 0 || toApprove.length > 0) && <Primary label={t("Publish {value1} approved", { value1: approved.length })} busy={working === "publish"} disabled={!approved.length || !!working} onClick={() => void act("publish", { action: "publish_pages" }, (j) => j.failed?.length ? toast(t("{value1} didn't publish", { value1: j.failed.length }), { description: j.failed.map((f: { group: string; error: string }) => `${f.group}: ${f.error}`).join(" · "), status: "error" }) : toast(t("Published"), { description: t("Each ad links to its page when the plan is created in Google Ads.") }))} />}
      </div>

      {rows.some((r) => r.ref.status !== "live") && <div className="flex items-end gap-2 rounded-2xl bg-background-secondary-default p-2">
        <textarea aria-label={t("Change all pages")} rows={1} value={ask} onChange={(e) => setAsk(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && ask.trim().length > 2) { e.preventDefault(); change(); } }} placeholder={t("Change every draft page… e.g. make the button say Get pricing")}
          className="min-h-10 flex-1 resize-none bg-transparent px-2 py-2 text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
        <button type="button" aria-label={t("Change all pages")} disabled={ask.trim().length < 3 || !!working} onClick={change} className="flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full bg-accent-500 text-white disabled:cursor-default disabled:bg-background-secondary-hover disabled:text-text-tertiary">{working === "change" ? <RiLoader4Line className="size-5 animate-spin motion-reduce:animate-none" aria-hidden /> : <RiSendPlane2Line className="size-5" aria-hidden />}</button>
      </div>}

      <div className="grid grid-cols-1 gap-4 @xl:grid-cols-2 @4xl:grid-cols-3">
        {rows.map(({ g, ref, doc, samples }) => (
          <figure key={g.name} className="flex flex-col gap-2 rounded-2xl p-1.5 hover:bg-background-secondary-default">
            <button type="button" onClick={() => openArtifact(`landing:${ref.id}`, { expand: true })} className="relative block aspect-[4/3] cursor-pointer overflow-hidden rounded-xl bg-background-secondary-default ring-1 ring-black/5">
              {doc && docs ? <LpCanvas input={baseInput({ ...doc, versions: [] } as LpPage, docs.brand)} lazy className="absolute inset-0" label={g.name} /> : <span className="flex size-full items-center justify-center text-body-2-regular text-text-tertiary">{t("Opening…")}</span>}
            </button>
            <figcaption className="flex items-center gap-2 px-1"><span className="min-w-0 flex-1"><span className="block truncate text-body-medium text-text-primary">{g.name}</span><span className="block truncate text-body-2-regular text-text-tertiary">{g.keywords.slice(0, 3).join(", ")}</span></span>
              <Status size="sm" tone={ref.status === "live" ? "good" : ref.approved ? "blue" : samples ? "amber" : "neutral"}>{ref.status === "live" ? t("Live") : ref.approved ? t("Approved") : samples ? t("Sample words") : t("Draft")}</Status></figcaption>
            <span className="flex flex-wrap gap-1 px-1">
              {ref.status !== "live" && (samples && !ref.approved
                ? <Primary label={tn(samples, "Fill {count} sample word", "Fill {count} sample words")} variant="secondary" compact title={t("Words in [brackets] are samples; replace them, or connect your AI to write them")} onClick={() => openArtifact(`landing:${ref.id}`, { expand: true })} />
                : <Primary label={ref.approved ? t("Undo approve") : t("Approve")} variant={ref.approved ? "ghost" : "secondary"} compact disabled={!!working} onClick={() => void act("approve", { action: "approve_pages", groups: [g.name], on: !ref.approved })} />)}
              {!(samples && !ref.approved) && <Primary label={t("Edit")} variant="ghost" compact onClick={() => openArtifact(`landing:${ref.id}`, { expand: true })} />}
              {ref.url && <Primary label={t("Open live")} variant="ghost" compact href={ref.url} />}
            </span>
          </figure>
        ))}
        {busy && groups.filter((g) => !pages[g.name]).slice(0, 3).map((g) => <span key={g.name} className="flex aspect-[4/3] flex-col items-center justify-center gap-2 rounded-2xl bg-background-secondary-default text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-5 animate-spin motion-reduce:animate-none" aria-hidden />{t("Writing {value1}", { value1: g.name })}</span>)}
      </div>
    </div>
  );
}
