"use client";
// Newsletter › Issues: every issue of the newsletter, coming up first, then sent. An issue opens in the issue editor.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useRef } from "react";
import { AgentPage, STATE_TAG } from "@/components/gtm-ui";
import { Empty, PageHeader, Status } from "@/components/ui";
import { gtm, gtmSnapshot, useGtm } from "@/lib/gtm";
import { serverReady } from "@/lib/state-sync";

const nlDate = (d: string) => new Date(d).toLocaleDateString("en-US", { month: "short", day: "numeric" });

export default function NewsletterIssues() {
  const g = useGtm(); const nl = g.newsletter; const router = useRouter();
  const lists = nl.lists ?? []; const active = lists.find((x) => x.id === nl.active); const nlId = active?.id ?? "main";
  const issues = nl.issues.filter((i) => (i.nl ?? "main") === nlId);
  const open = issues.filter((i) => i.state !== "sent").sort((a, b) => a.sendAt.localeCompare(b.sendAt));
  const sent = issues.filter((i) => i.state === "sent").sort((a, b) => b.sendAt.localeCompare(a.sendAt));
  const newIssue = () => { gtm.planNextIssue(); const id = gtmSnapshot().newsletter.issues[0]?.id; if (id) router.push(`/newsletter/i/${id}`); };
  const ready = nl.setup === "done";
  const rows = [...open, ...sent];
  // ?new=1 (the new look's Plan the next issue): once the company's copy is here, open the issue already waiting for its
  // plan, else plan the next one; replace, so a reload never plans another.
  const asked = useRef(false);
  useEffect(() => {
    if (asked.current || !ready || !serverReady("gtm") || new URLSearchParams(location.search).get("new") !== "1") return;
    asked.current = true;
    const waiting = open.find((i) => i.state === "plan");
    if (!waiting) gtm.planNextIssue();
    const id = waiting?.id ?? gtmSnapshot().newsletter.issues[0]?.id; if (id) router.replace(`/newsletter/i/${id}`);
  }, [g, ready, open, router]);
  return (
    <AgentPage agent="newsletter">
      <PageHeader title="Issues" sub={`${rows.length} issue${rows.length === 1 ? "" : "s"}${active ? ` · ${active.name}` : ""}`}
        actions={<span className="row" style={{ gap: 8 }}>
          {lists.length > 0 && <select className="input" style={{ width: "auto" }} aria-label="Newsletter" value={nlId} onChange={(e) => gtm.setActiveNl(e.target.value)}><option value="main">{nl.tool?.audience ?? "Main newsletter"}</option>{lists.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select>}
          <Link className="btn" href="/newsletter/new">New newsletter</Link>
          <button className="btn primary" disabled={!ready} title={ready ? "Plans the next issue; you pick what goes in, your Claude writes it" : "Finish setup first"} onClick={newIssue}>New issue</button>
        </span>} />
      {!ready ? <Empty icon="mail" title="Set up Newsletter first" text="Connect your newsletter tool, then plan issues here." action={<Link className="btn" href="/newsletter">Set up Newsletter</Link>} />
        : !rows.length ? <Empty icon="mail" title="No issues yet" text="Plan the first one: you pick what goes in, your Claude writes it." /> : (
        <div className="tcard"><table className="dt">
          <thead><tr><th>Issue</th><th>Status</th><th>Send date</th><th className="num">Recipients</th><th className="num" title="Clicks are reliable; opens are inflated by Apple Mail">Click rate</th></tr></thead>
          <tbody>{rows.map((i) => {
            const [label, tone] = STATE_TAG[i.state] ?? [i.state, "mute"];
            return (
              <tr key={i.id} className="click" onClick={() => router.push(i.state === "sent" ? `/newsletter/reports?i=${i.id}` : `/newsletter/i/${i.id}`)}>
                <td><Link href={i.state === "sent" ? `/newsletter/reports?i=${i.id}` : `/newsletter/i/${i.id}`}><b>#{i.no} {i.subject || <span className="dim" style={{ fontWeight: 400 }}>No subject yet</span>}</b></Link></td>
                <td><Status tone={tone as "good" | "warn" | "acc" | "mute"}>{i.state === "plan" ? "Needs you" : label}</Status></td>
                <td className="dim">{nlDate(i.sendAt)}</td>
                <td className="num">{i.to.count.toLocaleString("en-US")}</td>
                <td className="num">{i.stats ? `${(i.stats.clicks / i.stats.delivered * 100).toFixed(1)}%` : "–"}</td>
              </tr>);
          })}</tbody>
        </table></div>)}
    </AgentPage>
  );
}
