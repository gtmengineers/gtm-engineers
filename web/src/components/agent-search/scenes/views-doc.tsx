"use client";
import { t, msg, tx } from "@/lib/i18n";

// The draft review (review 2) rebuilt in the kit: a Ghost-like editor in plain Inter, one calm column (owner
// decision 8), the article settings beside it (Content Score, Next step, Checks, Terms, Comments, SEO title,
// Versions). States: must-fix blocks Approve (G13), version 2 with Show changes (G11), Write it yourself (G14),
// brought in and not scored (G19), phone review (G15, Q12 B). Plus the dialogs: Approve (G12, Q5 A), Ask a teammate
// (G62), Replace the live page (G22), a weekly schedule's priced confirm (G66).
import { RiArrowLeftLine, RiArrowLeftSLine, RiArrowRightSLine, RiChat3Line, RiCheckLine, RiShareLine, RiUserAddLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Modal, ModalBody, ModalFooter, ModalHeader } from "@/components/agent-ui/base/modal/modal";
import { PersonAvatar, Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { BrandMark } from "../logos";
import { Done } from "@/components/agent-frame/ui";
import { CalmTabs, Primary, Quiet } from "../ui";
import { ARTICLE, CHECKS, TERMS } from "./fixtures";

type DocVariant = "review" | "v2" | "yourself" | "unscored" | "ready";

/** Large · Editor. Desktop: canvas + settings sidebar. Phone: read, comment, fix checks, approve. */
export function DocView({ variant = "review" }: { variant?: DocVariant }) {
  const [fixed, setFixed] = useState<Set<string>>(new Set(variant === "ready" ? ["ch1", "ch2"] : []));
  const [tab, setTab] = useState(variant === "v2" ? "versions" : "checks");
  const [scored, setScored] = useState(false);
  const [draftN, setDraftN] = useState(2);
  const [ver, setVer] = useState<string>(variant === "v2" ? msg("Version 2") : msg("Version 1"));
  const [note, setNote] = useState<string | null>(null);
  const [approving, setApproving] = useState(0);
  const yourself = variant === "yourself";
  const unscored = variant === "unscored" && !scored;
  const ask = () => setNote(t("Asked Jordan Lee to review the draft. It waits in Work until they answer."));
  const share = () => { void navigator.clipboard?.writeText(`${location.origin}/agent/search/share/contract-renewal-checklist`); setNote(t("Link copied. Anyone with it can comment until Dec 20.")); };
  // Brought in and not scored yet: no checks until it's scored against the top 10.
  const must = unscored ? 0 : CHECKS.filter((c) => c.must && !fixed.has(c.id)).length;
  const score = unscored || yourself ? null : variant === "ready" ? 81 : ARTICLE.score;
  const { setExpanded } = useFrame();
  return (
    <div className="flex min-h-full flex-col">
      {/* Top bar: back · where it is · Draft 2 of 4 · share · ask · Approve */}
      <div className="sticky top-0 z-10 flex flex-wrap items-center gap-2 border-b border-separator-border bg-background-primary-default/95 px-3 py-2 backdrop-blur lg:px-5">
        <button type="button" aria-label={t("Back to the chat")} onClick={() => setExpanded(false)} className="flex size-11 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover lg:size-9"><RiArrowLeftLine className="size-5" aria-hidden /></button>
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-body-medium text-text-primary">{yourself ? t("Draft · you're writing it") : unscored ? t("Draft · not scored yet") : must ? <>{t("Draft ·")} <span className="max-lg:hidden">{t("Needs your review ·")} </span>{t("{must} to fix", { must })}</> : t("Draft · ready to approve")}</span>
          <span className="truncate text-body-2-regular text-text-tertiary">{variant === "v2" ? t("Version 2 · your AI changed 3 things") : t("Version 1 · saved 10:42")}</span>
        </span>
        {!yourself && !unscored && <span className="hidden items-center gap-1 text-body-2-regular text-text-tertiary lg:flex"><Quiet title={t("Previous draft waiting")} disabled={draftN <= 1} onClick={() => setDraftN(draftN - 1)}><RiArrowLeftSLine className="size-4" aria-hidden /></Quiet>{t("Draft {draftN} of 4", { draftN })}<Quiet title={t("Next draft waiting")} disabled={draftN >= 4} onClick={() => setDraftN(draftN + 1)}><RiArrowRightSLine className="size-4" aria-hidden /></Quiet></span>}
        <span className="hidden lg:contents"><Quiet title={t("Share a link to comment")} onClick={share}><RiShareLine className="me-1 size-4" aria-hidden />{t("Share")}</Quiet><Quiet onClick={ask}><RiUserAddLine className="me-1 size-4" aria-hidden />{t("Ask a teammate")}</Quiet></span>
        <span title={must ? t("Fix {must} checks first", { must }) : undefined}><Button size="small" disabled={must > 0 || unscored} onClick={() => setApproving(approving + 1)}>{t("Approve")}</Button></span>
      </div>
      {approving > 0 && <SceneDialog key={approving} id="approve-github" />}
      {note && <div className="border-b border-separator-border px-4 py-2 lg:px-5"><Done onUndo={() => setNote(null)}>{note}</Done></div>}
      {/* Phone: review, not typing — what to fix and who to ask, one tap away. */}
      {(must > 0 || unscored) && <div className="flex flex-wrap items-center gap-2 border-b border-separator-border px-4 py-2 lg:hidden"><span className="flex-1 text-body-2-regular text-text-secondary">{unscored ? t("Score it before approving") : t("{must} checks to fix before approving", { must })}</span><a href="#checks" className="inline-flex min-h-11 items-center rounded-lg px-2 text-body-2-medium text-accent-600">{t("Fix them")}</a><Quiet onClick={ask}>{t("Ask a teammate")}</Quiet></div>}
      <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
        {/* The canvas: one calm Inter column, Ghost's measure */}
        <article className="min-w-0 flex-1 px-5 py-8 lg:px-10 lg:py-12">
          <div className="mx-auto flex max-w-[720px] flex-col gap-5 font-sans">
            <h1 className="text-[34px] leading-[1.15] font-semibold tracking-[-0.01em] text-text-primary max-lg:text-[28px]">{ARTICLE.title}</h1>
            {yourself ? <>
              <p className="text-[17px] leading-[1.7] text-text-tertiary">{t("Write it here or paste it in. Checks run as you type.")}</p>
              {ARTICLE.sections.map((s) => <h2 key={s.h} className="pt-2 text-[22px] leading-snug font-semibold text-text-tertiary/70">{s.h}</h2>)}
            </> : <>
              <p className="text-[17px] leading-[1.7] text-text-primary">{ARTICLE.intro}</p>
              {ARTICLE.sections.map((s, i) => (
                <section key={s.h} className="flex flex-col gap-3">
                  <h2 className="pt-2 text-[22px] leading-snug font-semibold text-text-primary">{s.h}</h2>
                  <p className="text-[17px] leading-[1.7] text-text-primary">{renderBody(s.p, variant, i, unscored ? new Set(["ch1"]) : fixed)}</p>
                </section>
              ))}
            </>}
          </div>
        </article>
        {/* Article settings */}
        <aside className="flex w-full shrink-0 flex-col gap-3 border-t border-separator-border bg-background-secondary-default p-3 lg:w-[340px] lg:border-t-0 lg:border-s">
          <div className="flex items-center gap-3 rounded-2xl bg-background-primary-default px-3 py-3">
            <span className={cx("flex size-14 shrink-0 items-center justify-center rounded-full text-headline-medium tabular-nums ring-4 ring-inset", score === null ? "text-text-tertiary ring-background-tertiary-default" : score >= ARTICLE.target ? "text-text-primary ring-[color:var(--gtm-good-text)]" : "text-text-primary ring-accent-500")}>{score ?? "–"}</span>
            <span className="flex min-w-0 flex-col gap-0.5">
              <span className="text-body-medium text-text-primary">{t("Content Score{value1}", { value1: score !== null ? t(" · target {value1}", { value1: ARTICLE.target }) : "" })}</span>
              <span className="text-body-2-regular text-text-tertiary">{score === null ? (yourself ? t("Scores as you type") : t("Not scored yet")) : t("{value1} words · top 10 average 1,900", { value1: ARTICLE.words.toLocaleString("en-US") })}</span>
            </span>
          </div>
          {unscored && <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3"><p className="text-body-regular text-text-secondary">{t("Score it against today's top 10 for “saas contract” to see what to fix.")}</p><Primary label={t("Check against the top 10")} price="$0.04" onClick={() => setScored(true)} /></div>}
          <div className="flex flex-col gap-1 rounded-2xl bg-background-primary-default p-3">
            <span className="text-body-2-medium text-text-tertiary">{t("Next step")}</span>
            <span className="text-body-regular text-text-primary">{must ? t("Fix {must} checks, then approve. Approve sends it to GitHub as a pull request.", { must }) : yourself ? t("Write the sections; you still approve it before it goes anywhere.") : unscored ? t("Check it against the top 10, then approve.") : t("Approve it. It goes to GitHub as a pull request.")}</span>
          </div>
          <CalmTabs label={t("Article settings")} max={3} items={[["checks", t("Checks{value1}", { value1: must ? ` · ${must}` : "" })], ["comments", t("Comments · 2")], ["terms", t("Terms")], ["versions", t("Versions")], ["seo", "SEO"]] as const} value={tab} onChange={(k) => setTab(k as typeof tab)} />
          {tab === "checks" && unscored && <p className="rounded-2xl bg-background-primary-default p-3 text-body-2-regular text-text-secondary">{t("Checks run once it's scored against the top 10.")}</p>}
          {tab === "checks" && !unscored && (
            <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">
              {CHECKS.map((c) => (
                <li key={c.id} className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
                  <span className="flex items-start gap-2">
                    <Status size="sm" tone={fixed.has(c.id) ? "good" : c.must ? "amber" : "neutral"} className="w-16 shrink-0 justify-center">{fixed.has(c.id) ? t("Fixed") : c.must ? t("Must fix") : t("Better")}</Status>
                    <span className={cx("text-body-2-regular", fixed.has(c.id) ? "text-text-tertiary line-through" : "text-text-primary")}>{c.text}</span>
                  </span>
                  {!fixed.has(c.id) && <span className="ps-[72px]"><Quiet onClick={() => setFixed(new Set([...fixed, c.id]))} className="!px-0 text-accent-600">{c.fix}</Quiet></span>}
                </li>
              ))}
            </ul>
          )}
          {tab === "terms" && <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">{TERMS.map(([textValue, v, ok]) => <li key={textValue} className="flex min-h-10 items-center gap-2 border-b border-separator-border pe-3 last:border-b-0"><span className="flex-1 text-body-2-regular text-text-primary">{textValue}</span><span className={cx("text-body-2-regular tabular-nums", ok ? "text-text-secondary" : "text-text-tertiary")}>{v}</span></li>)}</ul>}
          {tab === "comments" && (
            <div className="flex flex-col gap-2">
              {[[t("Jordan Lee"), t("Can we say 30–90 days here? Our customers mostly see 60."), t("Section 2 · 10:51")], ["Sarah Kim", t("Add our own renewal template as the download."), t("Intro · 10:55")]].map(([who, textValue, at]) => (
                <div key={at} className="flex gap-2 rounded-2xl bg-background-primary-default p-3"><PersonAvatar name={who!} size="xs" /><span className="flex min-w-0 flex-col gap-0.5"><span className="text-body-2-medium text-text-primary">{who} <span className="font-normal text-text-tertiary">· {at}</span></span><span className="text-body-2-regular text-text-secondary">{textValue}</span></span></div>
              ))}
              <Primary label={t("Send 2 comments to your AI")} onClick={() => setNote(t("Sent 2 comments to your AI. Version 2 shows up in Versions."))} />
            </div>
          )}
          {tab === "versions" && (
            <div className="flex flex-col gap-2">
              {variant === "v2" && <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3"><p className="text-body-regular text-text-primary">{t("Your AI changed 3 things · version 2")}</p><ul className="flex flex-col gap-1 text-body-2-regular text-text-secondary"><li>{t("Section 2: notice period “30 to 90 days” → “30 to 90 days, most often 60”")}</li><li>{t("Intro: adds the renewal template download")}</li><li>{t("Section 3: adds “evergreen” and “price uplift”")}</li></ul><p className="text-body-2-regular text-text-tertiary">{t("Changes are marked in the article.")}</p></div>}
              <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">
                {(variant === "v2" ? [[t("Version 2"), t("Your AI · after 2 comments · 11:20"), true], [t("Version 1"), t("Your AI · 10:42"), false]] : [[t("Version 1"), t("Your AI · 10:42"), true]]).map(([v, s]) => <li key={String(v)} className="flex min-h-12 items-center gap-2 border-b border-separator-border py-2 pe-3 last:border-b-0"><span className="flex flex-1 flex-col"><span className="text-body-2-medium text-text-primary">{v}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>{v === ver ? <Status size="sm">{t("Showing")}</Status> : <Quiet onClick={() => setVer(String(v))}>{t("Show")}</Quiet>}</li>)}
              </ul>
            </div>
          )}
          {tab === "seo" && (
            <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3">
              {[[t("SEO title"), t("Contract renewal checklist: 11 steps (2026)"), t("48 of 60")], [t("Meta description"), t("Keep, renegotiate or leave: the 11 checks before any contract renews."), t("71 of 155")], [t("Address"), "fernway.io/guides/contract-renewal-checklist", ""]].map(([l, v, c]) => <label key={l} className="flex flex-col gap-1"><span className="flex justify-between text-body-2-medium text-text-tertiary">{tx(l)}<span className="font-normal tabular-nums">{c}</span></span><input aria-label={tx(l)} defaultValue={v} className="h-10 rounded-lg bg-background-secondary-default px-2.5 text-body-2-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" /></label>)}
            </div>
          )}
          <span className="flex gap-2 lg:hidden"><Primary label={t("Ask a teammate")} variant="secondary" onClick={ask} /><Primary label={t("Comment")} variant="ghost" onClick={() => setTab("comments")} /></span>
        </aside>
      </div>
    </div>
  );
}

function renderBody(p: string, variant: DocVariant, i: number, fixed: Set<string>): ReactNode {
  const need = p.match(/\[NEED:[^\]]*\]/);
  if (need && !fixed.has("ch1")) {
    const [a, b] = p.split(need[0]);
    return <>{a}<mark className="rounded bg-background-tertiary-default px-1 text-text-primary">{need[0]}</mark>{b}</>;
  }
  if (variant === "v2" && i === 1) return <>{t("Many agreements need")} <ins className="rounded bg-accent-500/12 px-0.5 no-underline">{t("30 to 90 days' written notice, most often 60,")}</ins> {t("to cancel. Miss it and you are bound for another term.")}</>;
  const hl = msg("by renewal date and notice period");
  if (i === 0 && p.includes(hl)) { const [a, b] = p.split(hl); return <>{a}<span className="rounded bg-accent-500/10 underline decoration-accent-500/50 decoration-2 underline-offset-4" title={t("Comment: Sarah")}>{hl}</span>{b}</>; }
  return need ? p.replace(need[0], t("11% of our customers missed one in 2025.")) : p;
}

/* ================================================================ dialogs */

export type DialogId = "approve-github" | "approve-wordpress" | "approve-webflow" | "ask-outline" | "ask-failed" | "replace-live" | "schedule-on";

export function SceneDialog({ id }: { id: DialogId }) {
  const [open, setOpen] = useState(true);
  const [done, setDone] = useState(false);
  const close = () => setOpen(false);
  const body = DIALOGS[id];
  return (
    <Modal isOpen={open} onOpenChange={setOpen} size="md" aria-label={body.title}>
      <ModalHeader title={body.title} description={body.desc} />
      <ModalBody className="flex flex-col gap-3">{done ? <Status tone="good"><RiCheckLine className="size-4" aria-hidden />{body.done}</Status> : body.content}</ModalBody>
      <ModalFooter>
        <Button variant="secondary" onClick={close}>{done ? t("Close") : t("Cancel")}</Button>
        {!done && <span className="flex items-center gap-2"><Button variant={body.danger ? "danger" : "primary"} onClick={() => setDone(true)} className="max-sm:flex-1">{body.cta}</Button>{body.price && <span className="shrink-0 text-body-2-regular whitespace-nowrap text-text-tertiary tabular-nums">{body.price}</span>}</span>}
      </ModalFooter>
    </Modal>
  );
}

const Rows = ({ rows }: { rows: [string, ReactNode][] }) => (
  <dl className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
    {rows.map(([k, v]) => <div key={k} className="flex min-h-11 flex-col gap-0.5 border-b border-separator-border py-2 pe-3 last:border-b-0 sm:flex-row sm:items-center sm:gap-3"><dt className="shrink-0 text-body-2-regular text-text-tertiary sm:w-32">{k}</dt><dd className="min-w-0 flex-1 text-body-regular text-text-primary">{v}</dd></div>)}
  </dl>
);
const approveRows = (where: ReactNode): [string, ReactNode][] => [
  [msg("Goes to"), where],
  [msg("Address"), "fernway.io/guides/contract-renewal-checklist"],
  [msg("Content Score"), <span key="s" className="tabular-nums">{t("81 · target 78")} <Status size="sm" tone="good">{t("Above")}</Status></span>],
  [msg("Links in"), msg("From 3 of your guides (added on approve)")],
  [msg("Names"), msg("Ironclad · your yes, Dec 6")],
];
const DIALOGS: Record<DialogId, { title: string; desc?: string; content: ReactNode; cta: string; price?: string; done: string; danger?: boolean }> = {
  "approve-github": { title: msg("Approve and open a pull request"), desc: msg("Your developer merges it; nothing is live until then."), content: <Rows rows={approveRows(<span className="inline-flex items-center gap-1.5"><BrandMark name="GitHub" size={16} />{t("fernway/website · content/guides")}</span>)} />, cta: msg("Approve and open a pull request"), done: msg("Approved · pull request #214 opened") },
  "approve-wordpress": { title: msg("Approve and save a draft in WordPress"), desc: msg("It's saved as a draft post; you publish it in WordPress."), content: <Rows rows={approveRows(<span className="inline-flex items-center gap-1.5"><BrandMark name="WordPress" size={16} />fernway.io · draft post, category Guides</span>)} />, cta: msg("Approve and save the draft"), done: msg("Approved · saved as draft #1842") },
  "approve-webflow": { title: msg("Approve and publish live on fernway.io"), desc: msg("Webflow puts it on your site right away. You can unpublish it after."), content: <Rows rows={approveRows(<span className="inline-flex items-center gap-1.5"><BrandMark name="Webflow" size={16} />{t("Guides collection · live")}</span>)} />, cta: msg("Approve and publish live on fernway.io"), done: msg("Published live · Unpublish is on the page") },
  "ask-outline": { title: msg("Ask a teammate to approve the outline"), desc: msg("They get an email with a link; it opens this card after they sign in."), content: <AskForm />, cta: msg("Email them the outline"), done: msg("Emailed Jordan · it waits in Work › Waiting on someone") },
  "ask-failed": { title: msg("Ask a teammate to approve the outline"), content: <AskForm failed />, cta: msg("Email them the outline"), done: msg("Emailed") },
  "replace-live": { title: msg("Replace the live article at /blog/saas-contracts?"), desc: msg("The refreshed version takes its place at the same address. The old one is kept in Versions."), content: <Rows rows={[[t("Live now"), t("SaaS contracts: a buyer's guide · 212 clicks in 28 days")], [t("Becomes"), t("SaaS contracts: a buyer's guide (2026) · score 54 → 79")], [t("Goes to"), t("GitHub · pull request · your developer merges")]]} />, cta: msg("Replace the live article"), done: msg("Approved · pull request #215 opened"), danger: true },
  "schedule-on": { title: msg("Check AI answers every Monday?"), desc: msg("10 questions · ChatGPT, Gemini, AI Overview · 3 runs each"), content: <Rows rows={[[t("Runs"), t("Mondays 7:00 New York")], [t("Costs"), t("$0.24 a week · $1.04 a month")], [t("Stop any time"), t("Work › Scheduled · Skip next or turn off")]]} />, cta: msg("Turn on weekly checks"), price: msg("$0.24 a week"), done: msg("On · first check Monday Dec 8, 7:00") },
};

function AskForm({ failed }: { failed?: boolean }) {
  const [who, setWho] = useState("ana");
  return (
    <div className="flex flex-col gap-3">
      <div role="radiogroup" aria-label={t("Who")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {([["ana", t("Jordan Lee"), t("Sales lead · can approve on Search")], ["priya", t("Priya Nair"), t("Sales rep · view only on Search")], ["new", t("Someone new"), t("Invite by email")]] as const).map(([id, n, s]) => (
          <button key={id} type="button" role="radio" aria-checked={who === id} onClick={() => setWho(id)} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
            {id === "new" ? <span className="flex size-6 items-center justify-center rounded-full bg-background-tertiary-default text-text-tertiary"><RiUserAddLine className="size-3.5" aria-hidden /></span> : <PersonAvatar name={n} size="xs" />}
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{n}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>
            <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", who === id ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{who === id && <span className="size-2 rounded-full bg-white" />}</span>
          </button>
        ))}
      </div>
      {who === "priya" && <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{t("Priya can view but not approve on Search. She'll see it read-only.")}</p>}
      {(who === "new" || failed) && <input aria-label={t("Email")} defaultValue={failed ? "maya@fernway.co" : ""} placeholder={"name@fernway.io"} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />}
      {failed && <p role="alert" className="text-body-2-regular text-text-secondary">{t("Couldn't email maya@fernway.co. Check the address.")}</p>}
      <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Note (optional)")}</span><textarea aria-label={t("Note")} rows={2} defaultValue="Can you check the notice-period section? Approve if it reads right." className="rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" /></label>
      <p className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary"><RiChat3Line className="size-4" aria-hidden />{t("Reminded once a day if it's still waiting, at most 3 times.")}</p>
    </div>
  );
}
