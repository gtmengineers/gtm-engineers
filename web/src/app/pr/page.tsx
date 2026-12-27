"use client";
// PR & Media overview: what's waiting (pitches to approve, replies, the one follow-up, requests due today), this
// month's results, and the week's best angles. Main move: Find angles.
import { LiveOverview } from "@/components/pr-outreach";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { AgentHomeHead, StartCards } from "@/components/agent-home";
import { TurnList, useTurnItems } from "@/components/turn-list";
import { CaughtUp } from "@/components/gtm-ui";
import { KIND_ICON, PrPage, useMailbox } from "@/components/pr-ui";
import { AGENT_LOOK, Glyph, List, Row, Section, Stat, Stats, Working } from "@/components/ui";
import { agoLabel, daysAgo, KIND_LABEL, pr, prTodos, usePr } from "@/lib/pr";
import { PRESS_DESK_ON } from "@/lib/pr-rules";

const L = AGENT_LOOK.pr!;

export default function PrOverview() { return <PrPage title="PR & Media" live={<LiveOverview />}><Body /></PrPage>; }

function Body() {
  const p = usePr(); const router = useRouter(); const box = useMailbox();
  const todos = prTodos(p);
  // The last 30 days, not the calendar month: early in a month the month's numbers would read as nothing happening.
  const recent = (d: string) => daysAgo(d) < 30;
  const sent = p.pitches.flatMap((x) => x.msgs.filter((m) => m.sentAt));
  const sentMonth = sent.filter((m) => recent(m.sentAt!)).length;
  const replied = sent.filter((m) => m.state === "replied").length;
  const cov = p.coverage.filter((c) => recent(c.date));
  const links = p.coverage.filter((c) => c.link === "followed").length;
  const finding = p.jobs.some((j) => j.kind === "angles");
  const angles = p.angles.filter((a) => !a.dismissed).slice(0, 3);
  const openReq = p.requests.filter((r) => (r.state === "new" || r.state === "drafted") && new Date(r.deadline).getTime() > Date.now() && r.fit >= 60).length;
  const draft = (angleId: string) => router.push(`/pr/pitches/${pr.newPitch({ angleId })}`);
  const turn = useTurnItems("pr");
  return (
    <div>
      {/* One fact in the header line (the mailbox and daily cap are on hover and in Settings). */}
      <AgentHomeHead agent="pr" name="PR & Media" extra={<span title={`${box ? `Sends from ${box.name}` : "Mailbox not connected"} · up to ${p.settings.dailyCap} pitches a day`}>{p.settings.topics.length} topic{p.settings.topics.length === 1 ? "" : "s"}</span>}
        actions={<button className={`btn ${turn.length ? "" : "primary"}`} disabled={finding} title="Reads today's news on your topics and competitors" onClick={() => pr.findAngles()}>{finding ? "Finding story ideas" : "Find story ideas"}</button>} />
      <StartCards agent="pr" max={5} items={[
        { href: "/pr/angles", icon: "flame", label: "Draft a pitch", line: "From a story in today's news", cta: "Draft", img: "/cards/pr-pitch.jpg" },
        { href: "/pr/journalists", icon: "users", label: "Find journalists to pitch", line: "Who wrote on your topics lately", cta: "Find", img: "/cards/pr-journalists.jpg" },
        ...(PRESS_DESK_ON ? [{ href: "/pr/requests", icon: "inbox", label: "Answer press requests", line: "Reporters asking for a source", cta: "Answer", img: "/cards/pr-requests.jpg", badge: openReq || undefined }] : []),
        { href: "/pr/podcasts", icon: "agent-pr", label: "Pitch a podcast", line: "Shows that fit, and a pitch", cta: "Find shows", img: "/cards/pr-podcast.jpg" },
        { href: "/pr/listings", icon: "list", label: "Get on best-of lists", line: "Reviews, lists and awards", cta: "Get listed", img: "/cards/pr-listings.jpg" },
      ]} />
      <TurnList agent="pr" />
      {finding && <Working>Reading today&apos;s news on {p.settings.topics.length} topics</Working>}

      {/* What's due is in "Waiting on you" at the top (one list, not two). */}
      {!todos.length && <CaughtUp next="new story ideas each morning" />}

      <Section title="Last 30 days" action={<Link href="/pr/coverage">Coverage</Link>}>
        <Stats>
          <Stat label="Coverage" value={cov.length} note={`${p.coverage.length} all time`} href="/pr/coverage" />
          <Stat label="Reply rate" value={sent.length ? `${Math.round((replied / sent.length) * 100)}%` : "–"} note={<span title="Journalists who replied, of everyone pitched. Half of journalists rarely reply to anyone.">{replied} of {sent.length} pitched</span>} />
          <Stat label="Pitches sent" value={sentMonth} href="/pr/pitches" />
          <Stat label="Links earned" value={links} note="Followed links" />
        </Stats>
      </Section>

      <Section title="This week's story ideas" action={<Link href="/pr/angles">All story ideas</Link>}>
        <List>{angles.map((a) => (
          <Row key={a.id} icon={<Glyph icon={KIND_ICON[a.kind]} tint={L.tint} />} title={a.angle}
            meta={<span title={`${KIND_LABEL[a.kind]} · “${a.news.title}”`}>{a.news.outlet} · {agoLabel(a.fresh)}</span>}
            right={<button className="btn small" onClick={() => draft(a.id)}>Draft pitch</button>} />
        ))}</List>
      </Section>
    </div>
  );
}
