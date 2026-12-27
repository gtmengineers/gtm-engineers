"use client";
// LinkedIn settings: your voice and topics; who's connected lives in Connections, posting slots in Posts › Schedule.
import { AgentPage } from "@/components/gtm-ui";
import Link from "next/link";
import { PageHeader, Section } from "@/components/ui";
import { gtm, useGtm } from "@/lib/gtm";

export default function SocialSettings() {
  const g = useGtm(); const so = g.social; const v = so.voice;
  return (
    <AgentPage agent="social">
      <div className="pgnarrow">
        <PageHeader title="LinkedIn settings" actions={<span className="row" style={{ gap: 8 }}><Link className="btn" href="/social/connections">LinkedIn accounts</Link><Link className="btn" href="/social/posts?tab=schedule">Posting slots</Link></span>} />
        <Section title="Voice">
          <div className="formbox">
            <label className="sxrow"><span>About you</span><textarea aria-label="About" className="input" rows={2} value={v.about} onChange={(e) => gtm.editVoice({ about: e.target.value })} /></label>
            <label className="sxrow"><span>Audience</span><input aria-label="Audience" className="input" value={v.audience} onChange={(e) => gtm.editVoice({ audience: e.target.value })} /></label>
            <label className="sxrow"><span>Tone</span><input aria-label="Tone" className="input" value={v.tone} onChange={(e) => gtm.editVoice({ tone: e.target.value })} /></label>
            <label className="sxrow"><span title="What your own posts are about, comma separated">Post themes</span><input aria-label="Topics" className="input" value={v.pillars.join(", ")} onChange={(e) => gtm.editVoice({ pillars: e.target.value.split(",").map((x) => x.trim()).filter(Boolean) })} /></label>
            <div className="sxrow"><span title="Viral posts follows these">Topics to follow</span><span className="row" style={{ gap: 8 }}>{(so.topics ?? []).map((t) => <span key={t} className="tag mute">{t}</span>)}<Link className="lnk small" href="/social/viral?edit=1">Edit topics</Link></span></div>
          </div>
        </Section>
      </div>
    </AgentPage>
  );
}
