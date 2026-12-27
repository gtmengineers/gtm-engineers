// Live vs demo. APP_MODE=live: no demo data, no DEMO pill, no stand-ins; anything not connected says so and offers the
// connect step. APP_MODE=demo (the default locally) keeps the demo data.
// The client reads NEXT_PUBLIC_APP_MODE (inlined at build); the server also honors APP_MODE.
export type AppMode = "live" | "demo";

export function appMode(): AppMode {
  const v = (typeof window === "undefined" ? process.env.APP_MODE ?? process.env.NEXT_PUBLIC_APP_MODE : process.env.NEXT_PUBLIC_APP_MODE) ?? "demo";
  return v === "live" ? "live" : "demo";
}
export const isLive = () => appMode() === "live";
export const isDemo = () => appMode() === "demo";
/** Local testing only: LOCAL_WRITER=codex lets a live-mode copy on this computer write with Codex. Never in production. */
export const localCodex = () => typeof window === "undefined" && process.env.LOCAL_WRITER === "codex" && process.env.NODE_ENV !== "production";

/** The error a stand-in throws in live mode instead of making something up. Shown as-is, so it names no supplier. */
export class NotConnectedError extends Error {
  constructor(what = "Live data") { super(`${what} isn't connected yet.`); this.name = "NotConnectedError"; }
}

/** A prepaid wallet with us (WALLET=on, the hosted product). Off (the default, self-hosted): every run still records
 *  what it cost and team budgets still cap spending, but nothing checks a balance and there's no paying in: the screens
 *  say Spend. */
export const walletOn = () => (typeof window === "undefined" ? process.env.WALLET ?? process.env.NEXT_PUBLIC_WALLET : process.env.NEXT_PUBLIC_WALLET) === "on";
