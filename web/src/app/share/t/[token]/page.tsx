// A table shared read-only by link: its values only, up to 1,000 rows. The owner can stop the link.
// Data: GET /api/share/t/:token (Rust; Node's page read it on the server).
import { useEffect, useState } from "react";
import { notFound } from "next/navigation";

type Shared = { name: string; total: number; columns: { id: string; name: string }[]; rows: Record<string, string>[] };

export default function SharedTable({ params }: { params: { token: string } }) {
  const [t, setT] = useState<Shared | null | undefined>(undefined);
  useEffect(() => {
    fetch(`/api/share/t/${encodeURIComponent(params.token)}`)
      .then((r) => (r.ok ? (r.json() as Promise<Shared | null>) : null))
      .then(setT)
      .catch(() => setT(null));
  }, [params.token]);
  if (t === undefined) return <main style={{ padding: "24px max(16px, 3vw)", background: "var(--n50)", minHeight: "100vh" }} aria-busy="true" />;
  if (!t) notFound();
  return (
    <main className="min-h-dvh w-full bg-background-secondary-default px-4 py-6 lg:px-8">
      <div className="mx-auto flex w-full max-w-[1280px] flex-col gap-3">
        <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <h1 className="text-title-3-medium text-text-primary">{t.name}</h1>
          <span className="text-body-2-regular text-text-tertiary tabular-nums">{t.total.toLocaleString("en-US")} rows{t.total > 1000 ? " · first 1,000 shown" : ""} · read-only</span>
        </div>
        <div className="max-h-[calc(100dvh-110px)] overflow-auto rounded-2xl border border-border-button-default bg-background-primary-default shadow-xs">
          <table className="w-max min-w-full border-separate border-spacing-0 text-body-regular text-text-primary">
            <thead className="sticky top-0 bg-background-primary-default"><tr>{t.columns.map((c) => <th key={c.id} className="border-b border-border-table px-3 py-2 text-start text-body-2-medium font-normal text-text-secondary">{c.name}</th>)}</tr></thead>
            <tbody>{t.rows.map((r, i) => <tr key={i}>{t.columns.map((c) => <td key={c.id} title={r[c.id] ?? ""} className="max-w-[320px] truncate border-b border-border-table px-3 py-2">{r[c.id] ?? ""}</td>)}</tr>)}</tbody>
          </table>
        </div>
      </div>
    </main>
  );
}
