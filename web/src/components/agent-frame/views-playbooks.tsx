"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Playbooks: written in plain English, read into steps (can do · partly · not possible, with why), tested
// on 10 people with nothing sent or spent, then turned on (a daily run). Layout copied from Gumloop: the sidebar stays, the main area shows only the playbook, no chat beside it.
// They live under the house button (Flows › Playbooks), which lists them and has New playbook.
//   /agent/playbooks/new   one question, the box, starting points listed under it, Build
//   /agent/playbooks/<id>  name + on/off switch at the top, the steps, the test; "Change it in words" where a composer sits
//   /agent/playbooks       goes to Flows › Playbooks
import { RiAddLine, RiArrowLeftSLine, RiArrowUpLine, RiBookOpenLine, RiCheckLine, RiCloseLine, RiErrorWarningLine, RiMore2Line, RiSearchLine } from "@remixicon/react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Suspense, useEffect, useRef, useState, type ReactNode } from "react";
import { AgentAvatar, AgentMsg, chatLog, EmptyChat, PromptBar, UserMsg, useView, type AgentDef } from "@/components/agent-ui/kit";
import { fullText, nextTurn, stepWords, type Reply, type Said } from "@/lib/playbook-chat";
import { AGENT_NAMES, playOf, type Picked } from "@/lib/any-goal";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { cx } from "@/components/agent-ui/utils/cx";
import { runAction } from "@/lib/data/hooks";
import { allSteps, counts, EXAMPLES, readCommand, stepOf, whenLine, type Playbook, type PStep } from "@/lib/playbooks";
import { askMessage, dmCap, emailAsk, perK, type Booster, type FinderGroup, type FinderToday } from "@/lib/influencers";
import { fmt, money, GOAL_EXAMPLES, goalLine, goalReached, goalNum, PLAN_COST, readGoal, shortDate, type Goal, type GoalCheck } from "@/lib/goals";
import { FrameApp } from "./app";
import { agentOf } from "./registry";
import { AgentTag, Empty, Group, LoadFailed, Primary, Skeleton } from "./ui";
import { keepChat } from "./past-chats";
import { PlanCard } from "./plan-card";
import { DataView } from "./data-view";
import { usePublicOrigin } from "@/lib/public-origin";
import { Needs247, useDesktop } from "./always-on";
// An address other tools can reach: https and not this computer.
const PUBLIC = /^https:\/\/(?!localhost|127\.|\[::1\])/;

const fail = (what: string) => (e: Error) => toast(what, { description: e.message, status: "error" });

/** The main area of a playbook page: phones get a Back to the agents list (the sidebar is a page of its own there). */
function Main({ title, children, foot, wide = false, back = { href: LIST, label: t("Playbooks") } }: { title: string; children: ReactNode; foot?: ReactNode; wide?: boolean; back?: { href: string; label: string } }) {
  useEffect(() => { document.title = `${title} · GTM Engineers`; }, [title]);
  return (
    <>
      <div className="flex h-12 shrink-0 items-center px-2 pt-[env(safe-area-inset-top)] lg:h-14 lg:px-3">
        <Link href={back.href} className="flex min-h-11 items-center gap-1 rounded-lg px-2 text-body-regular text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary lg:min-h-9"><RiArrowLeftSLine className="size-5" aria-hidden />{tx(back.label)}</Link>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-8 pt-2 lg:px-6 lg:pt-4"><div className={`mx-auto flex w-full flex-col gap-6 ${wide ? "max-w-[960px]" : "max-w-[720px]"}`}>{children}</div></div>
      {foot && <div className="shrink-0 px-4 pb-[max(1rem,env(safe-area-inset-bottom))] lg:px-6"><div className="mx-auto w-full max-w-[720px]">{foot}</div></div>}
    </>
  );
}

const LIST = "/agent?open=flows:playbooks";
const inFrame = (page: ReactNode) => <Suspense><FrameApp agent="chief" page={page} /></Suspense>;
export function PlaybooksPage() { const router = useRouter(); useEffect(() => { router.replace(LIST); }, [router]); return null; }
export const NewPlaybookPage = () => inFrame(<Writer />);
export const PlaybookIdPage = ({ id }: { id: string }) => inFrame(id.startsWith("plan-") ? <PlanPage id={id.slice(5)} /> : <PlaybookPage id={id} />);
/** /agent/data: where the numbers come from and what is inside; /agent/posts opens it on their own posts. */
export const DataPage = () => inFrame(<Main wide title={t("Data warehouse")} back={{ href: "/agent", label: t("Chief of staff") }}><DataView /></Main>);
export const PostsPage = () => inFrame(<Main wide title={t("Your posts")} back={{ href: "/agent", label: t("Chief of staff") }}><DataView start="posts" /></Main>);
export const TriggerIdPage = ({ id }: { id: string }) => inFrame(<TriggerPage id={id} />);

/** A playbook that came from a plan in the chat: its card (steps, what each made, runs, cost, limit), run again, and
 *  the way to its chat to change it. */
function PlanPage({ id }: { id: string }) {
  const v = useView("chief.plans", { id });
  const router = useRouter();
  const p = v.data?.rows.find((x) => x.id === id);
  if (v.error && !v.data) return <Main title={t("Playbook")}><LoadFailed onRetry={() => void v.refetch()} /></Main>;
  if (!v.data) return <Main title={t("Playbook")}><Skeleton rows={4} /></Main>;
  if (!p) return <Main title={t("Playbook")}><Empty title={t("That playbook is gone.")} action={<Primary label={t("See all playbooks")} href={LIST} />} /></Main>;
  return (
    <Main title={p.title}>
      <PlanCard p={p} />
      <div className="flex flex-wrap items-center gap-2">
        {p.chatId && <Primary compact variant="secondary" label={t("Change it in its chat")} onClick={() => { keepChat("chief", p.chatId!); router.push("/agent"); }} />}
        <Primary compact variant="ghost" label={t("Post results")} onClick={() => router.push("/agent/posts")} />
      </div>
    </Main>
  );
}

/** + › New playbook: a conversation with the chief of staff. You say what you want; it asks one question
 *  at a time with quick replies, tells you gently whether the goal is realistic and what would get you closer, you go
 *  back and forth, then it shows the steps and you build it. Same chat parts as every agent's chat. */
function Writer() {
  const router = useRouter();
  const chief = agentOf("chief")!;
  const me: AgentDef = { id: "chief", name: chief.name, tint: chief.tint, preview: "", href: "/agent" };
  const [said, setSaid] = useState<Said[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const end = useRef<HTMLDivElement>(null);
  // The conversation is recomputed from what you've said: each of your messages gets the reply it got at the time.
  // Any goal: the plays picked for it by the company's AI, kept per goal (a changed goal is picked again).
  const [picked, setPicked] = useState<{ key: string; p: Picked } | null>(null);
  const pickedFor = (xs: Said[]) => { const g = readGoal(fullText(xs)); return g?.kind === "custom" && picked?.key === g.what ? picked!.p : undefined; };
  const turns = said.map((_, i) => nextTurn(said.slice(0, i + 1), new Date(), pickedFor(said.slice(0, i + 1))));
  const last = turns.at(-1);
  const picking = last?.pick;
  useEffect(() => {
    if (!picking) return;
    const key = readGoal(picking)?.what ?? picking;
    void runAction("chief.pickPlays", { text: picking }).then((p) => setPicked({ key, p })).catch(fail(t("Couldn't look at the plays")));
  }, [picking]);
  useEffect(() => { end.current?.scrollIntoView({ behavior: "smooth", block: "end" }); }, [said.length]);
  const build = (all: Said[]) => { setBusy(true); const words = stepWords(all); const pk = pickedFor(all); void runAction("chief.draftPlaybook", { text: fullText(all), ...(pk ? { picked: pk } : {}) })
    .then((p) => (words ? runAction("chief.editSteps", { id: p.id, keys: p.steps.map((x) => x.key), words }) : p)).then((p) => router.replace(`/agent/playbooks/${p.id}`)).catch((e: Error) => { setBusy(false); fail(t("Not built"))(e); }); };
  const pick = (r: Reply) => { const next = [...said, { text: r.label, ...(r.line ? { line: r.line } : {}), ...(r.act ? { act: r.act } : {}) }]; setSaid(next); if (r.act === "build") build(next); };
  const send = () => {
    const t = text.trim(); if (!t || busy) return;
    setSaid([...said, { text: t, ...(last?.field ? { field: last.field } : {}) }]); setText("");
  };
  const foot = <PromptBar value={text} onChange={setText} onSend={send} working={busy} placeholder={said.length ? (last?.field ? t("Answer, or tell me something else") : t("Tell me what to change, or build it")) : t("What should this playbook do? A goal with a number and a date, or the steps")} />;
  return (
    <Main title={t("New playbook")} foot={foot}>
      {!said.length ? (
        <>
          <div className="pt-6 lg:pt-14"><EmptyChat agent={me} title={t("What should this playbook do?")} line={t("Tell me the goal, or the steps. I'll ask what I need, tell you honestly what it takes, and we'll agree on the plan together.")} /></div>
          <div className="flex flex-col">
            <p className="px-1 pb-1 text-body-2-medium text-text-tertiary">{t("Start from")}</p>
            {[...GOAL_EXAMPLES, ...EXAMPLES].map((e) => (
              <button key={e.name} type="button" onClick={() => setText(e.text)} className="flex min-h-11 cursor-pointer items-center gap-3 rounded-xl px-1 text-start hover:bg-background-tertiary-default">
                <RiAddLine className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
                <span className="text-body-regular text-text-primary">{tx(e.name)}</span>
              </button>
            ))}
          </div>
        </>
      ) : (
        <div {...chatLog()} className="flex flex-col gap-5">
          {said.map((m, i) => {
            const translationValue = turns[i]!;
            const isLast = i === said.length - 1;
            return (
              <div key={i} className="flex flex-col gap-5">
                <UserMsg text={m.text} />
                {translationValue.pick && <AgentMsg agent={me} actions={false} thinking={t("Looking at which plays can do this")} />}
                {!(m.act === "build") && !translationValue.pick && (
                  <AgentMsg agent={me} text={translationValue.text} actions={false}>
                    {translationValue.steps && (
                      <div className="flex flex-col rounded-2xl bg-background-primary-default px-3 py-1 ring-1 ring-separator-border">
                        {translationValue.steps.map((st, k) => (
                          <div key={st.key} className="flex min-w-0 items-start gap-2.5 border-b border-separator-border py-2 last:border-b-0">
                            <span className="w-4 shrink-0 pt-0.5 text-body-2-regular tabular-nums text-text-tertiary">{k + 1}</span>
                            <Mark s={st} />
                            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                              <span className="text-body-regular text-text-primary">{tx(st.step ? stepOf(st.step)?.label ?? st.says : st.says)}</span>
                              {(st.why ?? (st.step && playOf(st.step) ? st.says : null)) && <span className="text-body-2-regular text-text-tertiary">{tx(st.why ?? st.says)}{st.agent && st.step && playOf(st.step) ? ` · ${AGENT_NAMES[st.agent]}` : ""}</span>}
                            </span>
                          </div>
                        ))}
                      </div>
                    )}
                    {isLast && translationValue.replies.length > 0 && (
                      <div className="flex flex-wrap gap-2">
                        {translationValue.replies.map((r) => (
                          <button key={r.label} type="button" disabled={busy} onClick={() => pick(r)}
                            className={cx("min-h-9 cursor-pointer rounded-full px-3.5 text-body-2-medium ring-1 disabled:opacity-50", r.act === "build" ? "bg-accent-500 text-white ring-accent-500" : "bg-background-primary-default text-text-primary ring-border-button-default hover:bg-background-tertiary-default")}>{tx(r.label)}</button>
                        ))}
                      </div>
                    )}
                  </AgentMsg>
                )}
                {m.act === "build" && <AgentMsg agent={me} actions={false} thinking={t("Building the playbook")} />}
              </div>
            );
          })}
          <div ref={end} />
        </div>
      )}
    </Main>
  );
}

function Mark({ s }: { s: PStep }) {
  const I = s.can === "yes" ? RiCheckLine : s.can === "partly" ? RiErrorWarningLine : RiCloseLine;
  const word = s.can === "yes" ? t("Can do") : s.can === "partly" ? t("Partly") : t("Not possible");
  return <span title={tx(word)} aria-label={tx(word)} className={cx("mt-0.5 flex size-5 shrink-0 items-center justify-center", s.can === "no" ? "text-text-tertiary" : "text-text-secondary")}><I className="size-4" aria-hidden /></span>;
}

const WHEN: { id: NonNullable<Playbook["when"]>["event"]; label: string }[] = [
  { id: "crm.deal.stage", label: msg("A deal moves stage") }, { id: "crm.deal.created", label: msg("A new deal") }, { id: "crm.deal.won", label: msg("A deal is won") }, { id: "crm.deal.lost", label: msg("A deal is lost") }, { id: "webhook", label: msg("Someone fills in a form") }, { id: "reply", label: msg("A reply comes in") }, { id: "page.changed", label: msg("A page changes") }];
const sinceText = (iso?: string) => { if (!iso) return ""; const m = Math.round((Date.now() - Date.parse(iso)) / 60_000); return m < 2 ? t("just now") : m < 60 ? t("{m} min ago", { m }) : m < 2880 ? t("{value1} h ago", { value1: Math.round(m / 60) }) : tn(Math.round(m / 1440), "{count} day ago", "{count} days ago"); };
/** The reply inbox's kinds (pipeline/b/triggers.ts REPLY_KINDS); a new reply trigger starts on the first four. */
const KINDS: [string, string][] = [["interested", msg("Interested")], ["meeting", msg("Wants a meeting")], ["more_info", msg("Wants more info")], ["price", msg("Asks the price")], ["wrong_person", msg("Wrong person")], ["not_now", msg("Not now")], ["no", msg("No")], ["ooo", msg("Out of office")]];
const HOT_KINDS = ["interested", "meeting", "more_info", "price"];
const CHIP = "flex h-8 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset";
const FIELD = "h-9 rounded-lg bg-background-secondary-default px-2 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default";
type When = NonNullable<Playbook["when"]>;
type Ref = { id: string } | { trigger: string };
/** "When something happens" on a playbook: an event runs it, under a daily limit, paid from a budget. */
function WhenGroup({ p, crm, stages, budgets }: { p: Playbook; crm: string[]; stages: string[]; budgets: { id: string; name: string }[] }) {
  return <TriggerGroup w={p.when} target={{ id: p.id }} crm={crm} stages={stages} budgets={budgets} onSave={(next) => runAction("chief.setPlaybookTrigger", { id: p.id, ...next })} />;
}
/** The trigger's rows (a playbook's or an agent's): when, its filters, address or page, limits, last, the tests. */
function TriggerGroup({ w, target, crm, stages, budgets, onSave, canRemove = true, onRemoved }: { w: When | undefined; target: Ref; crm: string[]; stages: string[]; budgets: { id: string; name: string }[]; onSave: (next: When) => Promise<unknown>; canRemove?: boolean; onRemoved?: () => void }) {
  const [busy, setBusy] = useState(false);
  const [test, setTest] = useState<{ event: string | null; would: string } | null>(null);
  const [min, setMin] = useState(w?.minAmount ? String(w.minAmount) : "");
  const [cap, setCap] = useState(String(w?.dailyCap ?? 20));
  const [field, setField] = useState(w?.field ?? "");
  const [contains, setContains] = useState(w?.contains ?? "");
  const reply = w?.event === "reply", hook = w?.event === "webhook" || reply, page = w?.event === "page.changed";
  const { desktop } = useDesktop();
  const [pageAt, setPageAt] = useState(page ? w?.url ?? "" : "");
  const save = (patch: Partial<When>) => {
    const next: When = { event: w?.event ?? "crm.deal.stage", stages: w?.stages ?? [], minAmount: w?.minAmount, dailyCap: w?.dailyCap ?? 20, budgetId: w?.budgetId ?? null, enabled: w?.enabled ?? false, field: w?.field, contains: w?.contains, intents: w?.intents, ...(page ? { url: w?.url, paid: w?.paid } : {}), ...patch };
    setBusy(true); setTest(null);
    void onSave(next).catch(fail(t("Not saved"))).finally(() => setBusy(false));
  };
  const showStages = !!w && (w.event === "crm.deal.stage" || w.event === "crm.deal.created");
  const row = "flex min-w-0 flex-wrap items-center gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0";
  const label = "w-20 shrink-0 text-body-2-regular text-text-tertiary";
  return (
    <Group title={t("When something happens")} action={w ? <Switch aria-label={t("Run when something happens")} isSelected={w.enabled} isDisabled={busy} onChange={(on) => save({ enabled: on })} /> : <Primary compact variant="secondary" label={t("Add a trigger")} disabled={busy} title={t("Runs this playbook when a deal changes in your CRM, a form arrives, someone replies or a page changes")} onClick={() => save({})} />}>
      {!w ? <p className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("Run it when a deal changes in")} {crm.length ? crm.join(" or ") : t("your CRM")}{t(", when a form or webhook arrives, when someone replies, or when a page changes.")}</p> : <>
        {!crm.length && !hook && !page && <p className="py-2.5 pe-3 text-body-2-regular text-text-secondary">{t("Connect HubSpot or Zoho so we can see deal changes. They update hourly.")}</p>}
        <div className={row}><span className={label}>{t("When")}</span>
          <select aria-label={t("When")} className={FIELD} value={w.event} disabled={busy} onChange={(e) => { const event = e.target.value as When["event"]; setPageAt(""); setContains(""); save({ event, stages: [], contains: undefined, field: undefined, intents: event === "reply" ? HOT_KINDS : undefined, ...(event === "page.changed" ? { url: "", paid: false } : {}) }); }}>
            {WHEN.map((x) => <option key={x.id} value={x.id}>{tx(x.label)}</option>)}
          </select>
        </div>
        {showStages && (
          <div className={row}><span className={label}>{w.event === "crm.deal.created" ? t("In stage") : t("To stage")}</span>
            <span className="flex min-w-0 flex-1 flex-wrap gap-2">
            {stages.length ? stages.map((st) => { const on = (w.stages ?? []).includes(st); return (
              <button key={st} type="button" disabled={busy} aria-pressed={on} onClick={() => save({ stages: on ? (w.stages ?? []).filter((x) => x !== st) : [...(w.stages ?? []), st] })}
                className={cx(CHIP, on ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-secondary-default text-text-secondary ring-transparent")}>{tx(st)}</button>
            ); }) : <span className="text-body-2-regular text-text-tertiary">{t("Any stage. Your stages show here once your CRM is connected.")}</span>}
            {stages.length > 0 && !(w.stages ?? []).length && <span className="self-center text-body-2-regular text-text-tertiary">{t("Any stage")}</span>}
            </span>
          </div>
        )}
        {/* The desktop app: a form tool or Smartlead can't reach this laptop, so we set it up on a call. */}
        {hook && w.url && desktop && !PUBLIC.test(w.url) && <Needs247 />}
        {hook && w.url && !(desktop && !PUBLIC.test(w.url)) && (
          <div className={row}><span className={label}>{t("Address")}</span>
            <input aria-label={t("Webhook address")} readOnly className={cx(FIELD, "min-w-0 flex-1 font-mono max-sm:basis-full")} value={w.url} onFocus={(e) => e.currentTarget.select()} />
            <Primary compact variant="secondary" label={t("Copy")} title={reply ? t("Paste it in Smartlead's or HeyReach's webhooks, for replies received") : t("Paste this link into your form tool (or Zapier or Make) so it tells us when someone fills it in")} onClick={() => void navigator.clipboard.writeText(w.url!).then(() => toast(t("Copied"), { status: "success" }))} />
            <Primary compact variant="ghost" label={t("New address")} title={t("The old link stops working right away")} disabled={busy} onClick={() => { setBusy(true); void runAction("chief.newHookAddress", target).catch(fail(t("Not changed"))).finally(() => setBusy(false)); }} />
          </div>
        )}
        {page && <>
          <div className={row}><span className={label}>{t("Page")}</span>
            <input aria-label={t("Page address")} type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" className={cx(FIELD, "min-w-0 flex-1 max-sm:basis-full")} value={pageAt} placeholder="https://rival.com/pricing" disabled={busy} onChange={(e) => setPageAt(e.target.value)} onBlur={() => { if (pageAt.trim() !== (w.url ?? "")) save({ url: pageAt.trim() }); }} />
          </div>
          <div className={row}><span className={label}>{t("Only if")}</span>
            <span className="text-body-2-regular text-text-secondary">{t("the change mentions")}</span>
            <input aria-label={t("The change mentions")} className={cx(FIELD, "w-40")} value={contains} placeholder={t("Anything")} disabled={busy} onChange={(e) => setContains(e.target.value)} onBlur={() => { if (contains !== (w.contains ?? "")) save({ contains: contains || undefined }); }} />
          </div>
          <div className={row}><span className={label}>{t("Reader")}</span>
            <Switch aria-label={t("Paid reader")} isSelected={!!w.paid} isDisabled={busy} onChange={(on) => save({ paid: on })} />
            <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary" title={t("Looked at every 6 hours for free. Some pages only show their text in a browser: the paid reader reads those, at cost.")}>{t("Paid reader for pages that need a browser")} <span className="text-text-tertiary">{t("· under 1¢ a check")}</span></span>
          </div>
        </>}
        {reply && <p className="border-b border-separator-border py-2.5 pe-3 text-body-2-regular text-text-tertiary">{t("Replies from Instantly come in on their own. Using Smartlead or HeyReach? Paste this link into its reply settings.")}</p>}
        {reply ? (
          <div className={row}><span className={label}>{t("Only")}</span>
            <span className="flex min-w-0 flex-1 flex-wrap gap-2">
            {KINDS.map(([k, name]) => { const on = (w.intents ?? []).includes(k); return (
              <button key={k} type="button" disabled={busy} aria-pressed={on} onClick={() => save({ intents: on ? (w.intents ?? []).filter((x) => x !== k) : [...(w.intents ?? []), k] })}
                className={cx(CHIP, on ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-secondary-default text-text-secondary ring-transparent")}>{name}</button>
            ); })}
            {!(w.intents ?? []).length && <span className="self-center text-body-2-regular text-text-tertiary">{t("Any reply")}</span>}
            </span>
          </div>
        ) : page ? null : hook ? (
          <div className={row}><span className={label}>{t("Only if")}</span>
            <input aria-label={t("Field")} className={cx(FIELD, "w-36")} value={field} placeholder={t("Any field")} disabled={busy} onChange={(e) => setField(e.target.value)} onBlur={() => { if (field !== (w.field ?? "")) save({ field: field || undefined, contains: contains || undefined }); }} />
            <span className="text-body-2-regular text-text-secondary">{t("contains")}</span>
            <input aria-label={t("Contains")} className={cx(FIELD, "w-40")} value={contains} placeholder={t("Anything")} disabled={busy} onChange={(e) => setContains(e.target.value)} onBlur={() => { if (contains !== (w.contains ?? "")) save({ field: field || undefined, contains: contains || undefined }); }} />
          </div>
        ) : <>
        <div className={row}><span className={label}>{t("Only if")}</span>
          <span className="text-body-2-regular text-text-secondary">{t("Amount at least $")}</span>
          <input aria-label={t("Minimum amount")} inputMode="numeric" className={cx(FIELD, "w-28")} value={min} placeholder={t("Any")} disabled={busy} onChange={(e) => setMin(e.target.value.replace(/[^\d]/g, ""))} onBlur={() => { const n = Number(min) || undefined; if (n !== w.minAmount) save({ minAmount: n }); }} />
        </div>
        </>}
        <div className={row}><span className={label}>{t("Limits")}</span>
          <span className="text-body-2-regular text-text-secondary">{t("Up to")}</span>
          <input aria-label={t("Runs a day")} inputMode="numeric" className={cx(FIELD, "w-16")} value={cap} disabled={busy} onChange={(e) => setCap(e.target.value.replace(/[^\d]/g, ""))} onBlur={() => { const n = Math.max(1, Math.min(500, Number(cap) || 20)); setCap(String(n)); if (n !== w.dailyCap) save({ dailyCap: n }); }} />
          <span className="text-body-2-regular text-text-secondary">{t("runs a day")}{budgets.length ? t(" · pays from") : ""}</span>
          {budgets.length > 0 && <select aria-label={t("Pays from")} className={FIELD} value={w.budgetId ?? ""} disabled={busy} onChange={(e) => save({ budgetId: e.target.value || null })}>
            <option value="">{t("Main budget")}</option>
            {budgets.map((b) => <option key={b.id} value={b.id}>{b.name}</option>)}
          </select>}
        </div>
        <div className={row}><span className={label}>{t("Last")}</span>
          <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{page && w.page?.error ? w.page.error : w.last ?? (page && w.page?.checkedAt ? t("Looked {value1}{value2}{value3}", { value1: sinceText(w.page.checkedAt), value2: w.page.changedAt ? t(" · last change {when}", { when: sinceText(w.page.changedAt) }) : t(" · no change yet"), value3: w.enabled ? "" : " · off" }) : w.enabled ? (reply ? t("Waiting for the next reply") : page ? (w.url ? t("We'll check the page within the hour") : t("Add the page")) : t("Waiting for the next change")) : t("Off. Turn it on to start."))}</span>
        </div>
        {test && <div className={row}><span className={label}>{t("Test")}</span><span className="min-w-0 flex-1 text-body-2-regular text-text-primary">{test.event ? `${test.event} → ${test.would}` : test.would}</span></div>}
        <div className="flex flex-wrap gap-2 py-2.5">
          {page && <Primary compact variant="secondary" label={t("Check now")} title={w.paid ? t("Looks at the page now; the paid reader costs under 1¢ if the free look can't read it") : t("Looks at the page now (free) and says what changed")} disabled={busy || !w.url} onClick={() => { setBusy(true); void runAction("chief.checkPlaybookPage", target).then(setTest).catch(fail(t("Not checked"))).finally(() => setBusy(false)); }} />}
          {hook && <Primary compact variant="secondary" label={t("Send a test")} title={reply ? t("Sends a sample reply to its address and shows what it would do; nothing runs") : t("Sends a sample form to its address and shows what it would do; nothing runs")} disabled={busy} onClick={() => { setBusy(true); void runAction("chief.sendTestHook", target).then(setTest).catch(fail(t("Not sent"))).finally(() => setBusy(false)); }} />}
          <Primary compact variant="secondary" label={t("Test with the last event")} title={t("What it would do with the newest matching change; nothing runs")} disabled={busy} onClick={() => { setBusy(true); void runAction("chief.testPlaybookTrigger", target).then(setTest).catch(fail(t("Not tested"))).finally(() => setBusy(false)); }} />
          {canRemove && <Primary compact variant="ghost" label={t("Remove the trigger")} disabled={busy} onClick={() => { setBusy(true); void runAction("chief.removePlaybookTrigger", target).then(() => onRemoved?.()).catch(fail(t("Not removed"))).finally(() => setBusy(false)); }} />}
        </div>
      </>}
    </Group>
  );
}

/** "When it runs" (step 6): its daily run and its trigger, in one line. */
function runsLine(p: Playbook) {
  const parts = [p.state === "on" ? msg("daily at 8:00 AM") : null, p.when ? `${whenLine(p.when).replace(/^When/, "when")}${p.when.enabled ? "" : " (off)"}` : null].filter(Boolean) as string[];
  const line = parts.join(" and ");
  return line ? line.charAt(0).toUpperCase() + line.slice(1) : t("Not scheduled. Start it to run daily, or pick an event that runs it.");
}

const TRIGGERS = "/agent?open=flows:scheduled";
const ASK_AGENTS = Object.entries(AGENT_NAMES) as [string, string][];
/** An agent's trigger (step 6): when something happens, ask an agent to do something. Its proposal waits on
 *  Work (and Slack) for a yes; anything else it answers lands on Work. /agent/triggers/new asks the three things first. */
function TriggerPage({ id }: { id: string }) {
  const router = useRouter();
  const d = useView("chief.triggers").data;
  const translationValue = d?.rows.find((x) => x.id === id && x.kind === "ask");
  const [agent, setAgent] = useState("chief");
  const [say, setSay] = useState("");
  const [name, setName] = useState("");
  const [event, setEvent] = useState<When["event"]>("crm.deal.won");
  const [busy, setBusy] = useState(false);
  const seen = useRef("");
  useEffect(() => { if (translationValue && seen.current !== translationValue.id) { seen.current = translationValue.id; setAgent(translationValue.agent ?? "chief"); setSay(translationValue.say ?? ""); setName(translationValue.name); } }, [translationValue]);
  const back = { href: TRIGGERS, label: t("Schedules & triggers") };
  const field = "w-full rounded-lg bg-background-secondary-default px-3 py-2 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default placeholder:text-text-tertiary";
  const row = "flex min-w-0 flex-wrap items-center gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0";
  const label = "w-20 shrink-0 text-body-2-regular text-text-tertiary";
  const agentPick = (v: string, on: (x: string) => void) => (
    <select aria-label={t("Agent")} className={FIELD} value={v} disabled={busy} onChange={(e) => on(e.target.value)}>{ASK_AGENTS.map(([k, n]) => <option key={k} value={k}>{n}</option>)}</select>
  );
  if (!d) return <Main title={t("Trigger")} back={back}><Skeleton rows={4} /></Main>;
  if (id === "new") {
    const make = () => { if (!say.trim()) return; setBusy(true);
      void runAction("chief.saveAgentTrigger", { agent, say, event, enabled: false, ...(name.trim() ? { name } : {}), ...(event === "reply" ? { intents: HOT_KINDS } : {}) })
        .then((r) => router.replace(`/agent/triggers/${r.id}`)).catch(fail(t("Not made"))).finally(() => setBusy(false)); };
    return (
      <Main title={t("New trigger")} back={back}>
        <div className="flex flex-col gap-1 px-1"><h1 className="text-title-1-semibold text-text-primary">{t("New trigger")}</h1><p className="text-body-regular text-text-tertiary">{t("When something happens, ask an agent to do something. Anything that sends or spends waits for your yes.")}</p></div>
        <Group title={t("When")}>
          <div className={row}><span className={label}>{t("When")}</span><select aria-label={t("When")} className={FIELD} value={event} disabled={busy} onChange={(e) => setEvent(e.target.value as When["event"])}>{WHEN.map((x) => <option key={x.id} value={x.id}>{tx(x.label)}</option>)}</select></div>
        </Group>
        <Group title={t("Then ask")}>
          <div className={row}><span className={label}>{t("Agent")}</span>{agentPick(agent, setAgent)}</div>
          <div className="flex flex-col gap-2 py-2.5 pe-3"><textarea aria-label={t("Ask it to")} rows={3} className={field} value={say} disabled={busy} placeholder={t("Find three look-alike accounts and add them to ABM as targets")} onChange={(e) => setSay(e.target.value)} /></div>
          <div className={row}><span className={label}>{t("Name")}</span><input aria-label={t("Name")} className={cx(FIELD, "min-w-0 flex-1")} value={name} placeholder={t("Named after what it asks")} disabled={busy} onChange={(e) => setName(e.target.value)} /></div>
        </Group>
        <div className="flex flex-wrap items-center gap-3"><Primary label={t("Make the trigger")} busy={busy} disabled={busy || !say.trim()} title={t("It starts off: set its filters, test it, then switch it on")} onClick={make} /><span className="text-body-2-regular text-text-tertiary">{t("It starts paused, so you can set it up and test it first.")}</span></div>
      </Main>
    );
  }
  if (!translationValue) return <Main title={t("Trigger")} back={back}><Empty title={t("That trigger is gone.")} action={<Primary label={t("See schedules & triggers")} href={TRIGGERS} />} /></Main>;
  const save = (patch: { agent?: string; say?: string; name?: string } = {}, when: When = translationValue.when) => runAction("chief.saveAgentTrigger", { trigger: translationValue.id, name: patch.name ?? name, agent: patch.agent ?? agent, say: patch.say ?? say, ...when });
  const a = agentOf(agent);
  return (
    <Main title={translationValue.name} back={back}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3 px-1">
        {a && <span className="flex size-14 shrink-0 items-center justify-center rounded-2xl bg-background-tertiary-default"><AgentAvatar tint={a.tint} agent={a.key} size="md" badge={false} /></span>}
        <div className="flex min-w-0 flex-1 basis-40 flex-col gap-1">
          <h1 className="break-words text-title-1-semibold text-text-primary">{translationValue.name}</h1>
          <p className="text-body-regular text-text-tertiary">{tx(whenLine(translationValue.when))}{translationValue.when.enabled ? "" : t(" · off")}</p>
        </div>
      </div>
      <Group title={t("Then ask")}>
        <div className={row}><span className={label}>{t("Agent")}</span>{agentPick(agent, (x) => { setAgent(x); setBusy(true); void save({ agent: x }).catch(fail(t("Not saved"))).finally(() => setBusy(false)); })}</div>
        <div className="flex flex-col gap-2 py-2.5 pe-3"><textarea aria-label={t("Ask it to")} rows={3} className={field} value={say} disabled={busy} onChange={(e) => setSay(e.target.value)} onBlur={() => { if (say.trim() && say !== translationValue.say) void save().catch(fail(t("Not saved"))); }} /></div>
        <div className={row}><span className={label}>{t("Name")}</span><input aria-label={t("Name")} className={cx(FIELD, "min-w-0 flex-1")} value={name} disabled={busy} onChange={(e) => setName(e.target.value)} onBlur={() => { if (name.trim() && name !== translationValue.name) void save().catch(fail(t("Not saved"))); }} /></div>
        <p className="py-2.5 pe-3 text-body-2-regular text-text-tertiary">{t("What it proposes waits on Work for your yes (and in Slack, when it's connected). Anything else it answers lands on Work.")}</p>
      </Group>
      <TriggerGroup w={translationValue.when} target={{ trigger: translationValue.id }} crm={d.summary.crm ?? []} stages={d.summary.stages ?? []} budgets={d.summary.budgets ?? []} onSave={(next) => save({}, next)} onRemoved={() => router.replace(TRIGGERS)} />
    </Main>
  );
}

/** One playbook, like Gumloop's agent home: the name big, on/off at the top right, then the work; the change box sits
 *  where a chat composer would. */
function PlaybookPage({ id }: { id: string }) {
  const router = useRouter();
  const d = useView("chief.playbooks").data;
  const [change, setChange] = useState("");
  const changeRef = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState<"" | "test" | "change" | "state" | "edit">("");
  const [asked, setAsked] = useState<string[]>([]);
  const [reply, setReply] = useState("");
  const p = d?.rows.find((x) => x.id === id);
  const go = (what: typeof busy, run: () => Promise<unknown>, err: string) => { setBusy(what); void run().catch(fail(err)).finally(() => setBusy("")); };
  if (!d) return <Main title={t("Playbook")}><Skeleton rows={4} /></Main>;
  if (!p) return <Main title={t("Playbook")}><Empty title={t("That playbook is gone.")} action={<Primary label={t("See all playbooks")} href={LIST} />} /></Main>;
  const c = counts(p);
  // Nothing is fixed: reorder, remove, add from every step we can run, or describe one.
  const edit = (keys: string[], more: { add?: string[]; words?: string } = {}) => go("edit", () => runAction("chief.editSteps", { id: p.id, keys, ...more }), "Not changed");
  const keys = p.steps.map((x) => x.key);
  const move = (i: number, by: -1 | 1) => { const k = [...keys]; const [x] = k.splice(i, 1); k.splice(i + by, 0, x!); edit(k); };
  // Start, pause, test, or a step by its number ("remove step 3", "change step 3 to …"); anything else changes it in words.
  const goalBlocked = !!p.goal && p.goal.plan?.state !== "approved";
  const reached = !!p.goal?.plan && p.goal.plan.state === "approved" && goalReached(p.goal);
  const setState = (on: boolean) => {
    if (on && goalBlocked) { if (p.goal?.plan?.state === "ready") return go("state", () => runAction("chief.approvePlan", { id: p.id }).then(() => setReply(t("Approved the plan and started it: the first review runs now, then daily at 9:00 AM."))), "Not started"); return setReply(t("Make the plan and approve it, then it starts.")); }
    go("state", () => runAction("chief.updatePlaybook", { id: p.id, patch: { state: on ? "on" : "off" } }).then(() => setReply(on ? (p.goal ? t("Started: it reviews your numbers daily at 9:00 AM and puts what to change on Work.") : t("Started: it runs daily at 8:00 AM. Anything that sends or spends waits for your yes on Work.")) : t("Paused. Nothing runs until you start it again."))), on ? t("Not started") : t("Not paused"));
  };
  const send = () => {
    const words = change.trim(); if (!words || busy) return;
    const cmd = readCommand(words, p.steps.length);
    setChange(""); setReply("");
    if (cmd.kind === "start") return setState(true);
    if (cmd.kind === "pause") return setState(false);
    if (cmd.kind === "test") { if (p.goal) return setReply(t("Goal playbooks skip the test. Make the plan to see what it would do.")); return go("test", () => runAction("chief.testPlaybook", { id: p.id }).then(() => setReply(t("Testing on 10 people: the results show under Test on 10 people."))), "Not started"); }
    if (cmd.kind === "ask") { setChange(words); return setReply(cmd.say); }
    if (cmd.kind === "remove") { setReply(t("Removed step {value1}.", { value1: cmd.index + 1 })); return edit(keys.filter((_, k) => k !== cmd.index)); }
    if (cmd.kind === "move") { if ((cmd.by < 0 && cmd.index === 0) || (cmd.by > 0 && cmd.index === keys.length - 1)) return setReply(cmd.by < 0 ? t("Step {step} is already first.", { step: cmd.index + 1 }) : t("Step {step} is already last.", { step: cmd.index + 1 })); setReply(cmd.by < 0 ? t("Moved step {step} up.", { step: cmd.index + 1 }) : t("Moved step {step} down.", { step: cmd.index + 1 })); return move(cmd.index, cmd.by); }
    if (cmd.kind === "replace") {
      // The new step takes the old one's place.
      return go("edit", async () => {
        const out = await runAction("chief.editSteps", { id: p.id, keys: keys.filter((_, k) => k !== cmd.index), words: cmd.words });
        const before = new Set(keys); const added = [...out.steps].reverse().find((x) => !before.has(x.key)) ?? out.steps.at(-1)!;
        const order = out.steps.map((x) => x.key).filter((k) => k !== added.key); order.splice(cmd.index, 0, added.key);
        await runAction("chief.editSteps", { id: p.id, keys: order });
        setReply(added.can === "no" ? t("Changed step {value1}, but I can't do that part yet: {value2}.", { value1: cmd.index + 1, value2: (added.why ?? t("no tool for it")).replace(/^./, (c) => c.toLowerCase()) }) : t("Changed step {value1}.", { value1: cmd.index + 1 }));
      }, "Not changed");
    }
    go("change", () => runAction("chief.draftPlaybook", { id: p.id, change: words }).then(() => setReply(t("Changed it."))), "Not changed");
  };
  const foot = (
    <div className="flex flex-col gap-2">
    {reply && !reached && (
      <div className="flex items-start gap-2 px-1" role="status">
        <AgentAvatar tint={agentOf("chief")!.tint} agent="chief" size="xs" badge={false} />
        <p className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{tx(reply)}</p>
        <button type="button" aria-label={t("Dismiss")} onClick={() => setReply("")} className="shrink-0 cursor-pointer text-foreground-icon-tertiary hover:text-foreground-icon-primary"><RiCloseLine className="size-4" aria-hidden /></button>
      </div>
    )}
    <div className="flex items-center gap-2 rounded-3xl bg-background-primary-default p-2 ps-4 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring">
      <input ref={changeRef} aria-label={t("Change it in words")} value={change} onChange={(e) => setChange(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") send(); }}
        placeholder={p.goal ? t("Tell me: start it, add TikTok, $3,000 for ads, by September…") : t("Tell me: start it, remove step 3, change step 2 to …, only VPs and up…")} className="h-10 min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
      <button type="button" aria-label={t("Change it")} disabled={!change.trim() || busy === "change"} onClick={send}
        className="flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full bg-accent-500 text-white disabled:cursor-default disabled:bg-background-tertiary-default disabled:text-text-tertiary">
        <RiArrowUpLine className="size-5" aria-hidden />
      </button>
    </div>
    </div>
  );
  return (
    <Main title={p.name} foot={foot}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-3 px-1">
        <span className="flex size-14 shrink-0 items-center justify-center rounded-2xl bg-background-tertiary-default" aria-hidden><RiBookOpenLine className="size-7 text-foreground-icon-secondary" /></span>
        <div className="flex min-w-0 flex-1 basis-40 flex-col gap-1">
          <h1 className="break-words text-title-1-semibold text-text-primary">{p.name}</h1>
          <p className="text-body-regular text-text-tertiary">{p.goal ? goalLine(p.goal) : [c.yes && t("{count} can do", { count: c.yes }), c.partly && `${c.partly} partly`, c.no && t("{count} not possible", { count: c.no })].filter(Boolean).join(" · ")}</p>
          {!p.goal && <p className="text-body-2-regular text-text-secondary"><span className="text-text-tertiary">{t("When it runs:")} </span>{runsLine(p)}</p>}
        </div>
        <div className="flex shrink-0 basis-full flex-col items-start gap-1 sm:basis-auto sm:items-end">
          {reached ? (
            <span className="flex items-center gap-1.5 text-body-2-medium text-text-primary"><RiCheckLine className="size-4 text-accent-500" aria-hidden />{t("Goal reached")}</span>
          ) : p.state === "on" ? (
            <>
              <span className="flex items-center gap-1.5 text-body-2-medium text-text-secondary"><span className="size-2 rounded-full bg-accent-500" aria-hidden />{t("Running ·")} {p.goal ? t("daily 9:00 AM") : t("daily 8:00 AM")}</span>
              <Primary compact variant="secondary" label={t("Pause")} busy={busy === "state"} disabled={busy === "state"} onClick={() => setState(false)} />
            </>
          ) : (
            <>
              <Primary label={p.goal?.plan?.state === "ready" ? t("Approve the plan and start") : t("Start the playbook")} busy={busy === "state"} disabled={busy === "state" || (!!p.goal && !p.goal.plan)}
                title={p.goal && !p.goal.plan ? t("Make the plan first") : p.goal ? t("Reviews your numbers daily at 9:00 AM") : t("Runs daily at 8:00 AM; sends and ads always wait for your yes")} onClick={() => setState(true)} />
              <span className="text-body-2-regular text-text-tertiary">{p.goal && !p.goal.plan ? t("Make the plan first") : p.state === "draft" ? t("Not started") : t("Paused")}</span>
            </>
          )}
        </div>
      </div>

      {reached && (
        <Group title={t("What do you want to do?")}>
          <div className="flex flex-col gap-3 py-3 pe-3">
            <p className="text-body-regular text-text-secondary">{t("You reached")} {p.goal!.unit === "done" ? t("this goal") : `${fmt(p.goal!.target)} ${p.goal!.unit ?? ""}`.trim()}{t(". The daily review has stopped.")}</p>
            <div className="flex flex-wrap gap-2">
              <Primary label={t("Set a new goal")} onClick={() => router.push("/agent/playbooks/new")} />
              {p.goal!.unit !== "done" && <Primary label={t("Aim higher")} variant="secondary" onClick={() => { setChange(t("Change the target to ")); changeRef.current?.focus(); }} />}
            </div>
          </div>
        </Group>
      )}

      {p.goal && <GoalParts id={p.id} g={p.goal} middle={p.goal.kind === "influencers" ? <Finder id={p.id} g={p.goal} /> : null} />}

      <Group title={p.goal ? t("How it runs") : t("Steps")}>
        {p.steps.map((s, i) => {
          const cat = s.step ? stepOf(s.step) : undefined;
          // A play picked for a goal: what it does for this goal, its agent and usual cost (no "your words" quote).
          const play = !!(s.step && playOf(s.step));
          return (
            <div key={s.key} className="flex min-w-0 items-start gap-2.5 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
              <span className="w-5 shrink-0 pt-0.5 text-body-2-regular tabular-nums text-text-tertiary">{i + 1}</span>
              <Mark s={s} />
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="text-body-medium text-text-primary">{tx(cat ? cat.label : s.says)}</span>
                <span className="text-body-2-regular text-text-tertiary">{(play ? [s.added ? msg("Added") : null, s.why ?? s.says, cat?.cost] : [s.added ? msg("Added") : null, s.why, cat?.often, cat?.cost]).filter(Boolean).join(" · ")}</span>
                {cat && !play && !s.added && p.steps.findIndex((x) => x.says === s.says) === i && <span title={tx(s.says)} className="truncate text-body-2-regular text-text-tertiary">“{tx(s.says)}”</span>}
              </span>
              {cat && s.step && cat.agent !== "chief" && <AgentTag agent={cat.agent} name={false} />}
              <Dropdown>
                <DropdownTrigger aria-label={t("Change step {value1}", { value1: i + 1 })} className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-tertiary-default max-lg:size-10"><RiMore2Line className="size-4" aria-hidden /></DropdownTrigger>
                <DropdownPopover aria-label={t("Step")} placement="bottom end" className="w-44">
                  {i > 0 && <DropdownItem onSelect={() => move(i, -1)}>{t("Move up")}</DropdownItem>}
                  {i < p.steps.length - 1 && <DropdownItem onSelect={() => move(i, 1)}>{t("Move down")}</DropdownItem>}
                  <DropdownItem onSelect={() => edit(keys.filter((k) => k !== s.key))}>{t("Remove")}</DropdownItem>
                </DropdownPopover>
              </Dropdown>
              {s.can === "no" && (asked.includes(s.key) ? <span className="text-body-2-regular text-text-tertiary">{t("Asked")}</span>
                : <Primary compact variant="secondary" label={t("Ask our team")} title={t("Ask us to build it. We'll update you in Work.")} onClick={() => void runAction("chief.askForStep", { id: p.id, key: s.key }).then(() => setAsked((a) => [...a, s.key])).catch(fail(t("Not asked")))} />)}
            </div>
          );
        })}
      </Group>

      <AddStep have={p.steps.map((x) => x.step ?? "")} busy={busy === "edit"} goalOn={!!p.goal && p.state === "on"} onAdd={(id) => edit(keys, { add: [id] })} onWords={(w) => edit(keys, { words: w })} />

      {!p.goal && <WhenGroup p={p} crm={d.summary.crm ?? []} stages={d.summary.stages ?? []} budgets={d.summary.budgets ?? []} />}

      {!p.goal && <Group title={t("Test on 10 people")} action={<Primary compact variant="secondary" label={p.tested ? t("Test again") : t("Test on 10 people")} busy={busy === "test"} disabled={busy === "test"} title={t("Nothing is sent or spent")} onClick={() => go("test", () => runAction("chief.testPlaybook", { id: p.id }), "Not tested")} />}>
        {p.tested ? p.tested.counts.map((r) => (
          <div key={r.key} className="flex min-w-0 items-start gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <span className="w-8 shrink-0 text-end text-body-medium tabular-nums text-text-primary">{r.n}</span>
            <span className="flex min-w-0 flex-col"><span className="text-body-regular text-text-primary">{tx(r.label)}</span>{r.line && <span className="text-body-2-regular text-text-tertiary">{tx(r.line ?? "")}</span>}</span>
          </div>
        )) : <p className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("What each step would do, on 10 people. Nothing is sent or spent.")}</p>}
      </Group>}
      {p.tested && p.tested.sample.length > 0 && (
        <Group title={t("Who it found")}>
          {p.tested.sample.map((r) => (
            <div key={`${r.name}-${r.company}`} className="flex min-w-0 items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
              <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-regular text-text-primary">{r.name}</span><span className="truncate text-body-2-regular text-text-tertiary">{r.title} · {r.company}</span></span>
              <span className="shrink-0 text-body-2-regular text-text-secondary">{r.kept}</span>
            </div>
          ))}
        </Group>
      )}
      <Group title={t("Activity")}>
        {p.activity?.length ? p.activity.map((a) => (
          <div key={`${a.at}-${a.what}`} className="flex min-w-0 items-start gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <span className="w-28 shrink-0 text-body-2-regular tabular-nums text-text-tertiary">{new Date(a.at).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}</span>
            <span className={cx("min-w-0 flex-1 text-body-regular", a.state === "failed" ? "text-text-primary" : "text-text-secondary")}>{a.state === "failed" ? t("Failed · {value1}", { value1: a.what }) : a.state === "running" ? t("Running · {value1}", { value1: a.what }) : a.state === "queued" ? t("Waiting · {value1}", { value1: a.what }) : a.what}</span>
          </div>
        )) : <p className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("Nothing yet. Once it runs, you'll see what it did here.")}</p>}
      </Group>
      <div><Primary label={t("Delete the playbook")} variant="ghost" onClick={() => go("state", () => runAction("chief.deletePlaybook", { id: p.id }).then(() => router.replace(LIST)), "Not deleted")} /></div>
    </Main>
  );
}

/** A goal playbook's own parts: today against the goal with the moves, then the plan (review 1). */
function GoalParts({ id, g, middle }: { id: string; g: Goal; middle?: ReactNode }) {
  const [busy, setBusy] = useState(false);
  const run = (name: "chief.planGoal" | "chief.approvePlan", err: string) => { setBusy(true); void runAction(name, { id }).catch(fail(err)).finally(() => setBusy(false)); };
  const plan = g.plan;
  const now = g.progress?.at(-1)?.value ?? 0;
  const pct = g.target ? Math.min(100, Math.round((now / g.target) * 100)) : 0;
  return (
    <>
      {g.review && (
        <Group title={t("Today")} action={g.source === "test" ? <span className="text-body-2-regular text-text-tertiary" title={t("Sample numbers. Connect your accounts to see your real ones.")}>{t("Test numbers")}</span> : g.source === "logged" ? <span className="text-body-2-regular text-text-tertiary">{t("Numbers you log")}</span> : g.source === "connected" ? <span className="text-body-2-regular text-text-tertiary">{g.kind === "ads" ? t("From your ad accounts") : t("From your accounts")}</span> : undefined}>
          {g.kind === "custom" && g.unit === "done" ? (
            <div className="flex flex-wrap items-center gap-3 border-b border-separator-border py-3 pe-3">
              <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{tx(g.review.line ?? "")}</span>
              {now < 1 && <Primary compact variant="secondary" label={t("Mark it done")} busy={busy} disabled={busy} onClick={() => { setBusy(true); void runAction("chief.logGoal", { id, value: 1 }).catch(fail(t("Not saved"))).finally(() => setBusy(false)); }} />}
            </div>
          ) : (
          <div className="flex flex-col gap-2 border-b border-separator-border py-3 pe-3">
            <span className="flex items-baseline gap-2"><span className="text-title-2-semibold tabular-nums text-text-primary">{goalNum(g, now)}</span><span className="text-body-regular text-text-tertiary">{t("of {value1} {value2}", { value1: goalNum(g, g.target), value2: g.unit })}</span></span>
            <span className="block h-1.5 w-full overflow-hidden rounded-full bg-background-tertiary-default" aria-hidden><span className="block h-full rounded-full bg-accent-500" style={{ width: `${pct}%` }} /></span>
            <span className="text-body-2-regular text-text-tertiary">{tx(g.review.line ?? "")}</span>
            {(g.kind === "custom" || (g.kind === "followers" && g.handles === "none")) && <LogNumber id={id} unit={g.unit} />}
            {g.kind === "followers" && g.handles && g.handles !== "none" && <span className="text-body-2-regular text-text-tertiary">{t("Counted daily:")} {Object.entries(g.handles).map(([n, h]) => `${n} ${n === "LinkedIn" ? h : `@${h}`}`).join(" · ")}</span>}
          </div>
          )}
          {g.review.moves.map((m) => (
            <div key={m.key} className="flex min-w-0 items-start gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
              <span className="flex min-w-0 flex-1 flex-col gap-0.5"><span className="text-body-medium text-text-primary">{m.title}</span><span className="text-body-2-regular text-text-tertiary">{tx(m.why)}</span></span>
              {m.action && <Link href="/agent?open=work" className="shrink-0 pt-0.5 text-body-2-medium text-text-secondary hover:text-text-primary">{t("On Work")}</Link>}
            </div>
          ))}
        </Group>
      )}
      {middle}
      {g.check && !g.review && <Group title={t("Is it possible")}><CheckRows c={g.check} /></Group>}
      <Group title={t("The plan")} action={plan && plan.state !== "researching" ? <span className="text-body-2-regular text-text-tertiary" title={plan.test ? t("Sample research, not live yet") : undefined}>{[plan.test && plan.research.length > 0 && t("Test research"), plan.state === "approved" && plan.approvedAt && t("Approved {when}", { when: shortDate(plan.approvedAt.slice(0, 10)) })].filter(Boolean).join(" · ")}</span> : undefined}>
        {!plan ? (
          <div className="flex flex-col items-start gap-3 py-3 pe-3">
            <p className="text-body-regular text-text-secondary">{g.kind === "custom" ? t("I lay out the plays week by week and the pace, then you approve.") : t("First we research what works for {value1}, then you get a plan to approve.", { value1: g.kind === "ads" ? t("ads like yours") : g.kind === "followers" ? t("accounts like yours") : g.kind === "influencers" ? t("launches like yours") : t("companies selling to buyers like yours") })} {t("Nothing is made, sent or spent before your yes.")}</p>
            <Primary label={t("Make the plan")} busy={busy} {...(g.kind === "custom" ? {} : { price: PLAN_COST[g.kind] })} disabled={busy} onClick={() => run("chief.planGoal", t("Not started"))} />
          </div>
        ) : plan.state === "researching" ? <div className="py-3 pe-3"><Skeleton rows={2} /><p className="pt-2 text-body-2-regular text-text-tertiary">{t("Researching…")}</p></div> : (
          <>
            {plan.research.map((r) => (
              <div key={r.title} className="flex min-w-0 flex-col gap-0.5 border-b border-separator-border py-2.5 pe-3">
                <span className="text-body-medium text-text-primary">{r.title}</span><span className="text-body-2-regular text-text-tertiary">{tx(r.line ?? "")}</span>
              </div>
            ))}
            {plan.items.map((it) => (
              <div key={it.key} className="flex min-w-0 items-start gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
                <span className="w-28 shrink-0 text-body-2-medium text-text-secondary">{tx(it.label)}</span>
                <span className="min-w-0 flex-1 text-body-regular text-text-primary">{tx(it.line ?? "")}</span>
                {it.agent !== "chief" && <AgentTag agent={it.agent} name={false} />}
              </div>
            ))}
            {plan.state === "ready" && (
              <div className="flex flex-wrap items-center gap-3 py-3 pe-3">
                <Primary label={t("Approve the plan")} busy={busy} disabled={busy} onClick={() => run("chief.approvePlan", t("Not approved"))} />
                <span className="text-body-2-regular text-text-tertiary">{t("Or change it in words below")}</span>
              </div>
            )}
          </>
        )}
      </Group>
    </>
  );
}

/** Any goal: where it stands today, typed in (it's read from a connected account when there is one). */
function LogNumber({ id, unit }: { id: string; unit: string }) {
  const [v, setV] = useState("");
  const [busy, setBusy] = useState(false);
  const n = Number(v.replace(/[,\s]/g, ""));
  const ok = v.trim() !== "" && Number.isFinite(n) && n >= 0 && n <= 1e12;
  const save = () => { if (!ok || busy) { if (v.trim() && !ok) toast(t("Type a number of 0 or more")); return; } setBusy(true); void runAction("chief.logGoal", { id, value: n }).then(() => setV("")).catch(fail(t("Not saved"))).finally(() => setBusy(false)); };
  return (
    <span className="flex items-center gap-2 pt-1">
      <input aria-label={t("{unit} today", { unit })} inputMode="numeric" value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") save(); }} placeholder={t("{unit} today", { unit })} className="h-9 w-40 rounded-xl bg-background-tertiary-default px-3 text-body-2-regular text-text-primary outline-none placeholder:text-text-tertiary" />
      <Primary compact variant="secondary" label={t("Log it")} busy={busy} disabled={busy || !ok} title={v.trim() && !ok ? t("Type a number of 0 or more") : undefined} onClick={save} />
    </span>
  );
}

/** "Add a step": every step we can run, searchable, each with its agent and usual cost; or describe one in words (read
 *  against the same list; "not possible" with Ask our team when nothing fits). */
function AddStep({ have, busy, goalOn, onAdd, onWords }: { have: string[]; busy: boolean; goalOn: boolean; onAdd: (id: string) => void; onWords: (w: string) => void }) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [words, setWords] = useState("");
  if (!open) return <div className="px-1"><Primary compact variant="secondary" label={t("Add a step")} title={goalOn ? t("Changing the steps turns the goal off until you approve the new plan") : undefined} onClick={() => setOpen(true)} /></div>;
  const list = allSteps().filter((s) => !have.includes(s.id) && (!q || `${s.label} ${s.note ?? ""}`.toLowerCase().includes(q.toLowerCase())));
  return (
    <Group title={t("Add a step")} action={<button type="button" onClick={() => setOpen(false)} className="cursor-pointer text-body-2-medium text-text-secondary hover:text-text-primary">{t("Close")}</button>}>
      <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3">
        <label className="flex h-10 items-center gap-2 rounded-xl bg-background-tertiary-default px-3">
          <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          <input aria-label={t("Find a step")} placeholder={t("Find a step")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
        </label>
        {goalOn && <p className="text-body-2-regular text-text-tertiary">{t("Changing the steps turns the goal off until you approve the new plan.")}</p>}
      </div>
      <div className="max-h-[320px] overflow-y-auto">
        {list.map((s) => (
          <div key={s.id} className="flex min-w-0 items-start gap-3 border-b border-separator-border py-2.5 pe-3">
            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="text-body-medium text-text-primary">{tx(s.label)}</span>
              <span className="text-body-2-regular text-text-tertiary">{[s.can === "partly" ? msg("Partly") : null, s.note, s.often, s.cost].filter(Boolean).join(" · ")}</span>
            </span>
            {s.agent !== "chief" && <AgentTag agent={s.agent} name={false} />}
            <Primary compact variant="secondary" label={t("Add")} disabled={busy} onClick={() => onAdd(s.id)} />
          </div>
        ))}
        {!list.length && <p className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("No match. Describe it in your own words below.")}</p>}
      </div>
      <div className="flex items-center gap-2 py-2.5 pe-3">
        <input aria-label={t("Describe a step")} value={words} onChange={(e) => setWords(e.target.value)} placeholder={t("Or describe a step in your words")} className="h-10 min-w-0 flex-1 rounded-xl bg-background-tertiary-default px-3 text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
        <Primary compact variant="secondary" label={t("Add it")} disabled={busy || words.trim().length < 6} onClick={() => { onWords(words); setWords(""); }} />
      </div>
    </Group>
  );
}

/** The verdict, the math and its usual numbers (in the hover). */
function CheckRows({ c, children }: { c: GoalCheck; children?: ReactNode }) {
  return (
    <div className="flex flex-col gap-2 py-3 pe-3">
      <span className="flex items-start gap-2">
        <span className={cx("mt-0.5 flex size-5 shrink-0 items-center justify-center", c.verdict === "possible" ? "text-text-secondary" : "text-text-primary")} aria-hidden>{c.verdict === "possible" ? <RiCheckLine className="size-4" /> : c.verdict === "stretch" ? <RiErrorWarningLine className="size-4" /> : <RiCloseLine className="size-4" />}</span>
        <span className="text-body-medium text-text-primary" title={tx(c.assumptions)}>{tx(c.line ?? "")}</span>
      </span>
      {c.math.length > 0 && <span className="ps-7 text-body-2-regular text-text-tertiary" title={tx(c.assumptions)}>{c.math.join(" → ")}</span>}
      {children}
    </div>
  );
}

/** The influencer finder: launches like yours (picked for you, or yours pasted) → who quoted and reposted
 *  them → today's price asks, sent by you from X → their prices → who to pay within the budget. */
function Finder({ id, g }: { id: string; g: Goal }) {
  const [only, setOnly] = useState<FinderGroup | "">("");
  const d = useView("chief.finder", only ? { id, state: only } : { id }).data;
  const co = useView("frame.company").data?.summary.company as { name?: string; pitch?: string } | undefined;
  const [links, setLinks] = useState("");
  const [busy, setBusy] = useState("");
  const [more, setMore] = useState(false);
  const [allLaunches, setAllLaunches] = useState(false);
  const pub = usePublicOrigin();
  const step = (what: string, extra: Record<string, string> = {}, err = t("Not done")) => { setBusy(what + (extra.key ?? "")); void runAction("chief.finderStep", { id, what: what as "pick", ...extra }).catch(fail(err)).finally(() => setBusy("")); };
  if (!d) return <Group title={t("Launches like yours")}><Skeleton rows={2} /></Group>;
  const s = d.summary;
  const testTag = s.test ? <span className="text-body-2-regular text-text-tertiary" title={t("Sample people for now. Live X data is coming soon.")}>{t("Test numbers")}</span> : undefined;
  const asked = d.rows.filter((x) => x.state === "asked");
  // The work to do first (the server picks the group): asked and waiting for a price; then prices, picks, not asked.
  const chips = ([["asked", t("Asked")], ["price", t("Prices")], ["picked", t("Picked")], ["new", t("Not asked")], ["no", t("Skipped")], ["all", t("All")]] as const).map(([k, label]) => ({ k, label, n: s.counts[k] })).filter((c) => c.n > 0);
  const cur = s.state;
  const list = d.rows;
  const total = s.counts[cur];
  const shown = more ? list : list.slice(0, 30);
  const messageText = (p: Booster) => askMessage(p, { company: co?.name ?? t("our product"), offer: (co?.pitch ?? "").toLowerCase() || t("what we make"), ...(g.by ? { by: shortDate(g.by) } : {}), ...(p.link ? { link: `${pub}/share/price/${p.link}` } : {}) });
  return (
    <>
      <Group title={t("Launches like yours{value1}", { value1: s.launches ? ` · ${s.launches}` : "" })} action={testTag}>
        {!s.launches && <p className="py-3 pe-3 text-body-regular text-text-secondary">{t("I can pick launches like yours, or you can paste ones you like.")}</p>}
        {s.launchList.slice(0, allLaunches ? 100 : 8).map((l) => (
          <div key={l.key} className="flex min-w-0 items-center gap-3 border-b border-separator-border py-2 pe-3">
            <a href={l.url} target="_blank" rel="noreferrer" className="min-w-0 flex-1 truncate text-body-regular text-text-primary hover:underline">{l.title}</a>
            <span className="shrink-0 text-body-2-regular text-text-tertiary">{[l.source === "yours" ? msg("Yours") : msg("Picked"), l.views && `${l.views >= 1e6 ? `${(l.views / 1e6).toFixed(1)}M` : `${Math.round(l.views / 1000)}k`} views`].filter(Boolean).join(" · ")}</span>
            <button type="button" aria-label={t("Remove {value1}", { value1: l.title })} onClick={() => step("removeLaunch", { key: l.key })} className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-tertiary-default"><RiCloseLine className="size-4" aria-hidden /></button>
          </div>
        ))}
        {s.launches > 8 && !allLaunches && <button type="button" onClick={() => setAllLaunches(true)} className="cursor-pointer py-2 text-start text-body-2-medium text-text-secondary hover:text-text-primary">{t("Show all {value1}", { value1: s.launches })}</button>}
        <div className="flex flex-wrap items-center gap-2 py-3 pe-3">
          <input aria-label={t("Paste X post links")} spellCheck={false} autoCorrect="off" autoCapitalize="off" value={links} onChange={(e) => setLinks(e.target.value)} placeholder={t("Paste launch posts: https://x.com/…/status/…")} className="h-10 min-w-0 flex-1 rounded-xl bg-background-tertiary-default px-3 text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
          <Primary compact variant="secondary" label={t("Add them")} disabled={!links.trim() || !!busy} onClick={() => { step("addLaunches", { links }, t("Not added")); setLinks(""); }} />
          <Primary compact variant="secondary" label={s.launches ? t("Pick 20 more for me") : t("Pick 20 for me")} busy={busy === "findLaunches"} disabled={!!busy} onClick={() => step("findLaunches")} />
        </div>
      </Group>

      {s.people > 0 && <Today t={s.today} busy={busy} step={step} warm={(on) => void runAction("chief.finderStep", { id, what: "warmed", on }).catch(fail(t("Not saved")))} dm={messageText} mail={(p) => emailAsk(p, { company: co?.name ?? t("our product"), offer: (co?.pitch ?? "").toLowerCase() || t("what we make"), ...(g.by ? { by: shortDate(g.by) } : {}), link: `${pub}/share/price/…` })} />}

      <Group title={t("People who boosted them{value1}", { value1: s.people ? ` · ${fmt(s.people)}` : "" })} action={s.people ? <span className="text-body-2-regular text-text-tertiary">{fmt(s.asked)} {t("asked ·")} {fmt(s.prices)} {t("prices ·")} {s.picked} {t("picked")}</span> : undefined}>
        {!s.people ? (
          <div className="flex flex-col items-start gap-3 py-3 pe-3">
            <p className="text-body-regular text-text-secondary">{t("Everyone who quoted or reposted these launches, with followers and bio. Connect your X account to include quote posts.")}</p>
            <Primary label={t("Read who quoted and reposted them")} busy={busy === "readPeople"} price={s.launches ? `$${Math.max(1, s.launches * 2)}` : undefined} disabled={!s.launches || !!busy} onClick={() => step("readPeople")} />
          </div>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-2 border-b border-separator-border py-3 pe-3">
              <Primary compact variant="secondary" label={g.budget ? t("Pick who to pay within {value1}", { value1: money(g.budget) }) : t("Pick who to pay")} disabled={!!busy || !s.prices || !g.budget} title={!g.budget ? t("Say a budget first: Budget: $5,000") : !s.prices ? t("Once prices are in") : undefined} onClick={() => step("pick")} />
              {s.picked > 0 && <span className="text-body-2-regular text-text-tertiary">{t("{value1} picked · {value2} of {value3}", { value1: s.picked, value2: money(s.spent), value3: money(s.budget) })}</span>}
            </div>
            <div className="flex flex-wrap gap-1.5 border-b border-separator-border py-2.5 pe-3" role="group" aria-label={t("Show")}>
              {chips.map((c) => (
                <button key={c.k} type="button" aria-pressed={cur === c.k} onClick={() => { setOnly(c.k); setMore(false); }}
                  className={cx("h-8 cursor-pointer rounded-full px-3 text-body-2-medium", cur === c.k ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-tertiary-default")}>{c.label} <span className="tabular-nums text-text-tertiary">{fmt(c.n)}</span></button>
              ))}
            </div>
            {shown.map((p) => <Person key={p.key} p={p} messageText={messageText(p)} busy={busy === "setPrice" + p.key} onPrice={(price) => step("setPrice", { key: p.key, price }, t("Not saved"))} onState={(state) => step("setState", { key: p.key, state }, t("Not saved"))} />)}
            {list.length > shown.length && <button type="button" onClick={() => setMore(true)} className="cursor-pointer py-2 text-start text-body-2-medium text-text-secondary hover:text-text-primary">{t("Show {value1} more", { value1: fmt(list.length - shown.length) })}</button>}
            {more && total > list.length && <p className="py-2 text-body-2-regular text-text-tertiary">{t("The first {value1} of {value2}, the ones who boosted the most launches like yours first.", { value1: fmt(list.length), value2: fmt(total) })}</p>}
            {asked.length > 0 && <p className="pt-2 text-body-2-regular text-text-tertiary">{t("When someone replies with a price, type it here.")}</p>}
          </>
        )}
      </Group>
    </>
  );
}

/** Today's asks: DMs one at a time from your own X account on a warm-up ramp, emails through your
 *  Instantly or Smartlead inboxes in one go. Nothing sends a DM for you: X allows no automated cold DMs. */
function Today({ t: translationValue, busy, step, dm, mail, warm }: { t: FinderToday; busy: string; warm: (on: boolean) => void; step: (what: string, extra?: Record<string, string>, err?: string) => void; dm: (p: Booster) => string; mail: (p: Booster) => { subject: string; body: string } }) {
  const [opened, setOpened] = useState("");
  const [read, setRead] = useState(false);
  // After Send: the read emails fold away and the page would land in the people list; keep Emails in view.
  const mailBox = useRef<HTMLDivElement>(null);
  const sentBefore = useRef(translationValue.emailed);
  useEffect(() => {
    if (translationValue.emailed > sentBefore.current) { setRead(false); requestAnimationFrame(() => mailBox.current?.scrollIntoView({ block: "start", behavior: "smooth" })); }
    sentBefore.current = translationValue.emailed;
  }, [translationValue.emailed]);
  const left = translationValue.dms.filter((p) => !p.dmSentOn);
  const p = left[0];
  const done = translationValue.dms.length - left.length;
  const tomorrow = dmCap(translationValue.day, { warmed: translationValue.warmed });
  const open = (x: Booster) => { void navigator.clipboard?.writeText(dm(x)); window.open(`https://x.com/${x.handle}`, "_blank", "noopener"); setOpened(x.key); toast(t("Copied: paste it in their DMs and send")); };
  return (
    <>
      <Group title={t("DMs on X today")} action={<span className="text-body-2-regular text-text-tertiary" title={t("A new X account sends under 10 DMs on day 1, then a few more each day up to 30–50, so X doesn't flag it")}>{translationValue.warmed ? t("{value1} a day", { value1: translationValue.cap }) : t("Day {value1} of warming up · {value2} today", { value1: translationValue.day, value2: translationValue.cap })}</span>}>
        {p ? (
          <div className="flex flex-col gap-3 py-3 pe-3">
            <span className="text-body-2-regular text-text-tertiary">{t("{done} of {value1} sent", { done, value1: translationValue.dms.length })}{left.length > 1 ? t(" · next: {value1}{value2}", { value1: left.slice(1, 4).map((x) => x.name.split(" ")[0]).join(", "), value2: left.length > 4 ? "…" : "" }) : ""}</span>
            <span className="flex min-w-0 flex-col gap-0.5">
              <span className="truncate text-body-medium text-text-primary">{p.name} <a href={`https://x.com/${p.handle}`} target="_blank" rel="noreferrer" className="text-body-2-regular text-text-tertiary hover:underline">@{p.handle}</a></span>
              <span className="truncate text-body-2-regular text-text-tertiary">{fmt(p.followers)} {t("followers")}{p.emailedOn ? (p.emailAnswer === "bounced" ? t(" · the email to them bounced") : t(" · emailed {value1}, no reply yet", { value1: shortDate(p.emailedOn) })) : ""} · {p.bio}</span>
            </span>
            <p className="rounded-xl bg-background-tertiary-default px-3 py-2.5 text-body-regular whitespace-pre-wrap text-text-primary">{dm(p)}</p>
            <div className="flex flex-wrap items-center gap-2">
              <Primary compact variant={opened === p.key ? "secondary" : "primary"} label={t("Copy and open their X")} onClick={() => open(p)} />
              <Primary compact variant={opened === p.key ? "primary" : "secondary"} label={t("Sent · next")} disabled={busy === "dmSent" + p.key} onClick={() => { step("dmSent", { key: p.key }, t("Not saved")); setOpened(""); }} />
              <button type="button" onClick={() => step("setState", { key: p.key, state: "no" }, t("Not saved"))} className="cursor-pointer px-2 text-body-2-medium text-text-tertiary hover:text-text-primary">{t("Not for them")}</button>
            </div>
          </div>
        ) : translationValue.toAdd > 0 ? (
          <div className="flex flex-col items-start gap-3 py-3 pe-3">
            {done > 0 && <p className="text-body-regular text-text-secondary">{t("{done} sent today.", { done })}</p>}
            <Primary compact label={t("Ready today's {value1} DMs", { value1: translationValue.toAdd })} busy={busy === "askToday"} disabled={!!busy} onClick={() => step("askToday")} />
          </div>
        ) : (
          <p className="py-3 pe-3 text-body-regular text-text-secondary">{done ? t("All {done} sent today. Tomorrow: {tomorrow} more.", { done, tomorrow }) : t("No DMs today. Everyone left gets an email or has already been asked.")}</p>
        )}
        <button type="button" onClick={() => warm(!translationValue.warmed)} title={translationValue.warmed ? t("Start at under 10 a day and build up") : t("Skip the warm-up: start at 40 a day")} className="cursor-pointer pb-3 text-start text-body-2-medium text-text-tertiary hover:text-text-primary">{translationValue.warmed ? t("Warm up my X account again") : t("My X account already sends DMs")}</button>
      </Group>
      {(translationValue.withEmail > 0) && <div ref={mailBox} className="scroll-mt-4">
        <Group title={t("Emails")} action={translationValue.sender ? <span className="text-body-2-regular text-text-tertiary">{t("{value1} · {value2} inboxes · about {value3} a day", { value1: translationValue.sender, value2: translationValue.inboxes, value3: translationValue.perDay })}</span> : undefined}>
          <div className="flex flex-col items-start gap-3 py-3 pe-3">
            {translationValue.emailed > 0 && <p className="text-body-regular text-text-secondary">{t("{value1} emailed. One follow-up after 3 days; anyone quiet after 2 days goes on your DM list too.", { value1: fmt(translationValue.emailed) })}</p>}
            {translationValue.emailReady > 0 ? (
              <>
                <p className="text-body-regular text-text-secondary">{fmt(translationValue.emailReady)} {translationValue.emailed ? t("more ") : ""}{t("list an email.")} {translationValue.sender ? t("{value1} spreads them over your inboxes at each one's daily limit.", { value1: translationValue.sender }) : t("They go from your Instantly inboxes, spread at each one's daily limit.")}</p>
                {read ? translationValue.emailPreview.map((x) => { const m = mail(x); return (
                  <div key={x.key} className="w-full rounded-xl bg-background-tertiary-default px-3 py-2.5 text-body-2-regular text-text-primary">
                    <span className="block text-text-tertiary">{t("To {value1} · {value2}", { value1: x.name, value2: x.email })}</span>
                    <span className="block text-body-2-medium">{m.subject}</span>
                    <span className="block whitespace-pre-wrap">{m.body}</span>
                  </div>); })
                  : <button type="button" onClick={() => setRead(true)} className="cursor-pointer text-body-2-medium text-text-secondary hover:text-text-primary">{t("Read the emails")}</button>}
                {read && translationValue.emailReady > translationValue.emailPreview.length && <span className="text-body-2-regular text-text-tertiary">{t("and {value1} more like these, each with their own name and price link", { value1: fmt(translationValue.emailReady - translationValue.emailPreview.length) })}</span>}
                <Primary compact label={tn(translationValue.emailReady, "Send {count} email", "Send {count} emails")} busy={busy === "sendEmails"} disabled={!!busy} onClick={() => step("sendEmails", {}, t("Not sent"))} />
              </>
            ) : <p className="text-body-2-regular text-text-tertiary">{t("Everyone with an email has been emailed.")}</p>}
          </div>
        </Group>
      </div>}
    </>
  );
}

function Person({ p, messageText, busy, onPrice, onState }: { p: Booster; messageText: string; busy: boolean; onPrice: (price: string) => void; onState: (s: Booster["state"]) => void }) {
  const [price, setPrice] = useState("");
  const k = perK(p);
  return (
    <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1.5 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
      <span className="flex min-w-0 flex-1 basis-60 flex-col gap-0.5">
        <span className="truncate text-body-medium text-text-primary">{p.name} <a href={`https://x.com/${p.handle}`} target="_blank" rel="noreferrer" className="text-body-2-regular text-text-tertiary hover:underline">@{p.handle}</a></span>
        <span className="truncate text-body-2-regular text-text-tertiary">{fmt(p.followers)} {t("followers ·")} {p.how === "both" ? t("quoted and reposted") : p.how} {p.launches.length > 1 ? t("{value1} launches", { value1: p.launches.length }) : t("1 launch")} · {p.bio}</span>
      </span>
      {p.state === "picked" || p.state === "price" ? (
        <span className="flex shrink-0 items-center gap-2 text-body-2-regular text-text-secondary">
          <span className="tabular-nums" title={p.note ? t("They wrote: {value1}", { value1: p.note }) : undefined}>{money(p.price ?? 0)}{p.format ? t(" a {value1}", { value1: p.format }) : ""}{Number.isFinite(k) ? t(" · {value1} per 1,000", { value1: money(Math.round(k)) }) : ""}{p.from === "form" ? t(" · from their form") : ""}{p.note ? t(" · note") : ""}</span>
          {p.state === "picked" && <span className="rounded-full bg-background-tertiary-default px-2 py-0.5 text-body-2-medium text-text-primary">{t("Picked")}</span>}
        </span>
      ) : p.state === "asked" ? (
        <span className="flex max-w-full flex-wrap items-center gap-2">
          {p.emailAnswer === "replied" && <span className="text-body-2-medium text-text-primary" title={t("They answered the email: read it in your inbox and type their price here")}>{t("Replied by email")}</span>}
          {p.emailAnswer === "bounced" && <span className="text-body-2-regular text-text-tertiary" title={t("The email didn't arrive: they're on your DM list instead")}>{t("Email bounced")}</span>}
          <button type="button" onClick={() => { void navigator.clipboard?.writeText(messageText); toast(t("Message copied: paste it in their DMs")); }} className="cursor-pointer text-body-2-medium text-text-secondary hover:text-text-primary">{t("Copy message")}</button>
          <input aria-label={t("{value1}'s price", { value1: p.name })} value={price} onChange={(e) => setPrice(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && price.trim()) onPrice(price); }} placeholder={t("Their price")} className="h-9 w-28 rounded-lg bg-background-tertiary-default px-2.5 text-body-2-regular text-text-primary outline-none placeholder:text-text-tertiary" />
          <Primary compact variant="secondary" label={t("Save price")} disabled={!price.trim() || busy} onClick={() => onPrice(price)} />
        </span>
      ) : p.state === "no" ? <button type="button" onClick={() => onState("new")} className="shrink-0 cursor-pointer text-body-2-medium text-text-tertiary hover:text-text-primary">{t("Skipped · undo")}</button>
        : <button type="button" onClick={() => onState("no")} className="shrink-0 cursor-pointer text-body-2-medium text-text-tertiary hover:text-text-primary">{t("Skip")}</button>}
    </div>
  );
}
