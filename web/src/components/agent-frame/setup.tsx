"use client";
import { t, tx } from "@/lib/i18n";
// F1 first-run setup with the Chief of staff (flows.md F1): a chat with the xl blob, the Setup artifact filling live
// on the right (a bottom sheet on phones). Every state from ?state=setup-<…>. Demo: buttons step forward.
import { liveCompany, useCompanyData, useSession } from "./frame-api";
import { RiCheckLine, RiCloseLine, RiLoader4Line } from "@remixicon/react";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useState, type ReactNode } from "react";
import { AgentAvatar, AgentMsg, chatLog, UserMsg, type AgentDef } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { walletOn } from "@/lib/mode";
import { AGENTS } from "./registry";
import { Card, Done, Group, Line, Primary, Row, ToolLogo } from "./ui";
import { SetupView } from "./views-more";
import { useThemeParam } from "./url";

const CHIEF: AgentDef = { id: "chief", name: "Chief of staff", tint: "sand", href: "/agent", preview: "" };
const STEPS = ["Website", "Company", "Buyers", "Competitors", "Team", "Start"];
const STEP_OF: Record<string, number> = {
  "setup-website": 0, "setup-bad-url": 0, "setup-unreachable": 0, "setup-wallet": 0, "setup-payment": 0, "setup-reading": 1, "setup-thin": 1,
  "setup-company": 1, "setup-buyers": 2, "setup-competitors": 3, "setup-team": 4, "setup-managed": 5,
};

export function SetupPage() {
  // A real company has one set-up list, Settings › Get set up: this demo walk-through never shows there.
  const router = useRouter();
  const real = !!liveCompany();
  useEffect(() => { if (real) router.replace("/agent?settings=setup"); }, [real, router]);
  const { ICPS } = useCompanyData();
  const { company: COMPANY } = useSession();
  useThemeParam();
  const sp = useSearchParams();
  // No wallet (self-hosted): the add-money states don't exist, so they open on the website step.
  const [st, setSt] = useState(() => { const v = sp?.get("state") ?? "setup-website"; return !walletOn() && (v === "setup-wallet" || v === "setup-payment") ? "setup-website" : v; });
  const [sheet, setSheet] = useState(false);
  const [buyers, setBuyers] = useState(0);
  const [comps, setComps] = useState(0);
  const inputCls = "h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring";
  const step = STEP_OF[st] ?? 0;
  const panel = step >= 1 || st === "setup-managed";
  const say = (t: string | string[], kids?: ReactNode, big = false) => (
    <div className="flex flex-col gap-3">
      {big && <AgentAvatar tint="sand" size="xl" className="ms-1" />}
      <AgentMsg agent={CHIEF} text={t} actions={false}>{kids}</AgentMsg>
    </div>
  );
  const site = (value: string, opts: { error?: string; disabled?: boolean; price?: string; button?: string; next?: string } = {}) => (
    <Card title={t("Your website")}>
      <div className="flex flex-col gap-2">
        <input aria-label={t("Your website")} defaultValue={value} placeholder={"yourcompany.com"} aria-invalid={!!opts.error} className={cx("h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 focus:ring-2 focus:ring-border-focus-ring", opts.error ? "ring-red-500" : "ring-transparent")} />
        {opts.error && <span className="text-body-2-regular text-text-secondary">{opts.error}</span>}
        <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:items-center">
          <Primary label={opts.button ?? t("Read my site")} price={opts.price ?? "$0.03"} disabled={opts.disabled} title={opts.disabled ? t("Type your website first") : undefined} onClick={() => setSt(opts.next ?? "setup-reading")} />
          <Primary label={t("Fill it in myself")} variant="ghost" onClick={() => setSt("setup-company")} />
        </div>
      </div>
    </Card>
  );
  let body: ReactNode;
  switch (st) {
    case "setup-bad-url": body = <>{say("Hi. What's your website?", undefined, true)}{site("fernway", { error: "That doesn't look like a website. Try fernway.io" })}</>; break;
    case "setup-unreachable": body = <>{say("Hi. What's your website?", undefined, true)}<UserMsg text={"fernway.io"} />{say("We couldn't open fernway.io (it didn't answer). Check the address or read it again, or fill it in yourself.", site("fernway.io", { button: "Read my site again" }))}</>; break;
    case "setup-wallet": body = <>{say("Hi. What's your website?", undefined, true)}<UserMsg text={"fernway.io"} />{say("Add money to read your site.", <Card title={t("Add money to read your site")} meta={t("$49 minimum")} footer={<><Primary label={t("Add money")} onClick={() => setSt("setup-payment")} /><Primary label={t("Fill it in myself (free)")} variant="ghost" onClick={() => setSt("setup-company")} /></>}><Line>{"Reading fernway.io costs $0.03. Everything after is priced before it runs."}</Line></Card>)}</>; break;
    case "setup-payment": body = <>{say("Hi. What's your website?", undefined, true)}<UserMsg text={"fernway.io"} />{say("Adding $49… this takes a few seconds.", <Card title={t("Adding $49…")}><p className="flex items-center gap-2 text-body-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Then I'll read your site.")}</p></Card>)}</>; break;
    case "setup-reading": body = <>{say("Hi. What's your website?", undefined, true)}<UserMsg text={"fernway.io"} />{say("Reading fernway.io · 24 pages · products, buyers, brand, competitors", <Card title={"Reading fernway.io"} meta={t("12 of 24 pages")}><ul className="flex flex-col gap-1.5">{["Products", "Buyers", "Brand", "Competitors"].map((s, i) => <li key={s} className="flex items-center gap-2 text-body-regular text-text-secondary">{i < 2 ? <RiCheckLine className="size-4 text-text-secondary" aria-hidden /> : <RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none text-foreground-icon-tertiary" aria-hidden />}{tx(s)}</li>)}</ul></Card>)}</>; break;
    case "setup-thin": body = <>{say("Hi. What's your website?", undefined, true)}<UserMsg text={"fernway.io"} />{say("We found very little on fernway.io. Fill in the gaps below.", <Card title={t("What you do")} footer={<Primary label={t("Looks right")} onClick={() => setSt("setup-buyers")} />}><div className="flex flex-col gap-2">{["What you do", "What you sell", "Main market"].map((l) => <input key={l} aria-label={l} placeholder={l} className="h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring" />)}</div></Card>)}</>; break;
    case "setup-company": body = <>{say("Here's what I found on fernway.io. Edit anything that's off.", <Card title={COMPANY.name} footer={<Primary label={t("Looks right")} onClick={() => setSt("setup-buyers")} />}><Group><Row label={t("What you do")} sub={COMPANY.pitch} /><Row label={t("What you sell")} sub={"Fernway Core · Renewal reminders · Approvals"} /><Row label={t("Main market")} value={COMPANY.market} /></Group></Card>, true)}</>; break;
    case "setup-buyers": body = <>{say("Who do you sell to? Several kinds of buyer is fine.", <>{ICPS.map((i) => <Card key={i.id} title={i.name}><Line>{i.titles} · {i.size} · {i.where} · {i.industry}</Line></Card>)}{Array.from({ length: buyers }, (_, n) => <Card key={`new-${n}`} title={t("New buyer")}><input aria-label={t("Who they are")} placeholder={t("Titles, company size, where, industry")} autoFocus className={cx(inputCls, "w-full")} /></Card>)}<div className="flex gap-2"><Primary label={t("Looks right")} onClick={() => setSt("setup-competitors")} /><Primary label={t("Add a buyer")} variant="secondary" onClick={() => setBuyers(buyers + 1)} /></div></>)}</>; break;
    case "setup-competitors": body = <>{say("These look like your competitors. Untick any that aren't.", <Card title={t("Competitors")} footer={<><Primary label={t("Track 4 competitors")} onClick={() => setSt("setup-team")} /><Primary label={t("Skip for now")} variant="ghost" onClick={() => setSt("setup-team")} /></>}><div className="flex flex-col gap-2">{["Ironclad", "Juro", "ContractWorks", "PandaDoc"].map((c) => <label key={c} className="flex min-h-11 items-center gap-3"><input type="checkbox" defaultChecked className="size-4 accent-[var(--color-accent-500)]" /><ToolLogo name={c} size={24} /><span className="text-body-regular text-text-primary">{c}</span></label>)}{Array.from({ length: comps }, (_, n) => <input key={`new-${n}`} aria-label={t("Competitor")} placeholder={t("Competitor's name or website")} autoFocus className={inputCls} />)}<div><Primary label={t("Add a competitor")} variant="ghost" onClick={() => setComps(comps + 1)} /></div></div></Card>)}</>; break;
    case "setup-team": body = <>{say("Meet your team. Pick who starts; you can add the rest any time.", <TeamPick onStart={() => window.location.assign("/agent?state=setup-start")} />)}</>; break;
    case "setup-managed": body = <>{say("Your GTM Engineers team set this up. Check it and approve.", <Card title={t("Approve your setup")} footer={<Primary label={t("Approve your setup")} onClick={() => window.location.assign("/agent?state=setup-start")} />}><Group><Row label={t("Company")} sub={COMPANY.pitch}><Primary label={t("Edit")} variant="ghost" onClick={() => setSt("setup-company")} /></Row><Row label={t("Buyers")} sub={t("2 ICPs")}><Primary label={t("Edit")} variant="ghost" onClick={() => setSt("setup-buyers")} /></Row><Row label={t("Competitors")} sub={t("Ironclad, Juro, ContractWorks, PandaDoc")}><Primary label={t("Edit")} variant="ghost" onClick={() => setSt("setup-competitors")} /></Row><Row label={t("Team")} sub={t("Search, LinkedIn, ABM")}><Primary label={t("Edit")} variant="ghost" onClick={() => setSt("setup-team")} /></Row></Group></Card>, true)}</>; break;
    default: body = <>{say("Hi. What's your website?", site("", { disabled: true }), true)}</>;
  }
  if (real) return null;
  return (
    <div className="gtm-agent flex h-dvh w-full overflow-hidden bg-background-full lg:gap-4 lg:p-3">
      <main className="flex min-w-0 flex-1 flex-col overflow-hidden bg-background-secondary-default lg:rounded-3xl">
        <header className="flex shrink-0 items-center gap-3 overflow-x-auto px-3 pt-[max(0.75rem,env(safe-area-inset-top))] pb-2 [scrollbar-width:none] lg:px-5">
          <span className="shrink-0 text-body-medium text-text-primary">{t("Set up your workspace")}</span>
          <ol className="flex items-center gap-1">
            {STEPS.map((s, i) => (
              <li key={s} className={cx("flex h-8 shrink-0 items-center gap-1.5 rounded-full px-2.5 text-body-2-medium", i === step ? "bg-accent-500/12 text-accent-600" : i < step ? "text-text-secondary" : "text-text-tertiary")}>
                <span className={cx("flex size-5 items-center justify-center rounded-full text-caption-1-medium", i < step ? "bg-background-tertiary-default text-text-secondary" : i === step ? "bg-accent-500 text-white" : "bg-background-tertiary-default")}>{i < step ? <RiCheckLine className="size-3.5" aria-hidden /> : i + 1}</span>
                <span className="max-sm:hidden">{tx(s)}</span>
              </li>
            ))}
          </ol>
          <span className="ms-auto flex shrink-0 items-center gap-1">
            <Primary label={t("Skip for now")} variant="ghost" href="/agent" />
            <a href="/agent" aria-label={t("Close set-up")} className="flex size-8 items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover"><RiCloseLine className="size-4" aria-hidden /></a>
          </span>
        </header>
        <div className="min-h-0 flex-1 overflow-y-auto">
          <div {...chatLog("Set-up")} className="mx-auto flex min-h-full w-full max-w-[760px] flex-col justify-end gap-3 px-3 pt-2 pb-6 lg:px-6">{body}</div>
        </div>
        {panel && <div className="shrink-0 px-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] lg:hidden"><Primary label={t("See what we found")} variant="secondary" onClick={() => setSheet(true)} /></div>}
      </main>
      {panel && (
        <>
          {sheet && <div className="fixed inset-0 z-40 bg-black/40 lg:hidden" onClick={() => setSheet(false)} aria-hidden />}
          <aside aria-label={t("Setup")} className={cx("z-50 flex-col overflow-y-auto bg-background-full px-1 pt-2 lg:flex lg:w-[440px] lg:shrink-0", sheet ? "fixed inset-x-0 bottom-0 top-16 flex rounded-t-3xl px-4 shadow-dropdown" : "hidden")}>
            <SetupView step={st === "setup-managed" ? 6 : step + 1} />
          </aside>
        </>
      )}
    </div>
  );
}

function TeamPick({ onStart }: { onStart: () => void }) {
  const [on, setOn] = useState<Set<string>>(new Set());
  return (
    <Card title={t("Meet your team")} meta={t("{value1} picked", { value1: on.size })} label={t("Meet your team")} footer={<Primary label={t("Start")} disabled={!on.size} title={on.size ? undefined : t("Pick at least one agent")} onClick={onStart} />}>
      <p className="text-body-2-regular text-text-tertiary">{t("Asked later: your AI · asked before your first draft. Nothing that costs money is ticked.")}</p>
      <div className="flex flex-col">
        {AGENTS.filter((a) => a.key !== "chief").map((a) => (
          <label key={a.key} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border py-2 last:border-b-0">
            <input type="checkbox" checked={on.has(a.key)} onChange={(e) => { const s = new Set(on); if (e.target.checked) s.add(a.key); else s.delete(a.key); setOn(s); }} className="size-4 accent-[var(--color-accent-500)]" />
            <AgentAvatar tint={a.tint} size="md" state={on.has(a.key) ? "done" : "idle"} />
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{tx(a.name)}</span><span className="text-body-2-regular text-text-tertiary">{tx(a.does[0])}</span></span>
            <span className="shrink-0 text-body-2-regular text-text-tertiary tabular-nums">{tx(a.start)}</span>
          </label>
        ))}
      </div>
      {on.size > 0 && <div className="pt-2"><Done>{t("Nothing paid runs by itself.")}</Done></div>}
    </Card>
  );
}
