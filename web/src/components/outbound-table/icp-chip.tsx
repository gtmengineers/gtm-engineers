"use client";
// "ICP: Procurement, enterprise · change" on a list. The list's search, Fit and job titles start from it;
// "No ICP" lists run on their own filters or source.
import { useEffect, useState } from "react";
import { post } from "@/components/outbound-agent";

type D = { icp: { id: string; name: string; fields: any } | null; chosen: boolean; none: boolean; changed?: boolean; list: { id: string; name: string }[] };

export function IcpChip({ tableId }: { tableId: string }) {
  const [d, setD] = useState<D | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => { post("/api/outbound/tableops", { action: "icp", table_id: tableId }).then(({ ok, j }) => ok && setD(j)); }, [tableId]);
  if (!d || (!d.list.length && !d.icp)) return null;
  const f = d.icp?.fields ?? {};
  const hover = d.icp ? [(f.titles ?? []).slice(0, 3).join(", "), f.employees_min || f.employees_max ? `${f.employees_min ?? 1}–${f.employees_max ?? "any"}` : "", (f.countries ?? []).join(", ")].filter(Boolean).join(" · ") : "This list's filters or source decide who";
  async function pick(id: string) {
    setOpen(false);
    const { ok, j } = await post("/api/outbound/tableops", { action: "set_icp", table_id: tableId, icp_id: id });
    if (ok) setD(j);
  }
  return (
    <span className="pl-more" style={{ position: "relative" }}>
      <button className={`tag ${d.icp ? "acc" : "mute"}`} title={`${hover}${d.icp && !d.chosen ? " · your first ICP, as this list was made before ICPs per list" : ""}`} onClick={(e) => { e.stopPropagation(); setOpen(!open); }}>
        {d.icp ? `ICP: ${d.icp.name}` : "No ICP"} <span className="dim">· {d.icp ? "change" : "add one"}</span>
      </button>
      {d.changed && d.icp && <button className="tag warn" style={{ marginLeft: 6 }} title="The ICP was edited after this list was made. New searches and columns use the new version; run a column again to update its cells." onClick={(e) => { e.stopPropagation(); void pick(d.icp!.id); }}>ICP changed · use the new version</button>}
      {open && <div className="pl-menu" style={{ left: 0, minWidth: 240 }} onClick={(e) => e.stopPropagation()}>
        {d.list.map((x) => <button key={x.id} onClick={() => pick(x.id)}>{x.name}{d.icp?.id === x.id ? " ✓" : ""}</button>)}
        <button onClick={() => pick("none")}>No ICP{d.none ? " ✓" : ""}</button>
      </div>}
    </span>
  );
}
