// The visitor's IP for rate limits (security review). Never a header the visitor can set themselves:
//   TRUST_PROXY=fly         Fly's own fly-client-ip
//   TRUST_PROXY=cloudflare  Cloudflare's cf-connecting-ip (only when every request comes through Cloudflare)
//   TRUST_PROXY=<n>         the n-th X-Forwarded-For entry from the right (1 = added by the nearest proxy)
//   unset                   the last X-Forwarded-For entry: the one the host's own proxy added (Railway, Render, Caddy …)
export function clientIp(req: Request | Headers): string {
  const h = req instanceof Headers ? req : req.headers, trust = (process.env.TRUST_PROXY ?? (process.env.FLY_APP_NAME ? "fly" : "")).trim().toLowerCase();
  if (trust === "fly") return (h.get("fly-client-ip") ?? "unknown").trim();
  if (trust === "cloudflare") return (h.get("cf-connecting-ip") ?? "unknown").trim();
  const hops = (h.get("x-forwarded-for") ?? "").split(",").map((x) => x.trim()).filter(Boolean);
  const n = /^\d+$/.test(trust) ? Math.max(1, Number(trust)) : 1;
  return hops[hops.length - n] ?? hops[0] ?? h.get("x-real-ip")?.trim() ?? "unknown";
}
