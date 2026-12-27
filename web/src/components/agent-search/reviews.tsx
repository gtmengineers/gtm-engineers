"use client";
import { t, tx } from "@/lib/i18n";

// The two human reviews' helpers, in the kit (replaces the old content-page/reviews): ask a teammate to approve the
// outline or the draft (a real email, Remind once an hour), the line that says who it waits on, and "Which CLM do you
// mean?" before anything is written. Same store actions as before: askTeammate, cancelAsk, pickMeaning.
import { useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { RunningDot } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { isLive } from "@/lib/mode";
import { everyVisible } from "@/lib/poll";
import { ago, canRemind, needsMeaning } from "@/lib/page-review";
import type { Page } from "@/lib/types";
import { useMyEmail } from "./support";
import { Quiet } from "./ui";

import { live as callLive } from "./live";
type Who = { email: string; name?: string };
/** The team to pick from: the server's list on live, the workspace's people in the demo. Not you. */
function useTeam(me: string): Who[] {
  const s = useStore(); const [live, setLive] = useState<Who[] | null>(null);
  useEffect(() => {
    if (!isLive()) return;
    callLive("search.live.members", {}).then(({ body: j }) => setLive([...(j.members ?? []).map((m: Who) => ({ email: m.email, name: m.name })),
      ...(j.invites ?? []).filter((i: { email?: string; used_at?: string }) => i.email && !i.used_at).map((i: { email: string }) => ({ email: i.email, name: "invited" }))])).catch(() => setLive([]));
  }, []);
  const all = isLive() ? live ?? [] : (s.members ?? []).filter((m) => m.state === "active" || m.state === "invited").map((m) => ({ email: m.email, name: m.name }));
  return all.filter((m) => m.email.toLowerCase() !== me && m.email !== "you");
}

const field = "h-11 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-10";

/** Pick a teammate (or type an email) and send them the page to approve. */
export function AskTeammate({ p, what, onSent, onCancel }: { p: Page; what: "outline" | "draft"; onSent?: () => void; onCancel?: () => void }) {
  const me = useMyEmail(); const team = useTeam(me);
  const [pick, setPick] = useState(""); const [typed, setTyped] = useState("");
  const email = (pick === "other" || !team.length ? typed : pick).trim().toLowerCase();
  const known = team.some((m) => m.email.toLowerCase() === email && m.name !== "invited");
  const valid = /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email);
  return (
    <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
      <p className="text-body-medium text-text-primary">{t("Ask a teammate to approve the {what}", { what })}</p>
      {team.length > 0 && (
        <div role="radiogroup" aria-label={t("Who approves it")} className="flex flex-col rounded-xl bg-background-primary-default ps-3">
          {[...team.map((m) => [m.email, m.name && m.name !== "invited" ? m.name : m.email, m.name === "invited" ? t("Invited") : m.email] as const), ["other", t("Someone else"), t("Invite by email")] as const].map(([id, n, sub]) => (
            <button key={id} type="button" role="radio" aria-checked={pick === id} onClick={() => setPick(id)} className="flex min-h-12 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{n}</span><span className="text-body-2-regular text-text-tertiary">{sub}</span></span>
              <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", pick === id ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{pick === id && <span className="size-2 rounded-full bg-white" />}</span>
            </button>
          ))}
        </div>
      )}
      {(pick === "other" || !team.length) && <input spellCheck={false} autoCapitalize="none" autoCorrect="off" className={field} type="email" aria-label={t("Their email")} placeholder={"name@company.com"} value={typed} onChange={(e) => setTyped(e.target.value)} autoFocus />}
      {valid && !known && <p className="text-body-2-regular text-text-tertiary">{t("Not on your team yet: the email invites them, with the right to approve Search pages.")}</p>}
      <p className="text-body-2-regular text-text-tertiary">{t("They get an email with a link to this page. Nothing {value1} until it's approved.", { value1: what === "outline" ? "is written" : "is published" })}</p>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="small" disabled={!valid || email === me} title={email === me ? t("That's you") : undefined} onClick={() => { void act.askTeammate(p.id, what, email, me || undefined); onSent?.(); }}>{t("Email them the {what}", { what })}</Button>
        {onCancel && <Quiet onClick={onCancel}>{t("Cancel")}</Quiet>}
      </div>
    </div>
  );
}

/** "Waiting for ana@… to approve the outline · sent 2 min ago · Remind", or why the email didn't go out. */
export function AskStatus({ p, what }: { p: Page; what: "outline" | "draft" }) {
  const me = useMyEmail(); const [, tick] = useState(0);
  useEffect(() => everyVisible(() => tick((x) => x + 1), 60_000), []); // ui-timer: "x min ago" labels move on, no data is fetched
  const a = p.ask; if (!a || a.what !== what) return null;
  const mine = a.email === me;
  if (a.sending) return <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RunningDot />{t("Emailing {value1}…", { value1: a.email })}</p>;
  if (a.error) return (
    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-body-2-regular text-text-secondary">
      <span>{t("The email to {value1} didn't go out: {value2}.", { value1: a.email, value2: a.error })}</span>
      <Quiet onClick={() => void act.askTeammate(p.id, what, a.email, me || undefined)}>{t("Try again")}</Quiet><Quiet onClick={() => act.cancelAsk(p.id)}>{t("Ask someone else")}</Quiet>
    </div>
  );
  const remind = canRemind(p);
  return (
    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-body-2-regular text-text-secondary">
      <span>{mine ? <b className="font-medium text-text-primary">{t("{value1} to approve the {what}", { value1: a.by ? t("{value1} asked you", { value1: a.by }) : t("You were asked"), what })}</b> : <>{t("Waiting for")} <b className="font-medium text-text-primary">{a.email}</b> {t("to approve the {what}", { what })}</>}</span>
      <span className="text-text-tertiary">{t("· sent {value1}{value2}", { value1: ago(a.sentAt), value2: a.invited ? t(" · invited to the team") : "" })}</span>
      {!mine && <><Quiet disabled={!remind} title={remind ? t("Email {value1} again", { value1: a.email }) : t("You can remind them once an hour")} onClick={() => void act.askTeammate(p.id, what, a.email, me || undefined)}>{t("Remind")}</Quiet><Quiet onClick={() => act.cancelAsk(p.id)}>{t("Ask someone else")}</Quiet></>}
    </div>
  );
}

/** "Which CLM do you mean?": the meanings, then the brief is made again for the one picked. */
export function MeaningAsk({ p, price }: { p: Page; price?: string }) {
  const m = p.research?.meaning; const fit = m?.options.find((o) => o.fits)?.label ?? "";
  const [pick, setPick] = useState(fit);
  if (!m || !needsMeaning(p)) return null;
  const same = pick === m.top;
  return (
    <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
      <div className="flex flex-col gap-0.5"><p className="text-body-medium text-text-primary">{t("Which {value1} do you mean?", { value1: m.term })}</p><p className="text-body-2-regular text-text-tertiary">{t("The top results for “{value1}” are about {value2}.", { value1: p.keyword, value2: m.top })}</p></div>
      <div role="radiogroup" aria-label={t("Which {value1}", { value1: m.term })} className="flex flex-col rounded-xl bg-background-primary-default ps-3">
        {m.options.map((o) => (
          <button key={o.label} type="button" role="radio" aria-checked={pick === o.label} onClick={() => setPick(o.label)} className="flex min-h-12 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{tx(o.label)}</span><span className="text-body-2-regular text-text-tertiary">{o.fits ? t("How your site says it") : t("{value1} of the top 10", { value1: o.results })}</span></span>
            <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", pick === o.label ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{pick === o.label && <span className="size-2 rounded-full bg-white" />}</span>
          </button>
        ))}
      </div>
      <div className="flex items-center gap-2">
        <Button size="small" disabled={!pick} onClick={() => act.pickMeaning(p.id, pick)}>{same ? t("Keep this brief") : t("Rewrite the brief for this meaning")}{!same && price ? <span className="ms-1.5 opacity-70">{price}</span> : null}</Button>
      </div>
    </div>
  );
}

/** Under the status line: the meaning question, or who the outline or draft is waiting on. */
export function ReviewBar({ p }: { p: Page }) {
  if (p.state === "researching" && needsMeaning(p)) return <MeaningAsk p={p} />;
  if (p.state === "researching" && p.ask?.what === "outline") return <AskStatus p={p} what="outline" />;
  if ((p.state === "review" || p.state === "changes") && p.ask?.what === "draft") return <AskStatus p={p} what="draft" />;
  return null;
}
