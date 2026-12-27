"use client";
import type { PipelineTableProps } from "./types";
import { usePipelineTable } from "./use-table";
import { renderTop } from "./top";
import { renderToolbar } from "./toolbar";
import { renderGrid } from "./grid";
import { renderStatusBar } from "./status-bar";
import { renderOverlays } from "./overlays";

export function PipelineTable(props: PipelineTableProps) {
  const t = usePipelineTable(props);
  const { embed, guide } = t;
  return (
    <div className={embed ? "pl-embed" : guide ? "pl-full" : "pl-full pl-page"}>
      <section className="pl-main" aria-label="Table">
        {renderTop(t)}
        {renderToolbar(t)}

        {renderGrid(t)}

        {renderStatusBar(t)}
      </section>

      {renderOverlays(t)}
    </div>
  );
}
