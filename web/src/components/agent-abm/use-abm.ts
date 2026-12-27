"use client";
// ABM screens read their data here, through the kit hooks (contracts/abm.ts). Each helper returns the response's rows
// and summary; while a response is on its way (only with the real API) rows are empty and the summary undefined.
import { useView } from "@/components/agent-ui/kit";
import type { ViewContracts, ViewId } from "@/contracts/shape";
import type { Account } from "./model";

type V<K extends ViewId> = ViewContracts[K];
function use<K extends ViewId>(id: K, params?: Record<string, string | undefined>) {
  const d = useView(id, params).data as V<K> | undefined;
  return { rows: (d?.rows ?? []) as V<K>["rows"], summary: d?.summary as V<K>["summary"] | undefined };
}

export const useAccounts = () => use("abm.accounts");
export const usePeople = () => use("abm.people");
export const useWillow = () => use("abm.willow");
export const useSignals = () => use("abm.signals");
export const useStageChanges = () => use("abm.stageChanges");
export const useWork = (variant?: string) => use("abm.work", variant ? { variant } : undefined);
export const useNeeds = () => use("abm.needs");
export const usePlays = () => use("abm.plays");
export const useGroups = () => use("abm.buyingGroups");
export const useResults = () => use("abm.results");
export const useSpend = () => use("abm.spend");
export const useIcps = () => use("abm.icps");
export const useCandidates = (variant?: string) => use("abm.candidates", variant ? { variant } : undefined);
export const useAdLibrary = () => use("abm.adLibrary");
export const useOurAds = () => use("abm.ourAds");
export const useAdsByAccount = () => use("abm.adsByAccount");
export const useTailored = () => use("abm.tailored");
export const useScoring = () => use("abm.scoring");
export const useConnections = () => use("abm.connections");
export const useHome = () => use("abm.home");

const NONE: Account = { id: "", name: "", domain: "", icp: "Hospital legal teams", tier: 1, owner: "Marcus", stage: "Target", score: 0, week: 0, people: 0, engaged: 0, size: "", city: "", signals: 0, spark: [0, 0], lastTouch: "—", spend: 0 };
/** Look up an account by id (the first one when the id is unknown, as before). */
export function useAcct() {
  const { rows } = useAccounts();
  return (id: string): Account => rows.find((a) => a.id === id) ?? rows[0] ?? NONE;
}
/** The people at an account (its buying group). */
export function usePeopleAt() {
  const { rows } = usePeople();
  return (id: string) => rows.filter((p) => p.account === id);
}
