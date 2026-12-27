"use client";
// The LinkedIn week view: 7 equal columns; each day lists its posts and open slots as small rows (time · avatar ·
// title), sized by content, so empty days stay short. With many accounts a day folds to "+N more". Used by Overview
// (7 days) and Schedule (14).
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { Avatar } from "@/components/gtm-ui";
import { helpersGtm, whoOf, type Gtm, type Post } from "@/lib/gtm";

const STATE: Record<string, [string, string]> = { posted: ["Posted", "good"], scheduled: ["Scheduled", "acc"], review: ["Needs you", "warn"], ready: ["Ready to post", "warn"], writing: ["Writing", "mute"], waiting_claude: ["Waiting", "mute"], planned: ["Idea", "mute"] };
const FOLD = 4; // rows a day shows before "+N more"

type Item = { key: string; at: string; account: string; post?: Post };

export function WeekView({ g, acct, days: n = 7, start }: { g: Gtm; acct: string; days?: number; start: Date }) {
  const mine = (a: string) => acct === "all" || a === acct;
  const days = Array.from({ length: n }, (_, i) => { const d = new Date(start); d.setDate(d.getDate() + i); return d; });
  const same = (iso: string, d: Date) => new Date(iso).toDateString() === d.toDateString();
  const posts = g.social.posts.filter((p) => p.state !== "skipped" && mine(p.account) && (p.slot || p.postedAt));
  const slots = helpersGtm.slotsAhead(g).filter((s) => mine(s.account));
  const items = (d: Date): Item[] => {
    const ps = posts.filter((p) => same(p.state === "posted" && p.postedAt ? p.postedAt : p.slot!, d));
    const open = slots.filter((s) => same(s.at, d) && !ps.some((p) => p.slot === s.at || (p.account === s.account && p.slot && same(p.slot, d))));
    return [...ps.map((p) => ({ key: p.id, at: (p.state === "posted" && p.postedAt) || p.slot!, account: p.account, post: p })), ...open.map((s) => ({ key: s.at + s.account, at: s.at, account: s.account }))]
      .sort((a, b) => (a.at < b.at ? -1 : 1));
  };
  // Weekends are hidden unless something is on them.
  const weekend = (d: Date) => d.getDay() === 0 || d.getDay() === 6;
  const hideWeekends = n % 7 === 0 && !days.some((d) => weekend(d) && items(d).length > 0);
  const shown = hideWeekends ? days.filter((d) => !weekend(d)) : days;
  return (
    <div className={`wkv${hideWeekends ? " wk5" : ""}`}>
      {shown.map((d, i) => {
        const list = items(d); const today = d.toDateString() === start.toDateString() && i === 0;
        return (
          <div key={i} className={`wkvday ${today ? "today" : ""}`}>
            <div className="wkvhd"><span>{d.toLocaleDateString("en-US", { weekday: "short" })}</span><b>{d.getDate()}</b></div>
            {list.length === 0 ? <Link href="/social/write" className="wkvnone" title="Write a post for this day">–<span>Add post</span></Link>
              : <><div className="wkvlist">{list.slice(0, FOLD).map((it) => <Row key={it.key} g={g} it={it} />)}</div>
                {list.length > FOLD && <More g={g} rest={list.slice(FOLD)} />}</>}
          </div>);
      })}
    </div>
  );
}

function Row({ g, it }: { g: Gtm; it: Item }) {
  const w = whoOf(g, it.account); const t = new Date(it.at).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
  if (!it.post) return (
    <Link href={`/social/write?account=${encodeURIComponent(it.account)}&at=${encodeURIComponent(it.at)}`} className="wkvrow open" title={`${w.page ? "Company page" : w.name} · write a post for ${t}`}>
      <span className="wkvmeta">+ {t}<Avatar name={w.name} page={w.page} size={14} /><span className="wkvwho">{w.page ? "Company page" : w.name.split(" ")[0]}</span></span>
    </Link>);
  const p = it.post; const [label, tone] = STATE[p.state] ?? [p.state, "mute"];
  return (
    <Link href={p.state === "planned" ? "/social" : `/social/write?id=${p.id}`} className={`wkvrow ${tone === "warn" ? "needs" : ""}`} title={`${p.title} · ${label}`}>
      <span className="wkvmeta"><i className={`wkvdot ${tone}`} />{t}<Avatar name={w.name} page={w.page} size={14} /></span>
      <span className="wkvt">{p.title}</span>
    </Link>);
}

function More({ g, rest }: { g: Gtm; rest: Item[] }) {
  const [open, setOpen] = useState(false); const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  return (
    <div className="wkvmore" ref={ref}>
      <button className="wkvmorebtn" onClick={() => setOpen(!open)} aria-expanded={open}>+{rest.length} more</button>
      {open && <div className="wkvpop">{rest.map((it) => <Row key={it.key} g={g} it={it} />)}</div>}
    </div>);
}
