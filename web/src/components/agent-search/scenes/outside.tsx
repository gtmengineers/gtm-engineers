"use client";
import { t, msg, tx } from "@/lib/i18n";

// Search screens outside the chat (Phase A, demo data): the first run's site-read failures (G2), the outsider share
// page in the Ghost read view with comments in the margin (G65, Q28 A), the emails and the phone push (G86, G87), and
// the review list of every Search state with its address.
import { RiCheckLine, RiNotification3Line } from "@remixicon/react";
import { useSearchParams } from "next/navigation";
import { useState, type ReactNode } from "react";
import { AgentMsg, AgentAvatar, PersonAvatar, UserMsg, type AgentDef } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Mark } from "../logos";
import { useThemeParam } from "@/components/agent-frame/url";
import { Primary, Quiet } from "../ui";
import { ARTICLE } from "./fixtures";
import { SEARCH_SCENES, searchSceneById, searchSceneHref } from "./list";

/** An email's button opens Search on that card (demo scene). */
const sceneHref = (id: string) => { const sc = searchSceneById(id); return sc ? searchSceneHref(sc) : "/agent/search"; };

const GUIDE: AgentDef = { id: "setup", name: "GTM Engineers", tint: "sand", preview: "", href: "/agent/start" };
const STEPS = [msg("Website"), msg("Company"), msg("Buyers"), msg("Competitors"), msg("Agents"), msg("Start")];

/** /agent/search/first-run?state=failed|blocked|wallet — the site read didn't work; setup never stalls on it. */
export function FirstRunState() {
  useThemeParam();
  const st = useSearchParams()?.get("state") ?? "failed";
  const [typed, setTyped] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const line = st === "blocked" ? "fernway.io blocked our reader. Tell me in a line what you do."
    : st === "wallet" ? t("Add money to read your site, or type what you do instead.")
    : t("Couldn't read fernway.io. Check the address, or tell me what you do instead.");
  return (
    <div className="flex h-dvh flex-col bg-background-secondary-default">
      <header className="flex shrink-0 flex-col gap-2 px-4 pt-3 pb-2 lg:flex-row lg:items-center lg:gap-4 lg:px-6">
        <span className="flex items-center gap-2"><Mark size={24} /><span className="text-body-medium text-text-primary">{t("Set up your workspace")}</span></span>
        <ol className="-mx-1 flex items-center gap-1 overflow-x-auto px-1 [scrollbar-width:none]" aria-label={t("Setup steps")}>
          {STEPS.map((k, n) => (
            <li key={k} aria-current={n === 1 ? "step" : undefined} className={cx("flex min-h-8 shrink-0 items-center gap-1.5 rounded-full py-0.5 ps-0.5 pe-2.5 text-body-2-regular whitespace-nowrap", n === 1 ? "bg-accent-500/12 font-medium text-accent-600 ring-1 ring-inset ring-accent-500/30" : n < 1 ? "text-text-secondary" : "text-text-tertiary")}>
              <span className={cx("flex size-5 items-center justify-center rounded-full text-caption-1-medium tabular-nums", n === 1 ? "bg-accent-500 text-white" : n < 1 ? "bg-background-tertiary-default text-text-secondary" : "bg-background-tertiary-default text-text-tertiary")}>{n < 1 ? <RiCheckLine className="size-3.5" aria-hidden /> : n + 1}</span>{tx(k)}
            </li>
          ))}
        </ol>
      </header>
      <main className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex w-full max-w-[760px] flex-col gap-5 px-4 pt-2 pb-6 lg:px-6">
          <AgentMsg agent={GUIDE} actions={false} text="Hi! What's your website? I'll read it while we talk." />
          <div className="flex justify-end"><UserMsg text="fernway.io" /></div>
          <AgentMsg agent={GUIDE} actions={false} face="stopped" text={line}>
            <div className="flex w-full flex-col gap-3 rounded-2xl bg-background-primary-default px-4 py-3.5">
              <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{st === "blocked" ? t("The site answered “403 Forbidden” to our reader. Nothing was charged.") : st === "wallet" ? t("Reading your site costs $0.03; your wallet has $0.00.") : "fernway.io didn't answer in 30 seconds. Nothing was charged."}</p>
              <label className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{t("What your company does, in one line")}</span>
                <input aria-label={t("What your company does")} value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={t("e.g. Contract software for small legal and ops teams")} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
              </label>
              <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">
                <Primary label={t("Use this")} disabled={!typed.trim()} onClick={() => setNote(t("Got it. Next, who you sell to."))} />
                {st === "wallet" ? <Primary label={t("Add money")} variant="secondary" onClick={() => setNote(t("Added $20 (demo). Reading fernway.io now."))} /> : st === "failed" ? <Primary label={t("Try again")} price="$0.03" variant="secondary" onClick={() => setNote(t("Reading fernway.io again (demo)."))} /> : null}
                <Primary label={t("Skip")} variant="ghost" onClick={() => setNote(t("Skipped. You can add what you do later in Company."))} />
              </div>
              {note && <span className="flex items-center gap-1.5 text-body-2-medium text-text-secondary"><RiCheckLine className="size-4 shrink-0" aria-hidden />{note}</span>}
            </div>
          </AgentMsg>
        </div>
      </main>
    </div>
  );
}

/** /agent/search/share/<id> — a draft shared for comments without an account: Ghost read view, comments in the margin. */
export function SharePage() {
  useThemeParam();
  const [name, setName] = useState("");
  return (
    <div className="min-h-dvh bg-background-primary-default">
      <header className="sticky top-0 z-10 flex items-center gap-3 border-b border-separator-border bg-background-primary-default/95 px-4 py-3 backdrop-blur lg:px-8">
        <Mark size={22} />
        <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{t("Fernway · draft for review")}</span><span className="text-body-2-regular text-text-tertiary">{t("Shared by Sarah Kim · comments only · link ends Dec 20")}</span></span>
      </header>
      <div className="mx-auto flex max-w-[1180px] flex-col gap-8 px-5 py-10 lg:flex-row lg:gap-12 lg:px-8">
        <article className="mx-auto flex max-w-[720px] min-w-0 flex-1 flex-col gap-5">
          <h1 className="text-[34px] leading-[1.15] font-semibold tracking-[-0.01em] text-text-primary max-lg:text-[28px]">{ARTICLE.title}</h1>
          <p className="text-[17px] leading-[1.7] text-text-primary">{ARTICLE.intro}</p>
          {ARTICLE.sections.slice(0, 3).map((s, i) => (
            <section key={s.h} className="flex flex-col gap-3">
              <h2 className="pt-2 text-[22px] leading-snug font-semibold text-text-primary">{s.h}</h2>
              <p className="text-[17px] leading-[1.7] text-text-primary">{i === 1 ? <>{t("Many agreements need")} <span className="rounded bg-accent-500/10 underline decoration-accent-500/50 decoration-2 underline-offset-4">{t("30 to 90 days' written notice")}</span> {t("to cancel. Miss it and you are bound for another term.")}</> : s.p.replace(/\s*\[NEED:[^\]]*\]/, "")}</p>
            </section>
          ))}
        </article>
        <aside className="flex w-full shrink-0 flex-col gap-3 lg:w-[300px] lg:pt-[150px]">
          <div className="flex gap-2 rounded-2xl bg-background-secondary-default p-3"><PersonAvatar name="Jordan Lee" size="xs" /><span className="flex flex-col gap-0.5"><span className="text-body-2-medium text-text-primary">{t("Jordan Lee")} <span className="font-normal text-text-tertiary">{t("· on “30 to 90 days”")}</span></span><span className="text-body-2-regular text-text-secondary">{t("Our customers mostly see 60. Worth saying?")}</span></span></div>
          <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
            <span className="text-body-2-medium text-text-secondary">{t("Select text to comment, or add a general note")}</span>
            <input aria-label={t("Your name")} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Your name")} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
            <textarea aria-label={t("Comment")} rows={3} placeholder={t("Your comment")} className="rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" />
            <Primary label={t("Add comment")} disabled={!name.trim()} />
            <p className="text-body-2-regular text-text-tertiary">{t("Sarah sees it on the draft. Nothing here can approve or publish.")}</p>
          </div>
        </aside>
      </div>
    </div>
  );
}

/** /agent/search/email?kind=needs|teammate|digest|push — what Search sends (needs-you only notifies, Q51). */
export function EmailPreview() {
  useThemeParam();
  const kind = useSearchParams()?.get("kind") ?? "needs";
  if (kind === "push") return (
    <div className="flex min-h-dvh items-start justify-center bg-background-full px-4 py-10">
      <div className="flex w-full max-w-[380px] flex-col gap-3">
        <p className="text-center text-[56px] leading-none font-light tabular-nums text-text-primary">9:41</p>
        <p className="pb-4 text-center text-body-regular text-text-secondary">{t("Saturday, December 6")}</p>
        {([[t("Search & AI answers"), t("Approve the outline: Contract renewal checklist"), t("11 headings · your AI writes after you approve"), "now"], [t("Search & AI answers"), t("Stopped: the keyword plan"), t("Add money to finish it · needs $0.20"), "9:12"]] as const).map(([app, textValue, s, when]) => (
          <div key={textValue} className="flex gap-3 rounded-3xl bg-background-primary-default/90 p-3.5 shadow-dropdown backdrop-blur">
            <AgentAvatar tint="sky" size="sm" state={/Stopped/.test(textValue) ? "stopped" : "needs"} />
            <span className="flex min-w-0 flex-1 flex-col gap-0.5"><span className="flex justify-between text-body-2-regular text-text-tertiary"><span>{app}</span><span>{when}</span></span><span className="text-body-medium text-text-primary">{textValue}</span><span className="text-body-2-regular text-text-secondary">{s}</span></span>
          </div>
        ))}
        <p className="flex items-center justify-center gap-1.5 pt-2 text-body-2-regular text-text-tertiary"><RiNotification3Line className="size-4" aria-hidden />{t("Tapping opens Search on that card")}</p>
      </div>
    </div>
  );
  const subject = kind === "digest" ? msg("Search this week: 188 clicks, 2 up, 1 down · 2 things need you") : kind === "teammate" ? msg("Sarah asked you to approve an outline") : msg("Approve the outline: Contract renewal checklist");
  return (
    <div className="min-h-dvh bg-background-full px-3 py-8">
      <div className="mx-auto flex max-w-[600px] flex-col gap-3">
        <div className="flex flex-col gap-0.5 px-2 text-body-2-regular text-text-tertiary"><span>{t("From: Search & AI answers · GTM Engineers <search@example.com>")}</span><span>{t("To: {value1}", { value1: kind === "teammate" ? "jordan@fernway.io" : "sarah@fernway.io" })}</span><span className="text-body-medium text-text-primary">{subject}</span></div>
        <div className="flex flex-col gap-4 rounded-3xl bg-background-primary-default p-6">
          <div className="flex items-center gap-2"><AgentAvatar tint="sky" size="sm" state={kind === "digest" ? "done" : "needs"} /><span className="text-body-medium text-text-primary">{t("Search & AI answers")}</span><span className="text-body-2-regular text-text-tertiary">{t("· Fernway")}</span></div>
          {kind === "digest" ? <DigestBody /> : <>
            <p className="text-body-regular text-text-primary">{kind === "teammate" ? t("Sarah Kim asked you to approve the outline for “Contract renewal checklist”.") : t("The brief for “Contract renewal checklist” is ready. Approve the outline to start writing.")}</p>
            {kind === "teammate" && <blockquote className="border-s-2 border-separator-border ps-3 text-body-regular text-text-secondary">{t("“Can you check the notice-period section? Approve if it reads right.”")}</blockquote>}
            <Box rows={[[t("Keyword"), t("contract renewal checklist · 880 SV · KD 22")], [t("Outline"), t("11 headings · 1,900 words")], [t("Next"), t("Your AI writes the draft from it, on your plan")]]} />
            <div className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Approve the outline")} href={sceneHref(kind === "teammate" ? "teammate" : "needs-you")} /><Primary label={t("Open it")} variant="secondary" href={sceneHref("write-tools")} /></div>
            <p className="text-body-2-regular text-text-tertiary">{kind === "teammate" ? t("You'll sign in first; it opens on this card.") : t("You get these only when something can't move without you.")}</p>
          </>}
          <p className="border-t border-separator-border pt-3 text-body-2-regular text-text-tertiary">{t("Change what Search emails you in its profile · Notifications.")}</p>
        </div>
      </div>
    </div>
  );
}
function DigestBody() {
  return (
    <>
      <p className="text-body-regular text-text-primary">{t("Week of Dec 1. 188 clicks (5% fewer) · average position 20.4 · named in 20% of AI answers.")}</p>
      <Box rows={[[t("Rankings"), t("2 up, 1 down · biggest: contract repository #3, 1 down")], [t("AI answers"), t("Named in 20% · Gemini now cites your approval guide")], [t("Shipped"), t("Contract approval workflow (live Tue)")], [t("Spent"), t("$1.24 on Search")]]} />
      <p className="text-body-medium text-text-primary">{t("2 things need you")}</p>
      <Box rows={[[t("Outline"), t("Contract renewal checklist · approve")], [t("Stopped"), t("Keyword plan · add money ($0.20)")]]} />
      <div><Primary label={t("Open Search")} href={sceneHref("needs-you")} /></div>
    </>
  );
}
const Box = ({ rows }: { rows: [string, ReactNode][] }) => (
  <dl className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">{rows.map(([k, v]) => <div key={k} className="flex min-h-11 flex-wrap items-center gap-x-3 border-b border-separator-border py-2 pe-3 last:border-b-0"><dt className="w-24 shrink-0 text-body-2-regular text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 text-body-regular text-text-primary">{v}</dd></div>)}</dl>
);

/** /agent/search/states — review aid (not product): every Search state with its address, grouped by flow. */
export function SearchStatesIndex() {
  const flows = [...new Set(SEARCH_SCENES.map((s) => s.flow))];
  return (
    <div className="min-h-dvh bg-background-full p-4 lg:p-8">
      <div className="mx-auto flex max-w-[980px] flex-col gap-6">
        <header><h1 className="text-title-3-semibold text-text-primary">{t("Search screens and states · {value1}", { value1: SEARCH_SCENES.length })}</h1><p className="text-body-regular text-text-secondary">{t("Phase A review list, not product. Each opens the state on demo data (Fernway). Add &theme=dark for dark. The 93 earlier screens are in the gallery.")}</p></header>
        {flows.map((f) => (
          <section key={f} className="flex flex-col gap-1.5">
            <h2 className="px-1 text-body-medium text-text-secondary">{f}</h2>
            <ul className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
              {SEARCH_SCENES.filter((s) => s.flow === f).map((s) => (
                <li key={s.id} className="flex min-h-11 flex-wrap items-center gap-x-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
                  <a data-scene={s.id} href={searchSceneHref(s)} className="min-w-0 flex-1 text-body-regular text-text-primary hover:underline">{s.title}</a>
                  {s.gaps && <span className="text-body-2-regular text-text-tertiary">{s.gaps}</span>}
                </li>
              ))}
            </ul>
          </section>
        ))}
        <Quiet onClick={() => window.scrollTo({ top: 0 })}>{t("Back to top")}</Quiet>
      </div>
    </div>
  );
}
