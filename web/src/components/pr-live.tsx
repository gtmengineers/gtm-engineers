"use client";
import { everyVisible } from "@/lib/poll";
// PR & Media, live: the press desk in Settings and the Requests inbox, on the server routes under /api/pr.
// Demo pages are untouched; these render only in live mode (PrPage's `live` slot).
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { Empty, ErrorLine, List, PageHeader, Row, Section, Skel, SkelTable, Status, Working } from "./ui";
import { Fit } from "./pr-ui";
import { OutreachSettings } from "./pr-outreach";
import { Icon } from "./icons";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { dueLabel, shortDate, words } from "@/lib/pr";
import { PLACEHOLDER } from "@/lib/search-kit";
import { ANSWER_MAX_WORDS, OPT_OUT, PRESS_DESK_ON } from "@/lib/pr-rules";
import { UsedFacts } from "./used-facts";

type Flag = { level: "red" | "amber"; text: string };
type Req = {
  id: string; source: string; outlet: string; journalist: string; topic: string; wants: string; criteria: string[]; format: string;
  deadline: string | null; fit: number | null; reasons: { qualifies: string[]; missing: string[]; unsure: string[]; line: string } | null;
  hidden: boolean; status: string; draftState: string | null; draftError: string | null; answer: string | null; flags: Flag[]; sentAt: string | null; canReply: boolean; facts?: string[];
};
type Desk = { address: string | null; paused: boolean; ready: boolean; sources: { source: string; signup: string }[]; mail: { source: string; subject: string; at: string; links: string[] }[] };
type Settings = { spokesperson: { name: string; title: string; email: string; bio: string }; topics: string[]; dailyCap: number; minFit: number; sources: Record<string, boolean>;
  pitchCap: number; followUpDays: number; g2Url: string; capterraUrl: string; category: string };

async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? "That didn't work. Try again.");
  return j as T;
}

function CopyBtn({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  return <button className="btn small" onClick={() => { navigator.clipboard?.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1500); }).catch(() => {}); }}>{done ? "Copied" : "Copy"}</button>;
}

// ---- Settings -------------------------------------------------------------------------------------------------------

export function LiveSettings() {
  const [desk, setDesk] = useState<Desk | null>(null);
  const [st, setSt] = useState<Settings | null>(null);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false); const [saved, setSaved] = useState(""); const [topic, setTopic] = useState(""); const [spErr, setSpErr] = useState("");
  const load = useCallback(() => { setErr(""); Promise.all([api<Desk>("/api/pr/desk"), api<Settings>("/api/pr/settings")]).then(([d, s]) => { setDesk(d); setSt(s); }).catch((e) => setErr(e.message)); }, []);
  useEffect(load, [load]);
  const save = async (patch: Partial<Settings>, what: string) => {
    try { setSt(await api<Settings>("/api/pr/settings", patch)); setSaved(what); setTimeout(() => setSaved(""), 1500); } catch (e) { setErr((e as Error).message); }
  };
  if (err && !st) return <div className="pgnarrow"><PageHeader title="PR & Media settings" /><ErrorLine onRetry={load}>{err}</ErrorLine></div>;
  if (!desk || !st) return <div className="pgnarrow col" style={{ gap: 16 }}><Skel w={240} h={28} /><SkelTable rows={3} cols={2} /></div>;
  const sp = st.spokesperson;
  const setSp = (p: Partial<Settings["spokesperson"]>) => setSt({ ...st, spokesperson: { ...sp, ...p } });
  return (
    <div className="pgnarrow">
      <PageHeader title="PR & Media settings" sub={PRESS_DESK_ON ? (desk.address ? `Press desk ${desk.address}` : "No press desk yet") : undefined} />
      {err && <ErrorLine>{err}</ErrorLine>}
      {/* The press desk and journalist requests are hidden for now. */}
      {PRESS_DESK_ON && <Section title={<span id="desk">Your press desk</span>}>
        {!desk.address ? (
          <div className="formbox">
            <span className="small dim" title="Journalist request emails arrive here, not in your own inbox">An email address that receives request digests for you</span>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn primary" disabled={busy || !desk.ready} title={desk.ready ? undefined : "Not available yet · ask your GTM Engineers team"}
                onClick={async () => { setBusy(true); try { setDesk(await api<Desk>("/api/pr/desk", {})); } catch (e) { setErr((e as Error).message); } finally { setBusy(false); } }}>{busy ? "Setting up…" : "Set up press desk"}</button>
            </div>
          </div>
        ) : (
          <div className="col" style={{ gap: 12 }}>
            <List>
              <Row icon={<Icon name="inbox" size={18} />} title={<span className="mono">{desk.address}</span>} meta="Request digests arrive here" right={<CopyBtn text={desk.address} />} />
            </List>
            {desk.paused && <div className="flag red small">Sending is paused · ask your GTM Engineers team</div>}
            <List>{desk.sources.map((s) => (
              <Row key={s.source} title={s.source} meta="Sign up as a source with this address"
                right={<a className="btn small" href={s.signup} target="_blank" rel="noopener noreferrer">Sign up</a>} />
            ))}</List>
            {desk.mail.length > 0 && <List>{desk.mail.map((m, i) => (
              <Row key={i} title={<span className="small">{m.subject}</span>} meta={`${m.source} · ${shortDate(m.at)}`}
                right={m.links[0] ? <a className="btn small" href={m.links[0]} target="_blank" rel="noopener noreferrer" title={m.links[0]}>Open link</a> : undefined} />
            ))}</List>}
          </div>
        )}
      </Section>}

      <Section title="Spokesperson" action={saved === "sp" ? <Status tone="good">Saved</Status> : undefined}>
        <div className="formbox">
          <label className="sxrow"><span>Name</span><input className="input" aria-label="Name" value={sp.name} onChange={(e) => setSp({ name: e.target.value })} /></label>
          <label className="sxrow"><span>Title</span><input className="input" aria-label="Title" value={sp.title} onChange={(e) => setSp({ title: e.target.value })} /></label>
          <label className="sxrow"><span title="Journalists reply here">Email</span><input className="input" type="email" aria-label="Email" placeholder="you@company.com" value={sp.email} aria-invalid={!!spErr} onChange={(e) => { setSp({ email: e.target.value }); setSpErr(""); }} /></label>
          {spErr && <span className="tiny" style={{ color: "var(--er)", marginTop: -6 }}>{spErr}</span>}
          <label className="sxrow"><span title="Used when drafting answers">Bio</span><textarea className="input" rows={2} aria-label="Bio" value={sp.bio} onChange={(e) => setSp({ bio: e.target.value })} /></label>
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small primary" onClick={async () => { setSpErr(""); try { setSt(await api<Settings>("/api/pr/settings", { spokesperson: sp })); setSaved("sp"); setTimeout(() => setSaved(""), 1500); } catch (e) { setSpErr((e as Error).message); } }}>Save spokesperson</button></div>
        </div>
      </Section>

      <Section title="Topics">
        <div className="formbox">
          <div className="row" style={{ gap: 6 }}>{st.topics.map((t) => <span key={t} className="tag mute">{t}<button className="btn ghost small" style={{ padding: "0 2px", minHeight: 0 }} aria-label={`Remove ${t}`} onClick={() => save({ topics: st.topics.filter((x) => x !== t) }, "")}>✕</button></span>)}</div>
          <div className="row"><input className="input grow" aria-label="Add a topic" placeholder="Add a topic" value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim()) { save({ topics: [...st.topics, topic.trim()] }, ""); setTopic(""); } }} />
            <button className="btn small" disabled={!topic.trim()} onClick={() => { save({ topics: [...st.topics, topic.trim()] }, ""); setTopic(""); }}>Add topic</button></div>
        </div>
      </Section>

      {PRESS_DESK_ON && <Section title="Answers">
        <div className="formbox">
          <div className="sxrow"><span title="Answers over the limit wait for the next day">Daily limit</span><div className="chips"><input type="number" min={1} aria-label="Answers a day" className="input" style={{ width: 90 }} defaultValue={st.dailyCap} onBlur={(e) => { const n = Math.round(+e.target.value); if (n >= 1 && n !== st.dailyCap) void save({ dailyCap: n }, ""); }} /><span className="small dim">a day</span></div></div>
          <div className="sxrow"><span title="Requests below this fit are hidden">Fit bar</span><div className="chips"><input type="number" min={0} aria-label="Fit bar" className="input" style={{ width: 90 }} defaultValue={st.minFit} onBlur={(e) => { const n = Math.round(+e.target.value); if (n >= 0 && n !== st.minFit) void save({ minFit: n }, ""); }} /></div></div>
          <div className="sxrow"><span>Sources</span><div className="chips">{Object.keys(st.sources).map((k) => <button key={k} className={st.sources[k] ? "on" : ""} onClick={() => save({ sources: { ...st.sources, [k]: !st.sources[k] } }, "")}>{k}</button>)}</div></div>
          <div className="sxrow"><span>Every email</span><span className="small dim" title="Added to every answer; can't be removed">“{OPT_OUT}”</span></div>
        </div>
      </Section>}
      <OutreachSettings st={st} save={(patch, what) => save(patch as Partial<Settings>, what)} desk={desk.address} />
    </div>
  );
}

// ---- Requests -------------------------------------------------------------------------------------------------------

type Tab = "fit" | "hidden" | "sent" | "skipped";
const TAB_LABEL: Record<Tab, string> = { fit: "Fit", hidden: "Hidden", sent: "Answered", skipped: "Skipped" };

export function LiveRequests() {
  const router = useRouter(); const qs = useSearchParams();
  const [tab, setTab] = useState<Tab>("fit");
  const [rows, setRows] = useState<Req[] | null>(null);
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [desk, setDesk] = useState<Desk | null>(null);
  const [err, setErr] = useState("");
  const load = useCallback(() => {
    api<{ requests: Req[]; counts: Record<string, number> }>(`/api/pr/requests?view=${tab}`).then((r) => { setRows(r.requests); setCounts(r.counts); setErr(""); }).catch((e) => setErr(e.message));
  }, [tab]);
  useEffect(() => { load(); api<Desk>("/api/pr/desk").then(setDesk).catch(() => {}); }, [load]);
  // While an answer is being written, check every few seconds.
  useEffect(() => { if (!rows?.some((r) => r.draftState === "writing")) return; return everyVisible(load, 3000); }, [rows, load]);
  const sel = rows?.find((r) => r.id === qs.get("r")) ?? rows?.[0];
  const patch = (r: Req) => setRows((cur) => cur?.map((x) => (x.id === r.id ? { ...x, ...r } : x)) ?? null);
  return (
    <div>
      <PageHeader title="Requests" sub={desk?.address ? <span title="Request digests sent to your press desk">From {desk.address}</span> : undefined}
        actions={<div className="chips" role="group" aria-label="Show">{(Object.keys(TAB_LABEL) as Tab[]).map((k) => <button key={k} className={tab === k ? "on" : ""} onClick={() => { setTab(k); setRows(null); }}>{TAB_LABEL[k]}{counts[k] ? ` ${counts[k]}` : ""}</button>)}</div>} />
      {err && <ErrorLine onRetry={load}>{err}</ErrorLine>}
      {desk && !desk.address ? <Empty icon="inbox" title="No press desk yet" text="Requests arrive at your press desk." action={<Link className="btn primary" href="/pr/settings#desk">Set up press desk</Link>} />
        : !rows ? <SkelTable rows={4} cols={3} />
        : !rows.length ? <Empty icon="inbox" title={tab === "fit" ? "No open requests" : "Nothing here"} text={tab === "fit" ? "New requests arrive with each digest." : undefined} />
        : (
          <div className="prpane">
            <List>{rows.map((r) => (
              <Row key={r.id} onClick={() => router.replace(`/pr/requests?r=${r.id}`)}
                title={<span className="small" style={{ fontWeight: sel?.id === r.id ? 600 : 500 }}>{r.topic.length > 90 ? `${r.topic.slice(0, 88)}…` : r.topic}</span>}
                meta={`${r.source} · ${r.outlet} · ${r.status === "sent" ? `Answered ${shortDate(r.sentAt ?? undefined)}` : r.deadline ? dueLabel(r.deadline) : "No deadline"}`}
                right={r.fit !== null ? <Fit n={r.fit} /> : undefined} />
            ))}</List>
            {sel && <Detail key={sel.id} r={sel} onChange={(r) => { patch(r); if (r.status !== sel.status) load(); }} />}
          </div>
        )}
    </div>
  );
}

/** ✓ / ✗ / ? for one criterion, from the fit reasons (which hold the same phrases, maybe shortened). */
function mark(c: string, rs: Req["reasons"]): "yes" | "no" | "unsure" | null {
  if (!rs) return null;
  const has = (xs: string[]) => xs.some((x) => c.startsWith(x.replace(/…$/, "")));
  return has(rs.qualifies) ? "yes" : has(rs.missing) ? "no" : has(rs.unsure) ? "unsure" : null;
}

function Detail({ r, onChange }: { r: Req; onChange: (r: Req) => void }) {
  const s = useStore();
  const [text, setText] = useState(r.answer ?? "");
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  useEffect(() => { setText(r.answer ?? ""); }, [r.answer]);
  const closed = r.deadline ? dueLabel(r.deadline) === "Closed" : false;
  const may = can(s, "pr", "approve");
  const run = async (what: string, path: string, body: unknown = {}) => {
    setBusy(what); setErr("");
    try { onChange(await api<Req>(path, body)); } catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  const n = words(text);
  // Word count and the placeholder are checked on the text as edited; the rest come from the server.
  const own = (f: { text: string }) => / words · |customer result/.test(f.text);
  const red = r.flags.filter((f) => f.level === "red" && !own(f));
  const warn = [...(text.includes(PLACEHOLDER) ? ["Needs a real customer result · add one in Brain or edit it out"] : []), ...(n > ANSWER_MAX_WORDS ? [`${n} words · under ${ANSWER_MAX_WORDS} gets used more`] : [])];
  return (
    <div className="card col" style={{ gap: 12 }}>
      <div className="col" style={{ gap: 4 }}>
        <span className="tiny dim">{r.source} · {r.outlet}{r.journalist ? ` · ${r.journalist}` : ""} · <span title="What they asked for">{r.format === "data" ? "Data" : r.format === "interview" ? "Interview" : "Quote"}</span></span>
        <b>{r.topic}</b>
        <span className="row small" style={{ gap: 12, flexWrap: "wrap" }}>
          {r.deadline && <Status tone={closed ? "mute" : dueLabel(r.deadline).startsWith("Today") ? "warn" : "acc"}>{closed ? "Closed" : `Due ${dueLabel(r.deadline).toLowerCase()}`}</Status>}
          {r.fit !== null && <span title={r.reasons?.line}><Fit n={r.fit} /> <span className="dim">{r.reasons?.line}</span></span>}
        </span>
      </div>
      <div className="prquote" title="What the journalist wants">{r.wants}</div>
      <Link className="tiny" href="/swipe?tab=pr&kind=pitch" title="Real pitches journalists answered, with why they worked">See great expert answers</Link>
      {r.criteria.length > 0 && (
        <div className="col" style={{ gap: 2 }}>
          <span className="tiny dim">Who qualifies</span>
          {r.criteria.map((c) => { const m = mark(c, r.reasons); return (
            <span key={c} className="small row" style={{ gap: 6 }} title={m === "yes" ? "You qualify" : m === "no" ? "You don't" : "Not sure from what we know"}>
              <span style={{ color: m === "yes" ? "var(--ok)" : m === "no" ? "var(--bad)" : "var(--ink2)", width: 14 }}>{m === "yes" ? "✓" : m === "no" ? "✗" : "?"}</span>{c}
            </span>); })}
        </div>
      )}
      {err && <div className="flag red small">{err}</div>}
      {r.status === "sent" ? <><span className="small dim">Answered {shortDate(r.sentAt ?? undefined)}</span><div className="prquote">{r.answer}</div></>
        : r.draftState === "writing" ? <Working>Your Claude is drafting an answer from your Brain</Working>
        : r.answer && r.status !== "skipped" ? <>
          <textarea className="input" rows={8} aria-label="Answer" disabled={closed || !!busy} value={text} onChange={(e) => setText(e.target.value)} />
          <span className="row small dim" style={{ gap: 12 }}><span>{n} words · signed as your spokesperson, sent from your press desk</span><UsedFacts ids={r.facts} /></span>
          {r.flags.filter((f) => f.level === "amber" && !own(f)).map((f) => <div key={f.text} className="flag amber small">{f.text}</div>)}
          {red.map((f) => <div key={f.text} className="flag red small">{f.text}{/email/.test(f.text) && <> · <Link href="/pr/settings">Settings</Link></>}</div>)}
          {warn.map((w) => <div key={w} className="flag amber small">{w}</div>)}
          <div className="row" style={{ justifyContent: "flex-end" }}>
            <button className="btn ghost small" disabled={!!busy} onClick={() => run("skip", `/api/pr/requests/${r.id}/skip`)}>Skip</button>
            <button className="btn small" disabled={!!busy || closed} onClick={() => run("draft", `/api/pr/requests/${r.id}/draft`)}>Draft again</button>
            <button className="btn primary" disabled={!!busy || closed || !may || red.length > 0 || !r.canReply}
              title={!may ? "You can edit here but not send. Ask an owner or admin." : undefined}
              onClick={() => run("send", `/api/pr/requests/${r.id}/send`, { answer: text, anyway: warn.length > 0 })}>{busy === "send" ? "Sending…" : warn.length ? "Send anyway" : "Approve and send"}</button>
          </div>
        </> : <>
          {r.draftState === "waiting_ai" && <div className="nudge"><span className="ai">✦</span><div className="spread" style={{ gap: 12 }}><span className="small">{r.draftError}</span><Link className="btn small primary" href="/connections#claude">Connect Claude</Link></div></div>}
          {r.draftState === "failed" && <div className="flag red small">{r.draftError}</div>}
          <div className="row" style={{ justifyContent: "flex-end" }}>
            <button className="btn ghost small" disabled={!!busy} onClick={() => run("skip", `/api/pr/requests/${r.id}/skip`, r.status === "skipped" ? { undo: true } : {})}>{r.status === "skipped" ? "Bring back" : "Skip"}</button>
            {r.status !== "skipped" && <button className="btn primary" disabled={!!busy || closed} onClick={() => run("draft", `/api/pr/requests/${r.id}/draft`)}>{busy === "draft" ? "Starting…" : "Draft answer"}</button>}
          </div>
        </>}
    </div>
  );
}
