"use client";
// Creatives › Make: one picture card per thing you can make (Set, Ad, Video, Webinar clips), then the latest sets.
// Each card opens its existing page, so old links work. Product in context is removed for now.
import Link from "next/link";
import { StartCards, type StartCard } from "@/components/agent-home";
import { AgentPage, Tile } from "@/components/gtm-ui";
import { PageHeader, Section } from "@/components/ui";
import { useGtm } from "@/lib/gtm";
import { MadeCard } from "@/components/made-ad";

const MAKE_CARDS: StartCard[] = [
  { href: "/creatives/sets?new=1", icon: "layers", label: "Creative set", line: "One message, every ad size", cta: "New set", img: "/cards/cr-sizes.jpg" },
  { href: "/creatives/ads", icon: "wand", label: "Ad", line: "From your website: buyers, rivals, ideas", cta: "Make an ad", img: "/cards/cr-ad.jpg" },
  { href: "/creatives/presenter", icon: "user", label: "Presenter video", line: "A presenter says your script, 9:16", cta: "Make a video", img: "/cards/cr-presenter.jpg" },
  { href: "/creatives/video?step=clip", icon: "video", label: "Talking-head video", line: "Upload a clip; Claude edits it", cta: "Upload a clip", img: "/cards/cr-video.jpg" },
  { href: "/creatives/webinars", icon: "users", label: "Webinar clips", line: "Short clips from a recording", cta: "Upload webinar", img: "/cards/cr-webinar.jpg" },
];

export default function CreativesMake() {
  const g = useGtm(); const cr = g.creatives;
  const madeOf = (id: string) => (cr.made ?? []).filter((m) => m.campaignId === id);
  const sets = cr.campaigns.filter((c) => c.creativeIds.length || madeOf(c.id).length).slice(0, 2);
  return (
    <AgentPage>
      <PageHeader title="Make" sub="Everything here comes out on your brand" />
      <StartCards agent="creatives" items={MAKE_CARDS} max={5} title="What to make" />
      {sets.map((c) => (
        <Section key={c.id} title={c.title} action={<Link href={`/creatives/sets?c=${c.id}`}>Open set</Link>}>
          <div className="cgrid crsmall">{madeOf(c.id).slice(0, 4).map((m) => <MadeCard key={m.id} m={m} />)}{c.creativeIds.slice(0, 4).map((id) => cr.items.find((x) => x.id === id)).filter(Boolean).map((x) => <Tile key={x!.id} c={x!} />)}</div>
        </Section>))}
    </AgentPage>
  );
}
