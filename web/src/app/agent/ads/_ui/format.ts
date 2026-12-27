// Ads' number formats (Google's own: $1,240.00, 382, 3.10%). Pure helpers, shared by the screens and the demo data.
export const usd = (n: number, d = 2) => `$${n.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d })}`;
export const num = (n: number) => Math.round(n).toLocaleString("en-US");
export const pct = (a: number, b: number) => (b ? `${((a / b) * 100).toFixed(2)}%` : "—");
