// Live "Read them now" / "Find their keyword gaps". The server checks the wallet before it queues the run
// and says no (402) when there isn't enough; the competitors are marked read only once the run has written their
// snapshots. A refusal or a run that comes back empty is a stop: said in the chat, kept in Work, with its next step.
import { store } from "./state";
import { addStop, clearStops } from "./stops";

type Fetch = (url: string, init?: RequestInit) => Promise<Response>;
const MAX_MS = 30 * 60_000;   // a run that hasn't finished in 30 minutes is said to have stopped
const QUIET_MS = 90_000;      // not started (no hold, no progress) after 90 s: it didn't run

/** Ask the server to read these competitors now. Returns what to show next to the button. */
export async function readCompetitorsLive(domains: string[], fetcher: Fetch = fetch): Promise<{ ok: boolean; error?: string; money?: boolean }> {
  const r = await fetcher("/api/search/competitors", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ domains }) }).catch(() => null);
  const j = (r ? await r.json().catch(() => ({})) : {}) as { error?: string; out?: boolean };
  if (!r?.ok) {
    const error = j.error ?? "Couldn't start that. Try again.";
    store.set((s) => { addStop(s, "competitors", "all", error); });
    return { ok: false, error, money: !!j.out || r?.status === 402 };
  }
  store.set((s) => { clearStops(s, "competitors"); s.compRead = { at: Date.now(), domains, state: "running" }; });
  return { ok: true };
}

type Snap = { running?: boolean; progress?: { state?: string } | null; markets?: { sites: { domain: string; at?: string }[] }[] };

/** One check on a running read (the live poller calls it every few seconds). */
export async function pollCompetitorRead(fetcher: Fetch = fetch): Promise<void> {
  const cr = store.get().compRead;
  if (cr?.state !== "running") return;
  const r = await fetcher("/api/search/competitors", { cache: "no-store" }).catch(() => null);
  const j = (r?.ok ? await r.json().catch(() => null) : null) as Snap | null;
  if (!j) return;
  const fresh = new Set((j.markets ?? []).flatMap((m) => m.sites).filter((x) => x.at && Date.parse(x.at) >= cr.at - 5_000).map((x) => x.domain));
  const read = cr.domains.filter((d) => fresh.has(d));
  const age = Date.now() - cr.at;
  const failed = j.progress?.state === "failed" || age > MAX_MS || (!j.running && !read.length && !j.progress && age > QUIET_MS);
  const done = !j.running && (read.length === cr.domains.length || (read.length > 0 && age > QUIET_MS));
  if (!done && !failed) return;
  store.set((s) => {
    if (s.compRead?.at !== cr.at) return;
    const at = new Date().toISOString();
    for (const c of s.competitors) if (read.includes(c.domain)) c.readAt = at;
    if (read.length) s.compRead = { ...cr, domains: read, state: "done" };
    else { s.compRead = { ...cr, state: "failed", error: "Couldn't read your competitors this time. Nothing was charged." }; addStop(s, "competitors", "all", s.compRead.error!); }
  });
}
