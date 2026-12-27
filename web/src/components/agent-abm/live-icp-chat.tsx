"use client";
import { t, msg, tx } from "@/lib/i18n";

// ABM's ICP, asked in the chat. The Chief of staff's first-run pattern (agent-frame/live-first-run.tsx): one question at a time, answered ones
// as quiet lines above with Change, one Continue. Each answer starts from what set-up read about the company
// (fromKnown, as the panel's step 1 does). Save ICP goes through the panel's own save (live-setup.tsx saveIcp, the
// ICPs every agent reads at /api/outbound/icps) with the same rule (a title and a country), sets the buying signals and
// moves set-up to step 2, then opens the panel there. Editing an ICP later stays the panel's form.
import { RiCheckLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { Card, Line, LoadFailed, Primary, Skeleton, Warn } from "@/components/agent-frame/ui";
import { abmLiveFailed, abmLiveReady, flow, retryAbm, useLiveAbmFlow } from "@/lib/abm-flow-store";
import { hireSign, signalsForAll } from "@/lib/abm-flow";
import { COUNTRIES, INDUSTRIES, TITLES } from "@/lib/outbound-filters";
import { NEVER, SIZES, bandsFor, type Icp } from "@/components/outbound-setup";
import { useIcps } from "@/components/abm-flow/who-fits";
import { Multi, Pills, Words, fromKnown, nameFor, saveIcp, signsFrom, validIcp, type Ctx } from "./live-setup";
import { useCompanyProfile } from "@/components/agent-frame/suggest";

type Q = "offer" | "titles" | "size" | "countries" | "industries" | "never" | "signs" | "done";
const ORDER: Q[] = ["offer", "titles", "size", "countries", "industries", "never", "signs"];
const box = "h-10 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-brand";
const sizeWords = (v: Icp) => { const b = bandsFor(v.employees_min, v.employees_max); return b.length ? t("{value}{value2} people", { value: b[0]!.split("–")[0], value2: b.at(-1)!.includes("+") ? "+" : `–${b.at(-1)!.split("–").at(-1)}` }) : ""; };

/** One answered question, as a quiet line above the next (the Chief's first run). */
function Answered({ q, a, onEdit }: { q: string; a: ReactNode; onEdit: () => void }) {
  return (
    <div className="flex items-center gap-2 text-body-2-regular text-text-secondary">
      <RiCheckLine className="size-4 shrink-0 text-accent-500" aria-hidden />
      <span className="shrink-0 text-text-tertiary">{q}</span>
      <span className="min-w-0 truncate text-text-primary">{a}</span>
      <button type="button" onClick={onEdit} className="ms-auto shrink-0 cursor-pointer text-text-tertiary hover:text-text-primary">{t("Change")}</button>
    </div>
  );
}
function Ask({ q, hint, children }: { q: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-2">
      <p className="text-body-medium text-text-primary">{q}</p>
      {hint && <p className="-mt-1 text-body-2-regular text-text-tertiary">{hint}</p>}
      {children}
    </div>
  );
}
const Buttons = ({ children }: { children: ReactNode }) => <div className="flex flex-wrap gap-2 pt-1">{children}</div>;

/** "Set up ABM" in the chat: the ICP asked here when there's none yet; otherwise the set-up panel opens. */
export function LiveSetupStart() {
  const s = useLiveAbmFlow(); const ready = abmLiveReady();
  const { icps } = useIcps();
  const { openArtifact } = useFrame();
  // Decided once: a company with an ICP (or past step 1) goes straight to the panel.
  const [mode, setMode] = useState<"chat" | "panel" | null>(null);
  useEffect(() => {
    if (mode || !ready || !icps) return;
    const chat = !s.setup.done && s.setup.step === 1 && !icps.length;
    setMode(chat ? "chat" : "panel");
    if (!chat) openArtifact("setup");
  }, [mode, ready, icps]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!ready && abmLiveFailed()) return <LoadFailed what="ABM" onRetry={retryAbm} />;
  if (!mode) return <Skeleton rows={2} />;
  if (mode === "panel") return <Line>{t("Opening set up ABM.")}</Line>;
  return <IcpChat />;
}

function IcpChat() {
  const s = useLiveAbmFlow();
  const { reload } = useIcps();
  const { openArtifact } = useFrame();
  const ctx = useView("search.workspace").data?.summary.context as Ctx;
  const known = useCompanyProfile();
  const [v, setV] = useState<Icp>(() => fromKnown(ctx, known));
  // What set-up read and the company profile can land after the first render: start from them while nothing is answered.
  const touched = useRef(false);
  useEffect(() => { if (!touched.current) setV(fromKnown(ctx, known)); }, [ctx, known.ready]); // eslint-disable-line react-hooks/exhaustive-deps
  const [q, setQ] = useState<Q>("offer");
  const [signs, setSigns] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [saved, setSaved] = useState("");
  const set = (x: Icp) => { touched.current = true; setV(x); };
  const at = ORDER.indexOf(q);
  const go = (n: Q) => { touched.current = true; setErr(""); setQ(n); };

  const options = [...new Set([...signalsForAll([v]), ...s.setup.signs])];
  // The signals ticked at first: the panel's own picks (hiring for these titles, pricing visits, money raised for startups).
  useEffect(() => { if (q === "signs" && signs === null) setSigns(s.setup.signs.length ? s.setup.signs : signsFrom(ctx, hireSign(v.titles))); }, [q]); // eslint-disable-line react-hooks/exhaustive-deps

  const sizes = bandsFor(v.employees_min, v.employees_max);
  const setSizes = (x: string[]) => { const on = SIZES.filter((y) => x.includes(y[0])); if (on.length) set({ ...v, employees_min: on[0]![1], employees_max: on[on.length - 1]![2] }); };
  const suggest = TITLES.filter((textValue) => !(v.titles ?? []).includes(textValue)).slice(0, 6);

  const save = async () => {
    if (!validIcp(v) || busy) { setErr(t("Add at least one job title and country")); return; }
    setBusy(true); setErr("");
    const name = nameFor(v);
    const { ok, j } = await saveIcp({ name, fields: v }).catch(() => ({ ok: false, j: {} as { error?: string } }));
    if (!ok) { setBusy(false); setErr(j?.error ?? t("Couldn't save the ICP · try again")); return; }
    flow.setSigns(signs ?? []);
    await reload(); flow.setupStep(2);
    setBusy(false); setSaved(name); setQ("done");
    openArtifact("setup");
  };

  if (q === "done") return (
    <div className="flex flex-col gap-2">
      <Line>{t("ICP saved: {saved}. Next, the goal for the quarter.", { saved: saved })}</Line>
      <div><Primary label={t("Set the goal")} variant="secondary" onClick={() => openArtifact("setup")} /></div>
    </div>
  );

  const answered: ReactNode[] = [];
  if (at > 0) answered.push(<Answered key="o" q={t("Sells")} a={v.offer?.trim() || t("Not set")} onEdit={() => go("offer")} />);
  if (at > 1) answered.push(<Answered key="t" q={t("Titles")} a={(v.titles ?? []).join(", ")} onEdit={() => go("titles")} />);
  if (at > 2) answered.push(<Answered key="s" q={t("Size")} a={sizeWords(v)} onEdit={() => go("size")} />);
  if (at > 3) answered.push(<Answered key="c" q={t("Countries")} a={(v.countries ?? []).join(", ")} onEdit={() => go("countries")} />);
  if (at > 4) answered.push(<Answered key="i" q={t("Industries")} a={(v.industries ?? []).join(", ") || msg("Any")} onEdit={() => go("industries")} />);
  if (at > 5) answered.push(<Answered key="n" q={t("Never contact")} a={(v.never ?? []).join(", ") || t("No one excluded")} onEdit={() => go("never")} />);

  return (
    <Card title={t("Your ICP")} meta={t("{value} of {length}", { value: at + 1, length: ORDER.length })}>
      <div className="flex flex-col gap-3">
        {answered.length > 0 && <div className="flex flex-col gap-1.5">{answered}</div>}

        {q === "offer" && <Ask q={t("What do you sell?")}>
          <form className="flex flex-col gap-2" onSubmit={(e) => { e.preventDefault(); if (v.offer?.trim()) go("titles"); }}>
            <input autoFocus className={box} value={v.offer ?? ""} onChange={(e) => set({ ...v, offer: e.target.value })} placeholder={t("One line")} aria-label={t("What you sell")} />
            <Buttons><Primary label={t("Continue")} disabled={!v.offer?.trim()} onClick={() => go("titles")} /><Primary label={t("Skip")} variant="ghost" onClick={() => go("titles")} /></Buttons>
          </form>
        </Ask>}

        {q === "titles" && <Ask q={t("Which job titles should I reach?")} hint={t("Press Enter after each · similar titles are found too")}>
          <Words label={t("Add a job title")} placeholder={t("Add a title")} value={v.titles ?? []} onChange={(x) => set({ ...v, titles: x })} options={TITLES} />
          {suggest.length > 0 && <div className="flex flex-wrap gap-1.5">
            {suggest.map((textValue) => <button key={textValue} type="button" onClick={() => set({ ...v, titles: [...(v.titles ?? []), textValue] })} className="flex min-h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium text-text-tertiary ring-1 ring-border-button-default ring-dashed hover:bg-background-secondary-hover hover:text-text-primary">+ {tx(textValue)}</button>)}
          </div>}
          <Buttons><Primary label={t("Continue")} disabled={!(v.titles ?? []).length} title={(v.titles ?? []).length ? undefined : t("Add at least one job title")} onClick={() => go("size")} /></Buttons>
        </Ask>}

        {q === "size" && <Ask q={t("How many employees do they have?")} hint={t("Pick bands next to each other")}>
          <Pills label={t("Company size")} options={SIZES.map((x) => x[0])} value={sizes} onChange={setSizes} />
          <Buttons><Primary label={t("Continue")} onClick={() => go("countries")} /></Buttons>
        </Ask>}

        {q === "countries" && <Ask q={t("Which countries?")}>
          <Multi label={t("Countries")} options={COUNTRIES} value={v.countries ?? []} onChange={(x) => set({ ...v, countries: x })} placeholder={t("Search countries")} />
          <Buttons><Primary label={t("Continue")} disabled={!(v.countries ?? []).length} title={(v.countries ?? []).length ? undefined : t("Pick at least one country")} onClick={() => go("industries")} /></Buttons>
        </Ask>}

        {q === "industries" && <Ask q={t("Any industries in particular?")} hint={t("Leave it empty for any industry")}>
          <Multi label={t("Industries")} options={INDUSTRIES} value={v.industries ?? []} onChange={(x) => set({ ...v, industries: x })} placeholder={t("Search industries")} />
          <Buttons><Primary label={(v.industries ?? []).length ? t("Continue") : t("Any industry")} onClick={() => go("never")} /></Buttons>
        </Ask>}

        {q === "never" && <Ask q={t("Who should I never contact?")}>
          <Pills label={t("Never contact")} options={NEVER} value={v.never ?? []} onChange={(x) => set({ ...v, never: x })} />
          <Buttons><Primary label={t("Continue")} onClick={() => go("signs")} /></Buttons>
        </Ask>}

        {q === "signs" && <Ask q={t("Which buying signals matter?")} hint={t("Accounts showing these move up")}>
          <Pills label={t("Buying signals")} options={options} value={signs ?? []} onChange={setSigns} />
          <Buttons><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save ICP")} disabled={busy || !validIcp(v)} title={validIcp(v) ? undefined : t("Add at least one job title and country")} onClick={() => void save()} /></Buttons>
        </Ask>}

        {err && <Warn>{tx(err)}</Warn>}
      </div>
    </Card>
  );
}
