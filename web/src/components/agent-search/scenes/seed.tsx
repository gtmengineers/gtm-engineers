"use client";
// The Fernway demo workspace Search opens on (coordinator, 7 Dec: every agent opens on the demo workspace; setup stays
// at /agent/start). seedFernway() builds it at once from the demo's own generators, through the store: the site read,
// competitors, questions, and one page in every state (named gsprop01… so the gallery's screens keep stable addresses).
// /agent/search calls it on first load in demo mode; /agent/search/seed shows it (`?bare=1`: nothing connected;
// `?read=1`: only finish the first run's site read, for the walk). Demo only: never on live.
import { useSearchParams } from "next/navigation";
import { useEffect, useState } from "react";
import { useLoaded } from "@/lib/store";
import { act } from "../workspace";
import { store } from "@/lib/store/state";
import { isLive } from "@/lib/mode";
import { demoAi, demoCandidates, demoCompetitors, demoContext, demoDraft, demoOutline, demoPrompts, demoResearch, demoTopics, demoWeeks } from "@/lib/demo";
import { demoPlanSources, demoSources } from "@/lib/search-sources";
import { pageKind } from "@/lib/search-kit";
import type { Page } from "@/lib/types";
import { isLive as isServed } from "@/lib/data/api";

const KEYS: [string, string, string][] = [
  ["gsprop01", "contract management for startups", "proposed"], ["gsqueu01", "contract repository software", "queued"], ["gspaus01", "contract obligations tracking", "paused"],
  ["gsmean01", "clm", "meaning"], ["gsoutl01", "contract renewal checklist", "outline"], ["gsrevw01", "clause library", "review"],
  ["gsrefr01", "saas contracts", "refresh"], ["gsappr01", "nda template", "approved"], ["gsexpo01", "msa template", "export"],
  ["gspr0001", "contract approval workflow", "pr"], ["gspubn01", "redlining software", "published"], ["gspubr01", "e-signature for contracts", "results"],
];

/** Builds the demo workspace in one go. Returns false (and does nothing) on live or when it's there already. */
export function seedFernway(bare = false): boolean {
  // Never when Search is served by the server: that workspace is the company's own.
  if (isLive() || isServed("search.workspace") || store.get().pages.some((p) => p.id === "gsprop01")) return false;
  if (store.get().setup !== "done") {
    store.set((s) => { s.context = demoContext("fernway.io"); s.competitors = demoCompetitors(); s.prompts = demoPrompts(); s.onboard = { ...(s.onboard ?? {}), chat: "ai", agents: ["search"] }; });
    act.finishSetup();
  }
  const ids = KEYS.map(([, k]) => act.addOwn(k, { plan: true }));
  const at = new Date().toISOString();
  store.set((s) => {
    const site = s.context?.site ?? "fernway.io";
    s.connections.searchConsole = !bare; s.connections.claude = !bare;
    s.connections.publish = bare ? null : ({ kind: "github", repo: "fernway/website", folder: "content/guides", merger: "Dev" } as typeof s.connections.publish);
    if (bare) s.prompts = [];
    // The keyword plan is already done in a seeded workspace (no "your plan is ready" news on the first visit).
    if (s.discovery === "running" || !s.candidates.length) {
      s.candidates = demoCandidates(); s.candidates.forEach((c) => { if (c.topic === "t-redline") c.ticked = false; });
      s.topics = demoTopics(); s.kwStep = "map"; s.planSources = demoPlanSources(site, s.candidates.length); s.discovery = "done";
    }
    KEYS.forEach(([alias, kw, stage], i) => {
      const p = s.pages.find((x) => x.id === ids[i]); if (!p) return;
      const kind = pageKind(kw);
      const research = () => { p.research = demoResearch(kw, p.ranks, site, kind); p.sources = demoSources(kw, p.research.serp.length); p.outline = demoOutline(kw, [], kind); };
      const draft = () => { research(); const d = demoDraft(kw, p.outline!.title, [], kind); p.versions = [{ v: 1, at, blocks: d.blocks, by: "claude" }]; p.flags = d.flags; p.round = 1; p.briefOk = true; };
      const clean = () => { p.flags = p.flags.map((f) => ({ ...f, state: "fixed" as const })); const v = p.versions.at(-1); if (v) v.blocks = v.blocks.map((b) => ({ ...b, text: b.text.replace(/\[NEED:[^\]]*\]/g, "about 40%") })); };
      p.t = Date.now();
      if (stage === "proposed") p.state = "proposed";
      else if (stage === "paused") p.state = "paused";
      else if (stage === "meaning") { research(); p.state = "researching"; p.research!.meaning = { term: "CLM", top: "contract lifecycle management", options: [{ label: "Contract lifecycle management", fits: true, results: 7 }, { label: "Customer lifecycle management", fits: false, results: 3 }] }; }
      else if (stage === "outline") { research(); p.state = "researching"; }
      else if (stage === "review") { draft(); p.state = "review"; }
      else if (stage === "refresh") { draft(); p.state = bare ? "waiting_claude" : "review"; p.action = "improve"; p.url = "/blog/saas-contracts"; if (bare) { p.versions = []; p.flags = []; } }
      else if (stage === "approved") { draft(); clean(); p.state = "approved"; p.publish = undefined; }
      else if (stage === "export") { draft(); clean(); p.state = "approved"; p.publish = { kind: "export", chose: true } as Page["publish"]; }
      else if (stage === "pr") { draft(); clean(); p.state = "pr"; p.publish = { kind: "github", prUrl: "https://github.com/fernway/website/pull/214", prOpenedAt: Date.now() } as Page["publish"]; }
      else if (stage === "published" || stage === "results") {
        draft(); clean(); p.state = "published";
        p.publish = { kind: "github", liveUrl: `https://${site}/guides/${kw.replace(/\s+/g, "-")}`, publishedAt: at } as Page["publish"];
        p.results = { weeks: stage === "results" ? demoWeeks(null, p.volume).slice(0, 4) : [], ai: stage === "results" ? demoAi(s.prompts.map((x) => x.id)) : [] };
      }
      p.id = bare && alias === "gsrefr01" ? "gswait01" : alias;
    });
    s.demoSpeed = false;
  });
  return true;
}

export function SeedWorkspace() {
  const loaded = useLoaded();
  const sp = useSearchParams();
  const bare = sp?.get("bare") === "1"; const readOnly = sp?.get("read") === "1";
  const [log, setLog] = useState<string[]>([]);
  useEffect(() => {
    if (!loaded || isLive()) return;
    if (readOnly) {
      store.set((s) => {
        if (!s.context) s.context = demoContext("fernway.io");
        if (!s.competitors.length) s.competitors = demoCompetitors();
        if (s.setup === "website") s.setup = "found";
        s.readingSite = false;
        s.siteRead = { ...(s.siteRead ?? { domain: "fernway.io", steps: [] }), status: "done" } as typeof s.siteRead;
      });
      setLog(["Site read finished from the demo data."]);
    } else setLog([seedFernway(bare) ? `Seeded ${KEYS.length} pages${bare ? " (nothing connected)" : ""}.` : "Already seeded."]);
    const t = setTimeout(() => { document.body.dataset.seeded = "1"; }, 800);
    return () => clearTimeout(t);
  }, [loaded, bare, readOnly]);
  return (
    <div className="min-h-dvh bg-background-full p-6">
      <div className="mx-auto max-w-[640px] rounded-2xl bg-background-primary-default p-4">
        <h1 className="text-headline-medium text-text-primary">Gallery workspace</h1>
        <p className="text-body-2-regular text-text-tertiary">Phase A review aid. Builds one page in every state on demo data.</p>
        <ul className="mt-3 flex flex-col gap-1 text-body-regular text-text-secondary">{log.map((l, i) => <li key={i}>{l}</li>)}</ul>
      </div>
    </div>
  );
}
