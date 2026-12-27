"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// A campaign that isn't running yet: the summary New campaign ends on, with Edit links that reopen its 3 steps, and one
// button that starts it. On LinkedIn it is a draft until someone starts it.
import { useState } from "react";
import { isLive } from "@/lib/mode";
import { POLITICAL_NOTICE, notYet } from "@/lib/li-spec";
import { STAGE_LABEL, type AbmFlow, type Campaign } from "@/lib/abm-flow";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { liChecks, targets } from "./li-setup";
import { CampaignSummary, NewCampaign, draftOf } from "./campaign";

/** Which step of New campaign fixes a check. */
const stepOf = (itemText: string) => (/compan|members|accounts/i.test(itemText) ? 0 : 1);

export function CampaignDraft({ s, c }: { s: AbmFlow; c: Campaign }) {
  const [edit, setEdit] = useState<number | null>(null);
  const d = draftOf(s, c)!; const li = d.li;
  const liOn = !isLive() || s.setup.connected.linkedin;
  const issues = liChecks(s, c, li).filter((k) => !k.ok && !/LinkedIn Ads connected|political/i.test(k.text));
  const later = isLive() ? notYet(li) : [];
  const cr = s.creatives.find((x) => x.id === c.creativeId);
  const waitAd = cr?.status === "waiting";
  const blocked = issues.length > 0 || later.length > 0 || !li.notPolitical || waitAd;
  const setPolitical = (v: boolean) => flow.setLi(c.id, { ...li, notPolitical: v });
  return (
    <div className="ncpage">
      <div className="card ncpagecard">
        <div className="spread" style={{ marginBottom: 4 }}><b>{c.accountId ? s.accounts.find((a) => a.id === c.accountId)?.name : c.name} · {tx(STAGE_LABEL[c.stage])}</b><button type="button" className="btn small" onClick={() => setEdit(0)}>{t("Edit campaign")}</button></div>
        <CampaignSummary s={s} d={d} onEdit={setEdit} />
      </div>
      <aside className="card col ncpageside" style={{ gap: 12 }}>
        <b className="small">{c.linkedin?.state === "draft" ? t("Draft in LinkedIn") : t("Draft")}</b>
        <span className="small dim">{t("Nothing spends until you start it.")}</span>
        {!c.linkedin || !["active", "paused"].includes(c.linkedin.state) ? <label className={`ncpol box${li.notPolitical ? " ok" : ""}`}><input type="checkbox" checked={li.notPolitical} onChange={(e) => setPolitical(e.target.checked)} /><span>{t("Not political advertising")} <span className="dim" title={POLITICAL_NOTICE}>{t("· LinkedIn asks every advertiser")}</span></span></label> : null}
        {(issues.length > 0 || later.length > 0 || waitAd) && <div className="col" style={{ gap: 4 }}><b className="small">{t("Before it can start")}</b>
          {waitAd && <div className="fxtodo bad"><i>!</i><span>{t("Approve the ad “{name}” in Creatives", { name: cr!.name })}</span></div>}
          {issues.map((k) => <div key={k.text} className="fxtodo bad"><i>!</i><span>{tx(k.text)} <button type="button" className="linkbtn small" onClick={() => setEdit(stepOf(k.text))}>{t("Fix")}</button></span></div>)}
          {later.map((itemText) => <div key={itemText} className="fxtodo bad"><i>!</i><span>{tx(itemText)}</span></div>)}</div>}
        {!liOn ? <a className="btn primary" href="/api/abm/linkedin/start" style={{ textAlign: "center" }}>{t("Connect LinkedIn Ads")}</a>
          : isLive() ? <LiLaunch c={c} blocked={blocked} />
          : <button className="btn primary" disabled={blocked} title={blocked ? t("Fix the lines above first") : t("Starts spending on your ad account")} onClick={() => flow.approveCampaign(c.id)}>{t("Start campaign")}</button>}
      </aside>
      {edit !== null && <NewCampaign editId={c.id} startStep={edit} close={() => setEdit(null)} done={() => setEdit(null)} />}
    </div>
  );
}

// ---- On LinkedIn: create as a draft, then start; pause and resume after ---------------------------------------------------
const LI_STATE: Record<string, string> = { draft: msg("On LinkedIn as a draft"), on_hold: msg("On hold"), active: msg("Running on LinkedIn"), paused: msg("Paused on LinkedIn"), error: msg("Not on LinkedIn yet") };
function LiLaunch({ c, blocked }: { c: Campaign; blocked: boolean }) {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const p = c.linkedin;
  const s = useAbmFlow();
  // Accounts that joined the stage (plays, the list) since the campaign went to LinkedIn.
  const fresh = p?.companies ? targets(s, c).names.filter((n) => !p.companies!.includes(n)) : [];
  const act = async (action: "draft" | "start" | "pause" | "resume" | "companies") => {
    setBusy(action); setErr("");
    try {
      await flow.saveNow();
      const r = await fetch(`/api/abm/flow/campaigns/${encodeURIComponent(c.id)}/linkedin`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action }) });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) setErr(j.error ?? t("Something went wrong"));
    } finally { await flow.reload(); setBusy(""); }
  };
  const cm = p?.campaignUrn ? `https://www.linkedin.com/campaignmanager/accounts/${p.account}/campaigns/${p.campaignUrn.split(":").pop()}/details` : "";
  const running = p?.state === "active" || p?.state === "paused";
  const messageText = err || p?.error;
  return <div className="col" style={{ gap: 8 }}>
    {p && <div className="fxsum"><span>LinkedIn</span><span>{tx(LI_STATE[p.state] ?? p.state)}{p.audience !== undefined && !c.accountId ? t(" · audience {value1}", { value1: p.audience.toLocaleString() }) : ""}</span></div>}
    {p?.state === "on_hold" && <div className="fxtodo bad"><i>!</i><span>{c.accountId ? t("LinkedIn can’t run this audience yet · add job titles or seniority, then check again") : t("LinkedIn needs 300+ members · add companies, titles or seniority, then check again")}</span></div>}
    {!!p?.notFound?.length && <div className="tiny dim">{t("Not found on LinkedIn by name, left out: {value}{value2}", { value: p.notFound.slice(0, 6).join(", "), value2: p.notFound.length > 6 ? ` +${p.notFound.length - 6}` : "" })}</div>}
    {messageText && <div className="fxtodo bad"><i>!</i><span>{tx(messageText)}</span></div>}
    {!running && <button className={`btn${p?.state === "draft" ? "" : " primary"}`} disabled={blocked || !!busy} onClick={() => act("draft")} title={t("Nothing runs or spends until you start it")}>
      {busy === "draft" ? t("Sending to LinkedIn…") : p?.state === "draft" ? t("Update draft on LinkedIn") : p?.state === "on_hold" ? t("Check audience again") : t("Create on LinkedIn as a draft")}</button>}
    {p?.state === "draft" && <button className="btn primary" disabled={blocked || !!busy || !p.creativeUrn} onClick={() => act("start")} title={t("Starts spending on your ad account")}>{busy === "start" ? t("Starting…") : t("Start campaign")}</button>}
    {running && fresh.length > 0 && <button className="btn primary" disabled={!!busy} onClick={() => act("companies")} title={t("New since it started: {value1}{value2} · budget and ad stay the same", { value1: fresh.slice(0, 8).join(", "), value2: fresh.length > 8 ? ` +${fresh.length - 8}` : "" })}>{busy === "companies" ? t("Updating…") : tn(fresh.length, "Add {count} new company on LinkedIn", "Add {count} new companies on LinkedIn")}</button>}
    {p?.state === "active" && <button className="btn" disabled={!!busy} onClick={() => act("pause")}>{busy === "pause" ? t("Pausing…") : t("Pause campaign")}</button>}
    {p?.state === "paused" && <button className="btn primary" disabled={!!busy} onClick={() => act("resume")}>{busy === "resume" ? t("Resuming…") : t("Resume campaign")}</button>}
    {cm && <a className="btn ghost small" href={cm} target="_blank" rel="noreferrer" style={{ textAlign: "center" }}>{t("Open in Campaign Manager")}</a>}
  </div>;
}
