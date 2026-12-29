"use client";
import { t, tn, msg, tx } from "@/lib/i18n";
// A play's campaign plan on a real company's own data, in the new look: the old Review's first
// review (components/outbound-campaign.tsx PlanBar + CampaignPlan) on the same route. Load = GET /api/outbound/review
// ?play=<id> (the plan alone, even with no drafts waiting); Plan campaign = POST plan_make (the company's own AI writes it
// on the worker's outbound_write task); Save plan = plan_save (the idea, each variant's framework, soft or hard ask, on or
// off, and each part's spun versions); Ask for changes = plan_changes (written again by its AI); Approve plan =
// plan_approve (its AI then writes each person's email for Drafts' review; nothing is sent from here). Nothing saved =
// blank: a real company never sees the demo's plan. Only for a signed-in company (live-resolve.tsx).
import { RiFileTextLine } from "@remixicon/react";
import { useEffect, useState, type ReactNode } from "react";
import { EmptyState, Status, useFrame } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row, Tabs, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { cents } from "@/lib/money";
import { versions } from "@/pipeline/outbound/spin";
import { area, input, Loading, Note, plural, Problem, send, showSender, useGet } from "./live-bits";
import { tidyPrice } from "@/lib/job-price";

type Part = "subject" | "greeting" | "cta" | "signoff" | "ps" | "optout" | "followup";
type Variant = { key: string; framework: number; framework_name: string; offer: string | null; cta: "soft" | "hard"; sets: Partial<Record<Part, string>>; status: "on" | "stopped"; counts: Record<Part, number>; problems: Partial<Record<Part, string[]>>; problem_count: number; must_fix?: Partial<Record<Part, string[]>>; must_fix_count?: number; cta_mismatch: number };
type Sample = { row_id: string; name: string; company: string; variant: string; subject: string; body: string; followup: string; words: number };
type Plan = { id: string; name: string; status: "writing" | "draft" | "approved" | "on_hold" | "failed"; thesis: string; error: string | null; variants: Variant[]; samples: Sample[]; frameworks: { id: number; name: string; ps: boolean }[] };
type Res = { play: { id: string; name: string }; plan: Plan | null; table_id: string | null; has_offer: boolean };

// The old plan's parts, with its hovers (what each one is and how many versions it wants).
const PARTS: [Part, string, string][] = [
  ["subject", msg("Subject"), msg("1–3 words. No numbers, emoji, “free” or “guarantee”. 5+ versions")],
  ["greeting", msg("Greeting"), msg("{{first_name}} is filled before Review")],
  ["cta", msg("Ask"), msg("Soft: a low-commitment question. Hard: asks for a call. 5+ versions")],
  ["signoff", msg("Sign-off"), msg("Your sending tool fills in the sender's first name for each mailbox")],
  ["ps", msg("PS"), msg("The P.S. proof line. Vary the whole sentence. 5+ versions")],
  ["optout", msg("Opt-out line"), msg("No link. Rotate the reply word (pass, no thanks, stop). 5+ versions")],
  ["followup", msg("Follow-up"), msg("Same thread, 3 days later, under 40 words, one new point. 5+ versions")],
];
// A changed Ask is judged soft or hard once per version on save (pipeline/outbound/campaign.ts judgeAsks): cents at cost.
const JUDGE_CENTS = 0.05;

export function LiveCampaign({ id }: { id: string }) {
  const { openArtifact, openSettings } = useFrame();
  const [poll, setPoll] = useState(0);
  const { d, err, load } = useGet<Res>(`/api/outbound/review?play=${id}`, poll);
  const writing = d?.plan?.status === "writing";
  useEffect(() => setPoll(writing ? 5000 : 0), [writing]);
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState("");
  const make = async () => { setBusy("make"); setProblem(""); const r = await send("/api/outbound/review", { action: "plan_make", table_id: d!.table_id }); if (!r.ok) setProblem(r.error); setBusy(null); await load(); };
  if (!d) return err ? <LoadFailed what={t("this campaign")} onRetry={() => void load()} /> : <Loading />;
  const p = d.plan;
  const title = <PanelTitle title={t("Campaign plan")} sub={d.play.name} right={<Primary label={t("Open play")} variant="ghost" onClick={() => openArtifact(`play:${id}`)} />} />;
  if (!p) {
    const action = !d.has_offer ? <Primary label={t("Set your offer")} variant="secondary" onClick={() => openArtifact("offers")} />
      : !d.table_id ? <Primary label={t("Open play")} variant="secondary" onClick={() => openArtifact(`play:${id}`)} />
      : <Primary busy={busy === "make"} label={busy === "make" ? t("Starting…") : t("Plan campaign")} title={t("Your AI plans 2–4 variants and 5 sample emails; you approve the plan, then each email")} disabled={!!busy} onClick={() => void make()} />;
    const hint = !d.has_offer ? t("The plan is built on your offer and proof.") : !d.table_id ? t("Run the play once: the plan is written for its people.") : t("Your AI writes it · free here.");
    return <div className="flex flex-col gap-4"><PanelTitle title={t("Campaign plan")} sub={d.play.name} right={<span className="flex flex-wrap gap-2"><Primary label={t("Open play")} variant="ghost" onClick={() => openArtifact(`play:${id}`)} />{action}</span>} /><Problem text={problem} /><EmptyState icon={RiFileTextLine} title={t("No campaign plan yet")} hint={tx(hint)} /></div>;
  }
  if (p.status === "writing") return <div className="flex flex-col gap-4">{title}<Group><Row label={t("Your AI is writing the plan and 5 sample emails")} value={<Status size="sm" tone="blue">{t("Writing")}</Status>} /></Group></div>;
  if (p.status === "on_hold") return <div className="flex flex-col gap-4">{title}<Warn>{p.error ? tx(p.error) : t("Waiting for your AI.")}</Warn><div><Primary label={t("Open Your AI")} variant="secondary" onClick={() => openSettings("ai")} /></div></div>;
  if (p.status === "failed") return <div className="flex flex-col gap-4">{title}<Problem text={(p.error ?? t("The plan didn't finish.")).slice(0, 200)} /><div><Primary busy={busy === "make"} label={busy === "make" ? t("Starting…") : t("Plan campaign again")} variant="secondary" disabled={!!busy || !d.table_id} onClick={() => void make()} /></div></div>;
  return <div className="flex flex-col gap-4"><PlanEditor key={p.id + p.status} plan={p} reload={load} openDrafts={() => openArtifact("drafts")} head={(main) => <PanelTitle title={t("Campaign plan")} sub={d.play.name} right={<span className="flex flex-wrap gap-2"><Primary label={t("Open play")} variant="ghost" onClick={() => openArtifact(`play:${id}`)} />{main}</span>} />} /></div>;
}

function PlanEditor({ plan, reload, openDrafts, head }: { plan: Plan; reload: () => Promise<void>; openDrafts: () => void; head: (main: ReactNode) => ReactNode }) {
  const [thesis, setThesis] = useState(plan.thesis);
  const [vs, setVs] = useState(plan.variants);
  const [at, setAt] = useState(plan.variants[0]?.key ?? "A");
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  const [asking, setAsking] = useState(false); const [note, setNote] = useState("");
  const v = vs.find((x) => x.key === at) ?? vs[0];
  const approved = plan.status === "approved";
  const edit = (patch: Partial<Variant>) => { setVs(vs.map((x) => (x.key === v!.key ? { ...x, ...patch } : x))); setDirty(true); setDone(""); };
  const on = plan.variants.filter((x) => x.status === "on");
  // Only what would break an email or name a client without their OK stops the plan; the rest is advice.
  const mustFix = on.reduce((n, x) => n + (x.must_fix_count ?? 0), 0);
  const advice = on.reduce((n, x) => n + x.problem_count, 0) - mustFix;
  const act = async (what: string, body: Record<string, unknown>, ok: string) => {
    setBusy(what); setProblem(""); setDone("");
    const r = await send("/api/outbound/review", body);
    setBusy(null);
    if (!r.ok) return setProblem(r.error);
    setDirty(false); setAsking(false); setNote(""); setDone(ok); await reload();
  };
  if (!v) return <Note>{t("This plan has no variants.")}</Note>;
  const fw = plan.frameworks.find((f) => f.id === v.framework);
  const askVersions = vs.reduce((n, x) => { const was = plan.variants.find((y) => y.key === x.key); return n + ((x.sets.cta ?? "") !== (was?.sets.cta ?? "") ? versions(x.sets.cta ?? "").length : 0); }, 0);
  return (
    <>
      {head(<>{dirty ? <Primary busy={busy === "save"} label={busy === "save" ? t("Saving…") : t("Save plan")} price={tidyPrice(askVersions ? cents(askVersions * JUDGE_CENTS) : undefined)} title={askVersions ? t("Each changed Ask version is checked soft or hard ({value})", { value: tn(askVersions, "{count} version", "{count} versions") }) : undefined} disabled={!!busy}
            onClick={() => void act("save", { action: "plan_save", plan_id: plan.id, thesis, variants: vs.map((x) => ({ key: x.key, framework: x.framework, cta: x.cta, sets: x.sets, status: x.status })) }, t("Saved"))} /> : !approved ? <Primary busy={busy === "approve"} label={busy === "approve" ? t("Approving…") : t("Approve plan")} disabled={!!mustFix || !!busy} title={mustFix ? t("Fix {value} in the versions first", { value: tn(mustFix, "{count} problem", "{count} problems") }) : t("Your AI writes everyone's email from this plan, for your review")}
                onClick={() => void act("approve", { action: "plan_approve", plan_id: plan.id }, t("Approved · emails are being written for your review"))} /> : null}</>)}
      <Problem text={problem} />
      {!approved && !dirty && !mustFix && advice > 0 && <Note>{t("{value} to look at · you can approve as it is", { value: tn(advice, "{count} suggestion", "{count} suggestions") })}</Note>}
      {approved && <Group><Row label={t("Plan approved")} sub={t("Your AI writes each person's email for your review")} value={<Primary label={t("Review drafts")} variant="secondary" compact onClick={openDrafts} />} /></Group>}
      <Group title={t("The idea")}>
        <div className="py-2.5 pe-3"><input aria-label={t("The idea")} title={t("The campaign's idea in one line")} className={`${input} w-full`} value={thesis} onChange={(e) => { setThesis(e.target.value); setDirty(true); }} /></div>
      </Group>
      <Tabs items={vs.map((x) => [x.key, `${x.key} · ${x.framework_name.split(" + ")[0]}${x.status === "stopped" ? " · off" : ""}${x.must_fix_count ? t(" · {value1} to fix", { value1: x.must_fix_count }) : ""}`] as [string, string])} value={v.key} onChange={setAt} />
      <Group title={t("Variant {key}", { key: v.key })}>
        <Row label={t("Framework")}><select aria-label={t("Framework")} className={`${input} min-w-[16rem] max-w-full`} value={v.framework} onChange={(e) => edit({ framework: Number(e.target.value) })}>{plan.frameworks.map((f) => <option key={f.id} value={f.id}>{tx(f.name)}</option>)}</select></Row>
        <Row label={t("Ask")}>
          <span role="radiogroup" aria-label={t("Ask")} className="flex gap-1 rounded-full bg-background-tertiary-default p-1">
            {(["soft", "hard"] as const).map((k) => <button key={k} type="button" role="radio" aria-checked={v.cta === k} title={k === "soft" ? t("A low-commitment question: “Worth a look?” Test this first") : t("Asks for a call or meeting")} onClick={() => edit({ cta: k })} className={`h-8 cursor-pointer rounded-full px-3 text-body-2-medium max-lg:h-10 ${v.cta === k ? "bg-background-primary-default text-text-primary shadow-xs" : "text-text-secondary"}`}>{k === "soft" ? t("Soft ask") : t("Hard ask")}</button>)}
          </span>
        </Row>
        <Row label={t("On")} sub={t("Off: no new people get this variant")}><input type="checkbox" aria-label={t("Variant {key} on", { key: v.key })} className="size-5" checked={v.status === "on"} onChange={(e) => edit({ status: e.target.checked ? "on" : "stopped" })} /></Row>
        {v.offer && <Row label={t("Offer")} sub={v.offer} />}
      </Group>
      <Group title={t("Parts")} action={<span className="text-body-2-regular text-text-tertiary" title={t("Each part's versions mix per person: one per line, or {this|that}")}>{t("Versions mix per person")}</span>}>
        {PARTS.filter(([k]) => k !== "ps" || fw?.ps || (v.sets.ps ?? "").trim()).map(([k, label, hover]) => {
          const must = v.must_fix?.[k] ?? [];
          const bad = [...must, ...(v.problems?.[k] ?? []).filter((x) => !must.includes(x))];
          return (
            <div key={k} className="flex flex-col gap-1.5 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
              <span className="text-body-2-medium text-text-secondary" title={tx(hover)}>{tx(label)} <span className="font-normal text-text-tertiary">· {tn(v.counts?.[k] ?? 0, "{count} version", "{count} versions")}</span></span>
              <textarea aria-label={tx(label)} rows={k === "followup" || k === "ps" ? 3 : 2} className={`${area} min-h-0 font-mono text-body-2-regular`} value={v.sets[k] ?? ""} onChange={(e) => edit({ sets: { ...v.sets, [k]: e.target.value } })} />
              {!dirty && bad.length > 0 && <span className="text-body-2-regular text-text-secondary" title={bad.map((line) => tx(line)).join("\n")}>{must.length ? t("Fix: ") : t("Suggestion: ")}{tx(bad[0]!)}{bad.length > 1 ? t(" · {value} more", { value: bad.length - 1 }) : ""}</span>}
              {!dirty && k === "cta" && v.cta_mismatch > 0 && <span className="text-body-2-regular text-text-secondary">{v.cta === "soft" ? tn(v.cta_mismatch, "{count} version reads hard", "{count} versions read hard") : tn(v.cta_mismatch, "{count} version reads soft", "{count} versions read soft")}</span>}
            </div>
          );
        })}
      </Group>
      {plan.samples.length > 0 && (
        <Group title={t("Samples · {length}", { length: plan.samples.length })}>
          {plan.samples.map((s) => (
            <div key={s.row_id} className="flex flex-col gap-1 border-b border-separator-border py-3 pe-3 last:border-b-0">
              <span className="text-body-2-regular text-text-tertiary">{t("{value1} · {value2}{value3} · {value4} words", { value1: s.variant, value2: s.name, value3: s.company ? ` · ${s.company}` : "", value4: s.words })}</span>
              <span className="text-body-2-medium text-text-primary">{s.subject}</span>
              <p className="whitespace-pre-wrap text-body-2-regular text-text-secondary">{showSender(s.body)}</p>
              {s.followup && <span className="text-body-2-regular text-text-tertiary" title={t("Follow-up, same thread, 3 days later")}>{t("Follow-up: {value1}", { value1: s.followup })}</span>}
            </div>
          ))}
        </Group>
      )}
      {asking && <textarea aria-label={t("What to change")} autoFocus className={area} placeholder={t("What should change?")} value={note} onChange={(e) => setNote(e.target.value)} />}
      {done && <Note>{tx(done)}</Note>}
      <div className="flex flex-wrap items-center gap-2">
        {!dirty && (asking ? <Primary busy={busy === "changes"} label={busy === "changes" ? t("Sending…") : t("Send to your AI")} variant="secondary" disabled={!!busy || !note.trim()} onClick={() => void act("changes", { action: "plan_changes", plan_id: plan.id, note }, t("Sent · your AI is writing the plan again"))} />
                : <Primary label={t("Ask for changes")} variant="ghost" title={t("Your AI rewrites the plan with your note")} onClick={() => setAsking(true)} />)}
        {dirty && <Primary label={t("Undo changes")} variant="ghost" onClick={() => { setThesis(plan.thesis); setVs(plan.variants); setDirty(false); }} />}
      </div>
    </>
  );
}
