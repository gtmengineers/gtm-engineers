"use client";
// Live: find their blog once GitHub or Webflow is connected, and again from "Find it again" or a pick from the list.
// The server does the reading (app/api/search/publish/detect); the result is kept on s.connections.publish.detected.
// Demo mode never calls it. The place is saved on the server for the whole team; every browser takes the saved one
// (useSharedPublish), and the GitHub pickers read every repository and branch (app/api/search/publish/github).
import { useEffect, useRef, useState } from "react";
import { isLive } from "./mode";
import { act, useLoaded, useStore } from "./store";
import type { PublishTarget } from "./types";

export type PublishKind = "github" | "webflow";
export type DetectPick = { repo?: string; folder?: string; branch?: string; siteId?: string; collectionId?: string };

const same = (a?: PublishTarget, b?: PublishTarget | null) => !!a && !!b && a.kind === b.kind && (a.kind === "github"
  ? b.kind === "github" && a.found === b.found && a.repo === b.repo && a.folder === b.folder && a.branch === b.branch && !!a.saved === !!b.saved
  : b.kind === "webflow" && a.found === b.found && a.collectionId === b.collectionId && a.siteId === b.siteId);

// One read of the team's saved places per page load (shared by every piece on the page).
type Saved = Partial<Record<PublishKind, PublishTarget | null>> & { merger?: string };
let savedP: { at: number; p: Promise<Saved> } | null = null;
function loadSaved(force = false) {
  if (!force && savedP && Date.now() - savedP.at < 30_000) return savedP.p;
  const one = (k: PublishKind) => fetch(`/api/search/publish/detect?kind=${k}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null) as Promise<{ target?: PublishTarget | null; merger?: string } | null>;
  // Who merges comes with the GitHub place, the same for every teammate.
  const p = Promise.all([one("github"), one("webflow")]).then(([g, w]): Saved => ({ github: g?.target ?? null, webflow: w?.target ?? null, ...(typeof g?.merger === "string" ? { merger: g.merger } : {}) }));
  savedP = { at: Date.now(), p };
  return p;
}

/** Live: take the team's saved place into this browser. Returns true once it has been checked. */
export function useSharedPublish(): boolean {
  const live = isLive(); const loaded = useLoaded();
  const pub = useStore().connections.publish;
  const curRef = useRef(pub); curRef.current = pub;
  const [done, setDone] = useState(!live);
  useEffect(() => {
    if (!live || !loaded) return;
    let alive = true;
    void loadSaved().then((saved) => {
      if (!alive) return;
      const cur = curRef.current;
      // The kind this browser chose wins; with none (or Export), the saved GitHub or Webflow place.
      const kind: PublishKind | null = cur?.kind === "github" || cur?.kind === "webflow" ? cur.kind : !cur ? (saved.github ? "github" : saved.webflow ? "webflow" : null) : null;
      const t = kind ? saved[kind] : null;
      if (t && !same(cur?.detected, t)) act.setPublishTarget(t);
      const now = curRef.current;
      if (saved.merger !== undefined && now && (now.merger ?? "") !== saved.merger) act.setPublish({ ...now, merger: saved.merger || undefined });
      setDone(true);
    });
    return () => { alive = false; };
  }, [live, loaded]);
  return done;
}

export function usePublishTarget(opts: { /** false: never look on its own (a second copy on the same page). */ auto?: boolean } = {}) {
  const s = useStore();
  const live = isLive();
  const [on, setOn] = useState<Record<PublishKind, boolean> | null>(null);
  const [busy, setBusy] = useState<PublishKind | null>(null);
  const [error, setError] = useState("");
  const site = s.context?.site ?? "";
  const synced = useSharedPublish();

  useEffect(() => {
    if (!live) return;
    let alive = true;
    fetch("/api/connections", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((j) => { if (!alive) return; const act1 = (k: string) => (j.connections ?? []).some((c: { key: string; status: string }) => c.key === k && c.status === "active"); setOn({ github: act1("github"), webflow: act1("webflow") }); })
      .catch(() => alive && setOn({ github: false, webflow: false }));
    return () => { alive = false; };
  }, [live]);

  const find = async (kind: PublishKind, pick: DetectPick = {}) => {
    setBusy(kind); setError("");
    try {
      const r = await fetch("/api/search/publish/detect", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ kind, domain: site, ...pick }) });
      const j = await r.json().catch(() => ({}));
      if (r.ok && j?.target) { act.setPublishTarget(j.target); if (j.target.found) void loadSaved(true); }
      else setError(String(j?.error ?? `${kind === "github" ? "GitHub" : "Webflow"} didn't answer. Try again in a minute`));
    } catch { setError("Couldn't reach us. Try again"); }
    setBusy(null);
  };

  // Once connected and nothing found or saved yet: look right away. A chosen kind first; with none chosen, the one connected.
  const tried = useRef(false);
  const p = s.connections.publish;
  useEffect(() => {
    if (!live || !on || !synced || tried.current || opts.auto === false) return;
    const chosen = p?.kind === "github" || p?.kind === "webflow" ? p.kind : null;
    const want: PublishKind | null = chosen ? (on[chosen] ? chosen : null) : !p ? (on.webflow && !on.github ? "webflow" : on.github && !on.webflow ? "github" : null) : null;
    if (want && p?.detected?.kind !== want) { tried.current = true; void find(want); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [live, on, synced, p?.kind, p?.detected?.kind]);

  return { live, on, busy, error, find };
}

export type RepoOption = { full: string; private: boolean; pushed: string; branch: string };

/** Live: every repository the GitHub connection can see (loaded when the picker first opens). */
export function useGithubRepos(enabled: boolean) {
  const [repos, setRepos] = useState<RepoOption[] | null>(null);
  const [error, setError] = useState("");
  const load = (fresh = false) => {
    setError("");
    return fetch(`/api/search/publish/github${fresh ? "?fresh=1" : ""}`, { cache: "no-store" }).then(async (r) => {
      const j = await r.json().catch(() => ({}));
      if (r.ok) setRepos(j.repos ?? []); else { setRepos((x) => x ?? []); setError(String(j?.error ?? "GitHub didn't answer. Try again in a minute")); }
    }).catch(() => { setRepos((x) => x ?? []); setError("Couldn't reach us. Try again"); });
  };
  useEffect(() => { if (enabled && repos === null) void load(); }, [enabled]); // eslint-disable-line react-hooks/exhaustive-deps
  return { repos, error, reload: () => load(true) };
}

/** Live: one repository's branches, the default first. */
export function useGithubBranches(repo: string | undefined) {
  const [d, setD] = useState<{ repo: string; branches: string[]; default: string } | null>(null);
  useEffect(() => {
    if (!repo) return;
    let alive = true;
    fetch(`/api/search/publish/github?repo=${encodeURIComponent(repo)}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null))
      .then((j) => { if (alive) setD(j ? { repo, branches: j.branches ?? [], default: j.default ?? "main" } : { repo, branches: [], default: "main" }); })
      .catch(() => alive && setD({ repo, branches: [], default: "main" }));
    return () => { alive = false; };
  }, [repo]);
  return d && d.repo === repo ? d : null;
}

/** "Choose where pages go": a row of the repository list, website-first (app/api/search/publish/github?rank=1). */
export type RankedRepo = RepoOption & { homepage?: string; match?: "domain"; look?: "markdown" | "html" | "site" | "app" };

/** Live: every repository, the company's website first and app code last. */
export function useRankedRepos(enabled: boolean, domain: string) {
  const [repos, setRepos] = useState<RankedRepo[] | null>(null);
  const [error, setError] = useState("");
  const load = (fresh = false) => {
    setError("");
    return fetch(`/api/search/publish/github?rank=1&domain=${encodeURIComponent(domain)}${fresh ? "&fresh=1" : ""}`, { cache: "no-store" }).then(async (r) => {
      const j = await r.json().catch(() => ({}));
      if (r.ok) setRepos(j.repos ?? []); else { setRepos((x) => x ?? []); setError(String(j?.error ?? "GitHub didn't answer. Try again in a minute")); }
    }).catch(() => { setRepos((x) => x ?? []); setError("Couldn't reach us. Try again"); });
  };
  useEffect(() => { if (enabled && repos === null) void load(); }, [enabled]); // eslint-disable-line react-hooks/exhaustive-deps
  return { repos, error, reload: () => load(true) };
}

/** "Send a test page": a pull request with a short sample page on the saved place. The link, or an error in plain words. */
export async function sendTestPage(): Promise<{ prUrl?: string; number?: number | null; error?: string }> {
  try {
    const r = await fetch("/api/search/publish/test", { method: "POST" });
    const j = await r.json().catch(() => ({}));
    return r.ok && j?.prUrl ? { prUrl: j.prUrl, number: j.number ?? null } : { error: String(j?.error ?? "GitHub didn't answer. Try again in a minute") };
  } catch { return { error: "Couldn't reach us. Try again" }; }
}

/** Save who merges for the whole team. Returns an error in plain words, or "" when saved. */
export async function saveMerger(merger: string): Promise<string> {
  try {
    const r = await fetch("/api/search/publish/detect", { method: "PATCH", headers: { "content-type": "application/json" }, body: JSON.stringify({ merger }) });
    if (r.ok) { savedP = null; return ""; }
    const j = await r.json().catch(() => ({}));
    return String(j?.error ?? "Couldn't save that. Try again");
  } catch { return "Couldn't reach us. Try again"; }
}
