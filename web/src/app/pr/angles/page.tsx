"use client";
// Angles: today's news matched to your topics and competitors, each with an angle you could pitch and how fresh
// it is. Pick one and Draft pitch: the journalists who covered it become the recipients.
import { LiveAngles } from "@/components/pr-outreach";
import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { KIND_ICON, PrPage } from "@/components/pr-ui";
import { AGENT_LOOK, Empty, Glyph, List, PageHeader, Row, Working } from "@/components/ui";
import { agoLabel, jOf, KIND_LABEL, pr, usePr, type AngleKind } from "@/lib/pr";

const L = AGENT_LOOK.pr!;

export default function Angles() { return <PrPage title="Story ideas" live={<LiveAngles />}><Body /></PrPage>; }

function Body() {
  const p = usePr(); const router = useRouter();
  const [kind, setKind] = useState<AngleKind | "all">("all"); const [topic, setTopic] = useState("all");
  // From More tools: /pr/story-ideas?story=<headline>&outlet=… adds that story as an idea, at the top.
  const took = useRef(false);
  useEffect(() => { const u = new URLSearchParams(location.search); const t = u.get("story"); if (!t || took.current) return; took.current = true;
    pr.addAngleFromNews({ title: t, outlet: u.get("outlet") ?? "", by: u.get("by") ?? "" }); router.replace("/pr/story-ideas"); }, [router]);
  const finding = p.jobs.some((j) => j.kind === "angles");
  const list = p.angles.filter((a) => !a.dismissed && (kind === "all" || a.kind === kind) && (topic === "all" || a.topic === topic));
  const comps = new Set(p.angles.filter((a) => a.competitor).map((a) => a.competitor)).size;
  const draft = (angleId: string) => router.push(`/pr/pitches/${pr.newPitch({ angleId })}`);
  return (
    <div>
      <PageHeader title="Story ideas" sub={`From news on ${p.settings.topics.length} topics and ${comps || "your"} competitor${comps === 1 ? "" : "s"}${p.anglesAt ? ` · updated ${agoLabel(p.anglesAt).toLowerCase()}` : " · updated this morning"}`}
        actions={<button className="btn primary" disabled={finding} onClick={() => pr.findAngles()}>{finding ? "Finding story ideas" : "Find story ideas"}</button>} />
      <div className="row" style={{ marginBottom: 16, gap: 12 }}>
        <div className="chips" role="group" aria-label="Kind">{(["all", "react", "data", "launch", "expert"] as const).map((k) => <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{k === "all" ? "All" : KIND_LABEL[k]}</button>)}</div>
        <select className="input" aria-label="Topic" style={{ width: "auto" }} value={topic} onChange={(e) => setTopic(e.target.value)}><option value="all">All topics</option>{p.settings.topics.map((t) => <option key={t} value={t}>{t}</option>)}</select>
      </div>
      {finding && <Working>Reading today&apos;s news on your topics</Working>}
      {!list.length ? <Empty icon="flame" title="No story ideas here" text="Try another topic, or find story ideas in today's news." /> : (
        <List>{list.map((a) => (
          <Row key={a.id} icon={<Glyph icon={KIND_ICON[a.kind]} tint={L.tint} />} title={a.angle}
            meta={<span title={`${KIND_LABEL[a.kind]} · “${a.news.title}”${a.news.by ? ` by ${a.news.by}` : ""}${a.competitor ? ` · names ${a.competitor}` : ""}`}>{a.news.outlet} · {agoLabel(a.fresh)}</span>}
            right={<>
              <span className="small dim" title={a.journalists.map((id) => jOf(p, id)?.name).filter(Boolean).join(", ")}>{a.journalists.length} journalists</span>
              <button className="btn small" title="Your Claude writes a personal opening for each journalist; you approve each" onClick={() => draft(a.id)}>Draft pitch</button>
              <button className="btn ghost small" aria-label="Dismiss angle" title="Not for us" onClick={() => pr.dismissAngle(a.id)}>✕</button>
            </>} />
        ))}</List>
      )}
    </div>
  );
}
