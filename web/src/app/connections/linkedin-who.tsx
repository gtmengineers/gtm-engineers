"use client";
// LinkedIn: who's connected and who posts. Several people, each with their own LinkedIn, plus connect links a
// teammate opens to connect directly. Live reads /api/connections/linkedin/people
// (pipeline/connections/linkedin-people.ts); demo uses the made-up team. Shown on Connections, People and LinkedIn
// settings.
import { useEffect, useState } from "react";
import { Avatar } from "@/components/gtm-ui";
import { Status } from "@/components/ui";
import { gtm, team, useGtm } from "@/lib/gtm";
import { setLiNow } from "@/lib/gtm/li-author";
import { isLive } from "@/lib/mode";

export type LiPage = { urn: string; name: string; url?: string; logo?: string };
export type LiPerson = { person: string; name: string; photo: string | null; url: string | null; urn: string | null; pages: LiPage[]; status: string; error?: string | null };
export type LiAuthor = { urn: string; name: string; page: boolean };
export type LiInvite = { id: string; person: string; name: string; by: string; expires: string; opened?: boolean };
export type LiAll = { people: LiPerson[]; authors: LiAuthor[]; postAs: string | null; invites: LiInvite[] };
/** Kept for older callers: the first connected person, their pages, and who posts. */
export type LiWho = { name: string; photo: string | null; url: string | null; urn: string | null; pages: LiPage[]; postAs: string | null };

// One fetch shared by every piece on a page.
let shared: { at: number; p: Promise<LiAll | null> } | null = null;
const listeners = new Set<(w: LiAll | null) => void>();
function load(force = false): Promise<LiAll | null> {
  if (!force && shared && Date.now() - shared.at < 5000) return shared.p;
  const p = fetch("/api/connections/linkedin/people", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null) as Promise<LiAll | null>;
  shared = { at: Date.now(), p }; void p.then((w) => { setLiNow(w); listeners.forEach((l) => l(w)); });
  return p;
}
const post = (body: unknown) => fetch("/api/connections/linkedin/people", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) })
  .then(async (r) => ({ ok: r.ok, j: await r.json().catch(() => ({})) })).catch(() => ({ ok: false, j: { error: "Couldn't reach the server · try again" } }));

const DEMO_KEY = "gtm-li-postas-demo";
const DEMO_INV = "gtm-li-invites-demo";
const readLs = (k: string) => { try { return localStorage.getItem(k); } catch { return null; } };
const writeLs = (k: string, v: string) => { try { localStorage.setItem(k, v); } catch { /* private window */ } };
const demoInvites = (): LiInvite[] => { try { return JSON.parse(readLs(DEMO_INV) ?? "[]"); } catch { return []; } };
const WEEK = 7 * 86_400_000;
/** Who's "connected" on People: connected once, even if their sign-in has since run out (they get Reconnect). */
export const wasConnected = (s: string) => s === "active" || s === "expired" || s === "failed" || s === "inactive";

/** Everyone's LinkedIn, the open connect links, and who posts. */
export function useLinkedInPeople() {
  const g = useGtm(); const live = isLive();
  const [srv, setSrv] = useState<LiAll | null | undefined>(undefined);
  const [demoPick, setDemoPick] = useState<string | null>(null);
  const [demoInv, setDemoInv] = useState<LiInvite[]>([]);
  useEffect(() => {
    if (!live) { setDemoPick(readLs(DEMO_KEY)); setDemoInv(demoInvites()); return; }
    listeners.add(setSrv); void load().then(setSrv);
    return () => { listeners.delete(setSrv); };
  }, [live]);
  // Live: keep the plan's people in step with who is really connected (People, Write's "Post as", slots).
  useEffect(() => {
    if (!live || !srv) return;
    const founder = srv.people.find((p) => p.person === "profile" && wasConnected(p.status)); const page = founder?.pages[0];
    gtm.syncLinkedInPeople(srv.people.filter((p) => p.status !== "invited" && p.status !== "initiated").map((p) => ({ person: p.person, name: p.person === "profile" ? p.name : "", on: wasConnected(p.status) })),
      founder ? { name: page?.name ?? "", on: !!page } : undefined);
  }, [live, srv]);

  const a = g.social.accounts;
  const demo: LiAll = (() => {
    const people: LiPerson[] = team(g).filter((p) => p.connected).map((p) => ({ person: p.id, name: p.name, photo: null, url: null, urn: `demo:${p.id}`, pages: p.id === "profile" && a.page.connected ? [{ urn: "demo:page", name: a.page.name }] : [], status: "active" }));
    const authors: LiAuthor[] = [...people.map((p) => ({ urn: p.urn!, name: p.name, page: false })), ...people.flatMap((p) => p.pages.map((x) => ({ urn: x.urn, name: x.name, page: true })))];
    const postAs = demoPick && authors.some((x) => x.urn === demoPick) ? demoPick : authors[0]?.urn ?? null;
    return { people, authors, postAs, invites: demoInv.filter((i) => new Date(i.expires).getTime() > Date.now()) };
  })();
  const all = live ? srv ?? null : demo;

  const setPostAs = async (urn: string) => {
    if (!live) { writeLs(DEMO_KEY, urn); setDemoPick(urn); return; }
    const was = srv ?? null;
    setSrv((w) => (w ? { ...w, postAs: urn } : w));
    const r = await fetch("/api/connections", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ tool: "linkedin", postAs: urn }) }).catch(() => null);
    const j = await r?.json().catch(() => null);
    if (j?.people) { const w = { people: j.people, authors: j.authors, postAs: j.postAs, invites: j.invites }; gtm.keepAuthors(was); setLiNow(w); setSrv(w); } else void load(true).then(setSrv);
  };
  /** A new connect link for one person (stops their earlier one). Returns the link to copy. */
  const invite = async (person: string, name: string): Promise<{ url?: string; expires?: string; error?: string }> => {
    if (!live) {
      const expires = new Date(Date.now() + WEEK).toISOString();
      const list = [{ id: `demo-${person}`, person, name, by: a.profile.name, expires }, ...demoInvites().filter((i) => i.person !== person)];
      writeLs(DEMO_INV, JSON.stringify(list)); setDemoInv(list);
      return { url: `${window.location.origin}/connect/linkedin/demo-${person}`, expires };
    }
    const { ok, j } = await post({ action: "invite", person, name });
    void load(true).then(setSrv);
    return ok ? { url: j.url, expires: j.expires } : { error: j.error ?? "Couldn't make a link · try again" };
  };
  const revoke = async (id: string) => {
    if (!live) { const list = demoInvites().filter((i) => i.id !== id); writeLs(DEMO_INV, JSON.stringify(list)); setDemoInv(list); return; }
    await post({ action: "revoke", id }); void load(true).then(setSrv);
  };
  const remove = async (person: string) => { if (live) { await post({ action: "remove", person }); void load(true).then(setSrv); } };
  /** The founder signs in again here; a teammate gets a new link. */
  const reconnect = async (p: LiPerson): Promise<{ url?: string; expires?: string; error?: string }> => {
    if (p.person !== "profile") return invite(p.person, p.name);
    if (!live) return {};
    const { ok, j } = await post({ action: "reconnect", person: "profile" });
    if (ok && j.url) window.location.assign(j.url);
    return ok ? {} : { error: j.error ?? "Couldn't start · try again" };
  };
  return { all, loading: live && srv === undefined, setPostAs, invite, revoke, remove, reconnect, reread: () => (live ? load(true).then(setSrv) : Promise.resolve()) };
}

/** Older callers: the first connected person, or null when nobody is. */
export function useLinkedInWho() {
  const h = useLinkedInPeople();
  const first = h.all?.people.find((p) => p.status === "active");
  const who: LiWho | null = first ? { name: first.name, photo: first.photo, url: first.url, urn: first.urn, pages: h.all!.authors.filter((x) => x.page).map((x) => ({ urn: x.urn, name: x.name })), postAs: h.all!.postAs } : null;
  return { who, loading: h.loading, setPostAs: h.setPostAs, reread: h.reread };
}

/** The author name for a post: whoever Post as names. */
export const postAsName = (w: LiWho) => w.pages.find((p) => p.urn === w.postAs)?.name ?? w.name;

function Photo({ p, size }: { p: { photo: string | null; name: string }; size: number }) {
  // eslint-disable-next-line @next/next/no-img-element
  return p.photo ? <img className="liwho-photo" src={p.photo} alt="" width={size} height={size} referrerPolicy="no-referrer" /> : <Avatar name={p.name || "?"} size={size} />;
}


/** Copy a link without showing it (never retyped): "Copied" for a moment. */
export async function copyText(t: string) { try { await navigator.clipboard.writeText(t); return true; } catch { return false; } }

/** Everyone connected, each with their pages and Reconnect when their sign-in ran out; then Post as. */
export function LinkedInWho({ compact }: { compact?: boolean }) {
  const { all, loading, setPostAs, reconnect } = useLinkedInPeople();
  const [msg, setMsg] = useState<Record<string, string>>({});
  if (loading) return <div className="liwho"><span className="tiny dim">Checking who&apos;s connected…</span></div>;
  const ppl = (all?.people ?? []).filter((p) => p.status !== "invited" && p.status !== "initiated" && p.status !== "revoked");
  if (!all || !ppl.length) return null;
  const again = async (p: LiPerson) => {
    const r = await reconnect(p);
    if (r.url) { const ok = await copyText(r.url); setMsg((m) => ({ ...m, [p.person]: ok ? `Link copied · send it to ${p.name.split(" ")[0]}` : "Couldn't copy · use People" })); }
    else if (r.error) setMsg((m) => ({ ...m, [p.person]: r.error! }));
  };
  return (
    <div className={`liwho lippl ${compact ? "compact" : ""}`}>
      <div className="lippl-list">
        {ppl.map((p) => (
          <div key={p.person} className="liwho-me">
            <Photo p={p} size={compact ? 28 : 32} />
            <span className="liwho-txt">
              <span><b>{p.name || "LinkedIn member"}</b>{p.person === "profile" ? <span className="dim"> · you</span> : null}{p.url ? <> · <a className="lnk" href={p.url} target="_blank" rel="noreferrer">See profile</a></> : null}</span>
              <span className="tiny dim" title="Company pages they manage on LinkedIn">{p.pages.length ? <>Pages: {p.pages.map((x, i) => <span key={x.urn}>{i ? ", " : ""}{x.url ? <a className="lnk" href={x.url} target="_blank" rel="noreferrer">{x.name}</a> : x.name}</span>)}</> : "No company pages"}</span>
            </span>
            <span className="lippl-st">
              {p.status === "active" ? <><Status tone="good">Connected</Status>{p.person === "profile" && <SwitchAccount />}</> : <>
                <span className="conn-warn small">{msg[p.person] ?? p.error ?? "Signed out"}</span>
                <button className="btn small primary" title={p.person === "profile" ? "Sign in to LinkedIn again" : `Copy a new connect link for ${p.name}`} onClick={() => void again(p)}>{p.person === "profile" ? "Reconnect" : "Copy reconnect link"}</button>
              </>}
            </span>
          </div>
        ))}
      </div>
      <PostAs authors={all.authors} postAs={all.postAs} onPick={setPostAs} />
    </div>
  );
}

/** . LinkedIn signs in
 *  whoever is signed in to LinkedIn in this browser, so switching says that first, then goes to LinkedIn. The account
 *  in use keeps working until the new one is connected (an unfinished sign-in never replaces it). */
export function SwitchAccount() {
  const { reconnect } = useLinkedInPeople(); const [ask, setAsk] = useState(false); const [err, setErr] = useState("");
  if (!isLive()) return null;
  if (!ask) return <button className="btn ghost small" onClick={() => setAsk(true)}>Use a different account</button>;
  return (
    <span className="col" style={{ gap: 6, alignItems: "flex-end", maxWidth: 360 }}>
      <span className="small">First sign out of LinkedIn in this browser (or use a private window), then sign in there as the account you want. Otherwise LinkedIn connects the same one again.</span>
      <span className="row" style={{ gap: 6 }}>
        <a className="btn ghost small" href="https://www.linkedin.com/m/logout/" target="_blank" rel="noreferrer">Sign out of LinkedIn</a>
        <button className="btn small primary" onClick={async () => { const r = await reconnect({ person: "profile", name: "", photo: null, url: null, urn: null, pages: [], status: "active" }); if (r.error) setErr(r.error); }}>Continue to LinkedIn</button>
        <button className="btn ghost small" onClick={() => setAsk(false)}>Cancel</button>
      </span>
      {err && <span className="small conn-warn">{err}</span>}
    </span>
  );
}

/** Post as: any connected person, or a company page any of them manages. Saved for the whole company. */
export function PostAs({ authors, postAs, onPick }: { authors: LiAuthor[]; postAs: string | null; onPick: (urn: string) => void }) {
  if (!authors.length) return null;
  const hasPage = authors.some((a) => a.page);
  return (
    <label className="liwho-as" title={hasPage ? "Who your new posts go out as. Posts already scheduled keep who they were approved for. Teammates' posts go out as them; company page posts as the page." : "Allow page access when you connect LinkedIn to post as a company page"}>
      <span>Post as</span>
      <select className="input" aria-label="Post as" value={postAs ?? ""} onChange={(e) => onPick(e.target.value)}>
        {!postAs && <option value="" disabled>Choose who posts</option>}
        {authors.map((a) => <option key={a.urn} value={a.urn}>{a.name}{a.page ? " (page)" : ""}</option>)}
      </select>
    </label>
  );
}
