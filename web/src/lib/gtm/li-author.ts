// Who a post goes out as on LinkedIn. Post as (Connections) is only the start for new posts: each post keeps the person
// or page it was approved for (`postAs`), so changing Post as never moves a scheduled post to someone else.
import { isLive } from "../mode";
import { whoOf } from "./schedule";
import type { Gtm, Post } from "./types";

export type LiNow = { people: { person: string; name: string; urn: string | null; status: string }[]; authors: { urn: string; name: string; page: boolean }[]; postAs: string | null };
export type Author = { urn: string; name: string };
let now: LiNow | null = null;
/** The connected people, pages and Post as, each time they're read (connections/linkedin-who.tsx). */
export const setLiNow = (li: LiNow | null) => { now = li; };

/** Who this account's new posts go out as; undefined when it can't be said here (the server saves it then). */
export function authorFor(account: string, li: LiNow | null = now): Author | undefined {
  if (!li || account === "page") return undefined;
  const me = li.people.find((x) => x.person === account);
  if (account === "profile") {
    const a = me?.status === "active" ? li.authors.find((x) => x.urn === li.postAs) : undefined;
    return a && { urn: a.urn, name: a.name };
  }
  return me?.urn ? { urn: me.urn, name: me.name } : undefined;
}
/** Approving: the post keeps who it goes out as. */
export function keepAuthor(p: Post) { if (isLive() && p.account !== "page" && !p.postAs) p.postAs = authorFor(p.account); }
/** The name a post goes out under. */
export const goesOutAs = (g: Gtm, p: Post): string => p.postedAs || (p.account !== "page" && (p.postAs?.name || (isLive() ? authorFor(p.account)?.name : ""))) || whoOf(g, p.account).name;
/** The post's own person or page isn't connected (any more): it waits for a reconnect or another choice. */
export const authorGone = (p: Post, li: LiNow | null | undefined): boolean => !!p.postAs && !!li && !li.authors.some((a) => a.urn === p.postAs!.urn);

/** The choices for one post: everyone connected, each page (live), and the page he posts himself. */
export function authorChoices(p: Post, people: { id: string; name: string }[], li: LiNow | null | undefined): { value: string; id: string; name: string; page?: boolean; gone?: boolean }[] {
  const out: { value: string; id: string; name: string; page?: boolean; gone?: boolean }[] = people.map((x) => ({ value: x.id, id: x.id, name: x.name }));
  if (!isLive()) return out;
  for (const a of li?.authors ?? []) if (a.page) out.push({ value: a.urn, id: "profile", name: a.name, page: true });
  if (authorGone(p, li)) out.push({ value: p.postAs!.urn, id: p.account, name: p.postAs!.name, gone: true });
  return out;
}
/** The one chosen now. */
export function authorValue(p: Post, li: LiNow | null | undefined): string {
  const urn = p.account === "page" ? undefined : p.postAs?.urn ?? (isLive() ? authorFor(p.account, li ?? null)?.urn : undefined);
  return urn ? li?.people.find((x) => x.urn === urn && x.status === "active")?.person ?? urn : p.account;
}
/** What a choice means: the account, and who exactly (live). */
export function authorOf(value: string, li: LiNow | null | undefined): { account: string; author?: Author } {
  const page = li?.authors.find((a) => a.urn === value);
  if (page) return { account: "profile", author: { urn: page.urn, name: page.name } };
  const me = isLive() ? li?.people.find((x) => x.person === value) : undefined;
  return { account: value, author: me?.urn ? { urn: me.urn, name: me.name } : undefined };
}
