"use client";
import { t, tn, msg, tx } from "@/lib/i18n";
// Add a column to a real company's list, in the new look: the old table's "+ Add column" panel
// (components/outbound-columns.tsx AddColumnPanel, table-saved.tsx SavedTab) on the same routes. The picker and each
// item's price per row = GET /api/outbound/columns; the price for this list's rows = POST estimate (free); Add column =
// POST add with run "none" and auto-run off (adding is free; the list's "Fill N rows" runs it, with its price first).
// AI columns take a prompt with {{column}} references (the company's own Claude writes; free here); a saved AI column =
// POST /api/outbound/saved use_ai (run "none"); a formula shows its preview on the first rows (free); a typed column =
// add_manual. Edit = the column's own form again (POST edit, found values kept). Waterfalls use the company's provider
// order (Settings › Providers), or the column's own order (move, switch on/off; prefs on add/edit, as the old picker).
// Test on row N = POST test (one row, nothing saved; its price on the button). A formula from words = POST formula_words
// (the company's own AI writes it; free; "Connect your AI" when it isn't connected).
// Send (actions: Instantly/Smartlead/lemlist/Mixmax/HeyReach, CRM, Slack, webhooks, any app): added like any column,
// never run here. Pushes that reach people (a sending tool's campaign or list) are added with approved_only: only rows
// whose draft was approved and sent from Drafts go (pipeline/outbound/rowsio.ts skips the rest). The others run from
// the list with a confirm that says what is sent where (live-lists.tsx actionSummary).
// Only for a signed-in company (live-resolve.tsx).
import { useEffect, useMemo, useState } from "react";
import { useAI } from "@/lib/ai-connections";
import { EmptyState, useFrame } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row, Tabs } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { RiSearchLine } from "@remixicon/react";
import { cents } from "@/lib/money";
import { area, getJson, input, Loading, Note, plural, Problem, send, useGet } from "./live-bits";

type Inp = { key: string; label: string; optional?: boolean };
type Field = { key: string; label: string; type: "text" | "long" | "select" | "tables" | "columns" | "column" | "tablecol" | "remote"; options?: [string, string][]; placeholder?: string; when?: [string, string]; of?: string; only?: "steps" };
type Item = { id: string; group: string; label: string; gives: string; inputs: Inp[]; text?: { key: string; label: string; placeholder: string }; merge?: boolean; waterfall?: string; needs?: string; spawn?: boolean; fields?: Field[]; guess: Record<string, string>; price?: { usual: number; up: number } };
type OnOff = { key: string; on: boolean };
type Prefs = { mode?: "automatic" | "custom"; finders?: OnOff[]; providers?: OnOff[]; [k: string]: unknown };
type Prov = { workspace: Prefs; finders: { key: string; name: string; credits_per_100?: number }[] };
type Panel = { rows: number; options: { value: string; label: string }[]; steps?: string[]; catalog: Item[]; providers: Record<string, Prov>; tables?: { id: string; name: string; columns?: { key: string; name: string }[] }[] };
type Est = { rows: number; up: number; usual: number; free: boolean };
type Saved = { id: string; kind: string; name: string; prompt?: string | null; inputs?: string[]; outputs?: { name: string }[]; web?: boolean; deleted_at?: string | null; meta?: { inputs?: Record<string, { label?: string; required?: boolean }> } };

// The groups a customer adds from, in the old picker's order. Actions are left out (header).
const GROUPS: string[] = [msg("Waterfalls"), msg("People and company"), msg("Signals"), msg("Web"), msg("AI and logic"), msg("Clean up"), msg("Tables")];
// Send: the old picker's Export tab, in its groups.
const SEND_GROUPS: [string, string[]][] = [[msg("Sending tools"), [msg("instantly_campaign"), "smartlead_campaign", "lemlist_campaign", "mixmax_sequence", "heyreach_campaign", "heyreach_list", "instantly_lead", "smartlead_lead", "heyreach_stop", "heyreach_remove", "heyreach_tags"]], ["CRM", [msg("crm_push"), "hubspot_more", "attio_person"]], [msg("Notify"), [msg("slack")]], [msg("Automation"), [msg("webhook"), "app"]], [msg("Events"), [msg("luma_status")]], [msg("Lists and ads"), [msg("write_table"), "audience"]]];
/** Pushes that put people into a sequence: only rows approved in Drafts go. */
export const REACHES = new Set(["instantly_campaign", "smartlead_campaign", "lemlist_campaign", "mixmax_sequence", "heyreach_campaign", "heyreach_list"]);
const AI_DOWN = /not connected|not signed in|connect your claude|is not installed/i;
const MANUAL: [string, string][] = [["text", msg("Text")], ["number", msg("Number")], ["date", msg("Date")], ["url", msg("Link")], ["checkbox", msg("Checkbox")], ["select", msg("Pick one")], ["multiselect", msg("Pick many")]];

/** A row's price, quiet: "$0.04/row", or nothing when free. */
const perRow = (p?: { usual: number; up: number }) => (!p || !p.up ? undefined : p.usual && p.usual < p.up ? t("usually {price}", { price: cents(p.usual, "row") }) : cents(p.up, "row"));
/** This list's rows at that price (the old footer's "N rows · usually $X", the most in the hover). */
function EstLine({ est }: { est: Est | null }) {
  if (!est) return null;
  if (est.free || !est.up) return <Note>{t("{value1} · free to fill", { value1: tn(est.rows, "{count} row", "{count} rows") })}</Note>;
  return <p className="px-1 text-body-2-regular text-text-tertiary" title={t("At most {value} · misses are usually free", { value: cents(est.up) })}>{t("{value1} · usually {value2} to fill", { value1: tn(est.rows, "{count} row", "{count} rows"), value2: cents(est.usual) })}</p>;
}

/** A prompt or text with {{column}} references: the list's columns insert at the end with one click. */
function TagText({ value, onChange, options, placeholder, rows = 4, label }: { value: string; onChange: (v: string) => void; options: Panel["options"]; placeholder?: string; rows?: number; label: string }) {
  const top = options.filter((o) => !o.value.includes("."));
  return (
    <div className="flex flex-col gap-2">
      <textarea aria-label={tx(label)} rows={rows} className={area} placeholder={placeholder} value={value} onChange={(e) => onChange(e.target.value)} />
      {top.length > 0 && (
        <span className="flex flex-wrap gap-1.5">
          {top.slice(0, 16).map((o) => <button key={o.value} type="button" title={t("Insert {{{value}}}", { value: o.value })} onClick={() => onChange(`${value}${value && !/\s$/.test(value) ? " " : ""}{{${o.value}}}`)} className="min-h-8 cursor-pointer rounded-full bg-background-tertiary-default px-2.5 text-body-2-medium text-text-secondary hover:text-text-primary">{o.label}</button>)}
        </span>
      )}
    </div>
  );
}

function ColSelect({ value, onChange, options, label, none = t("Pick a column") }: { value: string; onChange: (v: string) => void; options: { value: string; label: string }[]; label: string; none?: string }) {
  return <select aria-label={tx(label)} className={`${input} min-w-[12rem] max-w-full`} value={value} onChange={(e) => onChange(e.target.value)}><option value="">{tx(none)}</option>{options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}</select>;
}

/** A pick-list read from a connected tool or the company's ICPs (the old RemoteSelect's route). */
function RemoteField({ of, value, onChange, label }: { of: string; value: string; onChange: (v: string, l: string) => void; label: string }) {
  const [opts, setOpts] = useState<[string, string][] | null>(null); const [err, setErr] = useState("");
  useEffect(() => { void getJson<{ options: [string, string][] }>(`/api/outbound/ownkeys?options=${encodeURIComponent(of)}`).then((r) => (r.ok ? setOpts(r.j.options ?? []) : setErr(r.error))); }, [of]);
  if (err) return <span className="text-body-2-regular text-text-tertiary">{tx(err)}</span>;
  if (!opts) return null;
  if (!opts.length) return <span className="text-body-2-regular text-text-tertiary">{t("None yet")}</span>;
  return <select aria-label={tx(label)} className={`${input} min-w-[12rem]`} value={value} onChange={(e) => onChange(e.target.value, opts.find((o) => o[0] === e.target.value)?.[1] ?? "")}><option value="">{t("Pick one")}</option>{opts.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>;
}

/* ================================================================ one item's form */

function ItemForm({ tableId, p, item, edit, onBack, onDone }: { tableId: string; p: Panel; item: Item; edit?: { key: string; name: string; form: any }; onBack: () => void; onDone: (msg: string) => void }) {
  const f0 = edit?.form ?? {};
  const [mapping, setMapping] = useState<Record<string, string>>(f0.mapping ?? item.guess ?? {});
  const [text, setText] = useState<string>(f0.text ?? "");
  const [merge, setMerge] = useState<string[]>(Array.isArray(f0.merge) && f0.merge.length ? f0.merge : ["", ""]);
  const [fv, setFv] = useState<Record<string, any>>(f0.fields ?? Object.fromEntries((item.fields ?? []).filter((f) => f.type === "select").map((f) => [f.key, f.options?.[0]?.[0]])));
  const [limit, setLimit] = useState<number>(Number(f0.limit ?? 3));
  const [name, setName] = useState<string>(f0.name ?? edit?.name ?? "");
  const [cond, setCond] = useState<string>(f0.run_condition ?? "");
  const [est, setEst] = useState<Est | null>(null); const [hint, setHint] = useState("");
  const [preview, setPreview] = useState<string[] | null>(null);
  const prov = item.waterfall ? p.providers[item.waterfall] : undefined;
  // The column's own provider order (null = the company's order from Settings › Providers).
  const [own, setOwn] = useState<Prefs | null>(f0.prefs ?? null);
  const [testRow, setTestRow] = useState(1);
  const [tested, setTested] = useState<null | { status: string; display: string; data: any; error: string | null; credits: number }>(null);
  const [testing, setTesting] = useState(false);
  const [words, setWords] = useState(""); const [writing, setWriting] = useState(false); const [aiNote, setAiNote] = useState("");
  const ai = useAI();
  const { openSettings } = useFrame();
  const action = item.group === "Actions";
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  const opts = p.options;
  const top = opts.filter((o) => !o.value.includes("."));
  // The old panel's body: mapping, text, merge, fields, name, condition; never a provider order of its own (the company's).
  const body = { table_id: tableId, item: item.id, mapping, text, merge: merge.filter(Boolean), name, fields: fv, limit, run_condition: cond || null, auto_run: false, prefs: own, ...(REACHES.has(item.id) ? { approved_only: true } : {}), test_row: testRow };
  const key = JSON.stringify(body);
  useEffect(() => {
    setEst(null);
    const t = setTimeout(async () => { const r = await send("/api/outbound/columns", { ...body, action: "estimate" }); if (r.ok) { setEst(r.j.all ?? null); setHint(""); } else setHint(r.error); }, 300);
    return () => clearTimeout(t);
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  // A formula: what it gives on the first rows, as you write it (free).
  useEffect(() => {
    if (item.id !== "formula" || !text.trim()) { setPreview(null); return; }
    const t = setTimeout(async () => { const r = await send("/api/outbound/columns", { action: "formula_preview", table_id: tableId, expr: text }); setPreview(r.ok ? (Object.values(r.j?.values ?? {}) as unknown[]).slice(0, 3).map((v) => String(v ?? "")) : null); }, 400);
    return () => clearTimeout(t);
  }, [item.id, text, tableId]);
  const save = async () => {
    setBusy(true); setProblem("");
    const r = edit ? await send("/api/outbound/columns", { ...body, action: "edit", key: edit.key, rerun: "none" }) : await send("/api/outbound/columns", { ...body, action: "add", run: "none" });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    onDone(edit ? t("{name} saved · found values kept", { name: r.j.name }) : t("{name} added", { name: r.j.name }));
  };
  const listOf = (x: Prefs) => x.finders ?? x.providers ?? [];
  const order = prov ? listOf(own ?? prov.workspace).filter((x) => x.on).map((x) => prov.finders.find((f) => f.key === x.key)?.name).filter(Boolean) as string[] : [];
  const mine = (l: OnOff[]) => { const base = own ?? prov!.workspace; setOwn({ ...base, mode: "custom", ...(base.finders ? { finders: l } : { providers: l }) }); };
  const test = async () => {
    setTesting(true); setTested(null); setProblem("");
    const r = await send("/api/outbound/columns", { ...body, action: "test" });
    setTesting(false);
    if (!r.ok) return setProblem(r.error);
    setTested(r.j);
  };
  const fromWords = async () => {
    setWriting(true); setAiNote(""); setProblem("");
    const r = await send("/api/outbound/columns", { action: "formula_words", table_id: tableId, words });
    setWriting(false);
    if (!r.ok) return AI_DOWN.test(r.error) ? setAiNote(t("Your AI isn't connected")) : setProblem(r.error);
    setText(String(r.j.expr ?? "")); setWords("");
  };
  const aiOff = ai.view ? !ai.view.writer : false;
  const field = (f: Field) => {
    const v = fv[f.key] ?? "";
    const set = (x: unknown) => setFv({ ...fv, [f.key]: x });
    switch (f.type) {
      case "select": return <select aria-label={tx(f.label)} className={`${input} min-w-[12rem]`} value={v} onChange={(e) => set(e.target.value)}>{(f.options ?? []).map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select>;
      case "remote": return <RemoteField of={f.of ?? ""} label={tx(f.label)} value={v} onChange={(x, l) => setFv({ ...fv, [f.key]: x, [`${f.key}_name`]: l })} />;
      case "tables": return <select aria-label={tx(f.label)} className={`${input} min-w-[12rem]`} value={v} onChange={(e) => set(e.target.value)}><option value="">{t("Pick a list")}</option>{(p.tables ?? []).map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select>;
      case "tablecol": { const textValue = (p.tables ?? []).find((x) => x.id === fv[f.of ?? ""]); return <select aria-label={tx(f.label)} className={`${input} min-w-[12rem]`} value={v} onChange={(e) => set(e.target.value)}><option value="">{textValue ? t("Pick a column") : t("Pick the list first")}</option>{(f.options ?? []).map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}{(textValue?.columns ?? []).map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}</select>; }
      case "column": return <ColSelect label={tx(f.label)} value={v} onChange={set} options={top} none={f.placeholder ?? t("None")} />;
      case "columns": {
        const avail = top.filter((o) => f.only !== "steps" || (p.steps ?? []).includes(o.value)); const cur: string[] = Array.isArray(v) ? v : [];
        return <span className="flex flex-wrap gap-1.5">{avail.map((o) => { const on = cur.includes(o.value); return <button key={o.value} type="button" aria-pressed={on} onClick={() => set(on ? cur.filter((x) => x !== o.value) : [...cur, o.value])} className={`min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ${on ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`}>{o.label}</button>; })}</span>;
      }
      case "long": return <div className="w-full"><TagText label={tx(f.label)} rows={3} value={String(v)} onChange={set} options={opts} placeholder={f.placeholder ? tx(f.placeholder) : undefined} /></div>;
      default: return <input aria-label={tx(f.label)} className={`${input} min-w-[14rem] flex-1`} placeholder={f.placeholder ? tx(f.placeholder) : undefined} value={String(v)} onChange={(e) => set(e.target.value)} />;
    }
  };
  const wide = (f: Field) => f.type === "long" || f.type === "columns";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={edit ? t("Edit {name}", { name: edit.name }) : tx(item.label)} sub={tx(item.gives)} right={<span className="flex flex-wrap gap-2"><Primary label={t("All columns")} variant="ghost" onClick={onBack} /><Primary busy={!!busy} label={busy ? t("Saving…") : edit ? t("Save column") : t("Add column")} title={edit ? t("Found values stay; fill again from the list") : t("Free to add · fill it from the list")} disabled={busy || !!hint || (!!prov && !order.length)} onClick={() => void save()} /></span>} />
      <Problem text={problem} />
      {item.inputs.length > 0 && (
        <Group title={t("Reads")}>
          {item.inputs.map((i) => <Row key={i.key} label={`${tx(i.label)}${i.optional ? "" : " *"}`}><ColSelect label={tx(i.label)} value={mapping[i.key] ?? ""} onChange={(v) => setMapping({ ...mapping, [i.key]: v })} options={opts} none={i.optional ? t("None") : t("Pick a column")} /></Row>)}
          {item.needs && <Row label={<span className="text-text-tertiary">{t("Needs {value1}", { value1: item.needs })}</span>} />}
        </Group>
      )}
      {item.id === "formula" && (
        <Group title={t("Describe it")}>
          <div className="flex flex-col gap-2 py-2.5 pe-3">
            <textarea aria-label={t("Describe the formula")} rows={2} className={area} placeholder={t("First name from the full name")} value={words} onChange={(e) => setWords(e.target.value)} />
            {aiOff || aiNote ? (
              <span className="flex flex-wrap items-center gap-2"><span className="text-body-2-regular text-text-tertiary">{t("Your AI writes formulas · not connected")}</span><Primary label={t("Connect your AI")} variant="secondary" compact onClick={() => openSettings("ai")} /></span>
            ) : <span><Primary label={writing ? t("Writing…") : t("Write formula")} variant="secondary" compact title={t("Your AI writes it and tries it on your first rows · free")} disabled={writing || !words.trim()} onClick={() => void fromWords()} /></span>}
          </div>
        </Group>
      )}
      {item.text && (
        <Group title={tx(item.text.label)}>
          <div className="py-2.5 pe-3"><TagText label={tx(item.text.label)} rows={item.id === "formula" ? 2 : 4} value={text} onChange={setText} options={opts} placeholder={tx(item.text.placeholder)} /></div>
          {item.spawn && <Row label={<span className="text-text-tertiary">{t("Empty = your ICP titles")}</span>} />}
          {preview && <Row label={t("First rows")} sub={preview.map((x) => x || "–").join(" · ")} />}
        </Group>
      )}
      {item.merge && (
        <Group title={t("Take the first that has a value")}>
          {merge.map((m, i) => <Row key={i} label={t("Column {value}", { value: i + 1 })}><ColSelect label={t("Column {value}", { value: i + 1 })} value={m} onChange={(v) => setMerge(merge.map((x, k) => (k === i ? v : x)))} options={opts} /></Row>)}
          <Row label={<button type="button" className="cursor-pointer text-body-2-medium text-accent-600 hover:underline" onClick={() => setMerge([...merge, ""])}>{t("Add another column")}</button>} />
        </Group>
      )}
      {(item.fields?.length || item.spawn || prov) ? (
        <Group title={t("Settings")}>
          {item.fields?.filter((f) => !f.when || fv[f.when[0]] === f.when[1]).map((f) => wide(f)
            ? <div key={f.key} className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0"><span className="text-body-2-medium text-text-secondary">{tx(f.label)}</span>{field(f)}</div>
            : <Row key={f.key} label={tx(f.label)}>{field(f)}</Row>)}
          {item.spawn && <Row label={t("People per company")}><select aria-label={t("People per company")} className={input} value={limit} onChange={(e) => setLimit(Number(e.target.value))}>{[...new Set([1, 2, 3, 5, 10, 25, 50, 100, limit])].sort((a, b) => a - b).map((n) => <option key={n} value={n}>{n}</option>)}</select></Row>}
          {prov && <Row label={t("Providers")} sub={order.length ? t("Tried in order until one finds it: {value}", { value: order.join(", ") }) : t("None switched on")}>
            <span className="flex gap-1">{own ? <Primary label={t("Use company order")} variant="ghost" onClick={() => setOwn(null)} /> : <Primary label={t("Set this column's order")} variant="ghost" onClick={() => mine(listOf(prov.workspace))} />}</span>
          </Row>}
          {prov && own && listOf(own).map((x, i, l) => { const f = prov.finders.find((y) => y.key === x.key); if (!f) return null; return (
            <Row key={x.key} label={<span className={x.on ? "" : "text-text-tertiary"}>{i + 1}. {f.name}</span>} sub={f.credits_per_100 !== undefined ? t("{value} per 100 found", { value: cents(f.credits_per_100) }) : undefined}>
              <span className="flex gap-1">
                <Primary label={t("Up")} variant="ghost" disabled={i === 0} onClick={() => { const n = [...l]; [n[i - 1], n[i]] = [n[i]!, n[i - 1]!]; mine(n); }} />
                <Primary label={t("Down")} variant="ghost" disabled={i === l.length - 1} onClick={() => { const n = [...l]; [n[i + 1], n[i]] = [n[i]!, n[i + 1]!]; mine(n); }} />
                <Primary label={x.on ? t("Switch off") : t("Switch on")} variant="ghost" onClick={() => mine(l.map((y, k) => (k === i ? { ...y, on: !y.on } : y)))} />
              </span>
            </Row>); })}
        </Group>
      ) : null}
      <Group title={t("Column")}>
        <Row label={t("Name")}><input aria-label={t("Column name")} className={`${input} min-w-[14rem] flex-1`} placeholder={tx(item.label)} value={name} onChange={(e) => setName(e.target.value)} /></Row>
        <Row label={t("Only run if")} sub={t("Optional, e.g. {{email}} == ''")}><input aria-label={t("Only run if")} className={`${input} min-w-[14rem] flex-1`} placeholder={t("Every row")} value={cond} onChange={(e) => setCond(e.target.value)} /></Row>
      </Group>
      {action && <Note>{REACHES.has(item.id) ? t("Only rows approved in Drafts are pushed · the rest show Skipped") : t("Runs from the list · you confirm what's sent where first")}</Note>}
      {hint ? <Note>{t("{value1} to add it.", { value1: hint.replace(/\.$/, "") })}</Note> : action ? null : <EstLine est={est} />}
      {tested && (
        <Group title={t("Row {testRow} · not saved", { testRow })}>
          <Row label={tested.status === "done" ? tested.display || t("(empty)") : tested.status === "error" ? t("Error: {value}", { value: tx(tested.error ?? "") }) : tested.display} sub={tested.credits ? cents(tested.credits) : undefined} />
          {tested.data && typeof tested.data === "object" && !Array.isArray(tested.data) && Object.entries(tested.data).filter(([k, v]) => !k.startsWith("_") && v !== null && typeof v !== "object").slice(0, 6).map(([k, v]) => <Row key={k} label={k.replace(/_/g, " ")} value={<span className="text-body-2-regular text-text-secondary">{String(v)}</span>} />)}
        </Group>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {!action && !item.spawn && p.rows > 0 && <>
          <select aria-label={t("Row to test on")} className={input} value={testRow} onChange={(e) => setTestRow(Number(e.target.value))}>{Array.from({ length: Math.min(10, p.rows) }, (_, k) => <option key={k} value={k + 1}>{t("Row {value1}", { value1: k + 1 })}</option>)}</select>
          <Primary label={testing ? t("Testing…") : t("Test on row {testRow}", { testRow })} variant="secondary" price={perRow(item.price)} title={t("Runs on that row and shows the answer here · nothing is saved")} disabled={testing || busy || !!hint || (!!prov && !order.length)} onClick={() => void test()} />
        </>}
      </div>
    </div>
  );
}

/* ================================================================ a saved AI column */

function SavedForm({ tableId, s, options, onBack, onDone }: { tableId: string; s: Saved; options: Panel["options"]; onBack: () => void; onDone: (msg: string) => void }) {
  const keys = s.inputs ?? [];
  const guess = (n: string) => options.find((o) => o.value === n)?.value ?? options.find((o) => o.value.replace(/_name$/, "") === n || o.label.toLowerCase() === n.replace(/_/g, " "))?.value ?? "";
  const [map, setMap] = useState<Record<string, string>>(() => Object.fromEntries(keys.map((k) => [k, guess(k)])));
  const [name, setName] = useState(""); const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  const req = (k: string) => s.meta?.inputs?.[k]?.required !== false;
  const missing = keys.filter((k) => req(k) && !map[k]);
  const add = async () => {
    setBusy(true); setProblem("");
    const r = await send("/api/outbound/saved", { action: "use_ai", table_id: tableId, id: s.id, inputs: Object.fromEntries(Object.entries(map).filter(([, v]) => v)), name, run: "none" });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    onDone(t("{name} added", { name: r.j.name }));
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={s.name} sub={s.outputs?.length ? t("{kind} · gives {outputs}", { kind: s.web ? t("Research") : t("AI column"), outputs: s.outputs.map((o) => o.name).join(", ") }) : s.web ? t("Research") : t("AI column")} right={<span className="flex flex-wrap gap-2"><Primary label={t("All columns")} variant="ghost" onClick={onBack} /><Primary busy={!!busy} label={busy ? t("Adding…") : t("Add column")} disabled={busy || missing.length > 0} title={missing.length ? t("Pick a column for {value}", { value: missing.join(", ") }) : undefined} onClick={() => void add()} /></span>} />
      <Problem text={problem} />
      {s.prompt && <p className="line-clamp-4 whitespace-pre-wrap px-1 text-body-2-regular text-text-secondary">{s.prompt}</p>}
      {keys.length > 0 && <Group title={t("Reads")}>{keys.map((k) => <Row key={k} label={`${s.meta?.inputs?.[k]?.label || k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase())}${req(k) ? " *" : ""}`}><ColSelect label={k} value={map[k] ?? ""} onChange={(v) => setMap({ ...map, [k]: v })} options={options} /></Row>)}</Group>}
      <Group><Row label={t("Name")}><input aria-label={t("Column name")} className={`${input} min-w-[14rem] flex-1`} placeholder={s.name} value={name} onChange={(e) => setName(e.target.value)} /></Row></Group>
      {s.web ? <Note>{t("Research costs a little per row; the list shows the price before you fill it.")}</Note> : <Note>{t("Your AI writes it · free here")}</Note>}
    </div>
  );
}

/* ================================================================ a typed column */

function ManualForm({ tableId, onDone }: { tableId: string; onDone: (msg: string) => void }) {
  const [name, setName] = useState(""); const [type, setType] = useState("text"); const [options, setOptions] = useState("");
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  const pick = type === "select" || type === "multiselect";
  const add = async () => {
    setBusy(true); setProblem("");
    const r = await send("/api/outbound/columns", { action: "add_manual", table_id: tableId, name, type, options: pick ? options.split(/[,\n]/).map((x) => x.trim()).filter(Boolean) : undefined });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    onDone(t("{name} added", { name: r.j.name }));
  };
  return (
    <div className="flex flex-col gap-4">
      <Problem text={problem} />
      <Group>
        <Row label={t("Name")}><input aria-label={t("Column name")} className={`${input} min-w-[14rem] flex-1`} placeholder={t("Notes")} value={name} onChange={(e) => setName(e.target.value)} /></Row>
        <Row label={t("Type")}><select aria-label={t("Type")} className={input} value={type} onChange={(e) => setType(e.target.value)}>{MANUAL.map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select></Row>
        {pick && <Row label={t("Choices")} sub={t("Comma-separated")}><input aria-label={t("Choices")} className={`${input} min-w-[14rem] flex-1`} placeholder={t("Hot, Warm, Cold")} value={options} onChange={(e) => setOptions(e.target.value)} /></Row>}
      </Group>
      <div><Primary busy={!!busy} label={busy ? t("Adding…") : t("Add column")} disabled={busy} onClick={() => void add()} /></div>
    </div>
  );
}

/* ================================================================ the panel */

type Tab = "enrich" | "ai" | "saved" | "formula" | "typed" | "send";

export function LiveAddColumn({ id, edit: editKey }: { id: string; edit?: string }) {
  const { openArtifact } = useFrame();
  const { d: p, err, load } = useGet<Panel>(`/api/outbound/columns?table_id=${id}`);
  const { d: view, err: viewErr, load: loadView } = useGet<{ table: { name: string }; columns: { key: string; name: string; config?: any }[] }>(`/api/outbound/tables/${id}?offset=0&limit=1`);
  const { d: saved, err: savedErr, load: loadSaved } = useGet<{ items: Saved[] }>("/api/outbound/saved");
  const [tab, setTab] = useState<Tab>("enrich");
  const [find, setFind] = useState("");
  const [item, setItem] = useState<Item | null>(null);
  const [pickSaved, setPickSaved] = useState<Saved | null>(null);
  const done = (msg: string) => { void msg; openArtifact(`list:${id}`); };
  const shown = useMemo(() => (p?.catalog ?? []).filter((i) => GROUPS.includes(i.group) && i.id !== "ai" && i.id !== "formula")
    .filter((i) => !find.trim() || `${i.label} ${i.gives} ${i.group}`.toLowerCase().includes(find.trim().toLowerCase())), [p, find]);
  if (!p) return err ? <LoadFailed what={t("the columns")} onRetry={() => void load()} /> : <Loading />;
  // Edit: the column's own form, filled with the choices it was made with.
  if (editKey) {
    const col = view?.columns.find((c) => c.key === editKey);
    if (!view) return viewErr ? <LoadFailed what={t("this column")} onRetry={() => void loadView()} /> : <Loading />;
    const form = col?.config?._form; const it = form ? p.catalog.find((x) => x.id === form.item) : null;
    if (!col || !it) return <div className="px-1 pt-2"><EmptyState icon={RiSearchLine} title={t("This column can't be edited here")} hint={t("Rename or delete it from the list.")} action={<Primary label={t("Open list")} variant="secondary" onClick={() => openArtifact(`list:${id}`)} />} /></div>;
    return <ItemForm tableId={id} p={p} item={it} edit={{ key: col.key, name: col.name, form }} onBack={() => openArtifact(`list:${id}`)} onDone={done} />;
  }
  if (item) return <ItemForm key={item.id} tableId={id} p={p} item={item} onBack={() => setItem(null)} onDone={done} />;
  if (pickSaved) return <SavedForm tableId={id} s={pickSaved} options={p.options} onBack={() => setPickSaved(null)} onDone={done} />;
  const byId = (k: string) => p.catalog.find((x) => x.id === k);
  const savedAi = (saved?.items ?? []).filter((s) => s.kind === "ai" && !s.deleted_at);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Add column")} sub={<span className="tabular-nums">{t("{value1}{value2} · free to add", { value1: view?.table.name ? `${view.table.name} · ` : "", value2: tn(p.rows, "{count} row", "{count} rows") })}</span>} right={<Primary label={t("Open list")} variant="ghost" onClick={() => openArtifact(`list:${id}`)} />} />
      <Tabs items={[["enrich", t("Enrich")], ["ai", "AI"], ["saved", t("Saved")], ["formula", t("Formula")], ["typed", t("Type in")], ["send", t("Send")]]} value={tab} onChange={(v) => setTab(v as Tab)} />
      {tab === "enrich" && (
        <>
          <input aria-label={t("Search columns")} className={`${input} w-full`} placeholder={t("Search: email, phone, funding…")} value={find} onChange={(e) => setFind(e.target.value)} />
          {GROUPS.map((g) => { const items = shown.filter((i) => i.group === g); return items.length ? (
            <Group key={g} title={tx(g)}>
              {items.map((i) => <Row key={i.id} onClick={() => setItem(i)} label={tx(i.label)} sub={tx(i.gives)} value={<span className="text-body-2-regular whitespace-nowrap text-text-tertiary tabular-nums">{perRow(i.price) ?? ""}</span>} />)}
            </Group>
          ) : null; })}
          {!shown.length && <Note>{t("Nothing matches “{find}”.", { find })}</Note>}
        </>
      )}
      {tab === "ai" && (
        <Group>
          {byId("ai") && <Row onClick={() => setItem(byId("ai")!)} label={t("AI column")} sub={t("Your AI writes or pulls out something per row, from a prompt with {{column}} values")} />}
          {byId("research") && <Row onClick={() => setItem(byId("research")!)} label={t("Research with sources")} sub={byId("research")!.gives} value={<span className="text-body-2-regular text-text-tertiary tabular-nums">{perRow(byId("research")!.price) ?? ""}</span>} />}
          {byId("icp_score") && <Row onClick={() => setItem(byId("icp_score")!)} label={byId("icp_score")!.label} sub={byId("icp_score")!.gives} value={<span className="text-body-2-regular text-text-tertiary tabular-nums">{perRow(byId("icp_score")!.price) ?? ""}</span>} />}
        </Group>
      )}
      {tab === "saved" && (!saved ? (savedErr ? <LoadFailed what={t("saved columns")} onRetry={() => void loadSaved()} /> : <Loading />) : savedAi.length ? (
        <Group>{savedAi.map((s) => <Row key={s.id} onClick={() => setPickSaved(s)} label={s.name} sub={s.web ? t("Research") : t("AI column{value}", { value: s.outputs?.length ? ` · ${s.outputs.map((o) => o.name).join(", ")}` : "" })} />)}</Group>
      ) : <Note>{t("No saved AI columns yet · save one from a list's AI column.")}</Note>)}
      {tab === "formula" && (
        <Group>
          {byId("formula") && <Row onClick={() => setItem(byId("formula")!)} label={t("Formula")} sub={t("A value worked out from other columns")} />}
          {byId("merge") && <Row onClick={() => setItem(byId("merge")!)} label={byId("merge")!.label} sub={byId("merge")!.gives} />}
          {byId("spintax") && <Row onClick={() => setItem(byId("spintax")!)} label={byId("spintax")!.label} sub={byId("spintax")!.gives} />}
        </Group>
      )}
      {tab === "typed" && <ManualForm tableId={id} onDone={done} />}
      {tab === "send" && SEND_GROUPS.map(([g, ids]) => { const items = ids.map(byId).filter((x): x is Item => !!x); return items.length ? (
        <Group key={g} title={tx(g)}>
          {items.map((i) => <Row key={i.id} onClick={() => setItem(i)} label={tx(i.label)} sub={tx(i.gives)} value={REACHES.has(i.id) ? <span className="text-body-2-regular whitespace-nowrap text-text-tertiary" title={t("Only rows approved in Drafts go")}>{t("After Drafts")}</span> : undefined} />)}
        </Group>
      ) : null; })}
      {!p.rows && <Note>{t("This list has no rows yet.")}</Note>}
    </div>
  );
}
