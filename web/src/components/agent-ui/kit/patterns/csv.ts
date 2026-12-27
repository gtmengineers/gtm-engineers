// Export CSV for the shared table (pattern 2): what's shown, as a real download. Demo data in Phase A.
import { cellText, type TCol, type TRow } from "../table/types";

const q = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);

export function toCsv(cols: TCol[], rows: TRow[]): string {
  return [cols.map((c) => q(c.label)).join(","), ...rows.map((r) => cols.map((c) => q(cellText(r.cells[c.id]))).join(","))].join("\n");
}

/** Downloads a file in the browser ("legal-ops-q1.csv"). */
export function downloadCsv(name: string, cols: TCol[], rows: TRow[]) {
  const blob = new Blob([toCsv(cols, rows)], { type: "text/csv;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url; a.download = `${name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "table"}.csv`;
  document.body.appendChild(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000); // ui-timer: free the download link
}
