"use client";
import { t, tx } from "@/lib/i18n";
// Chief › Weekly review for a real company. Written on
// Mondays by chief.weekly (pipeline/b/chief-jobs.ts): last week's work per agent from the ledger and finished runs, this
// week against the one before, a few lines from the company's own AI, and what waits on you. Same page as the demo's
// ReviewDoc, on the company's own numbers.
import { useState } from "react";
import { useAction, useView } from "@/lib/data/hooks";
import { agentOf } from "./registry";
import { AgentTag, Done, Primary, Warn } from "./ui";
import { EmptyState } from "@/components/agent-ui/kit";
import { RiFileTextLine } from "@remixicon/react";

const day = (iso: string) => new Date(`${iso}T12:00:00`).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" });
const when = (iso: string) => new Date(iso).toLocaleString("en-US", { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit", timeZone: "America/New_York" });
const delta = (now: number, before: number) => (before === now ? t("same as the week before") : before === 0 ? t("none the week before") : now > before ? t("up from {before}", { before }) : t("down from {before}", { before }));

export function LiveWeeklyReview() {
  const v = useView("chief.weekly"); const run = useAction("frame.runSchedule");
  const [asked, setAsked] = useState(false);
  const r = v.data?.summary;
  const write = <Primary label={r?.week ? t("Write it again") : t("Write it now")} busy={asked} variant={r?.week ? "ghost" : "primary"} disabled={asked}
    onClick={() => { setAsked(true); void run.run({ id: "chief.weekly" }); setTimeout(() => setAsked(false), 20_000); }} />;
  if (!r) return v.error ? <Warn>{tx(String(v.error))}</Warn> : null;
  if (!r.week) return (
    <div className="px-1 pt-2">
      <EmptyState icon={RiFileTextLine} title={t("No weekly review yet")} hint={r.next ? t("The first one is written {value1}, New York time.", { value1: when(r.next) }) : t("Your first one arrives Monday.")} action={write} />
    </div>
  );
  return (
    <article className="mx-auto flex w-full max-w-[720px] flex-col gap-5 px-2 py-2" data-weekly>
      <header className="flex flex-col gap-2">
        <p className="text-body-2-regular text-text-tertiary">{t("Weekly review ·")} {day(r.week)} · {r.source === "ai" ? t("written by your AI") : t("numbers only")}</p>
        <h1 className="text-[28px] leading-9 font-semibold tracking-tight text-text-primary">{r.headline}</h1>
      </header>
      <p className="text-[16px] leading-7 text-text-primary">{r.text}</p>
      {r.numbers.map((n) => (
        <section key={n.agent} className="flex flex-col gap-2">
          <h2 className="flex items-center gap-2 text-headline-medium text-text-primary"><AgentTag agent={n.agent} name={false} />{tx(agentOf(n.agent)?.name ?? n.agent)}</h2>
          <p className="text-[16px] leading-7 text-text-secondary">{n.now} {t("done (")}{delta(n.now, n.before)}) · ${n.spent.toFixed(2)} {t("spent")}</p>
          {n.what.length > 0 && <p className="text-[16px] leading-7 text-text-primary">{n.what.join(" · ")}</p>}
        </section>
      ))}
      {r.moves.length > 0 && (
        <section className="flex flex-col gap-2"><h2 className="text-headline-medium text-text-primary">{t("First this week")}</h2>
          <ol className="list-decimal ps-5 text-[16px] leading-7 text-text-primary">{r.moves.map((m, i) => <li key={i}>{tx(agentOf(m.agent)?.name ?? m.agent)}: {m.line}</li>)}</ol>
        </section>
      )}
      <footer className="flex flex-wrap items-center gap-3">
        {r.next && <Done>{t("Next review {value1}", { value1: when(r.next) })}</Done>}
        {write}
      </footer>
    </article>
  );
}
