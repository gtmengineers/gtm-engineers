"use client";
import { t, tx } from "@/lib/i18n";

// PR & Media's writing artifacts: the Pitch (subject + shared body once + one opening per journalist, each approved on its
// own; side by side at full width), the Pitches list, Guest posts (list) and one guest post in the Ghost-style canvas.
import { RiCheckLine, RiLoader4Line } from "@remixicon/react";
import { useState } from "react";
import { Status, useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea, Quiet } from "@/components/agent-search/ui";
import { Done, Group, PanelTitle, Primary, Row, Skeleton, Tabs, Toggle } from "../../linkedin/_shared/panels";
import { runFlow } from "../../linkedin/_shared/patterns";
import { Ask, Line, Warn } from "../../linkedin/_shared/cards";
import { useWide } from "./wide";
import type { PrJournalist, PrOpening as Opening, PrPitch, PrPitchView } from "@/contracts/pr";


function OpeningRow({ o, onToggle, sent, big, journalists }: { o: Opening; onToggle: () => void; sent?: boolean; big?: boolean; journalists: PrJournalist[] }) {
  const j = journalists.find((x) => x.id === o.jid)!;
  const blocked = !!o.flag && !o.approved;
  const [out, setOut] = useState(false);
  if (out) return <div className="flex items-center gap-2 px-1 text-body-2-regular text-text-tertiary">{t("Left out of this pitch:")} {j.name}<Quiet onClick={() => setOut(false)}>{t("Undo")}</Quiet></div>;
  return (
    <div className={cx("flex min-w-0 flex-col gap-2 rounded-2xl p-3.5", big ? "bg-background-primary-default shadow-xs ring-1 ring-separator-border" : "bg-background-secondary-default")}>
      <div className="flex items-center gap-2.5">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={j.photo} alt="" className="size-8 shrink-0 rounded-full object-cover" />
        <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{j.name}</span><span className="truncate text-body-2-regular text-text-tertiary">{t("{value1} · latest: {value2}", { value1: j.outlet, value2: j.latest })}</span></span>
        {sent ? <Status size="sm">{t("Sent")}</Status> : o.approved ? <button type="button" onClick={onToggle} className="cursor-pointer"><Status size="sm"><RiCheckLine className="size-3.5" aria-hidden />{t("Approved")}</Status></button> : null}
      </div>
      <AutoTextarea aria-label={t("Opening for {name}", { name: j.name })} defaultValue={o.text} readOnly={sent} className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-body-2-regular text-text-tertiary">
        <span className="tabular-nums">{t("{value1} words", { value1: o.words })}</span>
        <span className={o.usesLatest ? "text-text-secondary" : "text-text-secondary"}>{o.usesLatest ? t("Uses their latest article") : t("Doesn't use their latest article")}</span>
        {o.flag && <span className="text-text-secondary">{o.flag}</span>}
        {!sent && !o.approved && <span className="ms-auto flex items-center gap-1"><Quiet onClick={() => setOut(true)}>{t("Leave out")}</Quiet><Primary label={t("Approve")} variant="secondary" disabled={blocked} title={blocked ? o.flag : undefined} onClick={onToggle} /></span>}
      </div>
    </div>
  );
}

/** The pitch: subject, shared body (editing it takes back approvals), exclusive/embargo, one opening per journalist. */
export function PitchView({ variant }: { variant?: string }) {
  const P = useView("pr.pitch").data?.summary;
  return P ? <PitchViewBody variant={variant} P={P} /> : <Skeleton rows={5} />;
}
function PitchViewBody({ variant, P }: { variant?: string; P: PrPitchView["summary"] }) {
  const { state, openArtifact } = useFrame();
  const wide = useWide();
  const big = state.expanded && wide;
  const [open, setOpen] = useState(P.openings);
  const [spoke, setSpoke] = useState(0);
  const [embargo, setEmbargo] = useState<string | null>(null);
  const [editBody, setEditBody] = useState(variant === "body");
  const [exclusive, setExclusive] = useState(false);
  const sent = variant === "sent" || variant === "over" || variant === "refused";
  const approved = open.filter((o) => o.approved).length;
  if (variant === "loading") return <><PanelTitle title={t("Pitch")} /><Skeleton rows={5} /></>;
  if (variant === "writing") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("EU AI Act hits procurement")} sub="Pitch · Legal tech press · 6 journalists · as Sarah Kim" />
      <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-12 text-center">
        <RiLoader4Line className="size-6 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />
        <p className="text-body-medium text-text-primary">{t("Your AI is writing 6 openings · 3 of 6")}</p>
        <Line>{t("One line each, from the journalist's latest article. You can leave.")}</Line>
      </div>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("EU AI Act hits procurement")} sub={sent ? t("Sent Dec 6 from sarah@fernway.io · {value1}", { value1: variant === "over" ? "20 today, 4 tomorrow 9:15 AM" : variant === "refused" ? "5 of 6 delivered" : "6 journalists" }) : t("Pitch · Legal tech press · {approved} of {length} approved · from sarah@fernway.io", { approved, length: open.length })}
        right={sent ? <Status>{variant === "refused" ? t("Sent 5") : t("Sent 6")}</Status> : <Primary label={t("Send {approved} approved", { approved })} disabled={!approved || variant === "noemail"} title={!approved ? t("Approve at least one opening") : undefined} onClick={() => openArtifact("pitch:sent")} />} />
      {variant === "over" && <Warn>{t("20 sent today. 4 more go tomorrow at 9:15 AM.")}</Warn>}
      {variant === "refused" && <Warn>{"Gmail refused 1 email: mailbox full at the other end (Ben Carter). Others sent."}</Warn>}
      <Group>
        <Row label={t("Spokesperson")} sub={t("Picked per pitch")} value={<span className="flex items-center gap-2 text-body-2-regular text-text-secondary">{/* eslint-disable-next-line @next/next/no-img-element */}<img src={P.spokes[spoke % P.spokes.length]!.photo} alt="" className="size-6 rounded-full object-cover" />{spoke ? `${P.spokes[spoke % P.spokes.length]!.name}, ${P.spokes[spoke % P.spokes.length]!.title.split(" and")[0]}` : "Sarah Kim, Head of Marketing"}{!sent && P.spokes.length > 1 && <Quiet onClick={() => setSpoke((spoke + 1) % P.spokes.length)}>{t("Change")}</Quiet>}</span>} />
        <Row label={t("Subject")} sub={P.subject} value={<span className="text-body-2-regular text-text-tertiary tabular-nums">{t("52 characters")}</span>} />
        <Row label={t("Exclusive")} sub={exclusive ? "Offered to Daniel Reyes until Dec 9; others get it after" : t("Offer it to one journalist first")}><Toggle label={t("Exclusive")} on={exclusive} onChange={setExclusive} disabled={sent} /></Row>
        <Row label={t("Embargo")} sub={embargo ? t("Until {embargo}", { embargo }) : t("None")} value={sent ? undefined : embargo !== null ? <span className="flex items-center gap-1"><input type="date" aria-label={t("Embargo date")} value={embargo} onChange={(e) => setEmbargo(e.target.value)} className="h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-border-button-default" /><Quiet onClick={() => setEmbargo(null)}>{t("Remove")}</Quiet></span> : <Quiet onClick={() => setEmbargo("")}>{t("Set a date")}</Quiet>} />
      </Group>
      <section className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between px-1"><p className="text-body-medium text-text-secondary">{t("Shared body · everyone gets this")}</p>{!sent && !editBody && <Quiet onClick={() => setEditBody(true)}>{t("Edit")}</Quiet>}</div>
        {editBody ? (
          <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
            <AutoTextarea aria-label={t("Shared body")} defaultValue={P.body} className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default" />
            <Warn>{t("Saving changes the email for everyone and takes back {approved} approvals.", { approved })}</Warn>
            <div className="flex gap-2"><Primary label={t("Save for everyone")} onClick={() => { setOpen(open.map((o) => ({ ...o, approved: false }))); setEditBody(false); }} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setEditBody(false)} /></div>
          </div>
        ) : <p className="rounded-2xl bg-background-secondary-default px-4 py-3 text-body-regular text-text-primary">{P.body}<span className="mt-2 block text-body-2-regular text-text-tertiary">{t("68 words · numbers checked against Knowledge")}</span></p>}
      </section>
      <p className="px-1 text-body-medium text-text-secondary">{t("Openings · one per journalist, approved one by one")}</p>
      <div className={cx(big ? "grid grid-cols-2 gap-3 @4xl:grid-cols-3" : "flex flex-col gap-3")}>
        {open.map((o, i) => <OpeningRow key={o.jid} o={o} big={big} sent={sent} journalists={P.journalists} onToggle={() => setOpen(open.map((x, k) => (k === i ? { ...x, approved: !x.approved } : x)))} />)}
      </div>
    </div>
  );
}

export function PitchesView({ variant }: { variant?: string }) {
  const P = useView("pr.pitch").data?.summary;
  return P ? <PitchesViewBody variant={variant} P={P} /> : <Skeleton rows={5} />;
}
function PitchesViewBody({ variant, P }: { variant?: string; P: PrPitchView["summary"] }) {
  const { openArtifact } = useFrame();
  if (variant === "empty") return <><PanelTitle title={t("Pitches")} /><div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center"><p className="text-headline-medium text-text-primary">{t("No pitches yet.")}</p><Primary label={t("Today's story ideas")} onClick={() => openArtifact("ideas")} /></div></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Pitches")} sub="Grouped by week · replies read from sarah@fernway.io (replies to pitches only)" />
      {[["This week", P.pitches.slice(0, 2)], ["Earlier", P.pitches.slice(2)]].map(([w, list]) => (
        <Group key={w as string} title={w as string}>
          {(list as PrPitch[]).map((p) => (
            <Row key={p.id} onClick={() => openArtifact(p.id === "pc1" ? "pitch" : "pitch:sent")} label={p.title} sub={`${p.list} · ${p.sent === "Not sent" ? "not sent" : `sent ${p.sent}`} · ${p.next}`}
              value={<span className="flex gap-4 text-body-2-regular tabular-nums"><span title={t("Sent to")}>{p.n}</span><span className="text-text-secondary" title={t("Opened")}>{t("{value1} opened", { value1: p.opened })}</span><span className="text-text-secondary" title={t("Replied")}>{t("{value1} replied", { value1: p.replied })}</span></span>} />
          ))}
        </Group>
      ))}
    </div>
  );
}

// ------------------------------------------------------------------ Guest posts
export function GuestView({ variant }: { variant?: string }) {
  const P = useView("pr.pitch").data?.summary;
  return P ? <GuestViewBody variant={variant} P={P} /> : <Skeleton rows={5} />;
}
function GuestViewBody({ variant, P }: { variant?: string; P: PrPitchView["summary"] }) {
  const { openArtifact } = useFrame();
  const findMore = runFlow("pr", "guest");
  if (variant === "empty") return <><PanelTitle title={t("Guest posts")} /><div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center"><p className="text-headline-medium text-text-primary">{t("No guest-post sites yet")}</p><Line>{t("Sites that take guest posts on your topics, with the editor named.")}</Line><Primary label={t("Find guest-post sites")} price="$0.05" onClick={() => openArtifact("guest")} /></div></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Guest posts")} sub={t("5 sites · authority from the site's backlinks")} right={<Primary label={t("Find more sites")} price="$0.05" variant="secondary" onClick={findMore} />} />
      {variant === "link-gone" && <Warn>{"The link back to fernway.io is gone from the guest post on legalopsblog.com (checked Dec 6)."}</Warn>}
      <Group>
        {P.guest.map((g) => (
          <Row key={g.id} label={g.site} sub={t("Authority {da} · editor: {editor}", { da: g.da, editor: g.editor })} onClick={g.id === "g3" ? () => openArtifact("guestdoc") : undefined}
            value={<Status size="sm">{variant === "link-gone" && /Live/.test(g.status) ? t("Link gone") : tx(g.status)}</Status>} />
        ))}
      </Group>
      <Ask title={t("Pick a topic for g2.com/blog")} meta="3 ideas" line={t("Leah Morgan edits it. Your AI writes it after she says yes.")} primary={{ label: t("How to run a renewal review in 20 minutes"), result: t("Picked · pitch the editor next") }} secondary={{ label: t("What auditors read in your contracts"), result: t("Picked") }} third={{ label: t("The real cost of switching CLM tools"), result: t("Picked") }} />
    </div>
  );
}

/** One guest post in the Ghost-style canvas with Content Score (same editor as Search). */
export function GuestDocView({ variant }: { variant?: string }) {
  const [tab, setTab] = useState("score");
  const [sentToEditor, setSentToEditor] = useState(false);
  if (variant === "writing") return (
    <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-16 text-center">
      <RiLoader4Line className="size-6 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />
      <p className="text-body-medium text-text-primary">{t("Writing the guest post · usually 2–4 min")}</p>
      <Line>{"For contractnerds.com · your AI (Claude)"}</Line>
    </div>
  );
  return (
    <div className="flex min-h-full gap-6">
      <article className="mx-auto flex w-full max-w-[720px] flex-col gap-5 py-2">
        <p className="text-body-2-regular text-text-tertiary">{"Guest post · contractnerds.com · Sofia Ruiz said yes Dec 2 · 1,240 words"}</p>
        <h1 className="text-[32px] leading-[1.2] font-semibold tracking-tight text-text-primary">{t("How to run a contract renewal review in 20 minutes")}</h1>
        {["Most missed renewals aren't a legal problem. They're a calendar problem: the notice window closed before anyone opened the contract.", "Here's the review we run with small legal teams every quarter. It takes 20 minutes per batch and needs nothing but your contract list and one owner per contract."].map((p) => <p key={p} className="text-[16px] leading-7 text-text-primary">{p}</p>)}
        <h2 className="pt-2 text-[22px] font-semibold text-text-primary">{t("1. Pull everything renewing in the next 90 days")}</h2>
        <p className="text-[16px] leading-7 text-text-primary">{t("Start with the list, not the PDFs. If your contracts live in shared drives, sort by end date and stop at 90 days out.")}</p>
        <h2 className="pt-2 text-[22px] font-semibold text-text-primary">{t("2. Read five clauses only")}</h2>
        <p className="text-[16px] leading-7 text-text-primary">{t("Notice window, price-rise cap, term length, exit fee and owner. Everything else can wait for the full review.")}</p>
      </article>
      <aside className="hidden w-72 shrink-0 flex-col gap-3 @3xl:flex">
        <Tabs items={[["score", t("Content Score")], ["checks", t("Checks")]]} value={tab} onChange={setTab} />
        <div className="rounded-2xl bg-background-secondary-default p-3">
          <div className="flex items-baseline justify-between"><span className="text-body-medium text-text-primary">{t("Content Score")}</span><span className="text-body-2-regular text-text-tertiary">{t("top pages average 74")}</span></div>
          <p className="pt-1 text-[17px] leading-6 font-medium text-text-primary tabular-nums">71</p>
          <span className="mt-1 block h-1.5 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full w-[71%] rounded-full bg-accent-500" /></span>
          <p className="pt-2 text-body-2-regular text-text-tertiary">{t("Scored for $0.06 against the top 10 for “contract renewal review”")}</p>
        </div>
        <Group><Row label="Link back to fernway.io" value={<Status size="sm">1</Status>} /><Row label={t("Competitor named")} value={<Status size="sm">{t("None")}</Status>} /><Row label={t("Words")} value="1,240" /></Group>
        {sentToEditor ? <Done onUndo={() => setSentToEditor(false)}>{t("Sent to Sofia · waiting for her reply")}</Done> : <Primary label={t("Send to Sofia")} variant="secondary" onClick={() => setSentToEditor(true)} />}
        <p className="px-1 text-body-2-regular text-text-tertiary">{t("Once it's live, the link back is checked weekly · $0.003")}</p>
      </aside>
    </div>
  );
}
