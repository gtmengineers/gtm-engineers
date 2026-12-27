// The one adapter switch, per endpoint: the contracts named in NEXT_PUBLIC_DATA_LIVE (comma-separated
// view ids, thing kinds, list ids or action names, e.g. "search.competitors") are answered by the API, everything else
// by the demo. NEXT_PUBLIC_DATA=api sends every contract to the API. Screens never import an adapter; they use the hooks
// in lib/data/hooks.tsx (re-exported by the kit).
import { logged, type Adapter, type Key } from "./adapter";
import { ALL_LIVE, apiAdapter, isLive, LIVE_IDS } from "./api";
import { demoAdapter } from "./demo";

// An agent's profile is the product's own text, except who approved its budget and who answers its asks: a real
// company sees no budget yet and "You", never the demo's people.
const ownProfile = <T,>(v: T): T => {
  const page = v as unknown as { summary?: { profile?: { budget?: Record<string, unknown>; asks?: { what: string; who: string }[] } } };
  const p = page?.summary?.profile; if (!p) return v;
  return { ...page, summary: { ...page.summary, profile: { ...p, budget: { ...p.budget, approved: 0, used: 0, by: "" }, asks: (p.asks ?? []).map((a) => ({ ...a, who: "You" })) } } } as unknown as T;
};
const personal = (id: string) => isLive("frame.session") && !isLive(id) && id === "frame.profile";

const routed: Adapter = {
  name: "demo",
  view: (id, params) => (isLive(id) ? apiAdapter.view(id, params) : personal(id) ? demoAdapter.view(id, params).then(ownProfile) : demoAdapter.view(id, params)),
  thing: (kind, id) => (isLive(kind) ? apiAdapter.thing(kind, id) : demoAdapter.thing(kind, id)),
  list: (id, q) => (isLive(id) ? apiAdapter.list(id, q) : demoAdapter.list(id, q)),
  act: (name, req) => (isLive(name) ? apiAdapter.act(name, req) : demoAdapter.act(name, req)),
  actNow: demoAdapter.actNow,
  // Live contracts have no first-frame copy (the client cache keeps the last answer); demo ones keep theirs.
  peek: (key: Key) => (isLive(String(key[1])) ? undefined : personal(String(key[1])) ? (() => { const v = demoAdapter.peek?.(key); return v === undefined ? v : ownProfile(v); })() : demoAdapter.peek?.(key)),
  preload: demoAdapter.preload,
  subscribe(fn) { const a = demoAdapter.subscribe(fn), b = apiAdapter.subscribe(fn); return () => { a(); b(); }; },
};

export const adapter: Adapter = logged(ALL_LIVE ? apiAdapter : LIVE_IDS.size ? routed : demoAdapter);
