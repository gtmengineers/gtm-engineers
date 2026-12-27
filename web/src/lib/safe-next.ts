// Where to go after signing in: only a path inside this app (security review). The old check passed
// "/\t/evil.com" and "/\evil.com", which browsers turn into another site. Used by the server routes and the pages.
export function safeNext(n: unknown, fallback = "/home"): string {
  if (typeof n !== "string" || !n.startsWith("/") || n.length > 300) return fallback;
  // No backslashes, control characters or whitespace anywhere: browsers strip or rewrite them.
  if (/[\\\u0000- \u007f]/.test(n)) return fallback;
  try {
    const base = "https://app.invalid";
    const u = new URL(n, base);
    return u.origin === base ? u.pathname + u.search + u.hash : fallback;
  } catch { return fallback; }
}
