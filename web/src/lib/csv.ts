/** Download rows as a CSV file (keyword lists, a competitor's keywords). */
export function downloadCsv(name: string, header: string[], rows: (string | number | null | undefined)[][]) {
  const cell = (v: string | number | null | undefined) => { const t = v == null ? "" : String(v); return /[",\n]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t; };
  const csv = [header, ...rows].map((r) => r.map(cell).join(",")).join("\n");
  const u = URL.createObjectURL(new Blob([csv], { type: "text/csv" })); const a = document.createElement("a"); a.href = u; a.download = `${name}.csv`; a.click(); URL.revokeObjectURL(u);
}

/** Parse CSV text (RFC 4180: quoted fields, doubled quotes, commas and newlines inside quotes). */
export function parseCsv(text: string): string[][] {
  const out: string[][] = []; let row: string[] = []; let cell = ""; let q = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (q) { if (ch === '"' && text[i + 1] === '"') { cell += '"'; i++; } else if (ch === '"') q = false; else cell += ch; continue; }
    if (ch === '"') q = true;
    else if (ch === ",") { row.push(cell); cell = ""; }
    else if (ch === "\n" || ch === "\r") { if (ch === "\r" && text[i + 1] === "\n") i++; row.push(cell); out.push(row); row = []; cell = ""; }
    else cell += ch;
  }
  if (cell || row.length) { row.push(cell); out.push(row); }
  return out;
}

/** Download rows as an Excel file. The library loads only when someone downloads. */
export async function downloadXlsx(name: string, header: string[], rows: (string | number | null | undefined)[][]) {
  const { default: writeXlsxFile } = await import("write-excel-file/browser");
  const cell = (v: string | number | null | undefined, bold = false) => (v === null || v === undefined || v === "" ? null : { value: typeof v === "number" ? v : String(v), ...(bold ? { fontWeight: "bold" as const } : {}) });
  await (writeXlsxFile as any)([header.map((h) => cell(h, true)), ...rows.map((r) => r.map((v) => cell(v)))]).toFile(`${name.replace(/[\\/:*?"<>|]+/g, " ").trim() || "table"}.xlsx`);
}

/** A CSV or Excel file as rows of text (the first sheet for Excel). */
export async function readSpreadsheet(f: File): Promise<string[][]> {
  if (/\.xlsx$/i.test(f.name) || f.type.includes("spreadsheetml")) {
    const { readSheet } = await import("read-excel-file/browser");
    const data = await readSheet(f);
    return data.map((r: any[]) => r.map((v) => (v === null || v === undefined ? "" : v instanceof Date ? v.toISOString().slice(0, 10) : String(v))));
  }
  return parseCsv(await f.text());
}
