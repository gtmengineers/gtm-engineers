"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// First-run setup in the new frame (/agent/start, when New Search is on). The same questions and the same store actions
// as the old /start (components/setup-chat.tsx: startSetupSite, sendSetupBuyers, saveSetupIcps, toggleSetupAgent,
// goChat, finishOnboarding), in the chat-first look: grey replies, white answers, cards, a floating composer where you
// type. Calm pass: one centred column, the Chief of staff, one question at a time, Step N of 5. Your AI isn't asked here (research rule: ask at the step that needs it); it's
// shown as asked before the first draft, with Connect now for anyone who wants to.
import { runAction } from "@/components/agent-ui/kit";
import { isLive as isLiveMode } from "@/lib/mode";
import { liveAccount } from "./live-account";
import { AddMoneyButton, AddMoneyHost } from "./add-money";
import { RiArrowLeftSLine, RiCheckLine, RiCloseLine } from "@remixicon/react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Select, SelectItem } from "@/components/agent-ui/base/select/select";
import { AgentAvatar, Block } from "@/components/agent-ui/kit";
import { AGENTS } from "./app";
import { cx } from "@/components/agent-ui/utils/cx";
import { brandLogoSrc } from "./support";
import {
  SETUP_AGENTS, SETUP_NAMES, WHAT, aiLater, chatStage, finishOnboarding, goChat, readFailLine, saveSetupIcps, sendSetupBuyers, startSetupSite, toggleSetupAgent,
  type Setup, type SetupIcp,
} from "./setup-model";
import { useAI } from "@/lib/ai-connections";
import { track } from "@/lib/analytics";
import { gtm, useGtm } from "@/lib/gtm";
import { ICP_COUNTRIES, ICP_INDUSTRIES, ICP_SIZES, shortIcpName, sizeLabel } from "@/lib/icp-split";
import { changeMarket, followSiteRead } from "@/lib/site-read-client";
import { COUNTRY_NAMES, languageOf } from "@/lib/countries";
import { safeHttpUrl, stepLine } from "@/lib/site-read";
import { useLoaded, useStore } from "@/lib/store";
import { store } from "@/lib/store/state";
import { act } from "./workspace";
import type { AgentId } from "@/lib/types";
import { BrandMark, SiteLogo, aiNameOf } from "./logos";
import { Primary, Quiet } from "./ui";
import { RunningDot } from "@/components/agent-ui/kit";
import { useThemeParam } from "@/components/agent-frame/url";

type Stage = ReturnType<typeof chatStage>;
const ORDER: Stage[] = ["website", "company", "buyers", "icps", "competitors", "agents", "ai"];
const PHASES: [string, Stage[]][] = [[msg("Website"), ["website"]], [msg("Company"), ["company"]], [msg("Buyers"), ["buyers", "icps"]], [msg("Competitors"), ["competitors"]], [msg("Agents"), ["agents"]], [msg("Start"), ["ai"]]];
const field = "h-11 w-full min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring lg:h-10";

export function StartApp() {
  const s = useStore(); const loaded = useLoaded(); const g = useGtm();
  const o = s.onboard ?? {}; const c = s.context;
  const stage = chatStage(s); const at = ORDER.indexOf(stage);
  useThemeParam();   // ?theme=dark shows dark without saving it (Phase A gallery)
  useEffect(() => { document.title = t("Set up · GTM Engineers"); }, []);
  // Done already: straight to Search.
  useEffect(() => { if (loaded && s.setup === "done") location.replace("/agent/search"); }, [loaded, s.setup]);
  // The brand and the first plan's starters are built from the site as soon as it's read (as on the old screen).
  useEffect(() => { if (c && g.firstRun.stage === "idle") gtm.makeFirstRun(); }, [c, g.firstRun.stage]);
  useEffect(() => { if (loaded) track("onboarding_step", { step: stage }); }, [stage, loaded]);
  // A managed link (?managed=1) for a company its team already set up: the last step, with everything shown.
  useEffect(() => { if (loaded && c && !o.managed && new URLSearchParams(location.search).get("managed") === "1") act.setOnboard({ managed: true }); }, [loaded, !!c]);   // eslint-disable-line react-hooks/exhaustive-deps
  if (!loaded || s.setup === "done") return <div className="flex h-dvh items-center justify-center bg-background-secondary-default"><AgentAvatar tint="sand" agent="chief" size="lg" /></div>;

  const domain = c?.site ?? s.siteRead?.domain ?? "";
  const agents = (o.agents ?? []).filter((a): a is Setup => (SETUP_AGENTS as AgentId[]).includes(a));
  const comps = s.competitors.filter((x) => x.on);
  // The answers so far: quiet grey lines above the question (calm pass).
  const answers: [Stage, string, string][] = [
    ["website", msg("Website"), domain],
    ["company", msg("Company"), c ? [c.company, c.offerings.slice(0, 3).join(", ")].filter(Boolean).join(" · ") : ""],
    ["buyers", msg("Buyers"), (o.icps?.length ? o.icps.map((x) => x.name || shortIcpName(x)).join(" · ") : o.buyersText ?? "")],
    ["competitors", msg("Competitors"), comps.length ? comps.map((x) => x.domain).join(", ") : msg("None yet")],
    ["agents", msg("Agents"), agents.map((a) => AGENTS.find((x) => x.id === a)?.name ?? SETUP_NAMES[a] ?? a).join(", ")],
  ];
  const shown = answers.filter(([st]) => ORDER.indexOf(st) < at && !(st === "buyers" && stage === "icps"));
  // On the last step each answer can be changed from here (the one review screen; managed customers start here).
  const change = (st: Stage) => { act.setOnboard({ managed: false }); if (location.search.includes("managed")) history.replaceState(null, "", "/agent/start"); goChat(st === "website" ? "company" : st); };
  const step = Math.min(5, PHASES.findIndex(([, st]) => st.includes(stage)) + 1);
  const back = at > 0 ? ORDER[at - 1]! : null;
  const Q: Record<Stage, [string, string]> = {
    website: [msg("What's your website?"), msg("We read it to learn what you sell, who you sell to and who you compete with.")],
    company: [c ? msg("Is this right?") : t("Reading {domain}…", { domain }), c ? t("From {domain}. Change anything that's off.", { domain }) : msg("Products, buyers, brand and competitors. About a minute.")],
    buyers: [msg("Who do you sell to?"), msg("Several kinds of buyer is fine. Plain words work.")],
    icps: [t("{value1}. Check each one.", { value1: (o.icps?.length ?? 0) === 1 ? t("One kind of buyer") : t("{value1} kinds of buyer", { value1: o.icps?.length ?? 0 }) }), msg("Outbound and ABM use these. Change them any time.")],
    competitors: [msg("Who do you compete with?"), msg("Tick the ones we found, or add any.")],
    agents: [msg("Who should start?"), msg("Nothing that costs money is picked for you.")],
    ai: o.managed ? [msg("Your setup is ready."), msg("Your GTM Engineers team set this up. Change anything that's off, then open your workspace.")] : [msg("You're set."), msg("Your AI writes the drafts on your own Claude or ChatGPT. We ask for it before your first draft.")],
  };
  const [q, hint] = Q[stage];
  return (
    <div className="flex min-h-dvh flex-col bg-background-secondary-default">
      <AddMoneyHost />
      <main className="flex flex-1 items-start justify-center overflow-y-auto px-4 pt-[max(1.5rem,env(safe-area-inset-top))] pb-10 sm:items-center">
        <div className="flex w-full max-w-[560px] flex-col gap-6">
          <div className="flex flex-col items-center gap-2 text-center">
            <AgentAvatar tint="sand" agent="chief" size="lg" state={stage === "ai" ? "done" : stage === "company" && !c ? "thinking" : "idle"} />
            <span className="text-body-medium text-text-secondary">{t("Chief of staff")}</span>
          </div>
          {stage !== "ai" && (
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between gap-3">
                {back ? <button type="button" onClick={() => goChat(back === "icps" ? "buyers" : back)} className="-ms-2 flex min-h-10 cursor-pointer items-center gap-1 rounded-lg px-2 text-body-regular text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Back")}</button> : <span />}
                <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("Step {step} of 5", { step })}</span>
              </div>
              <span className="block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default" aria-hidden><span className="block h-full rounded-full bg-accent-500 transition-[width]" style={{ width: `${(step / 5) * 100}%` }} /></span>
            </div>
          )}
          {shown.length > 0 && (
            <dl className="flex flex-col gap-1">
              {shown.map(([st, k, v]) => v && <div key={st} className="flex items-center gap-3 text-body-regular"><dt className="w-24 shrink-0 text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 truncate text-text-secondary">{v}</dd>{stage === "ai" && st !== "website" && <dd className="shrink-0"><button type="button" onClick={() => change(st)} title={t("Change {value1}", { value1: k.toLowerCase() })} className="-me-2 min-h-10 shrink-0 cursor-pointer rounded-lg px-2 text-body-2-regular text-text-tertiary hover:bg-background-tertiary-default hover:text-text-primary">{t("Change")}</button></dd>}</div>)}
            </dl>
          )}
          <div className="flex flex-col gap-2">
            <h1 className="text-title-1-semibold text-text-primary">{q}</h1>
            <p className="text-body-regular text-text-secondary">{hint ? tx(hint) : undefined}</p>
          </div>
          {(stage === "website" || stage === "buyers") && <StepInput stage={stage} />}
          {stage === "company" && <CompanyCard />}
          {stage === "icps" && <IcpCards />}
          {stage === "competitors" && <CompetitorsCard />}
          {stage === "agents" && <AgentsCard />}
          {stage === "ai" && <FinishCard />}
        </div>
      </main>
    </div>
  );
}

/** The website, then who you sell to: the field and its button right under the question. Never prefilled. */
function StepInput({ stage }: { stage: Stage }) {
  const s = useStore(); const o = s.onboard ?? {}; const c = s.context;
  const site = stage === "website";
  const [v, setV] = useState(site ? "" : o.buyersText ?? "");
  const [err, setErr] = useState("");
  useEffect(() => { setV(site ? "" : o.buyersText ?? ""); setErr(""); }, [stage]); // eslint-disable-line react-hooks/exhaustive-deps
  const guess = !site ? (c?.buyers ?? "").trim() : "";
  const send = () => { if (!v.trim()) return; if (site) setErr(startSetupSite(v)); else sendSetupBuyers(v, o, c?.country); };
  return (
    <form className="flex flex-col gap-2" onSubmit={(e) => { e.preventDefault(); send(); }}>
      <div className="flex flex-col gap-2 sm:flex-row">
        {site
          ? <input autoFocus aria-label={t("Your website")} aria-invalid={!!err} placeholder="yourcompany.com" value={v} onChange={(e) => { setV(e.target.value); setErr(""); }} inputMode="url" autoCapitalize="off" autoCorrect="off" className={cx(field, "h-12 text-[16px] lg:h-12")} />
          : <textarea autoFocus rows={3} aria-label={t("Who you sell to")} placeholder={t("e.g. Legal ops at mid-size companies in the US")} value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); } }} className={cx(field, "h-auto resize-none py-3 text-[16px] lg:h-auto")} />}
        <Button type="submit" disabled={!v.trim()} title={!v.trim() ? (site ? t("Type your website first") : t("Say who you sell to first")) : undefined} className="h-12 shrink-0 px-5 sm:self-start">{site ? t("Read my site") : t("Continue")}</Button>
      </div>
      {err && <p role="alert" className="text-body-2-regular text-text-secondary">{tx(err)}</p>}
      {guess && guess !== v.trim() && (
        <button type="button" onClick={() => setV(guess)} title={t("Use this, then edit it")} className="w-fit text-start text-body-regular text-text-tertiary hover:text-text-secondary">{t("From your site:")} <span className="text-text-secondary underline decoration-dotted">{guess}</span></button>
      )}
    </form>
  );
}

function ReadLines() {
  const s = useStore(); const r = s.siteRead;
  if (!r) return <p className="flex items-center gap-2 text-body-regular text-text-secondary"><RunningDot />{t("Reading your site…")}</p>;
  if (r.status === "done") return null;
  return (
    <ul className="flex flex-col gap-1.5" aria-live="polite">
      {r.steps.map((x) => (
        <li key={x.key} className={cx("flex items-center gap-2 text-body-2-regular", x.state === "done" ? "text-text-secondary" : x.state === "failed" ? "text-text-secondary" : x.state === "running" ? "text-text-primary" : "text-text-tertiary")}>
          {x.state === "running" ? <RunningDot /> : x.state === "done" ? <RiCheckLine className="size-4 text-text-secondary" aria-hidden /> : x.state === "failed" ? <RiCloseLine className="size-4" aria-hidden /> : <span className="mx-1.5 size-1.5 rounded-full bg-text-tertiary" aria-hidden />}
          {stepLine(x)}
        </li>
      ))}
    </ul>
  );
}

function CompanyCard() {
  const s = useStore(); const g = useGtm(); const c = s.context;
  const b = g.creatives.brand; const logo = (b ? brandLogoSrc(b) : null) ?? safeHttpUrl(b?.logoUrl);
  const domain = c?.site ?? s.siteRead?.domain ?? "";
  const failed = s.siteRead?.status === "failed";
  // No name from the site (a refused read gives "Gtmengineers" from the address): the company's own name, when its
  // website is this one. Only replaces the guess, never something typed.
  const guess = c ? c.site.replace(/^www\./, "").split(".")[0]!.replace(/^./, (x) => x.toUpperCase()) : "";
  const guessed = !!c && c.company === guess;
  useEffect(() => {
    if (!guessed) return; let on = true;
    liveAccount().then((j) => {
      const host = (x: string) => x.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
      const ws = (j?.workspaces ?? []).find((w: { id: string }) => w.id === j?.current) as { name?: string } | undefined;
      const name = (ws?.name ?? "").trim();
      if (on && name && !/^(this )?workspace$/i.test(name) && j?.domain && host(j.domain) === host(c!.site) && store.get().context?.company === guess) act.editContext({ company: name });
    }).catch(() => {});
    return () => { on = false; };
  }, [guessed]);   // eslint-disable-line react-hooks/exhaustive-deps
  if (!c) return <Block tag={t("Reading")} title={domain}><ReadLines /></Block>;
  return (
    <Block tag={t("Company")} title={c.company || domain}
      footer={<>{s.readingSite && <span className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RunningDot />{t("Still reading · the rest fills in by itself")}</span>}<span className="sm:ms-auto"><Primary label={t("Looks right")} disabled={!c.company.trim()} onClick={() => { if (c.countryGuessed) act.setMarket(c.country, c.language); goChat("buyers"); }} /></span></>}>
      <div className="flex flex-col gap-3">
        {failed && (
          <div role="status" className="flex flex-col gap-2 rounded-xl bg-background-secondary-default text-text-secondary px-3 py-2 text-body-2-regular">
            <span>{readFailLine(s.siteRead?.error, s.siteRead?.domain)}</span>
            {/credit|wallet/i.test(s.siteRead?.error ?? "") && <span className="flex gap-2"><AddMoneyButton /><Quiet onClick={() => { const d = s.siteRead?.domain ?? domain; if (!d) return; act.rereadSite(d); void followSiteRead(d); }}>{t("Read my site again")}</Quiet></span>}
          </div>
        )}
        <div className="flex items-center gap-3">
          {/* eslint-disable-next-line @next/next/no-img-element */}
          {logo ? <span className="flex size-10 shrink-0 items-center justify-center overflow-hidden rounded-xl bg-white ring-1 ring-inset ring-black/8"><img src={logo} alt="" referrerPolicy="no-referrer" className="size-[78%] object-contain" /></span> : <SiteLogo domain={domain} size={40} />}
          <input aria-label={t("Company name")} title={t("Your company's name, as agents write it")} placeholder={t("Company name")} value={c.company} onChange={(e) => act.editContext({ company: e.target.value })} className={cx(field, "text-headline-medium font-semibold")} />
        </div>
        <Row label={t("What you do")}><textarea aria-label={t("What you do")} rows={2} className={cx(field, "h-auto resize-none py-2.5 lg:h-auto")} value={c.pitch ?? ""} placeholder={t("What your company does, in one line")} onChange={(e) => act.editContext({ pitch: e.target.value })} /></Row>
        <Row label={t("What you sell")}><Tags label={t("What you sell")} value={c.offerings.filter((x) => x.trim())} onChange={(offerings) => act.editContext({ offerings })} placeholder={t("Add a product or service")} /></Row>
        <Row label={t("Main market")} hint={s.siteRead?.market?.signals?.length ? t("From your site: {value1}", { value1: s.siteRead.market.signals.slice(0, 3).join(", ") }) : t("Competitors are looked up here")}>
          <Select aria-label={t("Main market")} size="sm" selectedKey={c.country} onSelectionChange={(k) => void changeMarket(c.site, String(k), languageOf(String(k)))} popoverClassName="min-w-52" className="w-full sm:max-w-[240px]">
            {[...new Set([c.country, ...COUNTRY_NAMES])].map((x) => <SelectItem key={x} id={x}>{x}</SelectItem>)}
          </Select>
          {c.countryGuessed && <span className="text-body-2-regular text-text-tertiary">{t("our guess")}</span>}
        </Row>
      </div>
    </Block>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1 sm:flex-row sm:items-start sm:gap-3">
      <span className="text-body-2-medium text-text-secondary sm:w-32 sm:shrink-0 sm:pt-2.5" title={hint ? tx(hint) : undefined}>{tx(label)}</span>
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  );
}

/** Chips with × and a box to add more (Enter or comma adds; leaving the box adds what's typed). */
function Tags({ label, value, onChange, placeholder, options, empty }: { label: string; value: string[]; onChange: (v: string[]) => void; placeholder: string; options?: string[]; empty?: string }) {
  const [textValue, setT] = useState("");
  const listId = options ? t("st-{value1}", { value1: label.replace(/\W+/g, "-").toLowerCase() }) : undefined;
  const add = (raw = textValue) => { const vs = raw.split(",").map((x) => x.trim()).filter((x) => x && !value.some((y) => y.toLowerCase() === x.toLowerCase())); if (vs.length) onChange([...value, ...vs]); setT(""); };
  return (
    <div className="flex min-h-11 flex-wrap items-center gap-1.5 rounded-xl bg-background-primary-default px-2 py-1.5 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring">
      {value.length === 0 && empty && <span className="rounded-full bg-background-secondary-default px-2.5 py-1 text-body-2-regular text-text-tertiary">{empty}</span>}
      {value.map((x) => (
        <span key={x} className="flex items-center gap-1 rounded-full bg-background-secondary-default py-1 ps-2.5 pe-1 text-body-2-regular text-text-primary ring-1 ring-inset ring-separator-border">
          {x}<button type="button" aria-label={t("Remove {x}", { x })} title={t("Remove")} onClick={() => onChange(value.filter((y) => y !== x))} className="flex size-6 items-center justify-center rounded-full text-foreground-icon-tertiary hover:bg-background-secondary-hover hover:text-foreground-icon-primary"><RiCloseLine className="size-3.5" aria-hidden /></button>
        </span>
      ))}
      <input aria-label={t("Add to {label}", { label })} placeholder={placeholder} value={textValue} list={listId}
        onChange={(e) => { const v = e.target.value; if (v.endsWith(",")) add(v); else setT(v); }}
        onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); add(); } else if (e.key === "Backspace" && !textValue && value.length) onChange(value.slice(0, -1)); }}
        onBlur={() => textValue.trim() && add()} className="h-8 min-w-[8rem] flex-1 bg-transparent px-1 text-body-regular text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring placeholder:text-text-tertiary" />
      {options && <datalist id={listId}>{options.filter((x) => !value.includes(x)).map((x) => <option key={x} value={x} />)}</datalist>}
    </div>
  );
}

function IcpCards() {
  const s = useStore(); const o = s.onboard ?? {}; const c = s.context;
  const cards = o.icps ?? [];
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const set = (i: number, patch: Partial<SetupIcp>) => act.setOnboard({ icps: cards.map((x, j) => (j === i ? { ...x, ...patch } : x)) });
  const ok = cards.length > 0 && cards.every((x) => x.titles.length || x.name.trim());
  const save = async () => { setBusy(true); setErr(""); const e = await saveSetupIcps(cards, c); setBusy(false); if (e) setErr(e); else goChat("competitors"); };
  return (
    <div className="flex flex-col gap-3">
      {cards.map((x, i) => (
        <Block key={i} tag={t("ICP {value1}", { value1: i + 1 })} title={<input aria-label={t("ICP name")} placeholder={shortIcpName(x) || t("Name this ICP")} value={x.name} onChange={(e) => set(i, { name: e.target.value })} className="w-full min-w-0 bg-transparent text-body-medium text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring placeholder:text-text-tertiary" />}>
          <div className="flex flex-col gap-2.5">
            <Row label={t("Titles")}><Tags label={t("Titles {value1}", { value1: i + 1 })} value={x.titles} onChange={(titles) => set(i, { titles })} placeholder={t("Add a title")} /></Row>
            <Row label={t("Company size")}>
              <Select aria-label={t("Company size {value1}", { value1: i + 1 })} size="sm" selectedKey={x.employees_min === undefined ? "any" : `${x.employees_min}-${x.employees_max ?? ""}`} className="w-full sm:max-w-[240px]" popoverClassName="min-w-48"
                onSelectionChange={(k) => { const v = String(k); if (v === "any") set(i, { employees_min: undefined, employees_max: undefined }); else { const [a, b] = v.split("-").map(Number); set(i, { employees_min: a, employees_max: b }); } }}>
                {[["any", t("Any size")] as [string, string], ...ICP_SIZES.map(([l, a, b]) => [`${a}-${b}`, l] as [string, string]), ...(x.employees_min !== undefined && !ICP_SIZES.some(([, a, b]) => a === x.employees_min && b === x.employees_max) ? [[`${x.employees_min}-${x.employees_max ?? ""}`, sizeLabel(x.employees_min, x.employees_max)] as [string, string]] : [])].map(([id, l]) => <SelectItem key={id} id={id}>{tx(l)}</SelectItem>)}
              </Select>
            </Row>
            <Row label={t("Where")}><Tags label={t("Where {value1}", { value1: i + 1 })} value={x.countries ?? []} onChange={(countries) => set(i, { countries })} placeholder={t("Add a country")} options={ICP_COUNTRIES} empty={t("Anywhere")} /></Row>
            <Row label={t("Industry")}><Tags label={t("Industry {value1}", { value1: i + 1 })} value={x.industries ?? []} onChange={(industries) => set(i, { industries })} placeholder={t("Add an industry")} options={ICP_INDUSTRIES} empty={t("Any")} /></Row>
            {cards.length > 1 && <span className="self-start"><Quiet onClick={() => act.setOnboard({ icps: cards.filter((_, j) => j !== i) })}>{t("Remove this ICP")}</Quiet></span>}
          </div>
        </Block>
      ))}
      {err && <p role="alert" className="text-body-2-regular text-text-secondary">{tx(err)}</p>}
      <div className="flex flex-col-reverse gap-2 sm:flex-row sm:items-center">
        <Quiet onClick={() => act.setOnboard({ icps: [...cards, { name: "", titles: [], countries: c?.country ? [c.country] : [] }] })}>{t("+ Another ICP")}</Quiet>
        <span className="sm:ms-auto"><Primary busy={!!busy} label={busy ? t("Saving…") : t("Looks right")} disabled={!ok || busy} title={!ok ? t("Give each ICP a name or a title") : t("Saves each one; change them later in Outbound › ICPs")} onClick={() => void save()} /></span>
      </div>
    </div>
  );
}

function CompetitorsCard() {
  const s = useStore();
  const [d, setD] = useState(""); const [err, setErr] = useState("");
  const add = () => { const e = act.addCompetitor(d); setErr(e); if (!e) setD(""); };
  const looking = s.readingSite && s.siteRead?.status === "running" && s.siteRead?.steps.find((x) => x.key === "competitors")?.state !== "done";   // only while a read runs: a failed or refused read never leaves "Still looking…" up
  const picked = s.competitors.filter((x) => x.on).length;
  return (
    <Block tag={t("Competitors")} title={picked ? t("{picked} picked", { picked }) : t("None picked yet")}
      footer={<span className="sm:ms-auto"><Primary label={picked ? tn(picked, "Track {count} competitor", "Track {count} competitors") : t("Skip for now")} variant={picked ? "primary" : "secondary"} onClick={() => goChat("agents")} /></span>}>
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap gap-2">
          {s.competitors.map((x) => (
            <button key={x.domain} type="button" role="checkbox" aria-checked={x.on} title={x.mine ? t("Added by you") : x.why} onClick={() => act.toggleCompetitor(x.domain)}
              className={cx("flex min-h-10 items-center gap-2 rounded-full py-1 ps-1.5 pe-3 text-body-2-regular ring-1 ring-inset transition-colors", x.on ? "bg-accent-500/12 text-accent-600 ring-accent-500/30" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-primary-hover")}>
              <SiteLogo domain={x.domain} size={22} className="rounded-full" />{x.domain}{x.on && <RiCheckLine className="size-4" aria-hidden />}
            </button>
          ))}
          {!s.competitors.length && <span className="flex items-center gap-2 text-body-2-regular text-text-tertiary">{looking ? <><RunningDot />{t("Still looking…")}</> : t("None found · add any you know")}</span>}
        </div>
        <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); add(); }}>
          <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Competitor website")} className={field} placeholder="competitor.com" value={d} onChange={(e) => { setD(e.target.value); setErr(""); }} />
          <Button type="submit" size="small" variant="secondary" disabled={!d.includes(".")} className="h-11 shrink-0 lg:h-10">{t("Add")}</Button>
        </form>
        {err && <span className="text-body-2-regular text-text-secondary">{tx(err)}</span>}
      </div>
    </Block>
  );
}

function AgentsCard() {
  const s = useStore(); const o = s.onboard ?? {};
  const agents = (o.agents ?? []).filter((a): a is Setup => (SETUP_AGENTS as AgentId[]).includes(a));
  return (
    <Block tag={t("Agents")} title={agents.length ? t("{value1} picked", { value1: agents.length }) : t("Pick at least one")}
      footer={<span className="sm:ms-auto"><Primary label={agents.length ? t("Start {value1}", { value1: agents.length === 1 ? tx(SETUP_NAMES[agents[0]!]) : t("{value1} agents", { value1: agents.length }) }) : t("Start agents")} disabled={!agents.length} onClick={() => goChat("ai")} /></span>}>
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        {SETUP_AGENTS.map((a) => {
          const on = agents.includes(a); const L = { name: SETUP_NAMES[a] };
          return (
            <button key={a} type="button" role="checkbox" aria-checked={on} onClick={() => toggleSetupAgent(a, agents)}
              className={cx("flex min-h-16 items-center gap-3 rounded-2xl px-3 py-2.5 text-start ring-1 ring-inset transition-colors", on ? "bg-accent-500/10 ring-accent-500/40" : "bg-background-primary-default ring-border-button-default hover:bg-background-primary-hover")}>
              <AgentAvatar tint={AGENTS.find((x) => x.id === a)?.tint ?? "teal"} agent={a} size="md" className={cx(!on && "opacity-60")} />
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{tx(AGENTS.find((x) => x.id === a)?.name ?? L.name)}</span><span className="text-body-2-regular text-text-tertiary">{tx(WHAT[a])}</span></span>
              <span aria-hidden className={cx("flex size-5 shrink-0 items-center justify-center rounded-md ring-1 ring-inset", on ? "bg-accent-500 text-white ring-accent-500" : "ring-border-button-default")}>{on && <RiCheckLine className="size-3.5" />}</span>
            </button>
          );
        })}
      </div>
    </Block>
  );
}

/** The last step: your AI shown as asked before the first draft (Connect now if you want), then Open my workspace. */
function FinishCard() {
  const s = useStore(); const o = s.onboard ?? {};
  const ai = useAI(); const writer = ai.view?.writer ?? null; const name = aiNameOf(writer);
  useEffect(() => { if (writer && o.ai !== writer) act.setOnboard({ ai: writer }); }, [writer, o.ai]);
  const done = () => {
    if (!writer) aiLater();
    // The company record every agent reads (Company brain, Outbound's "what's your website") gets what set-up learned.
    const c = s.context;
    if (c && isLiveMode()) {
      const company = Object.fromEntries(Object.entries({ name: c.company, site: c.site, pitch: c.pitch ?? "", market: c.country ?? "" }).filter(([, v]) => typeof v === "string" && v.trim()));
      if (Object.keys(company).length) void runAction("frame.saveCompany", { company } as never).catch(() => {});
    }
    finishOnboarding(s.onboard ?? {}, !!s.context);
  };
  return (
    <Block tag={t("Start")} title={t("Ready to open your workspace")}
      footer={<span className="sm:ms-auto"><Primary label={t("Open my workspace")} onClick={done} /></span>}>
      <div className="flex flex-col gap-3">
        <div className="flex min-h-11 items-center gap-3">
          {name ? <BrandMark name={name} size={24} /> : <span className="flex -space-x-1.5"><BrandMark name="Claude" size={24} className="ring-2 ring-background-primary-default" /><BrandMark name="ChatGPT" size={24} className="ring-2 ring-background-primary-default" /></span>}
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="text-body-medium text-text-primary">{t("Your AI{value1}", { value1: name ? ` · ${name}` : "" })}</span>
            <span className="text-body-2-regular text-text-tertiary">{writer ? t("Connected. Drafts are written on it, on your own plan.") : t("Asked before your first draft. Research and checks run without it.")}</span>
          </span>
          {!writer && <Quiet onClick={() => finishOnboarding(s.onboard ?? {}, !!s.context, t("?open=ai-connect"))}>{t("Connect now")}</Quiet>}
        </div>
      </div>
    </Block>
  );
}
