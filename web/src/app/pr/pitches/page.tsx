"use client";
// Pitches: every pitch campaign with how far it got: approved, sent, opened, replied. New pitch: an angle and a
// list; your Claude writes a personal opening for each journalist, you approve each, then send from your own mailbox.
import { LivePitches } from "@/components/pr-outreach";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { Modal } from "@/components/shell";
import { pitchStatus, PrPage } from "@/components/pr-ui";
import { Empty, PageHeader, Status } from "@/components/ui";
import { KIND_LABEL, pr, shortDate, usePr, type AngleKind } from "@/lib/pr";

export default function Pitches() { return <PrPage title="Pitches" live={<LivePitches />}><Body /></PrPage>; }

function Body() {
  const p = usePr(); const router = useRouter(); const [open, setOpen] = useState(false);
  const today = new Date().toISOString().slice(0, 10); const sentToday = p.sentDay === today ? p.sentToday : 0;
  return (
    <div>
      <PageHeader title="Pitches" sub={<span title="Your daily limit is in Settings">{sentToday} of {p.settings.dailyCap} sent today</span>}
        actions={<button className="btn primary" onClick={() => setOpen(true)}>New pitch</button>} />
      {!p.pitches.length ? <Empty icon="send" title="No pitches yet" text="Start from an angle in today's news." action={<button className="btn small" onClick={() => router.push("/pr/angles")}>Open angles</button>} /> : (
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>Pitch</th><th>Status</th><th className="num" title="Journalists it goes to (cool-down and Don't pitch left out)">To</th><th className="num">Approved</th><th className="num">Sent</th><th className="num">Opened</th><th className="num">Replied</th><th>Started</th></tr></thead>
          <tbody>{p.pitches.map((x) => {
            const to = x.msgs.filter((m) => !m.skipped); const st = pitchStatus(x);
            const sent = to.filter((m) => m.sentAt).length; const opened = to.filter((m) => m.state === "opened" || m.state === "replied").length; const replied = to.filter((m) => m.state === "replied").length;
            return (
              <tr key={x.id} className="click" onClick={() => router.push(`/pr/pitches/${x.id}`)}>
                <td><b>{x.title}</b> <span className="dim">· {KIND_LABEL[x.kind]}{x.exclusive !== "none" ? ` · ${x.exclusive === "exclusive" ? "Exclusive" : "Embargo"}` : ""}</span></td>
                <td><Status tone={st[1]}>{st[0]}</Status></td>
                <td className="num">{to.length}</td>
                <td className="num">{to.filter((m) => m.state !== "draft").length}</td>
                <td className="num">{sent || "–"}</td>
                <td className="num">{sent ? opened : "–"}</td>
                <td className="num">{sent ? replied : "–"}</td>
                <td className="dim">{shortDate(x.createdAt)}</td>
              </tr>);
          })}</tbody>
        </table></div>
      )}
      {open && <NewPitch onClose={() => setOpen(false)} onMade={(id) => router.push(`/pr/pitches/${id}`)} />}
    </div>
  );
}

function NewPitch({ onClose, onMade }: { onClose: () => void; onMade: (id: string) => void }) {
  const p = usePr();
  const angles = p.angles.filter((a) => !a.dismissed);
  const [angleId, setAngle] = useState(angles[0]?.id ?? ""); const [listId, setList] = useState(p.lists[0]?.id ?? "");
  const a = angles.find((x) => x.id === angleId);
  const [kind, setKind] = useState<AngleKind>(a?.kind ?? "react");
  const l = p.lists.find((x) => x.id === listId);
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>New pitch</h2>
      <label className="prfield"><span>Angle</span>
        <select className="input" value={angleId} onChange={(e) => { setAngle(e.target.value); const n = angles.find((x) => x.id === e.target.value); if (n) setKind(n.kind); }}>
          <option value="">Your own angle</option>{angles.map((x) => <option key={x.id} value={x.id}>{x.angle.slice(0, 80)}</option>)}
        </select></label>
      <label className="prfield"><span>Kind</span><div className="chips">{(["react", "data", "launch", "expert"] as const).map((k) => <button key={k} type="button" className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{KIND_LABEL[k]}</button>)}</div></label>
      <label className="prfield"><span>To</span>
        <select className="input" value={listId} onChange={(e) => setList(e.target.value)}>
          <option value="">The journalists who covered the news</option>{p.lists.map((x) => <option key={x.id} value={x.id}>{x.name} ({x.ids.length})</option>)}
        </select></label>
      {l?.notes && <div className="small dim" title="List notes">{l.notes}</div>}
      <div className="row" style={{ justifyContent: "flex-end" }}>
        <button className="btn ghost" onClick={onClose}>Cancel</button>
        <button className="btn primary" disabled={!angleId && !listId} title="Your Claude writes a personal opening for each journalist from their latest article" onClick={() => onMade(pr.newPitch({ angleId: angleId || undefined, listId: listId || undefined, kind, title: a ? undefined : l ? `Pitch to ${l.name}` : undefined }))}>Write pitches</button>
      </div>
    </Modal>
  );
}
