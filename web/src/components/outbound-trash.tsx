"use client";
// Trash: one list of everything deleted (tables, agents, recipes) with a Contents column, kept 30
// days; restore or delete for good.
import { useCallback, useEffect, useState } from "react";
import { PageHeader, Empty, SkelTable } from "@/components/ui";
import { post } from "@/components/outbound-agent";
import { Icon } from "@/components/icons";

type Gone = { id: string; kind: "table" | "agent" | "recipe"; name: string; contents: string; deleted: string };
const ICON = { table: "table", agent: "sparkles", recipe: "layers" } as const;
const ago = (d: string) => {
  const s = (Date.now() - new Date(d).getTime()) / 1000;
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))} min ago`; if (s < 86400) return `about ${Math.round(s / 3600)} hours ago`;
  return `${Math.round(s / 86400)} days ago`;
};

export function TrashPage({ embedded }: { embedded?: boolean } = {}) {
  const [items, setItems] = useState<Gone[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const load = useCallback(async () => {
    const [t, s] = await Promise.all([
      fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).catch(() => ({})),
      fetch("/api/outbound/saved", { cache: "no-store" }).then((r) => r.json()).catch(() => ({})),
    ]);
    const tables: Gone[] = (t.trash ?? []).map((x: any) => ({ id: x.id, kind: "table", name: x.name, contents: `Table · ${Number(x.row_count).toLocaleString("en-US")} rows`, deleted: x.deleted_at }));
    const saved: Gone[] = (s.items ?? []).filter((i: any) => i.deleted_at).map((i: any) => ({ id: i.id, kind: i.kind === "ai" ? "agent" : "recipe", name: i.name, contents: i.kind === "ai" ? "Agent" : "Recipe", deleted: i.deleted_at }));
    setItems([...tables, ...saved].sort((a, b) => b.deleted.localeCompare(a.deleted)));
  }, []);
  useEffect(() => { load(); }, [load]);
  async function act(g: Gone, action: "restore" | "purge") {
    setBusy(g.id);
    const { ok, j } = g.kind === "table" ? await post("/api/outbound/tables/manage", { id: g.id, action }) : await post("/api/outbound/saved", { action, id: g.id });
    setBusy(null); if (!ok) alert(j.error); load();
  }
  return (
    <div className="pgnarrow" style={{ maxWidth: 1080 }}>
      {embedded ? <div className="small dim" style={{ marginBottom: 12 }}>Kept for 30 days, then deleted for good.</div> : <PageHeader title="Trash" sub="Kept for 30 days, then deleted for good." />}
      {!items ? <SkelTable rows={4} /> : !items.length ? <Empty icon="x" title="The trash is empty" /> : (
        <div className="tcard"><table className="dt ah"><thead><tr><th>Name</th><th>Contents</th><th>Deleted</th><th /></tr></thead>
          <tbody>{items.map((g) => <tr key={g.id}>
            <td><span className="lp-name"><span className="lp-kind"><Icon name={ICON[g.kind]} size={13} /></span>{g.name}</span></td>
            <td className="sub">{g.contents}</td>
            <td className="sub" title={new Date(g.deleted).toLocaleString("en-US")}>{ago(g.deleted)}</td>
            <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
              <button className="btn small" disabled={busy === g.id} onClick={() => act(g, "restore")}><Icon name="undo" size={13} />Restore</button>{" "}
              <button className="btn small danger" disabled={busy === g.id} onClick={() => act(g, "purge")}>Delete permanently</button>
            </td>
          </tr>)}</tbody></table></div>)}
    </div>
  );
}
