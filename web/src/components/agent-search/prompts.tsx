"use client";
import { noAnswer } from "@/lib/no-answer";
import { t, tx, tn } from "@/lib/i18n";

// AI answers starts from suggested buyer questions (research report): ~10 built from what you sell, your
// buyers, competitors and your plan, each saying where it came from. Tick to keep, edit, add your own, then run the first
// check (live, with its price). Nothing is asked until you keep them.
import { AddMoneyButton } from "./add-money";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Block } from "@/components/agent-ui/kit";
import { demoSuggestInput } from "@/lib/demo-lazy";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { suggestPrompts, type PromptSuggestion } from "@/lib/suggest";
import { plural } from "./model";
import { AutoTextarea, PanelTitle, Primary, Quiet, usePrice } from "./ui";

import { live as callLive } from "./live";
const CAP = 25;
const field = "h-10 min-w-0 flex-1 rounded-lg bg-transparent px-2 text-body-regular text-text-primary outline-none focus:bg-background-primary-default focus:ring-2 focus:ring-border-focus-ring";

/** The suggested questions, as a card. `onKept` after they're saved (the caller shows what's next). */
export function PromptsPicker({ onKept, panel }: { onKept?: (n: number) => void; /** Opens a panel: its title, with Keep top right. */ panel?: { title: string; sub?: ReactNode } }) {
  const s = useStore();
  const [live, setLive] = useState<PromptSuggestion[] | null>(null);
  const [err, setErr] = useState("");
  const [tries, setTries] = useState(0);
  useEffect(() => {
    if (!isLive()) return; let on = true; setErr("");
    callLive("search.live.promptSuggest", {}).then((r) => { const j = r.body ?? {}; if (!on) return; if (r.ok) setLive(j.prompts ?? []); else setErr(j.error ?? t("Couldn't suggest questions")); }).catch(() => on && setErr(noAnswer()));
    return () => { on = false; };
  }, [tries]);
  const demo = useMemo(() => (isLive() ? null : suggestPrompts(demoSuggestInput(s))), [s]);
  const have = new Set(s.prompts.map((p) => p.text.trim().toLowerCase()));
  const base = (live ?? demo ?? []).filter((p) => !have.has(p.text.trim().toLowerCase())).slice(0, 10);
  const [rows, setRows] = useState<(PromptSuggestion & { on: boolean })[] | null>(null);
  useEffect(() => { if (rows === null && base.length) setRows(base.map((p) => ({ ...p, on: true }))); }, [base.length]); // eslint-disable-line react-hooks/exhaustive-deps
  const [own, setOwn] = useState("");
  const room = Math.max(0, CAP - s.prompts.length);
  const picked = (rows ?? []).filter((r) => r.on && r.text.trim()).slice(0, room);
  const head = panel ? <PanelTitle title={panel.title} sub={panel.sub} /> : null;
  if (isLive() && live === null && !err) return panel ? <>{head}<Skeleton rows={4} /></> : <Block tag={t("AI answers")} title={t("Suggesting the questions your buyers ask…")} />;
  if (err && !rows?.length) return panel ? <>{head}<LoadFailed what="suggested questions" onRetry={() => setTries((n) => n + 1)} /></> : <Block tag={t("AI answers")} title={t("No suggestions")}><p className="text-body-regular text-text-secondary">{tx(err)}</p></Block>;
  if (!rows?.length) return panel ? head : null;
  const keep = () => { picked.forEach((p) => act.addPrompt(p.text, p.from)); onKept?.(picked.length); setRows([]); };
  const keepBtn = <Primary label={t("Keep {value1}", { value1: picked.length })} disabled={!picked.length} onClick={keep} />;
  return (
    <>
    {panel && <PanelTitle title={panel.title} sub={panel.sub} right={keepBtn} />}
    <Block tag={t("AI answers")} title={tn(rows.length, "{count} question your buyers might ask", "{count} questions your buyers might ask")}
      footer={<>{!panel && keepBtn}<span className="text-body-2-regular text-text-tertiary">{t("Tick the ones that sound like your buyers; edit any line.")}</span></>}>
      <div className="-mx-1 flex flex-col">
        {rows.map((r, i) => (
          <div key={i} className="flex min-h-11 items-center gap-2 rounded-lg px-1">
            <Checkbox aria-label={t("Keep: {value1}", { value1: r.text })} isSelected={r.on} onChange={(v) => setRows((x) => x!.map((y, j) => (j === i ? { ...y, on: v } : y)))} />
            <span className="flex min-w-0 flex-1 flex-col">
              <AutoTextarea aria-label={t("Question")} rows={1} className={`${field} h-auto min-h-10 resize-none py-2`} value={r.text} onChange={(e) => setRows((x) => x!.map((y, j) => (j === i ? { ...y, text: e.target.value } : y)))} />
              {r.from && <span className="truncate px-2 text-caption-1-regular text-text-tertiary" title={t("Where it came from")}>{r.from}</span>}
            </span>
          </div>
        ))}
        <form className="flex items-center gap-2 px-1 pt-1" onSubmit={(e) => { e.preventDefault(); if (own.trim()) { setRows((x) => [...(x ?? []), { text: own.trim(), from: t("Added by you"), on: true }]); setOwn(""); } }}>
          <input aria-label={t("Add your own question")} placeholder={t("Add your own question")} value={own} onChange={(e) => setOwn(e.target.value)} className="h-10 min-w-0 flex-1 rounded-lg bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />
          <Quiet type="submit" disabled={!own.trim()}>{t("Add")}</Quiet>
        </form>
      </div>
    </Block>
    </>
  );
}

/** After the questions are kept: run the first check now (live, priced) instead of waiting for Monday. */
export function FirstCheck() {
  const s = useStore();
  const price = usePrice("search.ai_visibility", Math.max(1, s.prompts.length));
  const [st, setSt] = useState<"" | "busy" | "started" | string>("");
  if (!isLive()) return <Block tag={t("AI answers")} title={t("First check: sample result below")} meta={t("Demo")}><p className="text-body-regular text-text-secondary">{t("On your workspace this asks each question on ChatGPT, Gemini and AI Overview, 3 times each, and shows the share that names you.")}</p></Block>;
  const run = async () => {
    setSt("busy");
    const r = await callLive("search.live.aiVisibilityRun", {}).catch(() => null); const j = r?.body ?? {};
    setSt(r?.ok ? "started" : j?.error ?? t("Couldn't start that. Try again in a minute."));
  };
  return (
    <Block tag={t("AI answers")} title={st === "started" ? t("Asking the assistants now") : tn(s.prompts.length, "Run the first check on {count} question", "Run the first check on {count} questions")} meta={st === "started" ? t("Results in a few minutes") : price}
      footer={st === "started" ? undefined : <>{/wallet|credit|not enough/i.test(st) && <AddMoneyButton />}<Primary label={/wallet|credit|not enough/i.test(st) ? t("Try again") : t("Run the first check")} variant={/wallet|credit|not enough/i.test(st) ? "secondary" : "primary"} price={price} disabled={st === "busy"} onClick={() => void run()} /></>}>
      <p className="text-body-regular text-text-secondary">{st && st !== "busy" && st !== "started" ? st.replace(/\s*·\s*Add money in Settings › Plan & usage$/, ".") : t("Each question on ChatGPT, Gemini and AI Overview, 3 times each. After this it runs every Monday.")}</p>
    </Block>
  );
}

export const runsLine = (ais = 3) => t("AI answers vary from run to run; this is the share across 3 runs on each of {ais} assistants.", { ais });
export const RUNS_LINE = runsLine();
