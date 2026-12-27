// The one response shape every view, thing and list answers with, and the registries the areas fill.
// Phase B endpoints return exactly these types; the demo adapter (lib/data/demo) must satisfy them today.
//
//   summary     the focus-line numbers, counts, greetings and needs-you: every number on screen has one field here
//   rows        the first page only (lists: at most PAGE rows; totals come from summary)
//   nextCursor  the next page, or null
//   version     bumps when anything in this response changes ("anything new?" is a cheap version check)
//   updatedAt   ISO time of the data
//
// Areas add their contracts by augmenting the interfaces below (see contracts/search.ts), so each agent owns its file.

import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";

export const PAGE = 50;

export type Page<S, R = never> = { version: number; summary: S; rows: R[]; nextCursor: string | null; updatedAt: string };
/** The answer to "anything new?": the client sent `since=<version>` and nothing changed. The API adapter
 *  then keeps the copy it has; screens never see this shape. */
export type Same = { same: true; version: number };

/** Views and panels: `useView(id, params)` → GET /api/v/<id>?params */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type
export interface ViewContracts {}
/** Item pages (a competitor, a campaign, a journalist): `useThing(kind, id)` → GET /api/t/<kind>/<id> */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type
export interface ThingContracts {}
/** Tables: `useList(id, { cursor, filter, sort })` → GET /api/l/<id>?cursor&filter&sort (PAGE rows a page) */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type
export interface ListContracts {}
/** Anything that changes something: `useAction(name)` → POST /api/a/<name> */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type
export interface ActionContracts {}

export type ViewId = keyof ViewContracts & string;
export type ThingKind = keyof ThingContracts & string;
export type ListId = keyof ListContracts & string;
export type ActionName = keyof ActionContracts & string;

/** Params a view or list takes (kept small and serialisable: they are the cache key). */
export type Params = Record<string, string | number | boolean | undefined>;
export type ListQuery = { cursor?: string | null; filter?: string; sort?: string; params?: Params };

/** An action's request and response, plus its price when it costs (shown on the button). */
export type Action<Req, Res> = { req: Req; res: Res };
export type ActionReq<N extends ActionName> = ActionContracts[N] extends Action<infer Q, unknown> ? Q : never;
export type ActionRes<N extends ActionName> = ActionContracts[N] extends Action<unknown, infer R> ? R : never;

type SummaryOf<T> = T extends Page<infer S, unknown> ? S : never;
type Fields<T> = (keyof SummaryOf<T> & string)[];

/** The runtime list of an area's contracts: used by check:contracts, check:data and the endpoint list (E22).
 *  `summary` names every number the screens show from that response (one source per number). */
export type AreaContracts = {
  area: string;
  views?: { [K in ViewId]?: { summary: Fields<ViewContracts[K]>; note?: string; sample?: Params } };
  /** `sample` is an item id the demo answers (check:contracts calls it). */
  things?: { [K in ThingKind]?: { summary: Fields<ThingContracts[K]>; note?: string; sample?: string } };
  lists?: { [K in ListId]?: { summary: Fields<ListContracts[K]>; note?: string; sample?: Params } };
  /** `sample` is a request check:contracts may send (actions without one are only checked for a handler). */
  actions?: { [K in ActionName]?: { price?: string; note?: string; sample?: unknown } };
};

/** A table endpoint (Library items, tool results, any shared-table list): its columns and first page of rows.
 *  TCol/TRow are the kit table's plain-data types (no functions), so they travel as JSON. */
export type TableSummary = { name: string; noun: [string, string]; total: number; columns: TCol[] };
export type TablePage = Page<TableSummary, TRow>;
