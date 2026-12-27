// Small helpers the rest of ABM shares: lookups, dates, money, and Search's store (their Claude, the offering).
import { isLive } from "../mode";
import { act, helpers } from "../store";
import { DAY } from "../abm-kit";
import type { AbmState } from "./types";

// ---- helpers -------------------------------------------------------------------------------------------------------
export const now = () => Date.now();
export const nowIso = () => new Date().toISOString();
export const find = <T extends { id: string }>(xs: T[], id: string) => xs.find((x) => x.id === id)!;
export const toast = (text: string, href?: string) => act.notify(text, href);
export const acct = (id: string) => `/outbound/accounts/${id}`;
export const claudeOn = () => helpers.state().connections.claude;
export const offering = () => helpers.state().context?.offerings?.[0] ?? (isLive() ? "" : "Contract management");   // no sample offering on live
export const accOf = (p: AbmState, id: string) => p.accounts.find((a) => a.id === id);
export const personOf = (p: AbmState, id?: string) => (id ? p.people.find((x) => x.id === id) : undefined);
export const daysAgo = (d?: string) => (d ? Math.floor((now() - new Date(d).getTime()) / DAY) : Infinity);
export const shortDate = (d?: string) => (d ? new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");
export function agoLabel(d?: string) {
  if (!d) return "";
  const hrs = Math.round((now() - new Date(d).getTime()) / 36e5);
  return hrs < 1 ? "Just now" : hrs < 24 ? `${hrs} h ago` : `${Math.round(hrs / 24)} d ago`;
}
export const money = (n: number) => (n >= 1000 ? `$${Math.round(n / 100) / 10}k`.replace(".0k", "k") : `$${n}`);
export const targets = (p: AbmState) => p.accounts.filter((a) => a.tier);
export const programOf = (p: AbmState, accountId: string) => p.programs.filter((x) => x.accountId === accountId).sort((a, b) => Number(a.state === "ended") - Number(b.state === "ended") || b.createdAt.localeCompare(a.createdAt))[0];
export const activePrograms = (p: AbmState) => p.programs.filter((x) => x.state !== "ended");
/** Committee people we may still reach (not left, not do-not-contact). */
export const reachable = (p: AbmState, accountId: string) => p.people.filter((x) => x.accountId === accountId && !x.left && !x.dnc);
