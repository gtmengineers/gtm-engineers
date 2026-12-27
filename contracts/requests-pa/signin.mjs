// Sign-in and companies (step 4 part 2): every route of the group, the good path and the refusals, as the signed-in
// owner (run.mjs signs in first with SIGNIN_EMAIL), then signed out at the end.
export default async function (api) {
  const j = (body) => ({ body });
  await api.call("GET", "/api/auth/options");
  await api.call("GET", "/api/auth/companies");
  const me = await api.call("GET", "/api/account");
  const company = me.json?.current;

  // Asking for a link: bad addresses, a good one (the link comes back on screen here: no mail set up).
  for (const email of ["", "nope", "a b@c.de", "x@y", "a@.b.c", `${"a".repeat(195)}@b.cd`]) await api.call("POST", "/api/auth/email", { ...j({ email }), expect: [200, 400] });
  const asked = await api.call("POST", "/api/auth/email", j({ email: "Second.Person@Example.com", next: "//evil.com" }));
  const tok = asked.json?.link ? new URL(asked.json.link).searchParams.get("token") : "";
  await api.call("POST", "/api/auth/email", j({ email: "third@example.com", next: "/agent/search?x=1" }));

  // Looking at a link before it's spent, spending it, spending it again.
  await api.call("GET", "/api/auth/link", { query: { token: "short" } });
  await api.call("GET", "/api/auth/link", { query: { token: "x".repeat(40) } });
  await api.call("GET", "/api/auth/link", { query: { token: tok } });
  await api.call("POST", "/api/auth/link", { ...j({ token: "x".repeat(40) }), expect: 400 });
  await api.call("POST", "/api/auth/link", { ...j({}), expect: 400 });
  // Spent with no cookie sent back (a second browser): its own session, not this one.
  await api.call("POST", "/api/auth/link", { ...j({ token: tok }), headers: { cookie: "" } });
  await api.call("GET", "/api/auth/link", { query: { token: tok } });
  await api.call("POST", "/api/auth/link", { ...j({ token: tok }), headers: { cookie: "" }, expect: 400 });

  // Five links in 15 minutes, then refused.
  for (let i = 0; i < 6; i++) await api.call("POST", "/api/auth/email", { ...j({ email: "busy@example.com" }), expect: [200, 429] });

  // Companies: switch to nothing, to a company that isn't theirs, to their own.
  await api.call("POST", "/api/auth/companies", { ...j({}), expect: 400 });
  await api.call("POST", "/api/auth/companies", { ...j({ companyId: "00000000-0000-4000-8000-000000000000" }), expect: 403 });
  await api.call("POST", "/api/auth/companies", { ...j({ companyId: "not-a-uuid" }), expect: [403, 500] });
  await api.call("POST", "/api/auth/companies", j({ companyId: company }));
  await api.call("POST", "/api/account", { ...j({ workspace: "00000000-0000-4000-8000-000000000000" }), expect: 403 });
  await api.call("POST", "/api/account", j({ workspace: company }));
  await api.call("POST", "/api/account/password", { ...j({ password: "long enough" }), expect: 400 });

  // Pairing: wrong codes (each waits a second).
  await api.call("POST", "/api/auth/pair", { ...j({ code: "wrong-code-123" }), expect: 400 });
  await api.call("POST", "/api/auth/pair", { ...j({}), expect: 400 });

  // The desktop app's token and its browser hand-off.
  const t = await api.call("POST", "/api/desktop/token");
  if (t.json?.token) await api.call("GET", "/api/auth/companies", { headers: { cookie: "", authorization: `Bearer ${t.json.token}` } });
  await api.call("GET", "/api/auth/companies", { headers: { cookie: "", authorization: "Bearer short" }, expect: 401 });
  for (const next of ["", "/agent", "https://evil.com/api/abm/linkedin/start", "/api/abm/linkedin/start?x=1", "/api/connections/google-ads/start", `/api/imports/x/start?${"a".repeat(300)}`])
    await api.call("POST", "/api/desktop/handoff", { ...j({ next }), expect: [200, 400] });

  // Not signed in: every route that needs it says so.
  const out = { cookie: "" };
  for (const [m, p] of [["GET", "/api/auth/companies"], ["POST", "/api/auth/companies"], ["GET", "/api/account"], ["POST", "/api/desktop/token"], ["POST", "/api/desktop/handoff"], ["GET", "/api/v/frame.session"]])
    await api.call(m, p, { ...j(m === "POST" ? { companyId: company } : undefined), headers: out, expect: [401, 404] });

  // Sign out: the session ends; the same cookie no longer works.
  await api.call("POST", "/api/auth/signout");
  await api.call("GET", "/api/auth/companies", { expect: 401 });
  await api.call("POST", "/api/auth/signout");
}
