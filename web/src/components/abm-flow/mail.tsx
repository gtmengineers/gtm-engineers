"use client";
import { t, tx, msg } from "@/lib/i18n";
// Mail and gifts from ABM plays, on the customer's own tools: Lob or PostGrid (printed postcards), Thanks.io
// (handwritten cards), Goody or Snappy (gifts by email). The tools' rows for Settings › Connections (with the webhook link
// to paste back, for delivery news), the Mail block's settings on the canvas, and the approval card every piece waits on
// (approval is mandatory).
import { useEffect, useState } from "react";
import { List, Row, Status } from "@/components/ui";
import { ToolLogo } from "@/components/tool-logo";
import { MAIL_KIND, MAIL_NAME, ROLES, deliveryWords, type Addr, type Ask, type MailItem, type MailVia } from "@/lib/abm-flow";
import { mailVia } from "@/lib/abm-run";
import type { GNode } from "@/lib/abm-graph";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";

/** Shown inside the new version's panel (an iframe): no gifts or mail there. */
export function useNoMail() { const [f, setF] = useState(false); useEffect(() => { try { setF(window.self !== window.top); } catch { setF(true); } }, []); return f; }

const APPS: { k: MailVia; what: string; where: string; sign?: string }[] = [
  { k: "lob", what: msg("Printed postcards · billed to your Lob account"), where: msg("In Lob: Settings › API Keys › Secret key (test_… sends nothing for real)"), sign: msg("In Lob: Webhooks › your webhook › Secret") },
  { k: "postgrid", what: msg("Printed postcards, if Lob isn't connected · billed to your PostGrid account"), where: msg("In PostGrid: Settings › API Keys (the test key sends nothing for real)"), sign: msg("In PostGrid: Webhooks › your webhook › Secret (payload format JWT)") },
  { k: "thanks", what: msg("Handwritten cards and postcards · billed to your Thanks.io account"), where: msg("In Thanks.io: Settings › API Access › API key"), sign: msg("In Thanks.io: Settings › Webhooks › your webhook › Signing secret") },
  { k: "goody", what: msg("Gifts by email; they pick it and type their own address · billed to your Goody account"), where: msg("In Goody: Account › API Keys (sandbox keys send test gifts)"), sign: msg("In Goody: Webhooks › your endpoint › Signing Secret (whsec_…)") },
  { k: "snappy", what: msg("Gifts by email, if Goody isn't connected · billed to your Snappy account"), where: msg("In Snappy: Settings › API Keys"), sign: msg("In Snappy: Webhooks › your destination › Security Token") },
];

/** Settings › Connections: connect each tool with the customer's own key (checked, then never shown again), then paste
 *  our webhook link into the tool so delivery news comes back. */
export function MailTools() {
  return useNoMail() ? null : <MailToolsOn  />;
}
function MailToolsOn() {
  const s = useAbmFlow(); const itemText = s.setup.mailTools ?? {}; const signed = s.setup.mailSigned ?? {};
  const [ask, setAsk] = useState<{ app: MailVia; what: "key" | "secret" } | null>(null); const [val, setVal] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [hooks, setHooks] = useState<Partial<Record<MailVia, string>>>({}); const [copied, setCopied] = useState<MailVia | null>(null);
  const any = Object.values(itemText).some(Boolean);
  useEffect(() => { if (any) fetch("/api/abm/mail?hooks=1").then((r) => r.json()).then((j) => setHooks(j.hooks ?? {})).catch(() => {}); }, [any]);
  const call = async (body: object) => { setBusy(true); setErr(""); const r = await fetch("/api/abm/mail", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }); const j = await r.json().catch(() => ({})); setBusy(false); if (!r.ok) { setErr(j.error ?? t("That didn't work")); return null; } return j; };
  const copy = async (k: MailVia) => { try { await navigator.clipboard.writeText(hooks[k] ?? ""); setCopied(k); setTimeout(() => setCopied(null), 1500); } catch { /* select it instead */ } };
  const close = () => { setAsk(null); setVal(""); setErr(""); };
  return (
    <div className="col" style={{ gap: 8, marginTop: 16 }}>
      <b className="small">{t("Mail and gifts")}</b>
      <List>{APPS.map((a) => { const mode = itemText[a.k]; const name = MAIL_NAME[a.k]; const open = ask?.app === a.k ? ask.what : null; return (
        <Row key={a.k} icon={<ToolLogo name={name} size={28} />} title={<>{name}<span className="dim" style={{ fontWeight: 400 }}> {t("· optional")}</span></>}
          meta={open && err ? <span className="bad">{tx(err)}</span>
            : mode && hooks[a.k] ? <span className="row" style={{ gap: 6, minWidth: 0 }} title={t("Paste into {name}'s webhooks for delivery news", { name: name })}>
                <code className="tiny" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 340 }}>{hooks[a.k]}</code>
                <button className="btn ghost small" onClick={() => copy(a.k)}>{copied === a.k ? t("Copied") : t("Copy webhook URL")}</button></span>
            : tx(a.what)}
          right={open ? <span className="row" style={{ gap: 8 }}>
                <input className="input" type="password" autoComplete="off" style={{ width: 240 }} placeholder={open === "key" ? t("Paste your {name} API key", { name: name }) : t("Paste {name}'s signing secret", { name: name })} title={open === "key" ? tx(a.where) : a.sign ? tx(a.sign) : undefined} aria-label={open === "key" ? t("{name} API key", { name: name }) : t("{name} signing secret", { name: name })} value={val} onChange={(e) => setVal(e.target.value)} />
                <button className="btn small primary" disabled={busy || !val.trim()} onClick={async () => {
                  if (open === "key") { const j = await call({ app: a.k, api_key: val }); if (j?.mode) { flow.setMailTool(a.k, j.mode); close(); } }
                  else { const j = await call({ app: a.k, webhook_secret: val }); if (j?.signed) { flow.setMailSigned(a.k, true); close(); } } }}>{busy ? t("Checking…") : open === "key" ? t("Connect {name}", { name: name }) : t("Save secret")}</button>
                <button className="btn ghost small" onClick={close}>{t("Cancel")}</button></span>
            : mode ? <><Status tone={mode === "live" ? "good" : "warn"}>{mode === "live" ? t("Connected") : t("Test key")}</Status>
                {a.sign && (signed[a.k]
                  ? <button className="btn ghost small" title={t("Events must carry a good signature")} disabled={busy} onClick={async () => { if (await call({ app: a.k, webhook_secret: "" })) flow.setMailSigned(a.k, false); }}>{t("Remove secret")}</button>
                  : <button className="btn ghost small" title={a.sign ? tx(a.sign) : undefined} onClick={() => { setAsk({ app: a.k, what: "secret" }); setVal(""); setErr(""); }}>{t("Add signing secret")}</button>)}
                <button className="btn ghost small" disabled={busy} onClick={async () => { if (await call({ app: a.k, disconnect: true })) flow.setMailTool(a.k, undefined); }}>{t("Disconnect")}</button></>
            : <button className="btn small ghost" onClick={() => { setAsk({ app: a.k, what: "key" }); setVal(""); setErr(""); }}>{t("Connect {name}", { name })}</button>} />); })}</List>
      <span className="tiny dim">{t("Every postcard, card and gift waits for your yes before it's sent. Used by the Mail and Event invite steps in plays.")}</span>
      <EmailCampaign />
    </div>
  );
}

/** The Mail / Event invite block's settings on the canvas. Which tool sends is decided by what's connected. */
export function MailBlockFields({ x, patch }: { x: GNode; patch: (id: string, o: Partial<GNode>) => void }) {
  return useNoMail() ? null : <MailBlockFieldsOn x={x} patch={patch} />;
}
function MailBlockFieldsOn({ x, patch }: { x: GNode; patch: (id: string, o: Partial<GNode>) => void }) {
  const s = useAbmFlow(); const itemText = s.setup.mailTools ?? {};
  const giftVia = mailVia(itemText, "gift");
  const cfg = x.mail ?? { kind: x.tpl === "invite" ? "postcard" as const : giftVia ? "gift" as const : "postcard" as const, message: x.tpl === "invite" ? t("{first_name}, we'd like you at our roundtable for {company}'s peers. Details on the back.") : t("{first_name}, a small thank-you from us.") };
  const set = (o: Partial<NonNullable<GNode["mail"]>>) => patch(x.id, { mail: { ...cfg, ...o } });
  const [gifts, setGifts] = useState<{ id: string; name: string; price?: number }[]>([]);
  useEffect(() => { if (cfg.kind === "gift" && giftVia) fetch(`/api/abm/mail?app=${giftVia}`).then((r) => r.json()).then((j) => setGifts(j.gifts ?? [])).catch(() => {}); }, [cfg.kind, giftVia]);
  const via = mailVia(itemText, cfg.kind);
  const kinds = (["postcard", ...(itemText.thanks ? ["card" as const] : []), "gift"] as const);
  return (<>
    <div className="f"><span>{t("Send")}</span><div className="chips">
      {kinds.map((k) => <button key={k} className={cfg.kind === k ? "on" : ""} onClick={() => set({ kind: k })}>{tx(MAIL_KIND[k])}</button>)}</div>
      {!Object.values(itemText).some(Boolean) ? <div className="tiny warnt">{t("Connect Lob or Goody in Settings › Connections; until then it's a task for the owner.")}</div>
        : !via ? <div className="tiny warnt">{t("Nothing connected sends a {value}: {value2} goes instead.", { value: tx(MAIL_KIND[cfg.kind].toLowerCase()), value2: mailVia(itemText, "postcard") ? t("a postcard") : t("a gift") })}</div>
        : <div className="tiny dim">{t("Sent with {value}", { value: tx(MAIL_NAME[via]) })}</div>}</div>
    <div className="f"><span>{t("To")}</span><select className="input in" value={cfg.role ?? "Champion"} onChange={(e) => set({ role: e.target.value })} aria-label={t("Who gets it")}>{ROLES.map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select></div>
    {cfg.kind === "gift" && <div className="f"><span>{giftVia === "snappy" ? t("Campaign") : t("Gift")}</span><select className="input" value={cfg.gift?.id ?? ""} onChange={(e) => { const g = gifts.find((y) => y.id === e.target.value); set({ gift: g }); }} aria-label={t("Gift")}><option value="">{gifts.length ? (giftVia === "snappy" ? t("Pick a campaign") : t("Pick a gift")) : giftVia === "snappy" ? t("First campaign on your Snappy") : t("Gift of choice (first on your Goody)")}</option>{gifts.map((g) => <option key={g.id} value={g.id}>{g.name}</option>)}</select></div>}
    <div className="f"><span>{t("Message")}</span><textarea className="input" rows={3} value={cfg.message} onChange={(e) => set({ message: e.target.value })} aria-label={t("Message")} />
      <div className="tiny dim">{t("{first_name} and {company} are filled in. You see and can edit each one before it goes.{value}", { value: cfg.kind === "gift" && giftVia === "snappy" ? t(" Snappy uses the campaign's own greeting.") : "" })}</div></div>
  </>);
}

/** Approve one postcard, card or gift: the address for anything printed is typed here; the message can be changed. */
export function MailApproval({ m }: { m: MailItem }) {
  return useNoMail() ? null : <MailApprovalOn m={m} />;
}
function MailApprovalOn({ m }: { m: MailItem }) {
  const [msg, setMsg] = useState(m.message);
  const [a, setA] = useState<Addr>(m.address ?? { line1: "", line2: "", city: "", state: "", zip: "" });
  const needAddr = m.kind !== "gift";
  const what = `${m.kind === "gift" ? m.gift?.name ?? t("A gift") : MAIL_KIND[m.kind]} · ${MAIL_NAME[m.via]}`;
  const bad = needAddr ? (!a.line1.trim() ? t("Add the street") : !a.city.trim() ? t("Add the city") : !/^[A-Za-z]{2}$/.test(a.state.trim()) ? t("State as two letters, e.g. NY") : !/^\d{5}(-\d{4})?$/.test(a.zip.trim()) ? t("ZIP as 5 digits") : "") : "";
  if (m.status !== "waiting") {
    const d = m.status === "sent" && m.delivery ? deliveryWords(m) : "";
    const tone = m.status === "failed" || m.delivery === "returned" || m.delivery === "failed" ? "bad" : m.status === "sent" ? "good" : "mute";
    return <div className="small"><Status tone={tone}>{d || (m.status === "sent" ? t("Sent") : m.status === "approved" ? t("Approved · sending") : m.status === "failed" ? t("Didn't send") : m.status === "unknown" ? t("Check first") : t("Not sent"))}</Status>
      <div className="dim" style={{ marginTop: 6 }}>{m.status === "sent" ? t("{what} to {name}{value3}", { what, name: m.to.name, value3: m.kind !== "gift" && m.expected && !m.delivery ? t(" · arrives {expected}", { expected: m.expected }) : "" }) : m.note ?? ""}{m.test ? t(" · test, nothing mailed") : ""}</div></div>;
  }
  return (
    <div className="col" style={{ gap: 10 }}>
      <div className="small"><b>{tx(what)}</b> {t("to {name}{value} at {company}", { name: m.to.name, value: m.to.title ? `, ${m.to.title}` : "", company: m.to.company })}{m.kind === "gift" ? <span className="dim"> {t("· emailed to {email}; they type their own address{value}", { email: m.to.email, value: m.via === "snappy" ? t("; Snappy uses the campaign's greeting") : "" })}</span> : null}</div>
      <textarea className="input" rows={4} value={msg} onChange={(e) => setMsg(e.target.value)} aria-label={t("Message")} />
      {needAddr && <div className="col" style={{ gap: 6 }}>
        <span className="tiny dim">{t("Office address · US")}</span>
        <input className="input" placeholder={t("Street")} value={a.line1} onChange={(e) => setA({ ...a, line1: e.target.value })} aria-label={t("Street")} />
        <input className="input" placeholder={t("Suite or floor (optional)")} value={a.line2 ?? ""} onChange={(e) => setA({ ...a, line2: e.target.value })} aria-label={t("Suite")} />
        <div className="row" style={{ gap: 6 }}><input className="input grow" placeholder={t("City")} value={a.city} onChange={(e) => setA({ ...a, city: e.target.value })} aria-label={t("City")} />
          <input className="input" style={{ width: 64 }} placeholder="NY" maxLength={2} value={a.state} onChange={(e) => setA({ ...a, state: e.target.value.toUpperCase() })} aria-label={t("State")} />
          <input className="input" style={{ width: 96 }} placeholder="ZIP" value={a.zip} onChange={(e) => setA({ ...a, zip: e.target.value })} aria-label="ZIP" /></div>
      </div>}
      <div className="row" style={{ gap: 8, justifyContent: "flex-end", flexWrap: "wrap" }}>
        {bad && <span className="tiny" style={{ color: "var(--er)", marginRight: "auto" }}>{tx(bad)}</span>}
        <button className="btn ghost small" onClick={() => flow.skipMail(m.id)}>{t("Don't send")}</button>
        <button className="btn primary small" disabled={!!bad || !msg.trim()} onClick={() => flow.approveMail(m.id, needAddr ? { ...a, state: a.state.trim().toUpperCase(), zip: a.zip.trim() } : undefined, msg)}>{m.kind === "gift" ? t("Approve and send the gift") : m.kind === "card" ? t("Approve and mail the card") : t("Approve and mail it")}</button>
      </div>
      <span className="tiny dim">{m.test ? t("Test key: nothing is mailed for real.") : t("Billed to your own {value1} account.{value2}", { value1: tx(MAIL_NAME[m.via]), value2: m.kind !== "gift" ? " Printed mail can't be recalled once it's sent." : "" })}</span>
    </div>
  );
}
/** The waiting (or latest) mail item for an account's step in a play. */
export const mailFor = (s: ReturnType<typeof useAbmFlow>, playId: string, accountId: string, stepKey: string) => (s.mail ?? []).find((m) => m.playId === playId && m.accountId === accountId && m.stepKey === stepKey);

/** A rep post or brief your Claude wrote: read, change, approve. A brief goes to the rep in Slack; a post goes
 *  to the rep to share from their own LinkedIn. */
export function AskApproval({ k }: { k: Ask }) {
  const [itemText, setT] = useState(k.text ?? "");
  const [sub, setSub] = useState(k.subject ?? "");
  useEffect(() => { if (k.text && !itemText) setT(k.text); if (k.subject && !sub) setSub(k.subject); }, [k.text, k.subject]);   // eslint-disable-line react-hooks/exhaustive-deps
  if (k.kind === "email") {
    // One email to one person, written by the customer's Claude; approved here, then sent through Instantly.
    const to = k.to; const head = <div className="small"><b>{t("Email to {name}", { name: to?.name })}</b><span className="dim"> · {to?.title ?? to?.role}{to?.email ? ` · ${to.email}` : ""}</span></div>;
    if (k.status === "writing") return <div className="col small" style={{ gap: 6 }}>{head}<Status tone="acc">{t("Your Claude is writing")}</Status></div>;
    if (k.status !== "waiting") return <div className="col small" style={{ gap: 6 }}>{head}
      <Status tone={k.sentAt ? "good" : k.sendError ? "bad" : k.status === "skipped" ? "mute" : "warn"}>{k.sentAt ? t("Sent through your sender") : k.sendError ? t("Didn't send") : k.status === "skipped" ? t("Not sent") : t("Approved · sending")}</Status>
      {(k.sendError || k.note) && <span className="dim">{k.sendError ?? k.note}</span>}{k.text && <p className="dim" style={{ whiteSpace: "pre-line", margin: 0 }}><b>{k.subject}</b>{"\n"}{k.text}</p>}</div>;
    return (
      <div className="col" style={{ gap: 8 }}>
        {head}
        <input className="input" value={sub} onChange={(e) => setSub(e.target.value)} aria-label={t("Subject")} placeholder={t("Subject")} />
        <textarea className="input" rows={7} value={itemText} onChange={(e) => setT(e.target.value)} aria-label={t("Email")} />
        <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
          <button className="btn ghost small" onClick={() => flow.skipAsk(k.id)}>{t("Don't send")}</button>
          <button className="btn primary small" disabled={!itemText.trim() || !sub.trim()} onClick={() => flow.approveAsk(k.id, itemText, sub)}>{t("Approve and send")}</button>
        </div>
      </div>
    );
  }
  if (k.kind === "page") return <div className="col small" style={{ gap: 8 }}>
    <Status tone={k.status === "approved" ? "good" : k.status === "waiting" ? "warn" : "acc"}>{k.status === "approved" ? t("Live for this account") : k.status === "waiting" ? t("Waiting for your yes in Pages") : t("Your Claude is writing")}</Status>
    <span className="dim">{k.status === "approved" ? t("Its own link, ready for ads, emails and the rep.") : k.note ?? t("This account's version of your page is being written from its research. It shows in Pages to read, change and approve.")}</span>
    {k.link ? <a className="lnk" href={k.link} target="_blank" rel="noreferrer">{k.link}</a> : <a className="btn small" href="/abm/pages" style={{ alignSelf: "flex-start" }}>{t("Open Pages")}</a>}
  </div>;
  const name = k.kind === "brief" ? t("Brief for the rep") : t("Rep post");
  if (k.status === "writing") return <div className="small"><Status tone="acc">{t("Your Claude is writing")}</Status><div className="dim" style={{ marginTop: 6 }}>{t("{name} shows here when it's done, usually within a few minutes. Nothing goes until you approve it. If it doesn't come, check your Claude is connected in Settings.", { name })}</div></div>;
  if (k.status !== "waiting") return <div className="small"><Status tone={k.status === "approved" ? "good" : "mute"}>{k.status === "approved" ? (k.kind === "brief" ? t("Sent to the rep") : t("With the rep to share")) : t("Not used")}</Status>{k.text && <p className="small dim" style={{ whiteSpace: "pre-line", marginTop: 8 }}>{k.text}</p>}</div>;
  return (
    <div className="col" style={{ gap: 10 }}>
      <div className="small"><b>{name}</b> <span className="dim">{t("· written by your Claude{value}", { value: k.uses?.length ? t(" from {value1}", { value1: k.uses.join(", ").toLowerCase() }) : "" })}</span></div>
      <textarea className="input" rows={7} value={itemText} onChange={(e) => setT(e.target.value)} aria-label={name} />
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        <button className="btn ghost small" onClick={() => flow.skipAsk(k.id)}>{t("Don't use")}</button>
        <button className="btn primary small" disabled={!itemText.trim()} onClick={() => flow.approveAsk(k.id, itemText)}>{k.kind === "brief" ? t("Approve and send to the rep") : t("Approve for the rep to share")}</button>
      </div>
    </div>
  );
}
export const askFor = (s: ReturnType<typeof useAbmFlow>, playId: string, accountId: string, stepKey: string) => (s.asks ?? []).find((k) => k.playId === playId && k.accountId === accountId && k.stepKey === stepKey);
/** Every ask for a step (an Email step has one per person), the open ones first. */
export const asksFor = (s: ReturnType<typeof useAbmFlow>, playId: string, accountId: string, stepKey: string) => (s.asks ?? []).filter((k) => k.playId === playId && k.accountId === accountId && k.stepKey === stepKey).sort((a, b) => Number(b.status === "waiting") - Number(a.status === "waiting")).slice(0, 6);

/** Which of the customer's Instantly or Smartlead campaigns ABM's approved emails go into. */
function EmailCampaign() {
  const s = useAbmFlow(); const cur = s.setup.emailCampaign; const curApp = cur?.app ?? "instantly";
  type Tool = { app: "instantly" | "smartlead"; name: string; campaigns: { id: string; name: string }[]; error?: string };
  const [tools, setTools] = useState<Tool[] | null>(null);
  useEffect(() => { fetch("/api/abm/email-campaigns").then((r) => r.json()).then((j) => setTools(j?.tools ?? [])).catch(() => setTools([])); }, []);
  const curTool = tools?.find((itemText) => itemText.app === curApp);
  return (
    <div className="col" style={{ gap: 6, marginTop: 16 }}>
      <b className="small">{t("Emails from plays")}</b>
      <List><Row icon={<ToolLogo name={cur ? curTool?.name ?? (curApp === "smartlead" ? "Smartlead" : "Instantly") : tools?.[0]?.name ?? "Instantly"} size={28} />} title={cur ? (curApp === "smartlead" ? "Smartlead" : "Instantly") : t("Sending tool")}
        meta={tools && !tools.length ? t("Connect Instantly or Smartlead in Outbound › Sending first") : tools?.find((itemText) => itemText.error)?.error ?? (cur ? t("Approved emails go into “{name}”", { name: cur.name }) : t("Pick the campaign approved emails go into"))}
        right={tools?.length ? <select className="input in" style={{ maxWidth: 280 }} value={cur ? `${curApp}:${cur.id}` : ""} aria-label={t("Campaign for ABM emails")}
          onChange={(e) => { const [app, ...rest] = e.target.value.split(":"); const id = rest.join(":"); const c = tools.find((itemText) => itemText.app === app)?.campaigns.find((x) => x.id === id); flow.setEmailCampaign(c ? { id: c.id, name: c.name, app: app as Tool["app"] } : undefined); }}>
          <option value="">{t("Pick a campaign…")}</option>
          {tools.map((itemText) => <optgroup key={itemText.app} label={itemText.name}>{itemText.campaigns.map((c) => <option key={c.id} value={`${itemText.app}:${c.id}`}>{c.name}</option>)}</optgroup>)}</select> : null} /></List>
    </div>
  );
}
