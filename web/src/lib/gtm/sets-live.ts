"use client";
// Live creative sets: a set's pictures are Make an ad jobs on the server. While any set is
// making, the screens that show sets read those jobs every few seconds and turn finished ones into drafts.
import { useEffect } from "react";
import { everyVisible } from "../poll";
import { creativeActions } from "./creatives";
import { gtmNow } from "./state";
import type { Gtm } from "./types";

type JobRead = { state: string; versions?: { state: string; key?: string; error?: string }[] };

let running = false;
async function readSets() {
  if (running) return; running = true;
  try {
    for (const c of gtmNow().creatives.campaigns.filter((x) => x.making && x.jobs?.length)) {
      const reads = await Promise.all(c.jobs!.map(async (j) => {
        const r = await fetch(`/api/ads/make?job=${encodeURIComponent(j.job)}`, { cache: "no-store" }).catch(() => null);
        if (!r) return null;
        if (r.status === 404) return { job: j.job, error: "Lost · make it again" };
        const b = (await r.json().catch(() => null)) as JobRead | null;
        if (!b || b.state === "making") return null;
        const v = b.versions?.[0];
        return v?.state === "ready" && v.key ? { job: j.job, key: v.key } : { job: j.job, error: v?.error ?? "Failed" };
      }));
      const done = reads.filter(Boolean) as { job: string; key?: string; error?: string }[];
      if (done.length) creativeActions.setJobsDone(c.id, done);
    }
  } finally { running = false; }
}

/** Mount on screens that show sets: collects finished pictures while a set is making. */
export function useLiveSets(g: Gtm) {
  const busy = g.creatives.campaigns.some((c) => c.making && c.jobs?.length);
  useEffect(() => { if (!busy) return; void readSets(); return everyVisible(() => void readSets(), 4000); }, [busy]);
}
