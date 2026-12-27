// Search's live calls go through the data seam: `live("search.live.wallet", {})` answers
// { ok, status, body } like a fetch did, and rejects when the connection fails.
import { runAction } from "@/lib/data/hooks";
import type { LiveName, LiveReqs, LiveRes } from "@/contracts/search";

export const live = <N extends LiveName>(name: N, req: LiveReqs[N]): Promise<LiveRes> => runAction(name, req as never) as Promise<LiveRes>;
