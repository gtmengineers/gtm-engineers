"use client";
// Pipeline table: the grid takes the screen (fill rate and a menu per column, bulk actions, quick filters, cell values);
// the AI panel opens on the right and reports what a finished run found, with next steps. Sending is reviewed first.
// No costs or suppliers. The pieces live in components/outbound-table/, one file per job.
export { PipelineTable } from "./outbound-table/pipeline-table";
export { ImportCsv } from "./outbound-table/import-csv";
export { toast } from "./outbound-table/toasts";
export type { Embed, FindHooks, Guide, Preset, TableShell } from "./outbound-table/types";
