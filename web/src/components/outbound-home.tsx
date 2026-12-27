"use client";
// Outbound › Home, the same shape as ABM's Home: what's waiting on you in the subtitle, four numbers that link to their
// pages, then the lists (to approve, replies, what's running) and the next step when there's nothing to do.
import Link from "next/link";
import { useEffect, useState } from "react";
import { List, Row, Section, Glyph } from "@/components/ui";
import { OutboundHome, Results, RuleCards, useSummary } from "@/components/outbound-pages";
import { SkelTable } from "@/components/ui";
import { Tables } from "@/components/outbound-landing";
import { AgentHomeHead, StartCards, type StartCard } from "@/components/agent-home";
import { TurnList } from "@/components/turn-list";
import { useSearchParams, useRouter } from "next/navigation";

const when = (d: string) => new Date(d).toLocaleString("en-US", { weekday: "short", day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });

export { useFirstName } from "@/components/first-name";

/** Outbound's ways to start: verb first, a short line, a button that says the step. */
const OB_START: StartCard[] = [
  { href: "/outbound/find/people", icon: "users", label: "Get leads", line: "By title, company and location", cta: "Get leads", img: "/cards/ob-leads.jpg" },
  { href: "/outbound/find/companies", icon: "building", label: "Find target accounts", line: "Companies that match your ICP", cta: "Find accounts", img: "/cards/ob-accounts.jpg" },
  { href: "/outbound/plan", icon: "radar", label: "Build a lead list with AI", line: "Describe your buyer; AI builds it", cta: "Build list", img: "/cards/ob-ai-list.jpg" },
  { href: "/outbound/new?source=file", icon: "file", label: "Import leads", line: "CSV, Excel or your CRM", cta: "Import", img: "/cards/ob-import.jpg" },
  { href: "/outbound/plays", icon: "zap", label: "Launch an outbound play", line: "Prospect, write and send for you", cta: "Browse plays", img: "/cards/ob-plays.jpg" },
  // One card per source.
  { href: "/outbound/new?source=post", icon: "chat", label: "Get leads from a LinkedIn post", line: "People who liked or commented", cta: "Paste post link", img: "/cards/ob-post.jpg" },
  { href: "/outbound/new?source=jobs", icon: "users", label: "Find companies hiring", line: "Open roles that signal intent", cta: "Pick roles", img: "/cards/ob-hiring.jpg" },
  { href: "/outbound/new?source=maps", icon: "radar", label: "Find local businesses", line: "Pick a business type and area", cta: "Pick type and area", img: "/cards/ob-local.jpg" },
  { href: "/outbound/new?source=luma", icon: "calendar", label: "Get leads from an event", line: "Guests of a Luma event", cta: "Paste event link", img: "/cards/ob-event.jpg" },
  { href: "/outbound/new?source=linkedin", icon: "send", label: "Import from LinkedIn automation", line: "HeyReach, Gojiberry, Expandi and more", cta: "Pick a tool", img: "/cards/ob-heyreach.jpg" },
  { href: "/outbound/new?source=google", icon: "search", label: "Get leads from Google results", line: "Each search result as a lead", cta: "Search", img: "/cards/ob-google.jpg" },
  { href: "/outbound/new?source=meta_ads", icon: "megaphone", label: "Find companies running ads", line: "Active advertisers in your market", cta: "Search ads", img: "/cards/ob-ads.jpg" },
  { href: "/outbound/new?source=instagram", icon: "image", label: "Get leads from Instagram", line: "Accounts by topic or hashtag", cta: "Search", img: "/cards/ob-instagram.jpg" },
  { href: "/outbound/new?source=template", icon: "layers", label: "Use a lead list template", line: "Columns and steps ready to go", cta: "Pick template", img: "/cards/ob-template.jpg" },
  { href: "/outbound/new", icon: "table", label: "Start a blank table", line: "Your own columns", cta: "Open table", img: "/cards/ob-blank.jpg" },
];

/** Your turn, inside Outbound: each thing that needs you as a row with the button
 *  that does it, on an Outbound screen (Review, the play, Replies, Settings); the first is the page's one blue button.
 *  The Board stays one click away. Counts come from the same summary as the sidebar and Review. */

export function OutboundToday() {
  const { s, load } = useSummary(5_000);
  // The newest list without emails yet: Home says to carry on with it.
  const [open, setOpen] = useState<{ id: string; name: string } | null>(null);
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((d) => { const t = (d.own ?? [])[0]; if (t && !t.has_email && Date.now() - new Date(t.created_at).getTime() < 14 * 864e5) setOpen({ id: t.id, name: t.name }); }).catch(() => {}); }, []);
  if (!s) return null;
  const running: { play_id: string; name: string; done: number; total: number }[] = s.running ?? [];
  return (
    <div className="ob-home">
      <AgentHomeHead agent="outbound" name="Outbound" idle={open ? `Next: find the people to email in ${open.name}` : undefined} actions={open ? <Link className="btn primary" href={`/outbound/t/${open.id}`}>Open {open.name.length > 28 ? "the list" : open.name}</Link> : undefined} extra={running.length ? `${running.length} play${running.length === 1 ? "" : "s"} running` : undefined} />
      <AskBox />
      <StartCards agent="outbound" items={OB_START} max={5} />
      <TurnList agent="outbound" />
      <div className="col" style={{ gap: 24 }}>
        <Tables max={6} />
        {!!s.loop?.cards?.length && <Section title={<>Running rules <span className="dim" style={{ fontWeight: 400 }} title="Scale what works, pause what's broken, circle back 6 weeks on">{s.loop.cards.length}</span></>}>
          <RuleCards cards={s.loop.cards} onChange={load} />
        </Section>}
        {(running.length > 0 || s.next_run) && <Section title={<>Plays <span className="dim" style={{ fontWeight: 400 }}>{running.length ? `${running.length} running` : "next run"}</span></>}>
          <List>
            {running.map((p) => <Row key={p.play_id} icon={<Glyph icon="zap" tint="var(--ok)" />} title={p.name} meta={`${p.done} of ${p.total} checked`} href={`/outbound/plays/${p.play_id}`} right={<Link className="btn small" href={`/outbound/plays/${p.play_id}`}>Open</Link>} />)}
            {!running.length && s.next_run && <Row icon={<Glyph icon="calendar" tint="var(--acc)" />} title={s.next_run.name} meta={`Next run ${when(s.next_run.at)}`} href="/outbound/plays" right={<Link className="btn small" href="/outbound/plays">All plays</Link>} />}
          </List>
        </Section>}
        <Results embedded brief />
      </div>
    </div>
  );
}

/** /outbound: the setup checklist until setup is done, then Home (waiting on you, start cards, every table, results). */
export function OutboundLanding() {
  const { s } = useSummary(5_000);
  const tab = useSearchParams().get("tab"); const router = useRouter();
  useEffect(() => { if (tab) router.replace(`/outbound/find?tab=${tab === "tables" ? "build" : tab}`); }, [tab, router]);
  if (!s || tab) return <SkelTable rows={6} />;
  if (s.offline || !s.setup?.done) return <OutboundHome plays={null} />;
  return <OutboundToday />;
}

/** Ask the Outbound agent (was Chat in the sidebar): the question goes to a new chat. */
function AskBox() {
  const router = useRouter(); const [q, setQ] = useState("");
  return (
    <form className="row" style={{ gap: 8, margin: "4px 0 18px" }} onSubmit={(e) => { e.preventDefault(); router.push(q.trim() ? `/outbound/chat?ask=${encodeURIComponent(q.trim())}` : "/outbound/chat"); }}>
      <input className="input" style={{ flex: 1 }} aria-label="Ask the Outbound agent" placeholder="Ask the Outbound agent: build a list, change a table, plan a play…" value={q} onChange={(e) => setQ(e.target.value)} />
      <button className="btn">Ask</button>
    </form>
  );
}
