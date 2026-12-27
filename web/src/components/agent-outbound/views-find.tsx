"use client";
import { t, msg, tx } from "@/lib/i18n";
// Find leads (one search; large = filter rail left, results right), List plan (the Atishay method as one document),
// and the set-up artifacts Outbound reads from Company: ICP cards, Offers & proof, Never contact. flows.md §3, F0–F2.
import { RiCheckLine, RiCloseLine, RiUploadCloud2Line } from "@remixicon/react";
import { useContext, useState } from "react";
import { PersonAvatar, useFrame, useView } from "@/components/agent-ui/kit";
import { ChatCtx } from "./cards";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row, Toggle, Warn, Skeleton } from "@/components/agent-frame/ui";
import { CompanyTile } from "./grid";
import { Act, Blank, Doc, DocH, DocP, ForLine, PanelTitle, PhoneNote, Primary, Status } from "./ui";

/* ------------------------------------------------------------------ Find leads */

const FILTERS: [string, string, boolean?][] = [
  [msg("Titles"), "Head of Legal Operations, Legal Operations Director"],
  [msg("Seniority"), "Head, Director, VP"],
  [msg("Location"), "United States"],
  [msg("Company size"), "200–2,000"],
  [msg("Industry"), "Healthcare, Logistics, Software"],
  [msg("Revenue"), "Any"],
  [msg("Started in role"), "Any"],
  [msg("Exclude a list"), "Legal ops Q1", true],
];

export function FindView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const [mode, setMode] = useState(variant === "companies" ? "companies" : "people");
  const { openArtifact } = useFrame();
  const found = useView("outbound.find").data;
  if (variant === "empty") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Find leads")} />
      <Seg mode={mode} setMode={setMode} />
      <Blank title={t("Describe who you want, or set filters.")} line={t("Start from an ICP:")} action={<div className="flex flex-wrap items-center gap-2"><Primary label={t("Legal ops ICP")} variant="secondary" onClick={() => openArtifact("find")} /><Primary label={t("Procurement ICP")} variant="secondary" onClick={() => openArtifact("find")} /></div>} />
    </div>
  );
  if (!found) return <Skeleton rows={4} />;
  const companies = mode === "companies";
  const count = variant === "none" ? t("No people match all of these.") : variant === "wide" ? t("About 212,000 match. That's wide; add a filter or plan a list.") : variant === "counting" ? "" : companies ? t("About 1,920 companies match · companies we already have show free") : t("About 3,840 people match");
  const filters = (
    <Group title={t("Filters")} action={<span className="text-body-2-regular text-text-tertiary">{t("Contains · Exact · Exclude")}</span>}>
      {(variant === "none" ? [...FILTERS.slice(0, 6), ["Started in role", "Less than 6 months"] as [string, string], FILTERS[7]!] : FILTERS).filter((f) => !companies || !["Titles", "Seniority", "Started in role"].includes(f[0])).map(([k, v, ex]) => (
        <Row key={k} label={tx(k)} sub={v === "Any" ? undefined : <span>{ex ? t("Not in: {v}", { v }) : v}</span>} value={v === "Any" ? <span className="text-body-2-regular text-text-tertiary">{t("Any")}</span> : undefined} />
      ))}
    </Group>
  );
  const results = variant === "none" ? (
    <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-4">
      <Line>{t("Closest: drop \"Started in role < 6 months\" (adds about 1,100).")}</Line>
      <div><Primary label={t("Drop it")} onClick={() => openArtifact("find")} /></div>
    </div>
  ) : variant === "counting" ? (
    <Skeleton rows={3} />
  ) : (
    <Group title={companies ? t("First 25 companies") : t("First 25 people")} action={<span className="text-body-2-regular text-text-tertiary">{t("From: Our company index")}</span>}>
      {found.rows.slice(0, expanded ? 14 : 6).map((l) => companies ? (
        <Row key={l.id} label={<span className="flex items-center gap-2"><CompanyTile name={l.company} />{l.company}</span>} sub={t("{domain} · {value} people · {city}", { domain: l.domain, value: l.employees.toLocaleString("en-US"), city: l.city })} value={<Status size="sm">{t("US")}</Status>} />
      ) : (
        <Row key={l.id} label={<span className="flex items-center gap-2"><PersonAvatar name={l.name} size="xs" />{l.name}</span>} sub={`${l.title} · ${l.company} · ${l.city}`} />
      ))}
    </Group>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Find leads")} sub={<span className="tabular-nums">{count}</span>} right={variant !== "none" && variant !== "counting" ? <Primary label={variant === "huge" ? t("Save all 38,400") : companies ? t("Save 100 companies to a new list") : t("Save 100 to a new list")} price={variant === "huge" ? "$384" : companies ? "$0.50" : "$1.00"} onClick={() => openArtifact(variant === "huge" ? "list:huge" : "list")} /> : undefined} />
      <Seg mode={mode} setMode={setMode} />
      <ForLine icp="Legal ops" />
      {expanded ? <div className="grid gap-4 @3xl:grid-cols-[320px_minmax(0,1fr)]">{filters}{results}</div> : <>{filters}{results}</>}
      {expanded && <PhoneNote what={t("see the filter rail and results side by side")} />}
    </div>
  );
}

function Seg({ mode, setMode }: { mode: string; setMode: (m: string) => void }) {
  return (
    <div role="radiogroup" aria-label={t("Find")} className="flex w-fit gap-1 rounded-full bg-background-tertiary-default p-1">
      {[["people", t("People")], ["companies", t("Companies")]].map(([k, l]) => (
        <button key={k} type="button" role="radio" aria-checked={mode === k} onClick={() => setMode(k!)} className={cx("h-8 cursor-pointer rounded-full px-4 text-body-2-medium max-lg:h-10", mode === k ? "bg-background-primary-default text-text-primary shadow-xs" : "text-text-secondary")}>{l}</button>
      ))}
    </div>
  );
}

/* ------------------------------------------------------------------ List plan */


export function PlanView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const step = variant === "who" || variant === "broad" ? 1 : variant === "market" ? 2 : variant === "pull" ? 4 : variant === "fit" ? 5 : variant === "segments" ? 6 : variant === "people" ? 7 : variant === "done" ? 8 : 3;
  const broad = variant === "broad";
  const sample = [["Keep", 24], ["Unsure", 9], ["Drop", 7]] as const;
  const sources = useView("outbound.plan").data?.rows;
  const { openArtifact } = useFrame();
  const { push } = useContext(ChatCtx);
  if (!sources) return <Skeleton rows={4} />;
  const body = (
    <>
      <section className="flex flex-col gap-2">
        <DocH>{t("Who")}</DocH>
        <DocP>{t("In-house legal at US freight and logistics firms, 200–5,000 people. Why now: contract volume with carriers renews every quarter and most teams still redline by email.")}</DocP>
        {broad && <Warn>{t("This is very broad (about 210,000). Pick one industry or a region.")}</Warn>}
      </section>
      {step >= 2 && (
        <section className="flex flex-col gap-2">
          <DocH>{t("Market")}</DocH>
          <DocP>{t("About 4,100 companies. That's")} <b className="font-medium">{t("Focused")}</b>{t(": segments of 1–5k, about 1,000 a day.")}</DocP>
        </section>
      )}
      {step >= 3 && (
        <section className="flex flex-col gap-2">
          <DocH>{t("Where they're listed")}</DocH>
          <Group>
            {sources.map((s) => (
              <Row key={s.name} label={s.name} className={s.state === "off" ? "opacity-60" : undefined}
                sub={s.state === "pulled" && step >= 4 ? t("{use} · pulled {rows}", { use: s.use, rows: s.rows }) : s.use}
                value={s.state === "off" ? undefined : s.state === "pulled" && step >= 4 ? <Status tone="good" size="sm">{t("Pulled")}</Status> : <Act label={t("Preview")} variant="secondary" price={s.price} done={t("Previewing 10 rows")} undo={false} />} />
            ))}
          </Group>
        </section>
      )}
      {step >= 5 && (
        <section className="flex flex-col gap-2">
          <DocH>{t("Fit, in plain words")}</DocH>
          <ul className="flex list-disc flex-col gap-1 ps-5 text-[16px] leading-7 text-text-primary">
            <li>{t("Moves freight in the US with its own fleet or as a 3PL")}</li><li>{t("Has an in-house lawyer or a contracts team")}</li><li>{t("200–5,000 people")}</li>
          </ul>
          <div className="flex flex-wrap gap-2">{sample.map(([k, n]) => <Status key={k} tone={k === "Keep" ? "good" : k === "Unsure" ? "amber" : "neutral"}>{k} {n}</Status>)}<span className="text-body-2-regular text-text-tertiary">{t("40-row sample · $0.02")}</span></div>
        </section>
      )}
      {step >= 6 && (
        <section className="flex flex-col gap-2">
          <DocH>{t("Facts and segments")}</DocH>
          <Group>
            <Row label="Mid-size carriers" sub={t("Contract volume with carriers")} value="210" />
            <Row label={t("3PLs")} sub={t("Customer contracts per lane")} value="140" />
            <Row label={t("Brokers")} sub={t("Carrier onboarding paperwork")} value="88" />
          </Group>
          <DocP className="text-text-secondary">{t("Facts added: Has a GC (yes/no) · Fleet size band · Hiring legal.")}</DocP>
        </section>
      )}
      {step >= 8 && (
        <section className="flex flex-col gap-2">
          <DocH>{t("List score 78")}</DocH>
          <Group><Row label={t("Fit")} value="85" /><Row label={t("Niche")} value="80" /><Row label={t("Emails")} value="70" sub={t("Weakest part: 131 without a verified email")} /></Group>
        </section>
      )}
      <section className="flex flex-col gap-2">
        <DocH>{t("People path")}</DocH>
        <DocP className="text-text-secondary">{t("2 people per company: Head of Legal Ops, General Counsel. No named person → info@ for 31 local companies, no greeting.")}</DocP>
      </section>
    </>
  );
  return (
    <div className="flex flex-col gap-4">
      {!expanded ? <PanelTitle title={t("List plan · Logistics legal")} sub={t("Step {value} of 7 · {value2}", { value: Math.min(step, 7), value2: step >= 8 ? t("done") : step === 3 ? t("You approve the plan") : t("in progress") })} right={step === 3 && !broad ? <span className="flex flex-wrap gap-2"><Primary label={t("Approve the plan")} price="$3.10 to pull" onClick={() => openArtifact("plan:pull")} /><Primary label={t("Edit")} variant="ghost" onClick={() => push([{ say: t("What should change in the plan?"), card: { k: "input", title: t("Change the plan"), placeholder: t("Only 3PLs, 500+ people"), primary: msg("Update the plan") } }])} /></span> : undefined} /> : step === 3 && !broad && <PanelTitle title={t("List plan")} right={step === 3 && !broad ? <span className="flex flex-wrap gap-2"><Primary label={t("Approve the plan")} price="$3.10 to pull" onClick={() => openArtifact("plan:pull")} /><Primary label={t("Edit")} variant="ghost" onClick={() => push([{ say: t("What should change in the plan?"), card: { k: "input", title: t("Change the plan"), placeholder: t("Only 3PLs, 500+ people"), primary: msg("Update the plan") } }])} /></span> : undefined} />}
      {expanded ? (
        <>
          <Doc title={t("List plan · Logistics legal")} meta={t("For: Legal ops · Step {value1} of 7 · $3.10 to pull · Dec 6", { value1: Math.min(step, 7) })} wide>{body}</Doc>
          <PhoneNote what={t("see the plan with its table")} />
        </>
      ) : (
        <div className="flex flex-col gap-4 rounded-2xl bg-background-primary-default px-4 py-4">{body}</div>
      )}
    </div>
  );
}

/* ------------------------------------------------------------------ ICPs, offers, never contact (Company, shared) */

export function IcpsView({ variant }: { variant?: string }) {
  const [used, setUsed] = useState(false);
  const { push } = useContext(ChatCtx);
  const icps = useView("outbound.icps").data?.rows;
  if (!icps) return <Skeleton rows={4} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title="ICPs" sub={t("From fernway.io · shared by every agent (Company › ICPs)")} right={variant === "teammate" ? undefined : <span className="flex flex-wrap gap-2"><Primary label={t("Add an ICP")} variant="ghost" onClick={() => push([{ say: t("Who's the new ICP for?"), card: { k: "input", title: t("Add an ICP"), placeholder: t("Heads of procurement at US hospitals, 500+ people"), primary: msg("Draft the ICP") } }])} />{!used && <Primary label={t("Use these 2 ICPs")} onClick={() => setUsed(true)} />}</span>} />
      {icps.map((i) => (
        <Group key={i.id} title={i.name} action={<span className="text-body-2-regular text-text-tertiary tabular-nums">{i.count}</span>}>
          <Row label={t("Titles")} value={<span className="text-body-regular">{i.titles}</span>} />
          <Row label={t("Industries")} value={<span className="text-body-regular">{i.industry}</span>} />
          <Row label={t("Size")} value={i.size} />
          <Row label={t("Countries")} value={i.where} />
        </Group>
      ))}
      {variant === "teammate" && <Line>{t("Only admins can change ICPs.")}</Line>}
      {used && <Done onUndo={() => setUsed(false)}>{t("Using these 2 ICPs")}</Done>}
    </div>
  );
}

export function OffersView() {
  const [pick, setPick] = useState(0);
  const { push } = useContext(ChatCtx);
  const offers = ["Cut carrier contract review from a week to a day.", "Every clause and approval in one place, not 40 email threads.", "See which carrier contracts renew next quarter, in one view."];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Offers & proof")} sub={t("Company › Offers & proof · read by Outbound and ABM")} />
      <Group title={t("Offer (one line + link)")}>
        {offers.map((o, i) => (
          <Row key={o} label={o} sub={i === 0 ? "fernway.io/carriers" : undefined} onClick={() => setPick(i)} value={pick === i ? <RiCheckLine className="size-5 text-accent-600" aria-label={t("Picked")} /> : <span className="size-5" />} />
        ))}
      </Group>
      <Group title={t("Proof")}><Row label="Kestrel Logistics" sub={t("860 people · review time down 41% in one quarter")} /><Row label={t("Add a customer result")} sub={t("Client, size, result, time")} value={<Primary label={t("Add")} variant="secondary" onClick={() => push([{ say: t("Tell me the result."), card: { k: "input", title: t("Add a customer result"), placeholder: t("Client, size, result, time"), primary: msg("Add the result") } }])} />} /></Group>
    </div>
  );
}

export function NeverView() {
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Never contact")} sub={t("One list for Outbound and ABM · 1,204 customers · 6 domains")} />
      <label className="flex cursor-pointer items-center gap-3 rounded-2xl border border-dashed border-border-button-default bg-background-secondary-default px-4 py-5">
        <RiUploadCloud2Line className="size-6 text-foreground-icon-tertiary" aria-hidden />
        <span className="flex flex-col"><span className="text-body-medium text-text-primary">{t("Drop your customer list")}</span><span className="text-body-2-regular text-text-tertiary">{t("CSV or Excel · emails or domains")}</span></span>
        <input type="file" className="sr-only" aria-label={t("Upload customers")} />
      </label>
      <Group title={t("Domains")}>
        {["fernway.io", "kestrellogistics.com", "copperlinehealth.com", "competitor-a.com", "competitor-b.com", t("gmail.com (personal)")].map((d) => <Row key={d} label={d} value={<button type="button" aria-label={t("Remove {d}", { d })} className="flex size-9 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-secondary-hover"><RiCloseLine className="size-4" aria-hidden /></button>} />)}
      </Group>
      <Group title={t("Rules")}><Row label={t("Skip anyone emailed in the last 90 days by another list")}><Toggle label={t("Skip recently emailed")} on /></Row><Row label={t("Opted out and bounced stay here for good")} /></Group>
    </div>
  );
}
