"use client";
// Search & AI › Repurpose. Every approved or published post on the left with what's been made from it; pick one and turn it into
// LinkedIn posts, a carousel, a short video, a newsletter section or an ad set, right here.
import Link from "next/link";
import { useEffect, useState } from "react";
import { Shell } from "@/components/shell";
import { PageHeader, Empty, Status } from "@/components/ui";
import { act, useStore } from "@/lib/store";
import { RepurposeTab, repurposed } from "@/components/content-page/repurpose";
import type { Page } from "@/lib/types";

const ready = (p: Page) => ["approved", "pr", "published"].includes(p.state);

export default function RepurposePage() {
  const s = useStore();
  const posts = s.pages.filter(ready).sort((a, b) => Number(b.state === "published") - Number(a.state === "published") || String(b.due ?? "").localeCompare(String(a.due ?? "")));
  const [id, setId] = useState<string | null>(null);
  useEffect(() => { const q = new URLSearchParams(location.search).get("post"); if (q) setId(q); }, []);
  const pick = posts.find((p) => p.id === id) ?? posts[0];
  useEffect(() => { if (pick && !pick.repurpose?.length) act.startRepurpose(pick.id); }, [pick?.id]);   // eslint-disable-line react-hooks/exhaustive-deps
  const title = (p: Page) => p.outline?.title ?? p.planTitle ?? p.keyword;
  return (
    <Shell>
      <PageHeader title="Repurpose" sub="Turn each post into LinkedIn posts, a carousel, a short video, a newsletter section or an ad set" />
      {!posts.length ? <Empty icon="layers" title="Nothing to repurpose yet" text="Posts show here once you approve them." action={<Link className="btn" href="/content">Open Content</Link>} />
        : <div className="rp-page">
          <nav className="rp-posts" aria-label="Posts">{posts.map((p) => (
            <button key={p.id} type="button" className={p.id === pick?.id ? "on" : ""} onClick={() => { setId(p.id); history.replaceState(null, "", `/repurpose?post=${p.id}`); }}>
              <b>{title(p)}</b>
              <span className="row tiny dim" style={{ gap: 6 }}>{p.state === "published" ? "Live" : "Approved"} · {repurposed(p) ? <Status tone="good">{repurposed(p)} sent</Status> : "Not repurposed yet"}</span>
            </button>))}</nav>
          {pick && <section className="col" style={{ gap: 12, minWidth: 0 }}>
            <div className="spread"><b style={{ fontSize: 16 }}>{title(pick)}</b><Link className="small" href={`/content/${pick.id}`}>Open the post</Link></div>
            <RepurposeTab key={pick.id} p={pick} />
          </section>}
        </div>}
    </Shell>
  );
}
