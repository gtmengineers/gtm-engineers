"use client";
import { msg, t, tn, tx } from "@/lib/i18n";
// Outbound's set-up screens on a real company's own engine data, in the new look. Same routes as the
// old screens, so plays, Find, campaign plans and sending read what's saved here (not the frame's set-up store):
//   ICPs          = components/outbound-icps.tsx editor (GET/POST /api/outbound/icps: save, duplicate, archive)
//   Never contact = setup's do-not-contact list (GET /api/outbound/setup?never=1, POST dnc / dnc_remove); excludedDomains
//                   reads the same records, so sends and sequencer columns skip them
//   Offers        = components/outbound-offer.tsx (GET/POST /api/outbound/offer); "Write 3" = the company's own AI
//   Sending plan  = components/outbound-sending.tsx (GET/POST /api/outbound/sending: planner, mailboxes, ramp, checks);
//                   "Run today's step" changes caps in Instantly, so it asks first and says what changes
//   Segments      = components/outbound-segments.tsx + saved views (POST /api/outbound/segments propose/save, tableops
//                   views); propose = the company's own AI writing one angle per group, free
// Only for a signed-in company (live-resolve.tsx).
import { useEffect, useState } from "react";
import { ConfirmButton, EmptyState, Status, useFrame } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row, Tabs, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { RiCalendarLine, RiFilter3Line } from "@remixicon/react";
import { area, day, input, Loading, Note, nf, plural, Problem, send, useGet } from "./live-bits";
import { fromSource, Suggested, useCompanyProfile, type Buyer } from "@/components/agent-frame/suggest";

const joinL = (a?: string[]) => (a ?? []).join(", ");
const splitL = (s: string) => s.split(/[,\n]/).map((x) => x.trim()).filter(Boolean);
const pill = (on: boolean) => `min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ${on ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`;
function Pills({ label, value, opts, set }: { label: string; value?: string; opts: [string, string, string?][]; set: (v: string) => void }) {
  return <span role="radiogroup" aria-label={tx(label)} className="flex flex-wrap gap-1.5">{opts.map(([k, l, h]) => <button key={k} type="button" role="radio" aria-checked={value === k} title={h} onClick={() => set(k)} className={pill(value === k)}>{tx(l)}</button>)}</span>;
}

/* ================================================================ ICPs */

/** "200–2,000" → 200 and 2000. */
const sizeRange = (s?: string) => { const n = (s ?? "").replace(/,/g, "").match(/\d+/g)?.map(Number) ?? []; return { employees_min: n[0], employees_max: n[1] }; };
const icpOf = (b: Buyer, offer: string): { name: string; fields: Fields } => ({ name: b.name || b.titles, fields: { offer: offer || undefined, titles: splitL(b.titles), industries: b.industry ? [b.industry] : undefined, ...sizeRange(b.size) } });

type Fields = { offer?: string; industries?: string[]; employees_min?: number; employees_max?: number; countries?: string[]; titles?: string[]; pains?: string[]; signals?: string[]; [k: string]: unknown };
type Icp = { id: string; name: string; fields: Fields; archived: boolean };
const LISTS: [keyof Fields, string, string][] = [["titles", msg("Job titles"), msg("VP Sales, Head of Growth")], ["industries", msg("Industries"), msg("Software, Logistics")], ["countries", msg("Countries"), msg("United States, Canada")], ["pains", msg("Pains"), msg("What hurts today")], ["signals", msg("Signals to watch"), msg("Hiring, new funding")]];

export function LiveIcps() {
  const { d, err, load } = useGet<{ icps: Icp[] }>("/api/outbound/icps");
  const [v, setV] = useState<{ id?: string; name: string; fields: Fields } | null>(null);
  const [text, setText] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(""); const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  const active = (d?.icps ?? []).filter((x) => !x.archived), archived = (d?.icps ?? []).filter((x) => x.archived);
  const open = (x: { id?: string; name: string; fields: Fields }) => { setV(x); setText(Object.fromEntries(LISTS.map(([k]) => [k, joinL(x.fields[k] as string[])]))); setProblem(""); setDone(""); };
  useEffect(() => { if (d && !v && active[0]) open(active[0]); }, [d]); // eslint-disable-line react-hooks/exhaustive-deps
  const act = async (body: Record<string, unknown>, msg: string, after?: (j: any) => void) => {
    setBusy(String(body.action)); setProblem(""); setDone("");
    const r = await send("/api/outbound/icps", body); setBusy("");
    if (!r.ok) return setProblem(r.error);
    setDone(msg); after?.(r.j); await load();
  };
  const known = useCompanyProfile();
  if (!d) return err ? <LoadFailed what={t("your ICPs")} onRetry={() => void load()} /> : <Loading />;
  const useBuyers = async () => {
    setBusy("save"); setProblem(""); setDone("");
    for (const b of known.buyers) { const r = await send("/api/outbound/icps", { action: "save", icp: icpOf(b, known.pitch) }); if (!r.ok) { setProblem(r.error); break; } }
    setBusy(""); setDone(t("ICP saved")); await load();
  };
  const setF = (p: Partial<Fields>) => v && setV({ ...v, fields: { ...v.fields, ...p } });
  const save = () => { if (!v) return; const fields = { ...v.fields, ...Object.fromEntries(LISTS.map(([k]) => [k, splitL(text[k as string] ?? "")])) }; void act({ action: "save", icp: { ...v, fields } }, t("ICP saved"), (j) => open({ id: j.id, name: j.name, fields: j.fields ?? fields })); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title="ICPs" sub={tn(active.length, "{count} ICP", "{count} ICPs")} right={<span className="flex flex-wrap gap-2"><Primary label={t("New ICP")} variant={v ? "ghost" : "secondary"} onClick={() => open({ name: "", fields: {} })} />{v && <Primary busy={busy === "save"} label={busy === "save" ? t("Saving…") : t("Save ICP")} disabled={!!busy || !v.name.trim()} onClick={save} />}</span>} />
      {active.length > 0 && <Pills label="ICPs" value={v?.id ?? "__new"} opts={active.map((x) => [x.id, x.name])} set={(id) => { const x = active.find((i) => i.id === id); if (x) open(x); }} />}
      <Problem text={problem} />
      {done && <Note>{tx(done)}</Note>}
      {!v && !active.length && known.buyers.length > 0 ? <Suggested title={t("Who I think you sell to")} items={known.buyers.map((b) => [b.name, b.titles].filter(Boolean).join(" · "))} source={fromSource(known, "buyers")} busy={busy === "save"} useLabel={known.buyers.length > 1 ? t("Save these ICPs") : t("Save this ICP")} onUse={() => void useBuyers()} onEdit={() => open(icpOf(known.buyers[0]!, known.pitch))} />
        : !v ? <EmptyState icon={RiFilter3Line} title={t("No ICP yet")} hint={t("Who you sell to. Find, plays and campaign plans start from it.")} /> : (
        <>
          <Group title={v.id ? t("Edit ICP") : t("New ICP")}>
            <Row label={t("Name")}><input aria-label={t("ICP name")} className={`${input} min-w-[14rem] flex-1`} placeholder={t("Heads of finance at mid-size software")} value={v.name} onChange={(e) => setV({ ...v, name: e.target.value })} /></Row>
            <Row label={t("What you sell them")}><input aria-label={t("What you sell them")} className={`${input} min-w-[14rem] flex-1`} value={v.fields.offer ?? ""} onChange={(e) => setF({ offer: e.target.value })} /></Row>
            {LISTS.map(([k, label, ph]) => <Row key={k as string} label={tx(label)} sub={t("Comma-separated")}><input aria-label={tx(label)} className={`${input} min-w-[14rem] flex-1`} placeholder={tx(ph)} value={text[k as string] ?? ""} onChange={(e) => setText({ ...text, [k as string]: e.target.value })} /></Row>)}
            <Row label={t("Company size")} sub={t("People")}>
              <span className="flex items-center gap-2">
                <input aria-label={t("Fewest people")} type="number" min={1} className={`${input} w-24`} value={v.fields.employees_min ?? ""} onChange={(e) => setF({ employees_min: Number(e.target.value) || undefined })} />
                <span className="text-body-2-regular text-text-tertiary">{t("to")}</span>
                <input aria-label={t("Most people")} type="number" min={1} className={`${input} w-24`} value={v.fields.employees_max ?? ""} onChange={(e) => setF({ employees_max: Number(e.target.value) || undefined })} />
              </span>
            </Row>
          </Group>
          {v.id && <div className="flex flex-wrap gap-2">
            {v.id && <Primary busy={busy === "duplicate"} label={busy === "duplicate" ? t("Copying…") : t("Duplicate ICP")} variant="ghost" disabled={!!busy} onClick={() => void act({ action: "duplicate", id: v.id }, t("Copied"))} />}
            {v.id && <Primary busy={busy === "archive"} label={busy === "archive" ? t("Archiving…") : t("Archive ICP")} variant="ghost" disabled={!!busy || active.length < 2} title={active.length < 2 ? t("Keep at least one ICP") : undefined} onClick={() => void act({ action: "archive", id: v.id, archived: true }, t("Archived"), () => setV(null))} />}
          </div>}
        </>
      )}
      {archived.length > 0 && (
        <Group title={t("Archived")}>
          {archived.map((x) => <Row key={x.id} label={x.name}><Primary label={t("Restore")} variant="ghost" disabled={!!busy} onClick={() => void act({ action: "archive", id: x.id, archived: false }, t("{value1} restored", { value1: x.name }))} /></Row>)}
        </Group>
      )}
    </div>
  );
}

/* ================================================================ Never contact */

type Never = { entries: { id: string; kind: string; value: string }[]; customers: number };

export function LiveNever() {
  const { d, err, load } = useGet<Never>("/api/outbound/setup?never=1");
  const [add, setAdd] = useState(""); const [find, setFind] = useState("");
  const [busy, setBusy] = useState(""); const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  if (!d) return err ? <LoadFailed what={t("your never-contact list")} onRetry={() => void load()} /> : <Loading />;
  const go = async () => {
    setBusy("add"); setProblem(""); setDone("");
    const r = await send("/api/outbound/setup", { action: "dnc", entries: splitL(add) }); setBusy("");
    if (!r.ok) return setProblem(r.error);
    setAdd(""); setDone(t("{value1} added", { value1: tn(Number(r.j.added) || 0, "{count} entry", "{count} entries") })); await load();
  };
  const remove = async (id: string) => { setBusy(id); setProblem(""); const r = await send("/api/outbound/setup", { action: "dnc_remove", id }); setBusy(""); if (!r.ok) setProblem(r.error); await load(); };
  const shown = d.entries.filter((e) => !find.trim() || e.value.toLowerCase().includes(find.trim().toLowerCase()));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Never contact")} sub={<span className="tabular-nums" title={t("Customers are left out of cold sends too")}>{tn(d.entries.length, "{count} entry", "{count} entries")}{d.customers ? t(" · {value} left out too", { value: tn(d.customers, "{count} customer", "{count} customers") }) : ""}</span>} />
      <Problem text={problem} />
      {done && <Note>{tx(done)}</Note>}
      <Group title={t("Add")}>
        <div className="flex flex-col gap-2 py-2.5 pe-3">
          <textarea aria-label={t("Websites or emails")} className={area} placeholder={t("partner.com\nperson@company.com")} title={t("Websites or emails, one a line")} value={add} onChange={(e) => setAdd(e.target.value)} />
          <div><Primary busy={busy === "add"} label={busy === "add" ? t("Adding…") : t("Add to never contact")} variant="secondary" disabled={!!busy || !add.trim()} onClick={() => void go()} /></div>
        </div>
      </Group>
      {d.entries.length > 0 && (
        <Group title={t("On the list")}>
          {d.entries.length > 8 && <div className="py-2 pe-3"><input aria-label={t("Search the list")} className={`${input} w-full`} placeholder={t("Search")} value={find} onChange={(e) => setFind(e.target.value)} /></div>}
          {shown.slice(0, 300).map((e) => <Row key={e.id} label={e.value} sub={e.kind === "person" ? t("Email") : t("Website")}><Primary busy={busy === e.id} label={busy === e.id ? t("Removing…") : t("Remove")} variant="ghost" disabled={!!busy} onClick={() => void remove(e.id)} /></Row>)}
          {shown.length > 300 && <Row label={<span className="text-text-tertiary">{t("{value1} more · search to find one", { value1: nf(shown.length - 300) })}</span>} />}
        </Group>
      )}
    </div>
  );
}

/* ================================================================ Offers & proof */

type OfferType = "asset" | "front_end" | "free_sample";
type Answers = { saturation?: "low" | "some" | "high"; demand?: "capture" | "generation"; different?: "clearly" | "somewhat" | "same"; guarantee?: boolean };
type Offer = { id?: string; icp_id?: string | null; type: OfferType; promise: string; asset_url: string | null; answers: Answers };
type Proof = { id?: string; client: string; kind: string | null; result: string; timeframe: string | null; ok_to_name: boolean };
const TYPES: [OfferType, string, string][] = [["front_end", msg("A free first step"), msg("A free pilot, a free first campaign, or a small paid trial")], ["free_sample", msg("A sample of your work"), msg("Do a small piece of the work and send the result")], ["asset", msg("Something to look at"), msg("A case study, playbook or short demo video")]];
const QS: { key: "saturation" | "demand" | "different"; label: string; opts: [string, string, string][] }[] = [ // data-ok: the questions on screen, not records
  { key: "saturation", label: msg("Sales emails they get"), opts: [["low", msg("Hardly any"), msg("Few sellers reach out to them")], ["some", msg("A few a week"), msg("They get pitched now and then")], ["high", msg("Many every day"), msg("Their inbox is full of pitches")]] },
  { key: "demand", label: msg("When they buy"), opts: [["generation", msg("Any time"), msg("Everyone wants more of it")], ["capture", msg("Only when they need it"), msg("They must have the problem now")]] },
  { key: "different", label: msg("Against others"), opts: [["clearly", msg("Nobody else offers this"), msg("It stands out")], ["somewhat", msg("Better than most"), msg("A better version of something they know")], ["same", msg("Much the same"), msg("Hard to tell apart")]] },
];
/** The old screen's reply estimate (pipeline/outbound/offer.ts score), in words. */
function expect(type: OfferType, a: Answers) {
  if (!a.saturation || !a.demand || !a.different) return null;
  const market = { low: 8, some: 5, high: 2 }[a.saturation];
  const offer = Math.min(10, { free_sample: 3, front_end: 3, asset: 2 }[type] + { generation: 3, capture: 1 }[a.demand] + { clearly: 4, somewhat: 2, same: 0 }[a.different] + (a.guarantee ? 1 : 0));
  const textValue = offer + market;
  const per = textValue >= 15 ? t("750 or fewer") : textValue >= 11 ? "750–1,500" : textValue >= 7 ? "1,500–3,000" : "3,000+";
  const tip = !a.guarantee ? t("Money back if it doesn't work would raise this.") : a.different !== "clearly" ? t("An offer that stands out more would raise this.") : type === "asset" ? t("A free first step usually beats something to look at.") : "";
  return { text: t("About 1 interested reply per {per} people emailed", { per }), tip };
}
const BLANK: Offer = { type: "front_end", promise: "", asset_url: null, answers: {} };
const NO_PROOF: Proof = { client: "", kind: "", result: "", timeframe: "", ok_to_name: false };

export function LiveOffers() {
  const { openSettings } = useFrame();
  const { d, err, load } = useGet<{ offers: Offer[]; proof: Proof[] }>("/api/outbound/offer");
  const { d: icps } = useGet<{ icps: Icp[] }>("/api/outbound/icps");
  const [v, setV] = useState<Offer | null>(null);
  const [ideas, setIdeas] = useState<string[]>([]);
  const [n, setN] = useState<Proof>(NO_PROOF);
  const [busy, setBusy] = useState(""); const [problem, setProblem] = useState(""); const [done, setDone] = useState(""); const [noAi, setNoAi] = useState(false);
  useEffect(() => { if (d && !v) setV(d.offers[0] ?? BLANK); }, [d, v]);
  if (!d || !v) return err ? <LoadFailed what={t("your offers")} onRetry={() => void load()} /> : <Loading />;
  const set = (p: Partial<Offer>) => { setV({ ...v, ...p }); setDone(""); };
  const ans = (p: Partial<Answers>) => set({ answers: { ...v.answers, ...p } });
  const call = async (body: Record<string, unknown>, msg: string, after?: (j: any) => void) => {
    setBusy(String(body.action)); setProblem(""); setDone(""); setNoAi(false);
    const r = await send("/api/outbound/offer", body); setBusy("");
    if (!r.ok) { if (/connect your/i.test(r.error)) setNoAi(true); return setProblem(r.error); }
    if (msg) setDone(msg); after?.(r.j); await load();
  };
  const e = expect(v.type, v.answers);
  const activeIcps = (icps?.icps ?? []).filter((x) => !x.archived);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Offers & proof")} sub={`${tn(d.offers.length, "{count} offer", "{count} offers")} · ${tn(d.proof.length, "{count} result", "{count} results")}`} right={<span className="flex flex-wrap gap-2">{d.offers.length > 0 && <Primary label={t("New offer")} variant="ghost" onClick={() => { setV(BLANK); setIdeas([]); }} />}<Primary busy={busy === "save_offer"} label={busy === "save_offer" ? t("Saving…") : t("Save offer")} disabled={!!busy || !v.promise.trim()} onClick={() => void call({ action: "save_offer", offer: v }, t("Offer saved"), (j) => setV(j.offer))} /></span>} />
      {d.offers.length > 1 && <Pills label={t("Offers")} value={v.id ?? "__new"} opts={d.offers.map((o, i) => [o.id ?? String(i), t("Offer {value1}", { value1: i + 1 }), o.promise])} set={(id) => { const o = d.offers.find((x) => x.id === id); if (o) { setV(o); setIdeas([]); } }} />}
      <Problem text={problem} />
      {noAi && <div><Primary label={t("Connect your AI")} variant="secondary" onClick={() => openSettings("ai")} /></div>}
      {done && <Note>{tx(done)}</Note>}
      <Group title={v.id ? t("Offer") : t("New offer")}>
        {activeIcps.length > 1 && <Row label={t("For")}><select aria-label="ICP" className={`${input} min-w-[12rem]`} value={v.icp_id ?? ""} onChange={(x) => set({ icp_id: x.target.value || null })}><option value="">{t("Any ICP")}</option>{activeIcps.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></Row>}
        <Row label={t("Kind")}><Pills label={t("Kind of offer")} value={v.type} opts={TYPES} set={(t) => set({ type: t as OfferType })} /></Row>
        <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3">
          <span className="text-body-2-medium text-text-secondary" title={t("The first thing they can say yes to")}>{t("In one line")}</span>
          <input aria-label={t("Your offer in one line")} className={`${input} w-full`} placeholder={t("A free first campaign to 200 of your buyers")} value={v.promise} onChange={(x) => set({ promise: x.target.value })} />
          {ideas.length > 0 && <span className="flex flex-col gap-1.5">{ideas.map((x) => <button key={x} type="button" aria-pressed={v.promise === x} onClick={() => set({ promise: x })} className={`cursor-pointer rounded-xl px-3 py-2 text-start text-body-2-regular ${v.promise === x ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-primary"}`}>{x}</button>)}</span>}
          <div><Primary busy={busy === "suggest"} label={busy === "suggest" ? t("Writing…") : ideas.length ? t("Write 3 more") : t("Write 3 offers")} variant="ghost" title={t("Your AI writes them from what you sell · free")} disabled={!!busy} onClick={() => void call({ action: "suggest", type: v.type }, "", (j) => setIdeas(j.promises ?? []))} /></div>
          {(v.type === "asset" || v.asset_url) && <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Link to it")} className={`${input} w-full`} placeholder="https://…" value={v.asset_url ?? ""} onChange={(x) => set({ asset_url: x.target.value })} />}
        </div>
        {QS.map((q) => <Row key={q.key} label={tx(q.label)}><Pills label={tx(q.label)} value={v.answers[q.key]} opts={q.opts} set={(c) => ans({ [q.key]: c } as Partial<Answers>)} /></Row>)}
        <Row label={t("Money back")}><Pills label={t("Money back")} value={v.answers.guarantee ? "yes" : v.answers.guarantee === false ? "no" : undefined} opts={[["yes", t("Yes"), t("They only pay if it works")], ["no", t("No"), t("No guarantee")]]} set={(c) => ans({ guarantee: c === "yes" })} /></Row>
      </Group>
      {e ? <p className="px-1 text-body-2-regular text-text-secondary" title={e.tip || undefined}>{e.text}</p> : <Note>{t("Answer the questions to see replies to expect.")}</Note>}
      {v.id && <div className="flex flex-wrap gap-2">
        {v.id && <ConfirmButton label={busy === "delete_offer" ? t("Deleting…") : t("Delete offer")} question={t("Delete this offer?")} yes={t("Delete")} disabled={!!busy} onConfirm={() => void call({ action: "delete_offer", id: v.id }, t("Offer deleted"), () => setV(null))} />}
      </div>}
      <Group title={t("Results you can mention")}>
        {d.proof.map((p) => (
          <Row key={p.id} label={`${p.client}${p.kind ? ` · ${p.kind}` : ""}`} sub={`${p.result}${p.timeframe ? t(" in {value1}", { value1: p.timeframe }) : ""}`}>
            <span className="flex items-center gap-1">
              <label className="flex min-h-9 cursor-pointer items-center gap-1.5 px-1 text-body-2-regular text-text-secondary"><input type="checkbox" checked={p.ok_to_name} onChange={() => void call({ action: "save_proof", proof: { ...p, ok_to_name: !p.ok_to_name } }, "")} />{t("Use their name")}</label>
              <Primary label={t("Remove")} variant="ghost" disabled={!!busy} onClick={() => void call({ action: "delete_proof", id: p.id }, "")} />
            </span>
          </Row>
        ))}
        <Row label={t("Customer")}><input aria-label={t("Customer")} className={`${input} min-w-[12rem] flex-1`} placeholder={t("Customer name")} value={n.client} onChange={(x) => setN({ ...n, client: x.target.value })} /></Row>
        <Row label={t("Kind of company")} sub={t("Used when you can't name them")}><input aria-label={t("Kind of company")} className={`${input} min-w-[12rem] flex-1`} placeholder={t("A 40-person agency")} value={n.kind ?? ""} onChange={(x) => setN({ ...n, kind: x.target.value })} /></Row>
        <Row label={t("Result")}><input aria-label={t("Result")} className={`${input} min-w-[12rem] flex-1`} placeholder={t("Booked 18 sales calls")} value={n.result} onChange={(x) => setN({ ...n, result: x.target.value })} /></Row>
        <Row label={t("How long")}><input aria-label={t("How long it took")} className={`${input} min-w-[12rem] flex-1`} placeholder={t("6 weeks")} value={n.timeframe ?? ""} onChange={(x) => setN({ ...n, timeframe: x.target.value })} /></Row>
        <Row label={<label className="flex cursor-pointer items-center gap-2"><input type="checkbox" checked={n.ok_to_name} onChange={(x) => setN({ ...n, ok_to_name: x.target.checked })} />{t("We can use their name")}</label>}>
          <Primary busy={busy === "save_proof"} label={busy === "save_proof" ? t("Adding…") : t("Add result")} variant="secondary" compact disabled={!!busy || !n.client.trim() || !n.result.trim()} onClick={() => void call({ action: "save_proof", proof: n }, t("Result added"), () => setN(NO_PROOF))} />
        </Row>
      </Group>
    </div>
  );
}

/* ================================================================ Sending plan (planner, mailboxes, ramp, checks) */

type Mailbox = { email: string; status: string; warmup: string; dailyLimit: number | null };
type Ramp = { id: string; name: string; mailboxes: string[]; start_date: string; warmup_days: number; start_cap: number; step: number; target: number; reserve: string[]; paused: boolean; skip_until: string | null; today: number; next: { day: string; cap: number }[]; log: { id: string; day: string; from_cap: number | null; to_cap: number; reason: string; undone: boolean }[] };
type Health = { domain: string; checks: Record<string, { ok: boolean; detail: string }>; ok: boolean; checked_at: string };
type Plan = { mailboxes: { google: number; microsoft: number; reserve: number; total: number }; domains: { total: number }; cost: { path: string; label: string; monthly: number; yearly: number; note: string }[]; ready: string; ramp: { day: string; perDay: number }[] };
type SendData = { connected: boolean; error: string | null; mailboxes: Mailbox[]; ramps: Ramp[]; health: Health[]; plan: Plan };
const uday = (d: string) => new Date(`${String(d).slice(0, 10)}T00:00:00Z`).toLocaleDateString("en-US", { day: "numeric", month: "short", timeZone: "UTC" });
const money = (x: number) => `$${Math.round(x).toLocaleString("en-US")}`;

function Planner({ initial }: { initial: Plan }) {
  const [inp, setInp] = useState({ perDay: 200, mix: "google" as "google" | "mixed", reserve: false, prewarmed: true });
  const [p, setP] = useState(initial);
  useEffect(() => { const t = setTimeout(async () => { const r = await send("/api/outbound/sending", { action: "plan", input: inp }); if (r.ok) setP(r.j); }, 250); return () => clearTimeout(t); }, [inp]);
  const max = Math.max(1, ...p.ramp.map((r) => r.perDay));
  return (
    <div className="flex flex-col gap-4">
      <Group>
        <Row label={t("Emails a day")}><input aria-label={t("Emails a day")} type="number" min={10} max={20000} step={10} className={`${input} w-28`} value={inp.perDay} onChange={(e) => setInp({ ...inp, perDay: Number(e.target.value) })} /></Row>
        <Row label={t("Mailboxes")}><Pills label={t("Mailboxes")} value={inp.prewarmed ? "warm" : "new"} opts={[["warm", t("Pre-warmed"), t("Bought warm: send within a day, then the ramp")], ["new", t("New"), t("New mailboxes warm up for 15 days first")]]} set={(x) => setInp({ ...inp, prewarmed: x === "warm" })} /></Row>
        <Row label={t("Provider")}><Pills label={t("Provider")} value={inp.mix} opts={[["google", "Google"], ["mixed", t("Half Microsoft"), t("Half the volume from Microsoft, capped at 3 a day each")]]} set={(x) => setInp({ ...inp, mix: x as "google" | "mixed" })} /></Row>
        <Row label={<label className="flex cursor-pointer items-center gap-2" title={t("One warm spare per mailbox to swap in when one burns")}><input type="checkbox" checked={inp.reserve} onChange={(e) => setInp({ ...inp, reserve: e.target.checked })} />{t("Spare mailboxes")}</label>} />
      </Group>
      <Group>
        <Row label={t("Mailboxes you need")} sub={[p.mailboxes.google && t("{value1} Google", { value1: p.mailboxes.google }), p.mailboxes.microsoft && t("{value1} Microsoft", { value1: p.mailboxes.microsoft }), p.mailboxes.reserve && t("{value1} spare", { value1: p.mailboxes.reserve })].filter(Boolean).join(" · ")} value={<span className="tabular-nums">{nf(p.mailboxes.total)}</span>} />
        <Row label={t("Domains")} sub={t("3 Google mailboxes a domain")} value={<span className="tabular-nums">{nf(p.domains.total)}</span>} />
        <Row label={t("Ready to send")} sub={inp.prewarmed ? t("A day to settle, then the ramp") : t("15 days of warm-up, then the ramp")} value={uday(p.ready)} />
      </Group>
      <div className="flex flex-col gap-1.5 px-1">
        <span className="text-body-2-medium text-text-secondary" title={t("Cold emails a day across all mailboxes as the ramp climbs")}>{t("Daily volume")}</span>
        <div className="flex h-20 items-end gap-px">{p.ramp.map((r) => <span key={r.day} title={t("{value}: {perDay} a day", { value: uday(r.day), perDay: r.perDay })} style={{ height: `${Math.max(2, (100 * r.perDay) / max)}%` }} className={`min-w-0 flex-1 rounded-t-sm ${r.perDay >= inp.perDay ? "bg-accent-500" : "bg-background-tertiary-default"}`} />)}</div>
        {p.ramp.length > 0 && <span className="text-body-2-regular text-text-tertiary">{uday(p.ramp[0]!.day)} → {uday(p.ramp.at(-1)!.day)}</span>}
      </div>
      <Group title={t("Ways to buy them")}>{p.cost.map((c) => <Row key={c.path} label={<span title={`${c.note}${c.yearly ? t(" · plus {value1} a year for domains", { value1: money(c.yearly) }) : ""}`}>{tx(c.label)}</span>} value={<span className="tabular-nums">{t("about {value1}/mo", { value1: money(c.monthly) })}</span>} />)}</Group>
      <Note>{t("Buy them in your sending tool; they show up under Mailboxes.")}</Note>
    </div>
  );
}

function Mailboxes({ d, reload }: { d: SendData; reload: () => Promise<void> }) {
  const [busy, setBusy] = useState(""); const [problem, setProblem] = useState("");
  if (!d.mailboxes.length) return <Note>{t("No mailboxes yet · plan them, buy them in your sending tool, and they show up here.")}</Note>;
  const toggle = async (m: Mailbox) => { setBusy(m.email); setProblem(""); const r = await send("/api/outbound/sending", { action: m.status === "Paused" ? "resume_mailbox" : "pause_mailbox", email: m.email }); setBusy(""); if (!r.ok) setProblem(r.error); await reload(); };
  return (
    <div className="flex flex-col gap-3">
      <Problem text={problem} />
      <Group>
        {d.mailboxes.map((m) => { const g = d.ramps.find((r) => r.mailboxes.includes(m.email)); const spare = g?.reserve.includes(m.email); return (
          <Row key={m.email} label={m.email} sub={[m.warmup && t("Warm-up {status}", { status: tx(m.warmup) }), spare ? t("Spare") : m.dailyLimit != null ? t("{limit} a day", { limit: m.dailyLimit }) : "", g?.name].filter(Boolean).join(" · ")} value={<Status size="sm" tone={m.status === "Active" ? "good" : "amber"}>{tx(m.status)}</Status>}>
            <Primary busy={busy === m.email} label={busy === m.email ? t("Saving…") : m.status === "Paused" ? t("Resume mailbox") : t("Pause mailbox")} variant="ghost" title={t("{value} it in your sending tool", { value: m.status === "Paused" ? t("Resumes") : t("Pauses") })} disabled={!!busy} onClick={() => void toggle(m)} />
          </Row>); })}
      </Group>
    </div>
  );
}

function Ramps({ d, reload }: { d: SendData; reload: () => Promise<void> }) {
  const [busy, setBusy] = useState(""); const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  const [edit, setEdit] = useState<Record<string, Partial<Ramp>>>({});
  const save = async (r: Partial<Ramp> & { name: string; mailboxes: string[] }, msg = t("Schedule saved")) => {
    setBusy(r.id ?? "new"); setProblem(""); setDone("");
    const x = await send("/api/outbound/sending", { action: "save_ramp", ramp: { ...r, over_ok: true } }); setBusy("");
    if (!x.ok) return setProblem(x.error);
    setDone(msg); setEdit({}); await reload();
  };
  const today = new Date().toISOString().slice(0, 10);
  // Run today's step: it sets each mailbox's daily cap in Instantly, so it says which caps change first.
  const live = d.ramps.filter((r) => !r.paused && !(r.skip_until && r.skip_until >= today));
  const run = async () => {
    const lines = live.map((r) => t("{value1}: {value2} for {value3}", { value1: r.name, value2: r.today ? `${r.today} a day` : t("warm-up only"), value3: r.mailboxes.filter((m) => !r.reserve.includes(m)).join(", ") || t("no mailboxes") }));
    if (!window.confirm(t("Sets each mailbox's daily cold-email cap in Instantly now (instead of at 6:00):\n\n{changes}\n\nNo emails are sent.", { changes: lines.join("\n") }))) return;
    setBusy("run"); setProblem(""); setDone("");
    const x = await send("/api/outbound/sending", { action: "run_ramp" }); setBusy("");
    if (!x.ok) return setProblem(x.error);
    setDone(x.j.changes?.length ? t("{value1} changed", { value1: tn(x.j.changes.length, "{count} mailbox cap", "{count} mailbox caps") }) : t("Nothing to change today")); await reload();
  };
  const loose = d.mailboxes.map((m) => m.email).filter((e) => !d.ramps.some((r) => r.mailboxes.includes(e)));
  return (
    <div className="flex flex-col gap-4">
      <Problem text={problem} />
      {done && <Note>{tx(done)}</Note>}
      <div className="flex flex-wrap gap-2">
        {loose.length > 0 && <Primary busy={busy === "new"} label={busy === "new" ? t("Saving…") : t("Schedule {value}", { value: tn(loose.length, "{count} mailbox", "{count} mailboxes") })} variant="secondary" disabled={!!busy} onClick={() => void save({ name: d.ramps.length ? t("Mailboxes {number}", { number: d.ramps.length + 1 }) : t("All mailboxes"), mailboxes: loose, warmup_days: 0 }, t("Schedule made"))} />}
        {d.ramps.length > 0 && <Primary busy={busy === "run"} label={busy === "run" ? t("Running…") : t("Run today's step")} variant="ghost" title={t("Sets today's caps in Instantly now instead of at 6:00 · asks first")} disabled={!!busy || !live.length} onClick={() => void run()} />}
      </div>
      {!d.ramps.length && <EmptyState icon={RiCalendarLine} title={t("No ramp yet")} hint={t("Warm-up, then 5 cold emails a day, +1 a day up to 15.")} />}
      {d.ramps.map((r) => {
        const e = { ...r, ...(edit[r.id] ?? {}) }; const set = (p: Partial<Ramp>) => setEdit({ ...edit, [r.id]: { ...(edit[r.id] ?? {}), ...p } });
        const skipped = !!r.skip_until && r.skip_until >= today;
        const num = (k: "warmup_days" | "start_cap" | "step" | "target", label: string, min: number, max: number) => <Row label={tx(label)}><input aria-label={tx(label)} type="number" min={min} max={max} className={`${input} w-24`} value={e[k]} onChange={(x) => set({ [k]: Number(x.target.value) } as Partial<Ramp>)} /></Row>;
        return (
          <Group key={r.id} title={<span className="tabular-nums">{r.name} · {tn(r.mailboxes.length, "{count} mailbox", "{count} mailboxes")} · {r.paused ? t("paused") : skipped ? t("skipped until {value}", { value: uday(r.skip_until!) }) : r.today ? t("{today} a day today", { today: r.today }) : t("warming")}</span>}
            action={<span className="flex gap-1"><Primary label={skipped ? t("Unskip") : t("Skip today")} variant="ghost" disabled={!!busy} onClick={() => void save({ ...r, skip_until: skipped ? null : today }, skipped ? t("Back on") : t("Skipped today"))} /><Primary label={r.paused ? t("Resume ramp") : t("Pause ramp")} variant="ghost" disabled={!!busy} onClick={() => void save({ ...r, paused: !r.paused }, r.paused ? t("Resumed") : t("Paused"))} /></span>}>
            <Row label={t("Start")}><input aria-label={t("Start")} type="date" className={input} value={String(e.start_date).slice(0, 10)} onChange={(x) => set({ start_date: x.target.value })} /></Row>
            {num("warmup_days", t("Warm-up days"), 0, 30)}
            {num("start_cap", t("Start at (a day)"), 1, 2000)}
            {num("step", t("Add each day"), 1, 5)}
            {num("target", t("Up to (a day)"), 1, 2000)}
            {e.target > 30 && <Row label={<span className="text-text-secondary">{t("More than 30 a day from one mailbox often lands in spam.")}</span>} />}
            <Row label={t("Next days")} sub={r.next.map((x) => `${new Date(`${String(x.day).slice(0, 10)}T00:00:00Z`).toLocaleDateString("en-US", { weekday: "short", timeZone: "UTC" })} ${x.cap || t("warm")}`).join(" · ")} />
            {r.log.slice(0, 3).map((l) => <Row key={l.id} label={<span className={l.undone ? "line-through text-text-tertiary" : "text-text-secondary"}>{t("{value1}: {value2} → {value3} a day{value4}", { value1: uday(l.day), value2: l.from_cap ?? "–", value3: l.to_cap, value4: l.reason === "step_back" ? t(" · stepped back after replies dropped") : "" })}</span>} />)}
            {edit[r.id] && <div className="py-2.5 pe-3"><Primary busy={busy === r.id} label={busy === r.id ? t("Saving…") : e.target > 30 ? t("Send up to {value} anyway", { value: nf(e.target) }) : t("Save schedule")} variant="secondary" compact disabled={!!busy} onClick={() => void save(e)} /></div>}
          </Group>
        );
      })}
    </div>
  );
}

function Checks({ d, reload }: { d: SendData; reload: () => Promise<void> }) {
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  const cols = ["mx", "spf", "dkim", "dmarc", "redirect"];
  const check = async () => { setBusy(true); setProblem(""); const r = await send("/api/outbound/sending", { action: "check_domains" }); setBusy(false); if (!r.ok) setProblem(r.error); await reload(); };
  return (
    <div className="flex flex-col gap-4">
      <Problem text={problem} />
      <div className="flex flex-wrap items-center gap-2">
        <span className="min-w-0 flex-1 px-1 text-body-2-regular text-text-tertiary">{d.health[0] ? t("Checked {value} · every morning", { value: day(d.health[0].checked_at) }) : t("Not checked yet")}</span>
        <Primary busy={!!busy} label={busy ? t("Checking…") : t("Check domains")} variant="secondary" title={t("Reads each domain's DNS · free")} disabled={busy} onClick={() => void check()} />
      </div>
      {d.health.length > 0 && <Group>{d.health.map((h) => <Row key={h.domain} label={h.domain} sub={cols.map((c) => `${c === "redirect" ? "Redirect" : c.toUpperCase()} ${h.checks[c]?.ok ? "pass" : "fix"}`).join(" · ")} value={<Status size="sm" tone={h.ok ? "good" : "amber"}>{h.ok ? t("Pass") : t("Fix")}</Status>} />)}</Group>}
    </div>
  );
}

type HoursData = { thresholds: { hours_from: string; hours_to: string; days: number[]; timezone: string } };
const DAYS: [number, string][] = [[1, msg("Mon")], [2, msg("Tue")], [3, msg("Wed")], [4, msg("Thu")], [5, msg("Fri")], [6, msg("Sat")], [0, msg("Sun")]];
/** When emails go out: every campaign made here is set to these. */
function Hours() {
  const { d, err, load } = useGet<HoursData>("/api/outbound/cards");
  const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  if (!d) return err ? <LoadFailed what={t("the sending hours")} onRetry={() => void load()} /> : <Loading />;
  const h = d.thresholds;
  const save = async (p: Partial<HoursData["thresholds"]>) => { setProblem(""); setDone(""); const r = await send("/api/outbound/cards", { action: "thresholds", thresholds: p }); if (!r.ok) setProblem(r.error); else setDone(t("Saved · new campaigns use these hours")); await load(); };
  const zones = Intl.supportedValuesOf("timeZone");
  return (
    <div className="flex flex-col gap-3">
      <Problem text={problem} />
      <Group>
        <Row label={t("Days")}><span className="flex flex-wrap gap-1">{DAYS.map(([k, l]) => { const on = h.days.includes(k); return <button key={k} type="button" aria-pressed={on} onClick={() => void save({ days: on ? h.days.filter((x) => x !== k) : [...h.days, k] })} className={`h-8 cursor-pointer rounded-full px-3 text-body-2-medium max-lg:h-10 ${on ? "bg-background-tertiary-default text-text-primary" : "text-text-tertiary"}`}>{tx(l)}</button>; })}</span></Row>
        <Row label={t("Hours")}><span className="flex items-center gap-2"><input key={`f${h.hours_from}`} type="time" aria-label={t("From")} className={input} defaultValue={h.hours_from} onBlur={(e) => { if (e.target.value && e.target.value !== h.hours_from) void save({ hours_from: e.target.value }); }} />{t("to")}<input key={`t${h.hours_to}`} type="time" aria-label={t("To")} className={input} defaultValue={h.hours_to} onBlur={(e) => { if (e.target.value && e.target.value !== h.hours_to) void save({ hours_to: e.target.value }); }} /></span></Row>
        <Row label={t("Time zone")}><select aria-label={t("Time zone")} className={`${input} max-w-full`} value={h.timezone} onChange={(e) => void save({ timezone: e.target.value })}>{(zones.includes(h.timezone) ? zones : [h.timezone, ...zones]).map((z) => <option key={z} value={z}>{z.replace(/_/g, " ")}</option>)}</select></Row>
      </Group>
      {done && <Note>{done}</Note>}
    </div>
  );
}

export function LiveSendingPlan() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<SendData>("/api/outbound/sending");
  const [tab, setTab] = useState("plan");
  if (!d) return err ? <LoadFailed what={t("your sending plan")} onRetry={() => void load()} /> : <Loading />;
  const bad = d.health.filter((h) => !h.ok).length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Sending plan")} sub={d.connected ? `${tn(d.mailboxes.length, "{count} mailbox", "{count} mailboxes")}${d.health.length ? ` · ${bad ? t("{value1} to fix", { value1: tn(bad, "{count} domain", "{count} domains") }) : t("domains pass")}` : ""}` : t("No sending tool connected")} />
      <Tabs items={[["plan", t("Planner")], ["hours", t("Hours")], ["mailboxes", t("Mailboxes")], ["ramp", t("Ramp")], ["checks", t("Checks")]]} value={tab} onChange={setTab} />
      {d.error && <Warn>{tx(d.error)}</Warn>}
      {tab === "plan" ? <Planner initial={d.plan} />
        : tab === "hours" ? <Hours />
        : !d.connected ? <Warn><span className="flex flex-wrap items-center gap-2"><span className="min-w-0 flex-1">{t("Mailboxes, the ramp and checks read from Instantly.")}</span><Primary label={t("Connect Instantly")} variant="secondary" compact onClick={() => openArtifact("sending")} /><Primary label={t("Open Connections")} variant="ghost" onClick={() => openArtifact("connections")} /></span></Warn>
        : tab === "mailboxes" ? <Mailboxes d={d} reload={load} />
        : tab === "ramp" ? <Ramps d={d} reload={load} />
        : <Checks d={d} reload={load} />}
    </div>
  );
}

/* ================================================================ Segments (a list's saved groups) */

type Filter = { col: string; op: "contains" | "is" | "not" | "empty" | "filled" | "gt" | "lt"; value?: string };
type View = { id: string; name: string; spec: { filters: Filter[]; sort: unknown; hidden: string[] } };
type Proposed = { id: string; name: string; label: string; filters: Filter[]; count: number; share: number; angle: string };
const OPS: [Filter["op"], string][] = [["is", msg("is")], ["not", msg("is not")], ["contains", msg("contains")], ["filled", msg("has a value")], ["empty", msg("is empty")], ["gt", msg("is more than")], ["lt", msg("is less than")]];

function SegmentForm({ cols, initial, busy, onSave, onCancel }: { cols: { key: string; name: string }[]; initial: { name: string; filters: Filter[] }; busy: boolean; onSave: (name: string, f: Filter[]) => void; onCancel: () => void }) {
  const [name, setName] = useState(initial.name);
  const [fs, setFs] = useState<Filter[]>(initial.filters.length ? initial.filters : [{ col: cols[0]?.key ?? "", op: "is", value: "" }]);
  const setAt = (i: number, p: Partial<Filter>) => setFs(fs.map((x, k) => (k === i ? { ...x, ...p } : x)));
  return (
    <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3">
      <input aria-label={t("Segment name")} className={`${input} w-full`} placeholder={t("Segment name")} value={name} onChange={(e) => setName(e.target.value)} />
      {fs.map((f, i) => (
        <span key={i} className="flex flex-wrap items-center gap-2">
          <select aria-label={t("Column")} className={`${input} min-w-[10rem]`} value={f.col} onChange={(e) => setAt(i, { col: e.target.value })}>{cols.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}</select>
          <select aria-label={t("Match")} className={input} value={f.op} onChange={(e) => setAt(i, { op: e.target.value as Filter["op"] })}>{OPS.map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select>
          {f.op !== "filled" && f.op !== "empty" && <input aria-label={t("Value")} className={`${input} min-w-[8rem] flex-1`} value={f.value ?? ""} onChange={(e) => setAt(i, { value: e.target.value })} />}
          {fs.length > 1 && <Primary label={t("Remove rule")} variant="ghost" onClick={() => setFs(fs.filter((_, k) => k !== i))} />}
        </span>
      ))}
      <span className="flex flex-wrap gap-2">
        <Primary label={t("Add rule")} variant="ghost" onClick={() => setFs([...fs, { col: cols[0]?.key ?? "", op: "is", value: "" }])} />
        <Primary busy={!!busy} label={busy ? t("Saving…") : t("Save segment")} variant="secondary" compact disabled={busy || !name.trim() || !fs.every((f) => f.col)} onClick={() => onSave(name.trim(), fs)} />
        <Primary label={t("Cancel")} variant="ghost" onClick={onCancel} />
      </span>
    </div>
  );
}

export function LiveSegments({ tableId }: { tableId: string }) {
  const { openArtifact, openSettings } = useFrame();
  const { d, err, load } = useGet<{ views: View[] }>(`/api/outbound/tableops?table_id=${tableId}`);
  const { d: textValue, err: tErr, load: loadT } = useGet<{ table: { name: string }; columns: { key: string; name: string; kind: string }[]; total_rows: number }>(`/api/outbound/tables/${tableId}?offset=0&limit=1`);
  const [prop, setProp] = useState<{ total: number; segments: Proposed[] } | null>(null);
  const [pick, setPick] = useState<string[]>([]);
  const [editing, setEditing] = useState<string | null>(null);
  const [busy, setBusy] = useState(""); const [problem, setProblem] = useState(""); const [done, setDone] = useState(""); const [noAi, setNoAi] = useState(false);
  if (!d || !textValue) return err || tErr ? <LoadFailed what={t("the segments")} onRetry={() => { void load(); void loadT(); }} /> : <Loading />;
  const cols = textValue.columns.filter((c) => c.kind !== "action").map((c) => ({ key: c.key, name: c.name }));
  const colName = (k: string) => cols.find((c) => c.key === k)?.name ?? k;
  const rule = (f: Filter) => `${colName(f.col)} ${OPS.find(([k]) => k === f.op)?.[1] ?? f.op}${f.op === "filled" || f.op === "empty" ? "" : ` ${f.value ?? ""}`}`;
  const saveView = async (name: string, filters: Filter[], id?: string) => {
    setBusy(id ?? "new"); setProblem(""); setDone("");
    const r = await send("/api/outbound/tableops", { action: "view", table_id: tableId, name, spec: { filters, sort: null, hidden: [] }, ...(id ? { id } : {}) }); setBusy("");
    if (!r.ok) return setProblem(r.error);
    setEditing(null); setDone(t("{name} saved", { name })); await load();
  };
  const remove = async (v: View) => { setBusy(v.id); const r = await send("/api/outbound/tableops", { action: "delete_view", table_id: tableId, id: v.id }); setBusy(""); if (!r.ok) setProblem(r.error); await load(); };
  const propose = async () => {
    setBusy("propose"); setProblem(""); setDone(""); setNoAi(false);
    const r = await send("/api/outbound/segments", { action: "propose", table_id: tableId }); setBusy("");
    if (!r.ok) { if (/connect your/i.test(r.error)) setNoAi(true); return setProblem(r.error); }
    setProp(r.j); setPick([]);
  };
  const savePicked = async () => {
    if (!prop) return; setBusy("save"); setProblem("");
    const chosen = prop.segments.filter((s) => pick.includes(s.id));
    const r = await send("/api/outbound/segments", { action: "save", table_id: tableId, segments: chosen.map((s) => ({ name: s.name, filters: s.filters })) }); setBusy("");
    if (!r.ok) return setProblem(r.error);
    setProp(null); setDone(t("{value1} saved", { value1: tn(chosen.length, "{count} segment", "{count} segments") })); await load();
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Segments")} sub={<span className="tabular-nums">{textValue.table.name} · {tn(textValue.total_rows, "{count} row", "{count} rows")} · {tn(d.views.length, "{count} segment", "{count} segments")}</span>} right={<Primary label={t("Open list")} variant="ghost" onClick={() => openArtifact(`list:${tableId}`)} />} />
      <Problem text={problem} />
      {noAi && <div><Primary label={t("Connect your AI")} variant="secondary" onClick={() => openSettings("ai")} /></div>}
      {done && <Note>{tx(done)}</Note>}
      <Group title={t("Saved")} action={editing !== "new" ? <Primary label={t("New segment")} variant="ghost" disabled={!cols.length} onClick={() => setEditing("new")} /> : undefined}>
        {editing === "new" && <SegmentForm cols={cols} initial={{ name: "", filters: [] }} busy={busy === "new"} onSave={(n, f) => void saveView(n, f)} onCancel={() => setEditing(null)} />}
        {d.views.map((v) => editing === v.id
          ? <SegmentForm key={v.id} cols={cols} initial={{ name: v.name, filters: v.spec?.filters ?? [] }} busy={busy === v.id} onSave={(n, f) => void saveView(n, f, v.id)} onCancel={() => setEditing(null)} />
          : <Row key={v.id} label={v.name} sub={(v.spec?.filters ?? []).map(rule).join(" · ") || t("Every row")}><span className="flex gap-1"><Primary label={t("Edit")} variant="ghost" onClick={() => setEditing(v.id)} /><ConfirmButton label={busy === v.id ? t("Deleting…") : t("Delete segment")} question={t("Delete {value1}? The rows stay.", { value1: v.name })} yes={t("Delete")} disabled={!!busy} onConfirm={() => void remove(v)} /></span></Row>)}
        {!d.views.length && editing !== "new" && <Row label={<span className="text-text-tertiary">{t("No segments yet")}</span>} />}
      </Group>
      {!prop ? (
        <div><Primary busy={busy === "propose"} label={busy === "propose" ? t("Grouping…") : t("Propose segments")} variant="secondary" title={t("Groups rows by title, size, industry or signal; your AI writes an angle per group · free")} disabled={!!busy || textValue.total_rows < 10} onClick={() => void propose()} />{textValue.total_rows < 10 && <Note>{t("Needs 10 rows or more.")}</Note>}</div>
      ) : (
        <Group title={<span className="tabular-nums">{t("Proposed · {value1}", { value1: tn(prop.total, "{count} row", "{count} rows") })}</span>} action={<Primary label={t("Close")} variant="ghost" onClick={() => setProp(null)} />}>
          {!prop.segments.length && <Row label={<span className="text-text-tertiary">{t("Nothing to group by yet · add a title, size, industry or signal column")}</span>} />}
          {prop.segments.map((s) => (
            <Row key={s.id} label={<label className="flex cursor-pointer items-center gap-2"><input type="checkbox" checked={pick.includes(s.id)} onChange={() => setPick(pick.includes(s.id) ? pick.filter((x) => x !== s.id) : [...pick, s.id])} />{s.name}</label>}
              sub={`${s.label}${s.angle ? ` · ${s.angle}` : ""}`} value={<span className="tabular-nums" title={t("{value}% of rows", { value: Math.round(s.share * 100) })}>{nf(s.count)}</span>} />
          ))}
          {prop.segments.length > 0 && <div className="py-2.5 pe-3"><Primary busy={busy === "save"} label={busy === "save" ? t("Saving…") : t("Save {value}", { value: tn(pick.length, "{count} segment", "{count} segments") })} variant="secondary" compact disabled={!!busy || !pick.length} onClick={() => void savePicked()} /></div>}
        </Group>
      )}
    </div>
  );
}
