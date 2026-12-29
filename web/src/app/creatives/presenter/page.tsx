"use client";
// Creatives › Make › Presenter video (screen agreed 19 Nov): pick who presents (made-up, or your own
// with permission), write what they say, see the cost, make it. A 9:16 phone-selfie video with captions in your brand
// colour; every word is checked and a misread piece is filmed again. Finished videos land in Approved.
import { fitPicture } from "@/lib/fit-picture";
import Link from "next/link";
import { useCallback, useEffect, useRef, useState } from "react";
import { AgentPage } from "@/components/gtm-ui";
import { Drawer } from "@/components/shell";
import { Icon } from "@/components/icons";
import { ErrorLine, PageHeader, Section, Status } from "@/components/ui";
import { fileSrc } from "@/lib/ad-library";
import { everyVisible } from "@/lib/poll";
import { cents } from "@/lib/money";

type Presenter = { id: string; name: string; persona: string | null; still_key: string; source: "made" | "customer" };
type Video = { id: string; status: string; error: string | null; script: string; presenter: string; asset_key: string | null; created_at: string };
type Progress = { status: string; step: string | null; pct: number | null; pieces: { text: string; takes: number; score: number | null }[] };

async function api<T>(body: object | FormData): Promise<T> {
  const r = await fetch("/api/ads/presenter", body instanceof FormData ? { method: "POST", body } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({})); if (!r.ok) throw new Error(j.error ?? "That didn't work · try again"); return j as T;
}
const words = (t: string) => t.split(/\s+/).filter(Boolean).length;

export default function PresenterVideo() {
  const [d, setD] = useState<{ presenters: Presenter[]; videos: Video[] } | null>(null); const [err, setErr] = useState("");
  const [pick, setPick] = useState<string | null>(null); const [script, setScript] = useState("");
  // From a blog post's Repurpose › Short video: the lines arrive in ?script=.
  useEffect(() => { const t = new URLSearchParams(location.search).get("script"); if (t) setScript(t.slice(0, 1200)); }, []);
  const [est, setEst] = useState<{ credits: number } | null>(null); const [busy, setBusy] = useState(""); const [adding, setAdding] = useState(false);
  const load = useCallback(() => fetch("/api/ads/presenter", { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j.error) setErr(j.error); else { setD(j); setPick((p) => p ?? j.presenters[0]?.id ?? null); } }).catch(() => setErr("Couldn't load presenters")), []);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => { if (!d?.videos.some((v) => v.status === "making")) return; return everyVisible(() => { void load(); }, 8000); }, [d, load]);
  // The cost follows the script, a moment after typing stops.
  const t = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => { if (t.current) clearTimeout(t.current); const n = words(script); if (n < 6) { setEst(null); return; } t.current = setTimeout(() => { api<{ credits: number }>({ action: "estimate", script }).then(setEst).catch(() => setEst(null)); }, 400); }, [script]);
  const n = words(script); const secs = Math.round(n / 2.6);
  const make = async () => {
    setBusy("make"); setErr("");
    try { await api({ action: "make", script, presenterId: pick }); setScript(""); await load(); } catch (e) { setErr((e as Error).message); } finally { setBusy(""); }
  };
  return (
    <AgentPage>
      <PageHeader title="Presenter video" sub="A 9:16 phone-selfie ad: a presenter says your script, with captions in your brand color" back={["/creatives/make", "Make"]} />
      {err && <ErrorLine>{err}</ErrorLine>}
      {d && <div className="grid2 ob-pair" style={{ alignItems: "start" }}>
        <Section title="1 · Who presents" action={<button className="btn small" onClick={() => setAdding(true)}><Icon name="plus" size={13} />New presenter</button>}>
          {d.presenters.length === 0 ? <div className="card col" style={{ gap: 8, alignItems: "flex-start" }}><span className="small dim">No presenters yet. Make up a person who doesn&apos;t exist, or add your founder with their permission.</span><button className="btn primary small" onClick={() => setAdding(true)}>Add a presenter</button></div>
            : <div className="pv-grid">{d.presenters.map((p) => (
              <button key={p.id} className={`ccard pv-card ${pick === p.id ? "on" : ""}`} onClick={() => setPick(p.id)} aria-pressed={pick === p.id}>
                <span className="tileart" style={{ aspectRatio: "2 / 3" }}>{/* eslint-disable-next-line @next/next/no-img-element */}<img src={fileSrc(p.still_key)} alt="" style={{ width: "100%", height: "100%", objectFit: "cover" }} /></span>
                <b className="small">{p.name}</b><span className="tiny dim">{p.source === "made" ? "Made up" : "Your own, with permission"}</span>
              </button>))}</div>}
        </Section>
        <Section title="2 · What they say">
          <div className="card col" style={{ gap: 10 }}>
            <textarea className="input" rows={7} aria-label="Script" placeholder={"Closing the books took us 8 days. Now it takes 3. Here's the one change that did it…"} value={script} onChange={(e) => setScript(e.target.value)} />
            <span className="row tiny dim" style={{ justifyContent: "space-between" }}><span>{n} words · about {secs} seconds</span><span title="Read like a person talks: short sentences, one idea. A long script is filmed in takes and joined">Any length</span></span>
            <div className="row" style={{ justifyContent: "space-between", gap: 10, borderTop: "1px solid var(--line)", paddingTop: 10 }}>
              <span className="tiny dim" title="Each piece is filmed once; a piece where a word comes out wrong is filmed again, charged then">{est ? `about ${cents(est.credits)}` : "The cost shows as you write"}</span>
              <button className="btn primary" disabled={!!busy || !pick || n < 1} onClick={make}>{busy === "make" ? "Starting…" : "Make the video"}</button>
            </div>
            <span className="tiny dim">5 to 10 minutes. Every word is checked; you get it in Approved.</span>
          </div>
        </Section>
      </div>}
      {d && d.videos.length > 0 && <Section title="Your videos">
        <div className="pv-grid">{d.videos.map((v) => <VideoCard key={v.id} v={v} />)}</div>
      </Section>}
      {adding && <AddPresenter onClose={() => setAdding(false)} onAdded={(id) => { setAdding(false); setPick(id); void load(); }} />}
    </AgentPage>
  );
}

function VideoCard({ v }: { v: Video }) {
  const [p, setP] = useState<Progress | null>(null);
  useEffect(() => { if (v.status !== "making") return; const get = () => fetch(`/api/ads/presenter?video=${v.id}`).then((r) => r.json()).then(setP).catch(() => {}); get(); return everyVisible(get, 6000); }, [v.id, v.status]);
  return (
    <div className="ccard pv-card">
      <span className="tileart" style={{ aspectRatio: "9 / 16" }}>
        {v.status !== "making" && v.asset_key ? <video src={fileSrc(v.asset_key)} controls playsInline style={{ width: "100%", height: "100%", objectFit: "cover" }} />
          : <span className="col tiny dim" style={{ gap: 6, alignItems: "center", padding: 10, textAlign: "center" }}>{v.status === "failed" ? <><Icon name="x" size={16} />{v.error ?? "Failed"}</> : <><span className="spin" />{p?.step ?? "Starting"}{p?.pct ? ` · ${Math.round(p.pct)}%` : ""}</>}</span>}
      </span>
      <span className="tiny" style={{ display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>“{v.script}”</span>
      <span><Status tone={v.status === "failed" ? "bad" : v.status === "making" ? "acc" : "good"}>{v.status === "making" ? "Filming" : v.status === "failed" ? "Failed" : v.status === "approved" ? "Approved" : "Ready"}</Status></span>
    </div>
  );
}

function AddPresenter({ onClose, onAdded }: { onClose: () => void; onAdded: (id: string) => void }) {
  const [mode, setMode] = useState<"made" | "own">("made");
  const [persona, setPersona] = useState(""); const [setting, setSetting] = useState(""); const [name, setName] = useState("");
  const [file, setFile] = useState<File | null>(null); const [consent, setConsent] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const save = async () => {
    setBusy(true); setErr("");
    try {
      let r: { id: string };
      if (mode === "made") r = await api({ action: "presenter", persona, setting, name });
      else { const f = new FormData(); f.set("photo", await fitPicture(file!, 8_000_000, 3_000)); f.set("name", name); f.set("consent", consent); r = await api(f); }
      onAdded(r.id);
    } catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  return (
    <Drawer onClose={onClose}>
      <div className="spread"><b>New presenter</b><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <div className="chips apchips" role="tablist">
        <button className={mode === "made" ? "on" : ""} onClick={() => setMode("made")}>Make one up</button>
        <button className={mode === "own" ? "on" : ""} onClick={() => setMode("own")}>Your own person</button>
      </div>
      {mode === "made" ? <>
        <span className="small dim">A real-looking phone photo of a person who doesn&apos;t exist. Never describe a real or famous person.</span>
        <label className="small col" style={{ gap: 4 }}>Who they are<input className="input" value={persona} onChange={(e) => setPersona(e.target.value)} placeholder="a finance manager in her 40s" /></label>
        <label className="small col" style={{ gap: 4 }}>Where they are <span className="dim">· optional</span><input className="input" value={setting} onChange={(e) => setSetting(e.target.value)} placeholder="a bright home office" /></label>
        <label className="small col" style={{ gap: 4 }}>Name <span className="dim">· optional, for you</span><input className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="Maya" /></label>
        <span className="row" style={{ gap: 10 }}><button className="btn primary" disabled={busy || persona.trim().length < 8} onClick={save}>{busy ? "Making the photo…" : "Make the presenter"}</button><span className="tiny dim">about $0.01</span></span>
      </> : <>
        <span className="small dim">A founder or teammate who agreed to appear. Their photo, facing the camera, head and shoulders.</span>
        <label className="small col" style={{ gap: 4 }}>Photo<input className="input" type="file" accept="image/jpeg,image/png,image/webp" onChange={(e) => setFile(e.target.files?.[0] ?? null)} /></label>
        <label className="small col" style={{ gap: 4 }}>Name<input className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="Maya Chen" /></label>
        <label className="small col" style={{ gap: 4 }}>Who gave permission<input className="input" value={consent} onChange={(e) => setConsent(e.target.value)} placeholder="Maya Chen, our CEO, agreed on Nov 19" /></label>
        <button className="btn primary" disabled={busy || !file || consent.trim().length < 10} onClick={save}>{busy ? "Saving…" : "Add presenter"}</button>
      </>}
      {err && <p className="small" role="alert" style={{ color: "var(--er)", margin: 0 }}>{err}</p>}
      <span className="tiny dim">Presenters stay in your workspace. <Link className="lnk" href="/creatives/library">Approved</Link> keeps every video they make.</span>
    </Drawer>
  );
}
