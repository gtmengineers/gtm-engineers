// What an area's view builder gets besides its data: how to wrap a response (the demo's version and stamp, or the
// server's area version), how to page a list, and how to say something changed (the demo's bus; on the server the
// database triggers say it, so it's a no-op there).
import type { Key } from "@/lib/data/adapter";
import type { ActionName, ActionReq, ActionRes, ListContracts, ListId, ListQuery, Params, ThingContracts, ThingKind, ViewContracts, ViewId } from "@/contracts/shape";
import type { Pager, PagerOf } from "./search";

export type Toolkit = { page: Pager; pageOf: PagerOf; changed: (...keys: Key[]) => void };

/** An area's handlers: each view, item page, list and action by contract id (the demo registers them; the server serves
 *  them from the warehouse). */
export type AreaDef = {
  views?: { [K in ViewId]?: (params: Params) => ViewContracts[K] };
  things?: { [K in ThingKind]?: (id: string) => ThingContracts[K] };
  lists?: { [K in ListId]?: (q: ListQuery) => ListContracts[K] };
  actions?: { [K in ActionName]?: (req: ActionReq<K>) => ActionRes<K> | Promise<ActionRes<K>> };
};
