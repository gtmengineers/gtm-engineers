"use client";
// LinkedIn › People: everyone who posts (the founder, teammates and the company page). Each person connects their
// own LinkedIn, has their own days and a few words on how they sound; their Claude-written drafts come to review like
// the founder's. "Copy connect link" gives a teammate a link they open without an app login to connect their own
// LinkedIn (7 days, can be stopped); live, who is connected comes from the server.
import { isLive } from "@/lib/mode";
import Link from "next/link";
import { useEffect, useState } from "react";
import { copyText, useLinkedInPeople, type LiInvite } from "@/app/connections/linkedin-who";
import { AgentPage, Avatar } from "@/components/gtm-ui";
import { Empty, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { consistency, gtm, team, useGtm, type Person } from "@/lib/gtm";

const DAYS: [number, string][] = [[1, "M"], [2, "T"], [3, "W"], [4, "T"], [5, "F"], [6, "S"], [0, "S"]];
const FULL = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

export default function People() {
  const g = useGtm(); const ppl = team(g); const [adding, setAdding] = useState(false);
  // "Add a teammate" on setup lands here with ?add: the form opens.
  useEffect(() => { if (new URLSearchParams(window.location.search).has("add")) setAdding(true); }, []); const [open, setOpen] = useState<string | null>(null);
  const li = useLinkedInPeople(); const srvOf = (id: string) => li.all?.people.find((x) => x.person === id);
  const inviteOf = (id: string) => li.all?.invites.find((i) => i.person === id);
  const remove = (id: string) => { gtm.removePerson(id); void li.remove(id); };
  const on = ppl.filter((p) => p.connected); const waiting = ppl.filter((p) => !p.connected);
  const founderSlots = g.social.slots.filter((s) => s.account === "profile");
  return (
    <AgentPage agent="social">
      <PageHeader title="People" sub={`${on.length} posting · ${waiting.length} to connect · up to 20`} actions={<button className="btn primary" disabled={ppl.length >= 20} title={ppl.length >= 20 ? "20 people is the limit" : "They connect their own LinkedIn with a link you copy"} onClick={() => setAdding(true)}>Add person</button>} />
      {adding && <AddPerson onDone={() => setAdding(false)} />}

      {/* Who still needs to connect comes first; the consistency heatmap lives on Analytics only. */}
      {waiting.length > 0 && (
        <Section title={<>To connect <span className="dim" style={{ fontWeight: 400 }}>{waiting.length}</span></>}>
          <List>{waiting.map((p) => (
            <Row key={p.id} icon={<Avatar name={p.name} size={30} />} title={p.name} meta={p.role}
              right={<>
                {p.id === "profile" ? <button className="btn small" onClick={() => gtm.connectLinkedIn("profile")}>Connect my LinkedIn</button>
                  : <InviteLink person={p.id} name={p.name} invite={inviteOf(p.id)} li={li} />}
                {p.id !== "profile" && <button className="btn ghost small" onClick={() => remove(p.id)}>Remove</button>}
              </>} />
          ))}</List>
        </Section>
      )}

      <Section title={<>Posting <span className="dim" style={{ fontWeight: 400 }}>{on.length}</span></>}>
        {on.length === 0 ? <Empty icon="users" title="Nobody connected yet" text="Connect your profile in Setup, then invite teammates" action={<Link className="btn small" href="/social">Go to setup</Link>} />
          : <List>{on.map((p) => {
            const c = consistency(g, p.id); const days = p.id === "profile" ? founderSlots.map((s) => s.day) : p.days;
            return (
              <div key={p.id} className="col">
                <Row icon={<Avatar name={p.name} size={30} />} title={p.name} onClick={() => setOpen(open === p.id ? null : p.id)}
                  meta={<span title={p.voice || "No voice notes yet"}>{p.role}{days.length ? ` · ${days.length}× a week: ${days.map((d) => FULL[d]).join(", ")}` : " · no days yet"}</span>}
                  right={<>{c.planWeeks > 0 && <span className="small dim" title="Weeks that met the plan; a missed week never resets it">On plan {c.onWeeks}/{c.planWeeks} weeks</span>}{srvOf(p.id) && srvOf(p.id)!.status !== "active" && srvOf(p.id)!.status !== "invited" ? <InviteLink person={p.id} name={p.name} invite={inviteOf(p.id)} li={li} again /> : <Status tone="good">Connected</Status>}<button className="btn ghost small" onClick={(e) => { e.stopPropagation(); setOpen(open === p.id ? null : p.id); }}>{open === p.id ? "Close" : "Edit"}</button></>} />
                {open === p.id && <Edit p={p} founder={p.id === "profile"} onRemove={remove} />}
              </div>);
          })}</List>}
      </Section>

      <Section title="Company page">
        <List><Row icon={<Avatar name={g.social.accounts.page.name || "Company"} page size={30} />} title={g.social.accounts.page.name || "Company page"} meta={`${g.social.slots.filter((s) => s.account === "page").length}× a week · posting slots in Schedule`}
          right={isLive() ? <span className="tag mute" title="We write page posts and keep them ready; you copy them onto the page">You post these</span> : g.social.accounts.page.connected ? <Status tone="good">Connected</Status> : <button className="btn small" onClick={() => gtm.connectLinkedIn("page")}>Connect the page</button>} /></List>
      </Section>
    </AgentPage>
  );
}

type Li = ReturnType<typeof useLinkedInPeople>;
const day = (iso: string) => new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" });

/** A teammate's connect link: copy it (never shown to retype), see when it expires, stop it. */
function InviteLink({ person, name, invite, li, again }: { person: string; name: string; invite?: LiInvite; li: Li; again?: boolean }) {
  const [url, setUrl] = useState(""); const [note, setNote] = useState(""); const [busy, setBusy] = useState(false);
  const first = name.split(" ")[0] || "them";
  const make = async () => {
    setBusy(true); setNote("");
    const r = await li.invite(person, name); setBusy(false);
    if (!r.url) { setNote(r.error ?? "Couldn't make a link · try again"); return; }
    gtm.invitePerson(person);
    setUrl(r.url);
    setNote((await copyText(r.url)) ? `Copied · send it to ${first}` : "Copy didn't work · use Copy link");
  };
  const open = invite && new Date(invite.expires).getTime() > Date.now() ? invite : undefined;
  return (
    <span className="lilink">
      {note ? <span className="small dim" role="status">{note}</span>
        : open ? <span className="small dim" title={`Link made by ${open.by}`}>{again ? "Signed out · " : ""}Link expires {day(open.expires)}</span>
        : again ? <span className="small conn-warn">Signed out</span> : null}
      {url && !note.startsWith("Copied") ? <input className="input lilink-url" readOnly aria-label="Connect link" value={url} onFocus={(e) => e.currentTarget.select()} /> : null}
      {url ? <button className="btn small" onClick={async () => setNote((await copyText(url)) ? `Copied · send it to ${first}` : "Select the link and copy it")}>Copy link</button>
        : <button className={`btn small ${again ? "primary" : ""}`} disabled={busy} title={`${first} opens it, no account needed, and connects their own LinkedIn · lasts 7 days`} onClick={() => void make()}>{busy ? "Making link…" : open ? "Copy new link" : again ? "Copy reconnect link" : "Copy connect link"}</button>}
      {open && <button className="btn ghost small" title="The link stops working" onClick={() => { void li.revoke(open.id); setUrl(""); setNote(""); }}>Stop link</button>}
    </span>
  );
}

function Edit({ p, founder, onRemove }: { p: Person; founder: boolean; onRemove: (id: string) => void }) {
  return (
    <div className="formbox ppl" style={{ margin: "0 0 8px 48px" }}>
      <div className="sxrow"><span>Role</span><input aria-label="Role" className="input" value={p.role} onChange={(e) => gtm.editPerson(p.id, { role: e.target.value })} /></div>
      {founder ? <div className="sxrow"><span>Days</span><span className="small dim">Set in <Link href="/social/posts?tab=schedule">Posts › Schedule</Link></span></div> : <>
        <div className="sxrow"><span>Days</span><span className="daypick">{DAYS.map(([d, l]) => <button key={d} title={FULL[d]} className={p.days.includes(d) ? "on" : ""} onClick={() => gtm.editPerson(p.id, { days: p.days.includes(d) ? p.days.filter((x) => x !== d) : [...p.days, d].sort() })}>{l}</button>)}</span></div>
        <div className="sxrow"><span>Time</span><input aria-label="Time" className="input" type="time" style={{ width: 120 }} value={p.time} onChange={(e) => gtm.editPerson(p.id, { time: e.target.value })} /></div>
      </>}
      <div className="sxrow"><span title="Their Claude writes in this voice">How they sound</span><input aria-label="Warm, specific, uses customer quotes" className="input" placeholder="Describe the voice" value={p.voice} onChange={(e) => gtm.editPerson(p.id, { voice: e.target.value })} /></div>
      {!founder && <div className="sxrow"><span /><button className="btn ghost small" style={{ justifySelf: "start" }} onClick={() => onRemove(p.id)}>Remove from LinkedIn</button></div>}
    </div>
  );
}

function AddPerson({ onDone }: { onDone: () => void }) {
  const [name, setName] = useState(""); const [role, setRole] = useState(""); const [url, setUrl] = useState("");
  const ok = name.trim().length > 1;
  return (
    <div className="formbox" style={{ marginBottom: 20 }}>
      <div className="sxrow"><span>Name</span><input aria-label="Full name" className="input" autoFocus placeholder="Full name" value={name} onChange={(e) => setName(e.target.value)} /></div>
      <div className="sxrow"><span>Role</span><input aria-label="Sales lead" className="input" placeholder="Their role" value={role} onChange={(e) => setRole(e.target.value)} /></div>
      <div className="sxrow"><span title="Optional: we read their recent posts to learn how they sound">LinkedIn</span><input aria-label="linkedin.com/in/" className="input" placeholder="linkedin.com/in/…" value={url} onChange={(e) => setUrl(e.target.value)} /></div>
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn ghost" onClick={onDone}>Cancel</button><button className="btn primary" disabled={!ok} title="Adds them; then copy their connect link from the list" onClick={() => { gtm.addPerson(name.trim(), role.trim()); onDone(); }}>Add person</button></div>
    </div>
  );
}
