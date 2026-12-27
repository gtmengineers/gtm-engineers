"use client";
import { msg, t, tx, tn } from "@/lib/i18n";

// "Ask the AIs": one buyer question on ChatGPT, Gemini, AI Overview, Claude and Perplexity at once.
// Each answer shows: named or not (and where), your site cited or not, competitors named, the searches the AI ran,
// and the sources. Kept 7 days: the same question again is free.
import { useEffect, useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { isDemo } from "@/lib/mode";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { Status } from "@/components/agent-ui/kit";
import { EngineMark, SiteLogo } from "./logos";
import { PanelTitle, Primary } from "./ui";
import { tidyPrice } from "@/lib/job-price";
import { money as usdText } from "@/lib/money";

type Answer = { engine: string; ok: boolean; error?: string; cached: boolean; text: string; youAt: number | null; cited: boolean; sources: { domain: string; url: string }[]; searches: string[]; rivals: string[] };
type Probe = { question: string; answers: Answer[]; usd: number; error?: string };
const ENGINES = ["ChatGPT", "Gemini", "AI Overview", "Claude", "Perplexity"];
const DEFAULT_USD: Record<string, number> = { ChatGPT: 0.0028, Gemini: 0.0024, "AI Overview": 0.0028, Claude: 0.03, Perplexity: 0.002 };
const money = (v: number) => (v > 0 && v < 0.01 ? t("under 1¢") : usdText(v));

// The demo company (no data account): a fixed sample so the screen shows what it does.
const SAMPLE: Probe = { question: "", usd: 0, answers: [
  { engine: "ChatGPT", ok: true, cached: false, youAt: 2, cited: true, rivals: ["Ironclad", "Juro"], searches: ["best contract management software 2026", "contract renewal tracking tools"], sources: [{ domain: "g2.com", url: "https://www.g2.com/categories/contract-management" }, { domain: "fernway.com", url: "https://fernway.com/renewals" }], text: "Teams usually shortlist Ironclad, Fernway and Juro. Fernway is the lighter option for renewal tracking…" },
  { engine: "Claude", ok: true, cached: false, youAt: null, cited: false, rivals: ["Ironclad", "DocuSign CLM"], searches: ["contract management software comparison"], sources: [{ domain: "capterra.com", url: "https://www.capterra.com/contract-management-software/" }], text: "Common picks are Ironclad and DocuSign CLM for larger legal teams…" },
  { engine: "Perplexity", ok: true, cached: false, youAt: 1, cited: true, rivals: ["Juro"], searches: [], sources: [{ domain: "fernway.com", url: "https://fernway.com" }, { domain: "reddit.com", url: "https://www.reddit.com/r/legaltech/" }], text: "Fernway and Juro come up most for mid-size teams…" },
] };

export function AskAis() {
  const [question, setQuestion] = useState("");
  const [picked, setPicked] = useState<string[]>(["ChatGPT", "Gemini", "AI Overview", "Perplexity"]);
  const [usd, setUsd] = useState(DEFAULT_USD);
  const [recent, setRecent] = useState<{ question: string; engines: string[] }[]>([]);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [res, setRes] = useState<Probe | null>(null);
  // The demo company only: a real company (even in the demo app) asks for real.
  const demo = isDemo() && !liveCompany();
  useEffect(() => {
    if (demo) return;
    fetch("/api/search/ai-probe").then((r) => r.json()).then((j) => {
      if (j?.engines) setUsd(Object.fromEntries(j.engines.map((e: { engine: string; usd: number }) => [e.engine, e.usd])));
      if (j?.recent) setRecent(j.recent);
    }).catch(() => {});
  }, [demo]);
  const est = picked.reduce((s, e) => s + (usd[e] ?? 0), 0);
  const ask = async (q = question) => {
    if (q.trim().length < 6 || !picked.length) return;
    setBusy(true); setErr(""); setQuestion(q);
    if (demo) { setRes({ ...SAMPLE, question: q, answers: SAMPLE.answers.filter((a) => picked.includes(a.engine)) }); setBusy(false); return; }
    const r = await fetch("/api/search/ai-probe", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ question: q, engines: picked }) }).catch(() => null);
    const j = await r?.json().catch(() => null);
    setBusy(false);
    if (!r?.ok) { setErr(j?.error ?? t("That didn't work this time. Try again.")); return; }
    setRes(j); if (j?.error) setErr(j.error);
    if (!recent.some((x) => x.question.toLowerCase() === q.trim().toLowerCase())) setRecent((p) => [{ question: q.trim(), engines: picked }, ...p].slice(0, 20));
  };
  const named = res?.answers.filter((a) => a.ok && a.youAt).length ?? 0, okN = res?.answers.filter((a) => a.ok).length ?? 0;
  const cited = res?.answers.filter((a) => a.ok && a.cited).length ?? 0;
  return (
    <div className="flex flex-col gap-4" data-ask-ais>
      <PanelTitle title={t("Ask the AIs")} sub={t("One buyer question on every AI at once: who it names, what it cites, what it searched")} />
      <form className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3" onSubmit={(e) => { e.preventDefault(); void ask(); }}>
        <textarea value={question} onChange={(e) => setQuestion(e.target.value)} rows={2} maxLength={500} placeholder={t("e.g. What's the best contract software for a 50-person legal team?")} aria-label={t("Question")}
          className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2 text-body-regular outline-none focus:ring-2 focus:ring-accent-500" />
        <div className="flex flex-wrap items-center gap-2">
          {ENGINES.map((e) => { const on = picked.includes(e); return (
            <button key={e} type="button" aria-pressed={on} onClick={() => setPicked((p) => (on ? p.filter((x) => x !== e) : [...p, e]))} title={t("{value1} an answer", { value1: money(usd[e] ?? 0) })}
              className={cx("inline-flex h-9 items-center gap-1.5 rounded-full border px-3 text-body-2-medium", on ? "border-accent-500 bg-background-primary-default" : "border-transparent text-text-tertiary")}>
              <EngineMark engine={e} size={14} />{e}</button>); })}
          <span className="flex-1" />
          <Primary busy={!!busy} label={busy ? t("Asking…") : tn(picked.length, "Ask {count} AI", "Ask {count} AIs")} price={tidyPrice(demo ? undefined : money(est))} disabled={busy || question.trim().length < 6 || !picked.length} onClick={() => void ask()} title={t("Asked again within 7 days: free")} />
        </div>
      </form>
      {err && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary" role="alert">{tx(err)}</p>}
      {res && okN > 0 && (
        <p className="text-body-2-regular text-text-secondary" data-probe-summary>{t("Named in")} <b>{t("{named} of {okN}", { named, okN })}</b> {t("· your site cited in")} <b>{t("{cited} of {okN}", { cited, okN })}</b>{res.usd > 0 ? t(" · cost {value1}", { value1: money(res.usd) }) : res.answers.every((a) => a.cached) ? t(" · from the last 7 days, free") : ""}
        </p>)}
      {res && (
        <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
          {res.answers.map((a) => <AnswerCard key={a.engine} a={a} />)}
        </div>)}
      {!res && recent.length > 0 && (
        <div className="flex flex-col gap-1">
          <span className="text-body-2-medium text-text-tertiary">{t("Asked this week")}</span>
          {recent.slice(0, 8).map((r) => <button key={r.question} type="button" className="self-start text-start text-body-2-regular text-accent-600 hover:underline" onClick={() => { setPicked(r.engines.filter((e) => ENGINES.includes(e))); void ask(r.question); }}>{r.question}</button>)}
        </div>)}
    </div>);
}

function AnswerCard({ a }: { a: Answer }) {
  const [more, setMore] = useState(false);
  return (
    <article className="flex flex-col gap-2 rounded-2xl border border-border-secondary p-3" data-answer={a.engine}>
      <header className="flex items-center gap-2">
        <EngineMark engine={a.engine} size={18} /><b className="text-body-medium">{a.engine}</b><span className="flex-1" />
        {a.ok && <Status size="sm" tone={a.youAt ? "good" : "neutral"}>{a.youAt ? t("Named #{value1}", { value1: a.youAt }) : t("Not named")}</Status>}
        {a.ok && a.cited && <span title={t("Your site is one of its sources")}><Status size="sm" tone="blue">{t("Cited")}</Status></span>}
      </header>
      {!a.ok ? <p className="text-body-2-regular text-text-secondary">{a.error ? tx(a.error) : a.error}</p> : <>
        {a.rivals.length > 0 && <p className="text-body-2-regular"><span className="text-text-tertiary">{t("Also named:")} </span>{a.rivals.join(", ")}</p>}
        {a.searches.length > 0 && (
          <div className="flex flex-col gap-1"><span className="text-caption-medium text-text-tertiary">{t("It searched")}</span>
            <ul className="flex flex-wrap gap-1">{a.searches.slice(0, 8).map((s) => <li key={s} className="rounded-full bg-background-secondary-default px-2 py-0.5 text-caption-regular">{s}</li>)}</ul></div>)}
        {a.sources.length > 0 && (
          <div className="flex flex-col gap-1"><span className="text-caption-medium text-text-tertiary">{t("Sources · {value1}", { value1: a.sources.length })}</span>
            <ul className="flex flex-col gap-0.5">{a.sources.slice(0, more ? 30 : 5).map((s) => <li key={s.url} className="flex min-w-0 items-center gap-1.5 text-body-2-regular"><SiteLogo domain={s.domain} size={14} /><a href={s.url} target="_blank" rel="noreferrer noopener" className="truncate hover:underline">{s.domain}</a></li>)}</ul></div>)}
        {a.text && <p className={cx("whitespace-pre-line text-body-2-regular text-text-secondary", !more && "line-clamp-4")}>{a.text}</p>}
        {(a.text.length > 240 || a.sources.length > 5) && <button type="button" className="self-start text-body-2-medium text-accent-600 hover:underline" onClick={() => setMore(!more)}>{more ? t("Show less") : t("Show the whole answer")}</button>}
        {a.cached && <span className="text-caption-regular text-text-tertiary">{t("From the last 7 days")}</span>}
      </>}
    </article>);
}
