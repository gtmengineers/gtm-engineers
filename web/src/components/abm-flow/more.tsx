"use client";
import { t, tx } from "@/lib/i18n";
// ABM: Home's gate (setup until done, then today's inbox), Audiences › Buying groups, and Settings with its tabs
// (Plan and sign-off · Journey stages · Hand-off to sales).
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useState } from "react";
import { Empty, PageHeader, Status } from "@/components/ui";
import { ROLES, fmtDay, signOffWord, type Role } from "@/lib/abm-flow";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { AbmToday, RulesEditor } from "./engine-ui";
import { AbmPlan } from "./pages";
import { ContactLimits, HandoffSettings, TeamSettings } from "./phase2";
import { AbmSetup, LinkedInLive, SyncLog, ToolRows } from "./setup";
import { MailTools } from "./mail";
import { Av, BareFrame, Frame, Logo } from "./ui";
import { DataProviders } from "@/components/outbound-waterfall";
import { CreditTag } from "@/components/credits";

export function AbmHome() {
  const s = useAbmFlow();
  return s.setup.done ? <AbmToday /> : <AbmSetup />;
}

export function AbmPeople() {
  const s = useAbmFlow(); const r = s.rules!;
  const [f, setF] = useState<"all" | "engaged" | "missing" | Role>("all");
  // Home › "Complete buying committees" opens on the accounts missing a role (?show=missing).
  useEffect(() => { if (new URLSearchParams(location.search).get("show") === "missing") setF("missing"); }, []);
  const all = s.accounts.flatMap((a) => a.people.map((p) => ({ a, p, last: (a.signals ?? []).filter((x) => x.personId === p.id && !x.ignored).sort((x, y) => (x.at < y.at ? 1 : -1))[0] })));
  const engaged = (x: (typeof all)[number]) => !!x.last && Date.now() - new Date(x.last.at).getTime() < 30 * 864e5;
  const shown = all.filter((x) => f === "all" || (f === "engaged" && engaged(x)) || x.p.role === f);
  const gaps = s.accounts.filter((a) => ROLES.some((role) => !a.people.some((p) => p.role === role)));
  return (
    <div className="pl-full">
      <section className="pl-main">
        <div className="pl-top"><h1>{t("Buying groups")}</h1><span className="small dim">{all.length}</span><span className="small dim">{t("· people at {length} accounts · signals from a buying role count {role}×", { length: s.accounts.length, role: r.role })}</span><span className="grow" />{f === "missing" && gaps.some((a) => !a.peopleAsked) && <><CreditTag action="abm.find_people" /><button className="btn small primary" onClick={() => flow.findMissing()}>{t("Find everyone missing")}</button></>}<Link className="btn small" href="/abm/people" title={t("Everyone as a table: find emails, phones and more, results go back to the person")}>{t("Open as table")}</Link></div>
        <div className="pl-segchips" role="tablist" aria-label={t("Show")}>
          <button role="tab" aria-selected={f === "all"} className={f === "all" ? "on" : ""} onClick={() => setF("all")}>{t("Everyone")}<span className="dim">{all.length}</span></button>
          <button role="tab" aria-selected={f === "engaged"} className={f === "engaged" ? "on" : ""} onClick={() => setF("engaged")}>{t("Engaged this month")}<span className="dim">{all.filter(engaged).length}</span></button>
          {ROLES.map((role) => <button key={role} role="tab" aria-selected={f === role} className={f === role ? "on" : ""} title={t("Accounts with a {value1}: {length} of {lengthValue}", { value1: role.toLowerCase(), length: s.accounts.filter((a) => a.people.some((p) => p.role === role)).length, lengthValue: s.accounts.length })} onClick={() => setF(role)}>{tx(role)}<span className="dim">{all.filter((x) => x.p.role === role).length}</span></button>)}
          <button role="tab" aria-selected={f === "missing"} className={f === "missing" ? "on" : ""} onClick={() => setF("missing")}>{t("Missing roles")}<span className="dim">{gaps.length}</span></button>
        </div>
        <div className="pl-gridwrap">
          {!all.length ? <div className="pl-empty"><Empty icon="users" title={t("No one yet")} text={t("The plays find 3–5 people per account; add people on an account’s Buying group tab.")} /></div> : f === "missing" ? (
            <table className="pl-list"><thead><tr><th>{t("Company")}</th><th>{t("Missing")}</th><th /></tr></thead>
              <tbody>{gaps.map((a) => { const miss = ROLES.filter((role) => !a.people.some((p) => p.role === role));
                return <tr key={a.id}><td style={{ fontWeight: 500 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo a={a} /><Link href={`/abm/accounts/${a.id}?tab=buying`}>{a.name}</Link></span></td><td className="small">{miss.join(", ")}</td><td className="num">{a.peopleAsked ? <span className="small dim"><span className="spin" /> {t("Looking for {value}", { value: a.peopleAsked.roles.join(", ").toLowerCase() })}</span> : <span className="row" style={{ gap: 6, justifyContent: "flex-end" }}><button className="btn small" onClick={() => flow.findPerson(a.id, miss[0]!)}>{t("Find {value}", { value: miss[0]!.toLowerCase() })}</button>{miss.length > 1 && <button className="btn ghost small" onClick={() => flow.askPeople([a.id])}>{t("Find all {length}", { length: miss.length })}</button>}</span>}</td></tr>; })}</tbody></table>
          ) : (
            <table className="pl-list"><thead><tr><th>{t("Name")}</th><th>{t("Company")}</th><th>{t("Role")}</th><th>{t("Engagement")}</th><th>{t("Latest")}</th><th>{t("Source")}</th></tr></thead>
              <tbody>{shown.map(({ a, p, last }) => <tr key={p.id}>
                <td style={{ fontWeight: 500 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Av name={p.name} /><span className="col" style={{ gap: 0 }}><Link href={`/abm/people/${p.id}`}>{p.name}</Link><span className="sub" style={{ fontWeight: 400 }}>{p.title}</span></span></span></td>
                <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo a={a} /><Link href={`/abm/accounts/${a.id}?tab=buying`}>{a.name}</Link></span></td>
                <td>{tx(p.role ?? "") ?? <span className="sub">{t("No role")}</span>}</td>
                <td><Status tone={p.engagement === "engaged" ? "good" : p.engagement === "reached" ? "acc" : "mute"}>{p.engagement === "engaged" ? t("Engaged") : p.engagement === "reached" ? t("Reached") : t("Not reached")}</Status></td>
                <td className="small dim">{last ? `${last.what} · ${fmtDay(last.at)}` : p.latest ?? "—"}</td><td className="small dim">{tx(p.source)}</td></tr>)}</tbody></table>
          )}
        </div>
      </section>
    </div>
  );
}

export function AbmSettingsTabs() {
  const sp = useSearchParams(); const router = useRouter(); const s = useAbmFlow();
  const tab = sp.get("tab") ?? "plan";
  const tabs: [string, string][] = [["plan", t("Plan and sign-off")], ["stages", t("Journey stages")], ["handoff", t("Hand-off to sales")], ["limits", t("Contact limits")], ["team", t("Team and notifications")]];
  // Connections and data providers live in ABM › Connections; old links go there.
  useEffect(() => { if (tab === "connections" || tab === "data") router.replace(`/abm/connections${tab === "data" ? "#data" : ""}`); }, [tab, router]);
  return (
    <div>
      <PageHeader title={t("Settings")} sub={t("{quarter} plan {value2} · rules v{value3} · {value4} {value5}", { quarter: s.plan.quarter, value2: signOffWord(s.plan), value3: s.rules?.version ?? 1, value4: s.team?.length ?? 0, value5: s.team?.length === 1 ? "person" : "people" })} />
      <div className="chips" style={{ marginBottom: 20 }}>{tabs.map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => router.replace(`/abm/settings?tab=${k}`, { scroll: false })}>{tx(l)}</button>)}</div>
      <BareFrame.Provider value>
        {tab === "plan" ? <AbmPlan /> : tab === "stages" ? <Frame title={t("Journey stages")} sub={t("The rules every stage move follows · nothing changes until a draft is applied")}><RulesEditor /></Frame> : tab === "limits" ? <ContactLimits /> : tab === "team" ? <TeamSettings /> : tab === "data" ? <Frame title={t("Data providers")} sub={t("Who ABM's table columns ask first, second and next · separate from Outbound's")}><DataProviders agent="abm" /></Frame> : tab === "connections" ? <Frame title={t("Connections")} sub={t("What ABM uses · the same connections as the rest of the workspace")}><ToolRows /><MailTools /><LinkedInLive /><SyncLog /></Frame> : <HandoffSettings />}
      </BareFrame.Provider>
    </div>
  );
}
