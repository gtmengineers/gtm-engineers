import { t } from "@/lib/i18n";
// Helpers for the media agents' shared-pattern registrations: a shared-table spec
// from plain rows, opening a frame artifact, and starting an agent's flow from any page. Each agent registers its own
// Library items, tools and typed asks in app/agent/<agent>/_ui/patterns.ts (imported by its spec, so every page that
// reads the agent's flows also has them).
import type { Intent, TableSpec, TCol, TRow } from "@/components/agent-ui/kit";
import type { MFlow } from "./types";

export const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, num = false): TCol => ({ id, label, kind, width, num });

/** A shared-table spec from columns and plain rows (pattern 2). */
export function table(name: string, noun: [string, string], cols: TCol[], rows: Record<string, string | number>[], extra: Partial<TableSpec> = {}): TableSpec {
  const r: TRow[] = rows.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
  return { name, noun, total: r.length, columns: cols, rows: r, views: [{ id: "all", label: t("All {value1}", { value1: noun[1] }) }], title: (row) => ({ title: String(row.cells[cols[0]!.id] ?? "") }), ...extra };
}

/** Open something in the frame's right panel (an artifact, the Library, a tool) from anywhere. */
export const goTo = (artifact: string) => () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: artifact }));

/** Start an agent's flow: in this chat when we're on its page, else on its page (?run=<flow>). */
export const runFlow = (agent: string, local: string) => () => {
  if (window.location.pathname.replace(/\/$/, "") === `/agent/${agent}`) window.dispatchEvent(new CustomEvent("media:flow", { detail: local }));
  else window.location.assign(`/agent/${agent}?run=${encodeURIComponent(local)}`);
};

/** One typed ask per flow (pattern 8): the flow's name and its own words. */
export const flowIntents = (agent: string, agentName: string, flows: MFlow[], extra: Record<string, string[]> = {}): Intent[] =>
  flows.map((f) => ({ id: `flow:${agent}.${f.id}`, label: f.name, agent, sub: agentName, phrases: [f.name, f.ask, ...(extra[f.id] ?? [])], go: runFlow(agent, f.id) }));
