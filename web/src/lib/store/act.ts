// Every action in the step inventory, one object for the screens: `act.<name>(...)`.
import { setupActions } from "./actions-setup";
import { planActions } from "./actions-plan";
import { workspaceActions } from "./actions-workspace";
import { pageActions } from "./actions-page";
import { importActions } from "./actions-import";
import { publishActions } from "./actions-publish";
import { store } from "./state";
import { readCompetitorsLive } from "./competitor-read";

/** Stopped work: dismiss one from Work; open Add money in the agent frame (components/agent-search/add-money). */
const stopActions = {
  dismissStop(id: string) { store.set((s) => { s.stops = (s.stops ?? []).map((x) => (x.id === id ? { ...x, done: true } : x)); }); },
  addMoney() { if (typeof window !== "undefined") window.dispatchEvent(new Event("agent:add-money")); },
  readCompetitorsLive,
};

export const act = { ...setupActions, ...planActions, ...workspaceActions, ...pageActions, ...importActions, ...publishActions, ...stopActions };
