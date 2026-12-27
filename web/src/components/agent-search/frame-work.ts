// Search's Work items for the shared frame (one source for "needs you", coordinator 6 Dec): the same list Search's own
// Work panel and agent row count, read from the Search store without React, so components/agent-frame/sources.ts can
// put them in the Chief of staff's Work. Phase A: the frame still uses its fixture rows for Search until it calls this.
import { act } from "./workspace";
import { store } from "@/lib/store/state";
import { isLive } from "@/lib/mode";
import { searchWork, type WorkItem } from "./model";

export type SearchFrameRow = { id: string; group: WorkItem["group"]; title: string; sub?: string; primary?: { label: string; price?: string }; urgent?: "stopped" | "money" };

/** Search's Work as frame rows; empty until the store has loaded or before setup. */
export function searchFrameWork(me = ""): SearchFrameRow[] {
  if (!store.isLoaded() || store.get().setup !== "done") return [];
  return searchWork(store.get(), me, act, isLive()).map((w) => ({
    id: `search.${w.id}`, group: w.group, title: w.title, sub: w.sub,
    primary: w.primary ? { label: w.primary.label, price: w.primary.price } : undefined,
    urgent: w.kind === "money" ? "money" : /^Stopped/.test(w.title) ? "stopped" : undefined,
  }));
}
