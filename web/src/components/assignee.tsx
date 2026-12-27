"use client";
// Who owns a card: every Board and Home item has one person on the team; by default whoever approves that agent, else
// the workspace owner. Reassign from the avatar's menu.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { act } from "@/lib/store";
import type { AgentId, Member, State } from "@/lib/types";

export const teamOf = (s: State): Member[] => (s.members?.length ? s.members : [{ email: "you", role: "Owner", state: "active" } as Member]).filter((m) => m.state === "active" || m.role === "Owner");
export const nameOfMember = (email: string, s?: State) => (email === "you" ? "You" : s?.members?.find((m) => m.email === email)?.name ?? (email.split("@")[0] ?? email).replace(/^./, (c) => c.toUpperCase()));

export function defaultAssignee(s: State, agent: AgentId): string {
  const team = teamOf(s);
  return (team.find((m) => m.role === "Member" && m.access?.[agent] === "approve") ?? team.find((m) => m.role === "Owner") ?? team[0]!).email;
}
/** The card's person: the one picked, else (for work in flight or waiting on a human) whoever approves that agent.
 *  Ideas and live work stay unassigned until someone takes them. */
export const assigneeOf = (s: State, cardId: string, agent: AgentId, active = true): string | undefined =>
  s.assignees?.[cardId] || (active ? defaultAssignee(s, agent) : undefined);

/** A small initials circle. Neutral on purpose: the Board stays calm. */
export function Avatar({ email, size = 20 }: { email: string; size?: number }) {
  const n = nameOfMember(email);
  return <span className="avatar" style={{ width: size, height: size, fontSize: Math.max(10, Math.round(size * 0.5)) }} title={n}>{n === "You" ? "Y" : n[0]}</span>;
}

/** The avatar, and on click a short menu of the team to reassign. */
export function Assignee({ s, cardId, agent, size, active = true }: { s: State; cardId: string; agent: AgentId; size?: number; active?: boolean }) {
  const [open, setOpen] = useState(false); const ref = useRef<HTMLSpanElement>(null); const menuRef = useRef<HTMLSpanElement>(null);
  // The menu renders on <body> at the button's position, so a column's scroll box can't clip it.
  const [pos, setPos] = useState<{ top: number; left: number } | null>(null);
  const who = assigneeOf(s, cardId, agent, active);
  useEffect(() => {
    if (!open) return;
    const r = ref.current?.getBoundingClientRect();
    if (r) setPos({ top: Math.min(r.bottom + 4, window.innerHeight - 260), left: Math.max(8, Math.min(r.right - 200, window.innerWidth - 208)) });
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node) && !menuRef.current?.contains(e.target as Node)) setOpen(false); };
    const close = () => setOpen(false);
    document.addEventListener("mousedown", away); window.addEventListener("scroll", close, true);
    return () => { document.removeEventListener("mousedown", away); window.removeEventListener("scroll", close, true); };
  }, [open]);
  return (
    <span ref={ref} className={`assignee${who ? "" : " float"}${open ? " open" : ""}`} onClick={(e) => e.stopPropagation()}>
      <button className={`assbtn${who ? "" : " none"}`} title={who ? `${nameOfMember(who, s)} · reassign` : "Assign someone"} onClick={() => setOpen(!open)}>{who ? <Avatar email={who} size={size} /> : <span className="assplus" style={{ width: size ?? 20, height: size ?? 20 }}>+</span>}</button>
      {open && pos && createPortal(<span ref={menuRef} className="assmenu assmenu-portal" role="menu" style={{ top: pos.top, left: pos.left }} onClick={(e) => e.stopPropagation()}>
        <span className="tiny dim" style={{ padding: "4px 8px" }}>Assign to</span>
        {teamOf(s).map((m) => <button key={m.email} role="menuitem" className={m.email === who ? "on" : ""} onClick={() => { act.assignCard(cardId, m.email); setOpen(false); }}><Avatar email={m.email} size={18} /><span>{nameOfMember(m.email, s)}</span></button>)}
      </span>, document.body)}
    </span>
  );
}
