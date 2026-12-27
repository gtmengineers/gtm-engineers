
import { msg } from "@/lib/i18n";
// The shared Clay-style table: one grid for Outbound lists and ABM accounts.
// Data shapes only; the grid, its side panels and the Add column catalog live beside this file.
import type { ReactNode } from "react";

/** What a cell says in words when it has no value yet (never colour alone). */
export type CellState = "finding" | "queued" | "notrun" | "none" | "error" | "hold" | "ai" | "skipped" | "risky";
export const STATE_WORDS: Record<CellState, string> = {
  finding: msg("Finding…"), queued: msg("Queued"), notrun: msg("Not run"), none: msg("Not found"), error: msg("Error"), hold: msg("On hold"), ai: msg("Waiting for your AI"), skipped: msg("Skipped"), risky: msg("Risky"),
};

export type Cell = {
  v?: string;
  state?: CellState;
  /** The tool that found it ("Blitz", "Your AI", "Typed by Sarah"). */
  by?: string;
  /** What it cost ("$0.0005"). */
  cost?: string;
  /** Why an error happened, from the tool ("BuiltWith: timeout after 30 s"). */
  error?: string;
  /** Earlier values, newest first. A cell with history shows a small changed dot. */
  history?: { v: string; at: string; by?: string }[];
  locked?: boolean;
  comments?: { who: string; text: string; at: string }[];
  /** Extra fields the tool returned; each can become its own column. */
  fields?: [string, string][];
};
export type CellIn = Cell | string | number | undefined;
export const asCell = (c: CellIn): Cell => (c === undefined ? {} : typeof c === "object" ? c : { v: String(c) });
export const cellText = (c: CellIn): string => { const x = asCell(c); return x.v ?? (x.state ? STATE_WORDS[x.state] : ""); };

export type ColKind = "text" | "number" | "date" | "url" | "checkbox" | "pick" | "person" | "file" | "email" | "phone" | "ai" | "research" | "data" | "formula" | "lookup" | "write" | "send" | "signal" | "score" | "people" | "clean";
export type TCol = {
  id: string; label: string; kind: ColKind;
  width?: number; num?: boolean; frozen?: boolean;
  /** A company or tool name: its logo in front (initials for made-up companies). */
  logo?: boolean;
  /** Shown when the table sits in a narrow panel (mark 3–4; else the first four show). */
  panel?: boolean;
  /** Where the values come from ("Waterfall · 6 tools", "Your AI", "Typed"). */
  from?: string;
  /** Price per row, shown only inside the Run button that pays it. */
  price?: string;
  /** Waterfall tools in order, with how many each found (coverage). */
  tools?: { tool: string; found: number; on?: boolean; price?: string }[];
  onlyIf?: string; when?: string; inputs?: string[];
  /** Pick-list options for a typed pick column. */
  options?: string[];
  /** Send columns: the destination and whether it's connected, coming soon or on the customer's key. */
  dest?: { name: string; state: "connected" | "soon" | "key" };
};
/** `kept`: the person's Keep / Skip on a lead (phone cards and the bulk buttons), when the table is saved. */
export type TRow = { id: string; cells: Record<string, CellIn>; archived?: boolean; kept?: "Keep" | "Skip" };
export type TView = { id: string; label: string; test?: (r: TRow) => boolean };
export type Linked = { id: string; label: string; count?: number; active?: boolean; onOpen?: () => void };

export type TableSpec = {
  /** "New row / Add 10" under the rows. Off where a blank row means nothing (pictures, pages, issues in the Library). */
  blankRows?: boolean;
  name: string;
  /** "row" / "account" / "person". */
  noun?: [string, string];
  /** The true row count (big tables show the first rows and say the real number). */
  total: number;
  columns: TCol[];
  rows: TRow[];
  views: TView[];
  /** Linked tables at the bottom (Companies · People, Accounts · Buying group). */
  linked?: Linked[];
  /** Bulk actions beside the one priced primary. */
  bulk?: { label: string; menu?: string[] }[];
  bulkPrimary?: (n: number) => { label: string; price?: string };
  /** Phone row cards and the record title. */
  title: (r: TRow) => { title: string; sub?: string };
  onRecord?: (r: TRow) => void;
  runPrices?: { empty: string; ten: string; all: string; emptyRows: number };
  /** "Running 212 cells · $3.10 so far" in the footer, with Stop. */
  running?: string;
  /** Big import in progress: [done, total]. */
  importing?: [number, number];
  /** Scheduled sources that feed this table. */
  sources?: { name: string; when: string; price?: string; on: boolean }[];
  /** Extra above the grid (a Warn, a "Find the buying group" bar). */
  above?: ReactNode;
  /** Opens with this side panel (gallery states): "catalog", "setup:<item>", "cell:<row>:<col>", "filter"… */
  initialPanel?: string;
  initialSandbox?: boolean;
  /** Extra items for the ⋯ menu. */
  menu?: { label: string; onSelect?: () => void }[];
  /** Phone row cards: true adds Keep / Skip (Outbound lead lists only); otherwise cards show labelled values. */
  phoneKeep?: boolean;
  /** Saves every change to the data side under this table's key (a list id, e.g. "outbound.leads"): "table.save". */
  saveAs?: string;
  /** Rows a page (default 50, at most 1000); pages over 60 rows are virtualised. */
  pageSize?: number;
  /** Height fits the rows (no minimum), for a table inside a scrolling view. */
  fit?: boolean;
  /** Pattern 3: "Add many" (paste, CSV, suggestions) adds rows keyed on this column, duplicates shown first. */
  addMany?: { noun: [string, string]; column: string; suggestions?: string[]; options?: ReactNode; price?: string;
    /** Saves what was added (the rows show at once; the saved list replaces them when it reloads). */ onAdd?: (items: string[]) => unknown;
    /** Saves a removal (Archive, the Delete key; Undo of an add): the key column's values. Undo of a removal calls onAdd. */ onRemove?: (items: string[]) => unknown };
};
