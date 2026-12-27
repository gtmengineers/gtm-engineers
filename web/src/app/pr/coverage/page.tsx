"use client";
// Coverage: every article, quote, podcast and listing that mentions you, linked to the pitch or request that won
// it, whether it gave you a followed link, and how many AI answers cite it. Share it: LinkedIn and Newsletter each
// draft one; nothing is posted without you.
import { LiveCoverage } from "@/components/pr-outreach";
import Link from "next/link";
import { PrPage } from "@/components/pr-ui";
import { Empty, PageHeader, Stat, Stats, Status } from "@/components/ui";
import { daysAgo, pr, shortDate, usePr, type Coverage as Cov } from "@/lib/pr";

export default function Coverage() { return <PrPage title="Coverage" live={<LiveCoverage />}><Body /></PrPage>; }

const KIND: Record<Cov["kind"], string> = { article: "Article", quote: "Quote", podcast: "Podcast", listing: "Listing" };

function Body() {
  const p = usePr();
  const recent = (d: string) => daysAgo(d) < 30;
  const rows = [...p.coverage].sort((a, b) => b.date.localeCompare(a.date));
  const won = (c: Cov) => (c.pitchId ? p.pitches.find((x) => x.id === c.pitchId) : undefined);
  const firstUnshared = rows.find((c) => !c.shared)?.id;
  return (
    <div>
      <PageHeader title="Coverage" sub={`${rows.length} mentions · ${rows.filter((c) => recent(c.date)).length} in the last 30 days`} />
      <Stats>
        <Stat label="Last 30 days" value={rows.filter((c) => recent(c.date)).length} />
        <Stat label="Links earned" value={rows.filter((c) => c.link === "followed").length} note={<span title="Links that pass ranking value to your site">Followed links</span>} />
        <Stat label="In AI answers" value={rows.reduce((n, c) => n + c.aiCited, 0)} note={<span title="AI answers (ChatGPT, Gemini, AI Overviews) that cite these articles, from your weekly AI check">Citations</span>} href="/ai/overview" />
        <Stat label="From your pitches" value={rows.filter((c) => c.pitchId || c.requestId).length} note={`of ${rows.length}`} />
      </Stats>
      {!rows.length ? <Empty icon="bars" title="No coverage yet" text="Articles that mention you show here, linked to the pitch that won them." /> : (
        <div className="tcard" style={{ marginTop: 16 }}><table className="dt ah">
          <thead><tr><th>Mention</th><th>Kind</th><th>Date</th><th>Won by</th><th title="Followed links help your site rank; nofollow links don't">Link</th><th className="num" title="AI answers citing it">AI answers</th><th /></tr></thead>
          <tbody>{rows.map((c) => { const x = won(c); return (
            <tr key={c.id}>
              <td title={c.title}><a href={c.url} target="_blank" rel="noopener noreferrer"><b>{c.title.slice(0, 48)}{c.title.length > 48 ? "…" : ""}</b></a> <span className="dim">· {c.outlet}</span></td>
              <td className="dim">{KIND[c.kind]}</td>
              <td className="dim">{shortDate(c.date)}</td>
              <td>{x ? <Link href={`/pr/pitches/${x.id}`}>{x.title.slice(0, 30)}{x.title.length > 30 ? "…" : ""}</Link> : c.requestId ? <span className="dim">A request answer</span> : <span className="dim">–</span>}</td>
              <td>{c.link === "followed" ? <Status tone="good">Followed</Status> : c.link === "nofollow" ? <Status tone="mute">Nofollow</Status> : <span className="dim">None</span>}</td>
              <td className="num">{c.aiCited || "–"}</td>
              <td>{c.shared ? <span className="small dim">Shared</span> : <button className={`btn small${c.id === firstUnshared ? " primary" : ""}`} title="LinkedIn drafts a post and Newsletter drafts an item; review them on the Board" onClick={() => pr.shareCoverage(c.id)}>Share it</button>}</td>
            </tr>); })}</tbody>
        </table></div>
      )}
    </div>
  );
}
