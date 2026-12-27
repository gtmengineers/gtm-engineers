"use client";
import { t, tx, msg } from "@/lib/i18n";
import { everyVisible } from "@/lib/poll";
// 1:1 ads: the list (Ads › Creatives), and one ad with two
// tabs: Brief (what it says, what the picture looks like, sizes, the words with {company}, what changes per company, who
// pays, Make the picture) and Companies (5 samples, then the rest; every company in every size; checks; edit; approve).
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { Empty, ErrorLine, PageHeader, Section, Status } from "@/components/ui";
import { AD_OUT, HEADLINE_MAX, LAYOUT_LABEL, LINE_MAX, type AdLayout, type AdMaster, type AdSizeKey, type AdVersion } from "@/lib/abm-ad";
import { STAGE_LABEL, type Stage } from "@/lib/abm-flow";
import { MultiPick } from "@/components/pick";
import { walletOn } from "@/lib/mode";
import { FxCard, FxCheck, FxRow } from "@/components/form-grid";
import { COMMON_TITLES } from "@/lib/li-options";
import { useGenKeys } from "@/lib/ad-pay";

async function api<T>(path: string, body?: unknown, method = "POST"): Promise<T> {
  const r = await fetch(path, body === undefined && method === "POST" ? { cache: "no-store" } : { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}

type Item = AdMaster & { versions: Record<string, number> };
export function OneAds() {
  const router = useRouter(); const [v, setV] = useState<Item[] | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  useEffect(() => { api<{ masters: Item[] }>("/api/abm/oneads").then((x) => setV(x.masters)).catch((e) => setErr(e.message)); }, []);
  const add = async () => { setBusy(true); try { const r = await api<{ master: AdMaster }>("/api/abm/oneads", {}); router.push(`/abm/creatives/${r.master.id}`); } catch (e) { setErr((e as Error).message); setBusy(false); } };
  return (
    <Section title={<>{t("1:1 ads")} <span className="dim" style={{ fontWeight: 400 }}>{t("one design, a finished ad for every target company")}</span></>} action={<button className="btn primary small" disabled={busy} onClick={add}>{t("New 1:1 ad")}</button>}>
      {err && <ErrorLine>{tx(err)}</ErrorLine>}
      {!v ? <div className="small dim">{t("Loading…")}</div> : !v.length ? <Empty icon="image" title={t("No 1:1 ads yet")} text={t("Write a brief, make the picture once, and each target company gets its own ad with its name and problem.")} action={<button className="btn primary" disabled={busy} onClick={add}>{t("New 1:1 ad")}</button>} />
        : <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))", gap: 12 }}>{v.map((m) => (
          <Link key={m.id} href={`/abm/creatives/${m.id}`} className="card col tplcard" style={{ padding: 0, gap: 0, overflow: "hidden", color: "inherit", textDecoration: "none" }}>
            <img src={`/api/abm/oneads/${m.id}/preview?size=wide&t=${m.updatedAt}`} alt="" style={{ width: "100%", aspectRatio: "1200/627", objectFit: "cover", display: "block", background: "var(--n100)" }} />
            <span className="col" style={{ padding: "10px 12px", gap: 2 }}><b className="small">{m.name}</b><span className="tiny dim">{t("{value} approved · {value2} to review", { value: m.versions.approved ?? 0, value2: (m.versions.draft ?? 0) + (m.versions.waiting ?? 0) })}</span></span>
          </Link>))}</div>}
    </Section>
  );
}

type Acc = { id: string; name: string; domain: string; industry?: string; stage?: Stage; facts: number };
type View = { master: AdMaster; versions: AdVersion[]; accounts: Acc[] };
export function OneAdPage({ id }: { id: string }) {
  const [v, setV] = useState<View | null>(null); const [err, setErr] = useState(""); const [tab, setTab] = useState<"brief" | "image" | "companies">("brief");
  const load = useCallback(() => { api<View>(`/api/abm/oneads/${id}`).then((x) => { setV(x); setErr(""); }).catch((e) => setErr(e.message)); }, [id]);
  useEffect(load, [load]);
  const making = v && Object.values(v.master.pictures).some((p) => p?.state === "making");
  useEffect(() => { if (!making) return; return everyVisible(load, 4000); }, [making, load]);
  if (err && !v) return <ErrorLine onRetry={load}>{tx(err)}</ErrorLine>;
  if (!v) return <div className="small dim">{t("Loading…")}</div>;
  return (
    <div className="col" style={{ gap: 18 }}>
      <PageHeader back={["/abm/creatives", t("Creatives")]} title={v.master.name} sub={t("1:1 ad · {length} of {lengthValue} accounts approved", { length: v.versions.filter((x) => x.status === "approved").length, lengthValue: v.accounts.length })} />
      <div className="chips"><button className={tab === "brief" ? "on" : ""} onClick={() => setTab("brief")}>{t("1 · Brief")}</button><button className={tab === "image" ? "on" : ""} onClick={() => setTab("image")}>{t("2 · Generate image")}</button><button className={tab === "companies" ? "on" : ""} onClick={() => setTab("companies")}>{t("3 · Review per account")} <span className="dim">{v.versions.length}/{v.accounts.length}</span></button></div>
      {tab === "companies" ? <Companies v={v} reload={load} /> : <Brief key={v.master.updatedAt + tab} v={v} reload={load} step={tab} next={() => setTab(tab === "brief" ? "image" : "companies")} />}
    </div>
  );
}

const OBJ: string[] = [msg("Awareness"), msg("Website visits"), msg("Demo requests"), msg("Downloads"), msg("Event registrations")];
const STYLES: [string, string][] = [[msg("Product screenshot"), msg("A clean product screenshot on a laptop or browser frame, soft gradient background in the brand colors, generous empty space for the words.")],
  [msg("Abstract brand shapes"), msg("Abstract geometric shapes and soft gradients in the brand colors, modern and calm, no objects, generous empty space for the words.")],
  [msg("Industry scene (no people)"), msg("A calm, realistic scene from the customer's industry (office, warehouse, store), no people's faces, soft light, generous empty space for the words.")],
  [msg("Bold color block"), msg("A bold solid color block in the brand's main color with one subtle texture or shape, very minimal, lots of empty space for the words.")]];
export function Brief({ v, reload, step, next }: { v: View; reload: () => void; step: "brief" | "image"; next: () => void }) {
  const keys = useGenKeys().status?.keys ?? {};
  const [m, setM] = useState<AdMaster>(v.master); const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const dirty = JSON.stringify(m) !== JSON.stringify(v.master);
  const up = (fn: (x: AdMaster) => void) => setM((c) => { const x = structuredClone(c); fn(x); return x; });
  const save = async () => { setBusy("s"); setErr(""); try { await api(`/api/abm/oneads/${m.id}`, m, "PUT"); reload(); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  const picture = async () => { setBusy("p"); setErr(""); try { if (dirty) await api(`/api/abm/oneads/${m.id}`, m, "PUT"); await api(`/api/abm/oneads/${m.id}/picture`, {}); reload(); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  const pics = m.sizes.map((s) => [s, v.master.pictures[s]] as const);
  const ins = (k: "company" | "industry") => up((x) => { x.text.headline = `${x.text.headline}${x.text.headline && !x.text.headline.endsWith(" ") ? " " : ""}{${k}}`; });
  return (
    <div className="row" style={{ gap: 24, alignItems: "flex-start", flexWrap: "wrap" }}>
      <div className="col" style={{ gap: 16, flex: "999 1 600px", minWidth: 0 }}>
        <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
          {err && <span className="small warnt" style={{ marginRight: "auto" }}>{tx(err)}</span>}
          <button className="btn" disabled={!dirty || !!busy} onClick={save}>{busy === "s" ? t("Saving…") : dirty ? t("Save") : t("Saved")}</button>
          <button className="btn primary" disabled={!!busy} onClick={async () => { if (dirty) await save(); next(); }}>{step === "brief" ? t("Next: generate image") : t("Next: review per account")}</button>
        </div>
        {step === "brief" ? <>
          <FxCard title={t("Campaign")}>
            <FxRow label={t("Name")}><input className="input" value={m.name} onChange={(e) => up((x) => { x.name = e.target.value; })} aria-label={t("Name")} /></FxRow>
            <FxRow label={t("Objective")}><select className="input fxw-md" value={OBJ.includes(m.brief.goal) ? m.brief.goal : "Website visits"} onChange={(e) => up((x) => { x.brief.goal = e.target.value; })} aria-label={t("Objective")}>{OBJ.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select></FxRow>
            <FxRow label={t("Funnel stage")}><select className="input fxw-md" value={m.brief.stage ?? ""} onChange={(e) => up((x) => { x.brief.stage = (e.target.value || undefined) as Stage | undefined; })} aria-label={t("Funnel stage")}><option value="">{t("Any stage")}</option>{(["target", "aware", "interested", "sales", "opportunity"] as Stage[]).map((s) => <option key={s} value={s}>{tx(STAGE_LABEL[s])}</option>)}</select></FxRow>
            <FxRow label={t("Target audience")} hint={t("Job titles this ad speaks to")}><MultiPick label={t("Target audience")} value={m.brief.who.split(/\s*(?:;| and |,)\s*/).filter(Boolean)} onChange={(v) => up((x) => { x.brief.who = v.join("; "); })} options={COMMON_TITLES} allowCustom placeholder={t("Search titles")} /></FxRow>
            <FxRow label={t("Key message")}><input className="input" value={m.brief.message} onChange={(e) => up((x) => { x.brief.message = e.target.value; })} aria-label={t("Key message")} /></FxRow>
            <FxRow label={t("Proof point")} hint={t("A result you can stand behind, e.g. a customer number")}><input className="input" value={m.brief.proof} onChange={(e) => up((x) => { x.brief.proof = e.target.value; })} aria-label={t("Proof point")} /></FxRow>
          </FxCard>
          <FxCard title={t("Ad copy")} sub={t("{company} and {industry} are filled in for each account")}>
            <FxRow label={t("Headline")} error={m.text.headline.length > HEADLINE_MAX ? t("Too long: {length}/{HEADLINE_MAX}", { length: m.text.headline.length, HEADLINE_MAX: HEADLINE_MAX }) : undefined} hint={<span className="row" style={{ gap: 6 }}>{t("{length}/{HEADLINE_MAX} · Insert", { length: m.text.headline.length, HEADLINE_MAX })} <button type="button" className="btn small" onClick={() => ins("company")}>{t("+ Account name")}</button><button type="button" className="btn small" onClick={() => ins("industry")}>{t("+ Industry")}</button></span>}>
              <input className="input" value={m.text.headline} onChange={(e) => up((x) => { x.text.headline = e.target.value; })} aria-label={t("Headline")} /></FxRow>
            <FxRow label={t("Subheadline")} error={m.text.line.length > LINE_MAX ? t("Too long: {length}/{LINE_MAX}", { length: m.text.line.length, LINE_MAX: LINE_MAX }) : undefined} hint={`${m.text.line.length}/${LINE_MAX}${m.slots.problem ? t(" · AI rewrites this per account with its pain point; this is the fallback") : ""}`}>
              <input className="input" value={m.text.line} onChange={(e) => up((x) => { x.text.line = e.target.value; })} aria-label={t("Subheadline")} /></FxRow>
            <FxRow label="CTA"><select className="input fxw-md" value={m.text.button} onChange={(e) => up((x) => { x.text.button = e.target.value; })} aria-label="CTA">{[...new Set([m.text.button, msg("Learn more"), msg("See how"), msg("Book a demo"), msg("Request demo"), msg("Get the report"), msg("Download"), msg("Register"), msg("Sign up"), msg("Try it free"), msg("Get started")])].filter(Boolean).map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select></FxRow>
          </FxCard>
        </> : <>
          <FxCard title={t("Visual")} sub={t("No text in the image: your copy is set on top, so it stays sharp and every account name is spelled right")}>
            <FxRow label={t("Style")}><span className="fxseg" style={{ display: "grid", gridTemplateColumns: "repeat(2, minmax(0, 1fr))" }}>{STYLES.map(([k, p]) => <button key={k} type="button" className={m.brief.picture === p ? "on" : ""} onClick={() => up((x) => { x.brief.picture = p; })}>{tx(k)}</button>)}</span></FxRow>
            <FxRow label={t("Image prompt")} hint={t("Pick a style above, or describe your own")}><textarea className="input" rows={4} value={m.brief.picture} placeholder={t("Describe the picture")} onChange={(e) => up((x) => { x.brief.picture = e.target.value; })} aria-label={t("Image prompt")} /></FxRow>
            <FxRow label={t("Layout")}><span className="fxseg">{(Object.keys(LAYOUT_LABEL) as AdLayout[]).map((k) => <button key={k} type="button" className={m.brief.layout === k ? "on" : ""} onClick={() => up((x) => { x.brief.layout = k; })}>{tx(LAYOUT_LABEL[k])}</button>)}</span></FxRow>
            <FxRow label={t("Avoid")}><input className="input" value={m.brief.never} onChange={(e) => up((x) => { x.brief.never = e.target.value; })} aria-label={t("Avoid")} /></FxRow>
            <FxRow label={t("Ad sizes")}><div className="fxline" style={{ height: 38, gap: 20 }}>{(Object.keys(AD_OUT) as AdSizeKey[]).map((s) => <label key={s} className="row small" style={{ gap: 8 }}><input type="checkbox" checked={m.sizes.includes(s)} onChange={(e) => up((x) => { x.sizes = e.target.checked ? [...new Set([...x.sizes, s])] : x.sizes.filter((y) => y !== s); })} />{tx(AD_OUT[s].label)}</label>)}</div></FxRow>
          </FxCard>
        </>}
      </div>
      <aside className="col" style={{ gap: 16, flex: "1 1 320px", maxWidth: 400 }}>
        {step === "brief" ? <>
          <FxCard title={t("Personalization")} sub={t("What changes for each account")}>
            <FxCheck checked={m.slots.name} onChange={(v) => up((x) => { x.slots.name = v; })} label={t("Account name")} note={t("Fills {company} in the copy")} />
            <FxCheck checked={m.slots.industry} onChange={(v) => up((x) => { x.slots.industry = v; })} label={t("Industry")} note={t("Fills {industry} in the copy")} />
            <FxCheck checked={m.slots.problem} onChange={(v) => up((x) => { x.slots.problem = v; })} label={t("Pain point")} note={t("AI writes the subheadline from each account’s research")} />
            {m.slots.problem && <textarea className="input" rows={3} value={m.slots.problemInstruction} onChange={(e) => up((x) => { x.slots.problemInstruction = e.target.value; })} aria-label={t("AI instruction")} />}
            <FxCheck checked={m.slots.logo} onChange={(v) => up((x) => { x.slots.logo = v; })} label={t("Account logo")} note={t("Off by default · LinkedIn may reject ads that use another company’s logo without permission")} warn />
          </FxCard>
          <FxCard title={t("Preview")} sub={t("With “Acme” · the image comes in step 2")}>
            <img src={`/api/abm/oneads/${m.id}/preview?size=wide&t=${v.master.updatedAt}`} alt={t("Preview")} style={{ width: "100%", aspectRatio: "1200 / 627", objectFit: "cover", borderRadius: 8, boxShadow: "var(--ring)", background: "var(--n100)" }} />
          </FxCard>
        </> : <FxCard title={t("Generate image")}>
          <label className="col" style={{ gap: 6 }}><span className="small" style={{ fontWeight: 500, color: "var(--ink2)" }}>{t("Billing")}</span>
            <select className="input" value={m.pay} onChange={(e) => up((x) => { x.pay = e.target.value as AdMaster["pay"]; })} aria-label={t("Billing")}><option value="credits">{walletOn() ? t("From your wallet") : t("Your default account, at cost")}</option><option value="fal" disabled={!keys.fal}>{t("My fal account{value}", { value: keys.fal ? ` · ••••${keys.fal.last4}` : t(" · not connected") })}</option><option value="higgsfield" disabled={!keys.higgsfield}>{t("My Higgsfield account{value}", { value: keys.higgsfield ? ` · ••••${keys.higgsfield.last4}` : t(" · not connected") })}</option></select>
            {(!keys.fal || !keys.higgsfield) && <span className="tiny dim">{t("Use your own account:")} <Link className="lnk" href="/creatives/connections#who-pays">{t("add a fal or Higgsfield key")}</Link></span>}</label>
          <button className="btn primary" disabled={!!busy || !m.brief.picture.trim() || !m.sizes.length} title={!m.brief.picture.trim() ? t("Write an image prompt or pick a style first") : undefined} onClick={picture}>{busy === "p" ? t("Starting…") : pics.some(([, p]) => p?.state === "ready") ? t("Generate again") : t("Generate image")}</button>
          {pics.map(([s, p]) => <div key={s} className="col" style={{ gap: 6 }}>
            <span className="tiny dim">{tx(AD_OUT[s].label)} · {!p || p.state === "none" ? t("not generated yet") : p.state === "making" ? t("generating… about a minute") : p.state === "failed" ? `failed: ${p.error}` : t("ready")}</span>
            <img src={`/api/abm/oneads/${m.id}/preview?size=${s}&t=${p?.at ?? v.master.updatedAt}`} alt={t("{label} preview", { label: AD_OUT[s].label })} style={{ width: s === "wide" ? "100%" : "56%", aspectRatio: s === "wide" ? "1200 / 627" : "1 / 1", objectFit: "cover", borderRadius: 8, boxShadow: "var(--ring)", background: "var(--n100)" }} /></div>)}
          <span className="tiny dim">{t("Previews use “Acme”. Each account gets its own copy on the same image.")}</span>
        </FxCard>}
      </aside>
    </div>
  );
}

function Companies({ v, reload }: { v: View; reload: () => void }) {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState(""); const [edit, setEdit] = useState<{ id: string; h: string; l: string } | null>(null);
  const by = new Map(v.versions.map((x) => [x.accountId, x])); const left = v.accounts.filter((a) => !by.has(a.id)).length;
  const run = async (k: string, path: string, body: object = {}, method = "POST") => { setBusy(k); setErr(""); try { await api(path, body, method); reload(); } catch (e) { setErr((e as Error).message); } setBusy(""); };
  const word: Record<AdVersion["status"], [string, "good" | "warn" | "bad" | "acc"]> = { approved: [msg("Approved · in its 1:1 campaign"), "good"], draft: [msg("To review"), "warn"], writing: [msg("Writing…"), "acc"], waiting: [msg("Waiting for your Claude"), "warn"], failed: [msg("Couldn’t write"), "bad"] };
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <span className="small dim">{t("{length} generated · {left} to go ·", { length: v.versions.length, left })} {v.versions.filter((x) => x.status === "approved").length} {t("approved")}</span><span className="grow" />
        {err && <span className="small warnt">{tx(err)}</span>}
        {!v.versions.length ? <button className="btn primary" disabled={!!busy || !v.accounts.length} onClick={() => run("s", `/api/abm/oneads/${v.master.id}/write`, { sample: true })}>{busy === "s" ? t("Writing…") : t("Generate 5 samples")}</button>
          : <>{left > 0 && <button className="btn" disabled={!!busy} onClick={() => run("r", `/api/abm/oneads/${v.master.id}/write`, { rest: true })}>{busy === "r" ? t("Writing…") : t("Generate the other {left}", { left })}</button>}
            <button className="btn primary" disabled={!!busy} onClick={() => run("a", `/api/abm/oneads/${v.master.id}/approve-all`)}>{t("Approve all without flags")}</button></>}
      </div>
      {!v.accounts.length && <Empty icon="image" title={t("No target accounts yet")} text={t("Add accounts in Setup, then come back.")} />}
      <div className="tcard" style={{ overflowX: "auto" }}><table className="dt" style={{ minWidth: 900 }}><thead><tr><th style={{ width: 220 }}>{t("Account")}</th>{v.master.sizes.map((s) => <th key={s}>{tx(AD_OUT[s].label)}</th>)}<th style={{ width: 240 }}>{t("Checks")}</th></tr></thead>
        <tbody>{v.accounts.map((a) => { const x = by.get(a.id); return (
          <tr key={a.id} style={{ verticalAlign: "top" }}>
            <td><b>{a.name}</b><div className="tiny dim">{a.industry ?? ""}{a.stage ? ` · ${STAGE_LABEL[a.stage]}` : ""}{!a.facts ? t(" · no research yet") : ""}</div>
              {x && <div className="row tiny" style={{ gap: 8, marginTop: 6 }}><button className="btn ghost small" onClick={() => setEdit({ id: a.id, h: x.values.headline, l: x.values.line })}>{t("Edit")}</button><button className="btn ghost small" disabled={!!busy} onClick={() => run("w" + a.id, `/api/abm/oneads/${v.master.id}/write`, { accountIds: [a.id] })}>{t("Regenerate")}</button></div>}
              {!x && <button className="btn small" style={{ marginTop: 6 }} disabled={!!busy} onClick={() => run("w" + a.id, `/api/abm/oneads/${v.master.id}/write`, { accountIds: [a.id] })}>{t("Generate")}</button>}</td>
            {v.master.sizes.map((s) => <td key={s}>{x ? <img src={`/api/abm/oneads/${v.master.id}/preview?account=${encodeURIComponent(a.id)}&size=${s}&t=${encodeURIComponent(x.at)}`} alt={`${a.name} ${AD_OUT[s].label}`} loading="lazy" style={{ width: s === "wide" ? 280 : 150, borderRadius: 6, boxShadow: "var(--ring)", display: "block" }} /> : <span className="sub">—</span>}</td>)}
            <td className="small">
              {edit?.id === a.id ? <div className="col" style={{ gap: 6 }}>
                <input className="input" value={edit.h} onChange={(e) => setEdit({ ...edit, h: e.target.value })} aria-label={t("Headline")} />
                <input className="input" value={edit.l} onChange={(e) => setEdit({ ...edit, l: e.target.value })} aria-label={t("Line")} />
                <span className="row" style={{ gap: 6 }}><button className="btn primary small" onClick={() => { void run("e", `/api/abm/oneads/${v.master.id}/versions/${a.id}`, { values: { headline: edit.h, line: edit.l } }, "PUT"); setEdit(null); }}>{t("Save")}</button><button className="btn ghost small" onClick={() => setEdit(null)}>{t("Cancel")}</button></span></div>
                : x ? <div className="col" style={{ gap: 4 }}>
                  {x.flags.length ? <span className="warnt">✕ {x.flags.join(" · ")}</span> : <span style={{ color: "var(--ok)" }}>{t("✓ Fits · name checked · has a source")}</span>}
                  {x.why.line && <span className="tiny dim">{t("Line: {line}", { line: x.why.line })}</span>}
                  <Status tone={word[x.status][1]}>{tx(word[x.status][0])}</Status>
                  {x.status !== "approved" && x.status !== "waiting" && x.status !== "writing" && <button className="btn primary small" style={{ alignSelf: "flex-start" }} disabled={!!busy} onClick={() => run("ap" + a.id, `/api/abm/oneads/${v.master.id}/versions/${a.id}`, { approve: true }, "PUT")}>{t("Approve")}</button>}
                  {x.error && <span className="tiny warnt">{tx(x.error)}</span>}</div> : <span className="sub">{t("Not written yet")}</span>}
            </td></tr>); })}</tbody></table></div>
      <span className="small dim">{t("Approved ads become each account’s 1:1 creative, ready for its campaign. Their logo is {value} (Brief › What changes).", { value: v.master.slots.logo ? "on" : "off" })}</span>
    </div>
  );
}
