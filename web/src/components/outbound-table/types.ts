import type { ReactNode } from "react";
import type { ViewSpec } from "@/components/outbound-tabletools";

export type Cell = { status: string; display: string; data: any; error: string | null; at?: string | null };
export type Column = { id: string; key: string; name: string; kind: string; config: any; run_condition: string | null; depends_on: string[] };
export type View = {
  table: { id: string; name: string; brief: any };
  columns: Column[];
  rows: { id: string; cells: Record<string, Cell>; added?: string; changed?: string; archived?: boolean }[];
  archived_rows?: number;
  total_rows: number;
  runs: { id: string; status: string; total: number; done: number }[];
  labels: Record<string, string>;
  stats: Record<string, { found: number; ran: number; by?: Record<string, number> }>;
  sent: Record<string, string>;
};
export type ReviewRow = { row_id: string; company: string; domain: string; name: string; title: string; email: string; email_status?: string; first_line: string };
export type Review = { rows: ReviewRow[]; apps: { app: string; name: string; kind?: "linkedin"; campaigns: { id: string; name: string }[]; error?: string }[]; li_rows?: (ReviewRow & { linkedin_url: string })[] };

/** Inside a play page the table brings no header or panel of its own: the play's Assistant takes asks, cell details and
 *  its report's buttons (command) arrive from there. */
export type Embed = { onAsk: (text: string) => void; onSide: (node: ReactNode | null) => void; command?: { filter?: string; review?: boolean; n: number } | null };

/** Outbound › Find uses the grid to act on companies: keep (saves to Accounts and People), skip, or add to a play. */
export type FindHooks = { decisions: Record<string, "keep" | "skip" | null>; onDecide: (ids: string[], d: "keep" | "skip" | null) => void; onPlay: (ids: string[]) => void };

/** Outbound's landing wraps a table in guidance: the four steps with the current one lit, starter asks from the ICP,
 *  and its own header. */
export type Guide = { starters: { title: string; sub: string; ask: string }[]; icpAsk: string; top?: ReactNode; tabs?: ReactNode };

export type Preset = { id: string; label: string; count?: number; spec: Partial<ViewSpec>; title?: string };
/** One table everywhere: a record page can give the table its own heading, its saved views as tabs, a link per
 *  row to the record, and extra actions for selected rows. */
export type TableShell = {
  heading?: { title: ReactNode; sub?: ReactNode; actions?: ReactNode };
  presets?: Preset[]; onSavePreset?: (name: string, spec: ViewSpec) => Promise<void>;
  recordHref?: (src: { entity_id?: string; abm_id?: string }) => string | null;
  bulk?: (rows: { id: string; cells: Record<string, Cell> }[], done: () => void) => ReactNode;
  steps?: "company" | "person" | "abm_accounts" | "abm_people";
  initialPreset?: string;
  hidden?: string[];   // columns hidden until shown from the columns menu (system and ABM fields)
  /** Rows come from the record's own page (ABM accounts: Plan your accounts): Add rows goes there, and
   *  empty rows can't be added (they would never become records). */
  addRows?: { href: string; label: string };
};
export type ColPanelSpec = null | { mode: "add"; item?: string; text?: string } | { mode: "sources" } | { mode: "providers" | "coverage" | "settings" | "edit"; key: string };
export type PipelineTableProps = { tableId: string; threadId?: string; openReview?: boolean; embed?: Embed; ask?: string; back?: [string, string]; find?: FindHooks; guide?: Guide; shell?: TableShell };
