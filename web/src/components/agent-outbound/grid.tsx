"use client";
import { t } from "@/lib/i18n";
// The Outbound list on the shared Clay-style table (components/agent-ui/kit/table). The list endpoint
// (outbound.leads) answers its columns (with waterfall tools and coverage), rows with cell states and scheduled
// sources; this file adds the table's UI: views, linked tables, bulk actions. Every list state (running, held, waiting for your AI, errors, not run, huge import,
// a side panel open) is a variant of the same spec.
import { Skeleton } from "@/components/agent-frame/ui";
import { Loaded, useFrame, useList } from "@/components/agent-ui/kit";
import { ClayTable, type TRow } from "@/components/agent-ui/kit/table";
import type { ObLeadsList } from "@/contracts/outbound";

/** How the demo list looks right now (each is a state in flows.md). */
export type GridMode = "normal" | "running" | "held" | "ai" | "errors" | "notrun" | "empty";

export function CompanyTile({ name, size = 24 }: { name: string; size?: number }) {
  return <span aria-hidden className="flex shrink-0 items-center justify-center rounded-md bg-background-primary-default text-caption-1-medium text-text-secondary shadow-xs ring-1 ring-inset ring-black/8" style={{ width: size, height: size, fontSize: size * 0.45 }}>{name.slice(0, 1)}</span>;
}

/** The list's full view. `panel` opens one side panel (gallery states): catalog, setup:<item>, cell:<row>:<col>… */
export function ListGrid({ mode = "normal", total = 412, label = "Legal ops Q1", panel, copy }: { full?: boolean; mode?: GridMode; total?: number; label?: string; panel?: string; copy?: boolean }) {
  return <Loaded q={useList("outbound.leads", { params: { mode, total } })} skeleton={<Skeleton rows={4} />}>{(d) => <Grid d={d} total={total} label={label} panel={panel} copy={copy} mode={mode} />}</Loaded>;
}
function Grid({ d, mode, total, label, panel, copy }: { d: ObLeadsList; mode: GridMode; total: number; label: string; panel?: string; copy?: boolean }) {
  const { openArtifact } = useFrame();
  const r = d.rows;
  const v = (row: TRow, id: string) => (typeof row.cells[id] === "object" ? (row.cells[id] as { v?: string; state?: string; by?: string }) : {});
  const big = total >= 10000;
  return (
    <ClayTable spec={{
      name: label, noun: ["row", "rows"], total, columns: d.summary.columns, rows: r,
      // A lead list: on a phone each person is a card with Keep / Skip.
      phoneKeep: true,
      // Every edit, Keep / Skip and archive is saved for the company (the demo keeps them in this tab).
      saveAs: "outbound.leads",
      views: [
        { id: "all", label: t("All rows") },
        { id: "ready", label: t("Ready to send"), test: (x) => !!v(x, "email").v && v(x, "email").state !== "risky" && v(x, "fit").v === "Keep" },
        { id: "unsure", label: t("Unsure"), test: (x) => v(x, "fit").v === "Unsure" },
        { id: "noemail", label: t("No email"), test: (x) => !v(x, "email").v },
        { id: "errors", label: t("Errors"), test: (x) => v(x, "tech").state === "error" },
        { id: "blitz", label: t("Found by Blitz"), test: (x) => v(x, "email").by === "Blitz" },
      ],
      linked: [{ id: "companies", label: t("Companies"), count: Math.round(total * 0.6), onOpen: () => openArtifact("list:carriers") }, { id: "people", label: t("People"), count: total, active: true }],
      bulk: [{ label: t("Keep") }, { label: t("Skip") }, { label: t("Send to a play") }, { label: t("Add to ABM") }, { label: t("Export") }],
      bulkPrimary: (n) => ({ label: t("Find emails for {value}", { value: n.toLocaleString("en-US") }), price: `$${(n * 0.021).toFixed(2)}` }),
      title: (x) => ({ title: String(x.cells.person ?? ""), sub: `${x.cells.title ?? ""} · ${x.cells.company ?? ""}` }),
      onRecord: () => openArtifact("record:person"),
      runPrices: { empty: big ? "$84.00" : "$1.64", ten: "$0.40", all: big ? "$496" : "$16.48", emptyRows: big ? 2100 : 41 },
      running: mode === "running" ? t("Running 212 cells · $3.10 so far") : mode === "held" ? t("212 cells on hold · add money and they run again") : undefined,
      importing: big ? [8000, 22000] : undefined,
      sources: d.summary.sources,
      initialPanel: panel, initialSandbox: copy,
    }} />
  );
}
