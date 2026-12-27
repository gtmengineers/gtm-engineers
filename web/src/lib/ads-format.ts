// Number formats for the Ads screens, as Google Ads shows them.
export const money = (v: number, cur = "USD", dp = 2) => { try { return new Intl.NumberFormat("en-US", { style: "currency", currency: cur || "USD", maximumFractionDigits: dp, minimumFractionDigits: dp }).format(v); } catch { return `$${v.toFixed(dp)}`; } };
export const n0 = (v: number) => v.toLocaleString("en-US", { maximumFractionDigits: 0 });
export const pct = (a: number, b: number) => (b ? `${((a / b) * 100).toFixed(2)}%` : "–");
export const RANGES: [number, string][] = [[7, "7 days"], [30, "30 days"], [90, "90 days"]];
