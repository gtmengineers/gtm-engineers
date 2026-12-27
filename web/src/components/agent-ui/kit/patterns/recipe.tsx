"use client";
import { t, tx } from "@/lib/i18n";

// Pattern 7 · Recipe editor: anything built from steps (an ABM play, an Outbound campaign, a flow) is edited the same
// way: the steps on the left, the picked step's settings on the right, "Test on 5 rows", versions. A step's settings
// can hold an offer A/B split and spintax fields (previewed with one random pick).
import { RiAddLine, RiFlaskLine, RiHistoryLine } from "@remixicon/react";
import { useMemo, useState, type ReactNode } from "react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { Slider } from "@/components/agent-ui/base/slider/slider";
import { Textarea } from "@/components/agent-ui/base/textarea/textarea";
import { cx } from "@/components/agent-ui/utils/cx";
import { priceLine } from "../hint";

export type RecipeField =
  | { kind: "text"; id: string; label: string; value: string }
  | { kind: "select"; id: string; label: string; value: string; options: string[] }
  /** Offer A / Offer B with the share that gets A. */
  | { kind: "split"; id: string; label: string; a: string; b: string; share: number }
  /** {Hi|Hello} {first name}: one of each {…|…} is picked per row. */
  | { kind: "spintax"; id: string; label: string; value: string };
export type RecipeStep = { id: string; name: string; line?: string; price?: string; fields: RecipeField[] };
export type RecipeVersion = { id: string; label: string; when: string; by: string };
export type RecipeProps = {
  name: string;
  steps: RecipeStep[];
  versions?: RecipeVersion[];
  /** The 5 sample rows' names for "Test on 5 rows". */
  sample?: string[];
  testPrice?: string;
  onSave?: (steps: RecipeStep[]) => void;
  /** Extra under the settings (a picture of the step, a hint). */
  aside?: ReactNode;
};

/** One spintax pick ("{Hi|Hello} {first name}" → "Hello {first name}"); the seed keeps a row's pick stable. */
export function spin(text: string, seed = 0): string {
  let n = seed;
  return text.replace(/\{([^{}]*\|[^{}]*)\}/g, (_, body: string) => { const opts = body.split("|"); n = (n * 9301 + 49297) % 233280; return opts[n % opts.length]!; });
}

export function RecipeEditor({ name, steps: steps0, versions = [], sample = ["Brightwell Health", "Ardent Capital", "Kestrel Logistics", "Pinecrest Medical", "Ironwood Supply"], testPrice, onSave, aside }: RecipeProps) {
  const [steps, setSteps] = useState(steps0);
  const [on, setOn] = useState(steps0[0]?.id);
  const [version, setVersion] = useState(versions[0]?.id);
  const [tested, setTested] = useState(false);
  const [dirty, setDirty] = useState(false);
  const step = steps.find((s) => s.id === on);
  const set = (fid: string, patch: Partial<RecipeField>) => { setDirty(true); setTested(false); setSteps((ss) => ss.map((s) => (s.id !== on ? s : { ...s, fields: s.fields.map((f) => (f.id === fid ? ({ ...f, ...patch } as RecipeField) : f)) }))); };
  const preview = useMemo(() => sample.slice(0, 5).map((row, i) => {
    const out = steps.flatMap((s) => s.fields).map((f) => f.kind === "spintax" ? spin(f.value, i + 1) : f.kind === "split" ? (i / 5 < f.share / 100 ? `A: ${f.a}` : `B: ${f.b}`) : null).filter(Boolean);
    return { row, out: out.join(" · ") || t("Runs every step") };
  }), [steps, sample]);
  const input = "h-10 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
  return (
    <div className="flex min-h-0 flex-col gap-4" data-recipe>
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="min-w-0 flex-1 truncate text-[18px] leading-6 font-semibold text-text-primary">{name}</h2>
        {versions.length > 0 && (
          <Dropdown>
            <DropdownTrigger className="flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover max-lg:h-11"><RiHistoryLine className="size-4" aria-hidden />{versions.find((v) => v.id === version)?.label ?? t("Versions")}</DropdownTrigger>
            <DropdownPopover aria-label={t("Versions")} placement="bottom end" className="w-64">
              {versions.map((v) => <DropdownItem key={v.id} selected={v.id === version} onSelect={() => { setVersion(v.id); setSteps(steps0); setDirty(false); }}>{v.label} · {v.when} · {v.by}</DropdownItem>)}
            </DropdownPopover>
          </Dropdown>
        )}
        <button type="button" onClick={() => setTested(true)} className="flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover max-lg:h-11"><RiFlaskLine className="size-4" aria-hidden />{t("Test on 5 rows")}{testPrice && <span {...priceLine(testPrice)} className="text-[12px] text-text-tertiary tabular-nums">{testPrice}</span>}</button>
        <button type="button" disabled={!dirty} onClick={() => { onSave?.(steps); setDirty(false); }} className="flex h-9 cursor-pointer items-center rounded-full bg-linear-to-b from-accent-500 to-accent-600 px-4 text-body-medium text-white disabled:cursor-default disabled:from-background-tertiary-default disabled:to-background-tertiary-default disabled:text-text-tertiary max-lg:h-11">{t("Save as a new version")}</button>
      </div>
      <div className="grid min-h-0 grid-cols-1 gap-4 md:grid-cols-[minmax(200px,260px)_minmax(0,1fr)]">
        <ol aria-label={t("Steps")} className="flex flex-col gap-1">
          {steps.map((s, i) => (
            <li key={s.id}><button type="button" aria-current={s.id === on ? "step" : undefined} onClick={() => setOn(s.id)}
              className={cx("flex w-full cursor-pointer items-center gap-3 rounded-xl px-3 py-2.5 text-start", s.id === on ? "bg-background-secondary-hover" : "hover:bg-background-secondary-default")}>
              <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-background-primary-default text-caption-1-medium text-text-secondary tabular-nums ring-1 ring-inset ring-border-button-default">{i + 1}</span>
              <span className="flex min-w-0 flex-col"><span className="truncate text-[14px] leading-5 font-medium text-text-primary">{s.name}</span>{s.line && <span className="truncate text-[13px] leading-[18px] text-text-tertiary">{tx(s.line)}</span>}</span>
            </button></li>
          ))}
          <li><button type="button" onClick={() => { const id = `s${steps.length + 1}`; setSteps([...steps, { id, name: t("New step"), fields: [{ kind: "text", id: "what", label: t("What it does"), value: "" }] }]); setOn(id); setDirty(true); }} className="flex w-full cursor-pointer items-center gap-2 rounded-xl px-3 py-2.5 text-body-medium text-text-secondary hover:bg-background-secondary-default"><RiAddLine className="size-4" aria-hidden />{t("Add a step")}</button></li>
        </ol>
        <div className="flex min-w-0 flex-col gap-4 rounded-2xl bg-background-secondary-default p-4">
          {step ? <>
            <p className="text-[14px] leading-5 font-medium text-text-primary">{tx(step.name)}{step.price && <span className="ms-2 font-normal text-text-tertiary">{step.price}</span>}</p>
            {step.fields.map((f) => (
              <label key={f.id} className="flex flex-col gap-1.5">
                <span className="text-body-2-medium text-text-secondary">{tx(f.label)}</span>
                {f.kind === "text" && <input aria-label={f.label} value={f.value} onChange={(e) => set(f.id, { value: e.target.value })} className={input} />}
                {f.kind === "select" && <select aria-label={f.label} value={f.value} onChange={(e) => set(f.id, { value: e.target.value })} className={input}>{f.options.map((o) => <option key={o}>{o}</option>)}</select>}
                {f.kind === "spintax" && <>
                  <Textarea aria-label={f.label} value={f.value} onChange={(v) => set(f.id, { value: v })} rows={3} />
                  <span className="text-body-2-regular text-text-tertiary">{t("One pick:")} {spin(f.value, 7)}</span>
                </>}
                {f.kind === "split" && (
                  <span className="flex flex-col gap-2">
                    <input aria-label={t("Offer A")} value={f.a} onChange={(e) => set(f.id, { a: e.target.value })} className={input} />
                    <input aria-label={t("Offer B")} value={f.b} onChange={(e) => set(f.id, { b: e.target.value })} className={input} />
                    <Slider aria-label={t("Share that gets offer A")} value={f.share} minValue={10} maxValue={90} step={10} onChange={(v) => set(f.id, { share: Array.isArray(v) ? v[0]! : (v as number) })} />
                    <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("Offer A {a}% · Offer B {b}% · the better one wins after 200 sends", { a: f.share, b: 100 - f.share })}</span>
                  </span>
                )}
              </label>
            ))}
            {aside}
          </> : <p className="text-body-regular text-text-tertiary">{t("Pick a step.")}</p>}
          {tested && (
            <div className="flex flex-col gap-1.5">
              <p className="text-body-2-medium text-text-secondary">{t("Test on 5 rows")}</p>
              <div className="flex flex-col rounded-xl bg-background-primary-default px-3">
                {preview.map((p) => <p key={p.row} className="flex min-h-10 items-center gap-3 border-b border-separator-border py-2 text-[14px] last:border-b-0"><span className="w-40 shrink-0 truncate text-text-primary">{p.row}</span><span className="min-w-0 truncate text-text-secondary">{p.out}</span></p>)}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
