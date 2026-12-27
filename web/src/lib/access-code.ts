// The branded site-password gate. While SITE_PASSWORD is set, visitors type it once on /access; the cookie holds an
// HMAC of the password (never the password), so changing SITE_PASSWORD signs everyone out of the gate. Web Crypto only,
// so the proxy and route handlers share it.
export const ACCESS_COOKIE = "gtm_access";

export async function accessToken(pass: string): Promise<string> {
  const enc = new TextEncoder();
  const key = await crypto.subtle.importKey("raw", enc.encode(pass), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const sig = new Uint8Array(await crypto.subtle.sign("HMAC", key, enc.encode("gtm-engineers-site-access")));
  return Array.from(sig, (b) => b.toString(16).padStart(2, "0")).join("");
}

export function same(a: string, b: string) {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}
