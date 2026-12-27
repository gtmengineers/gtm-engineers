// PR screens: settings, story ideas, local outreach drafts and review. Never send mail.
export default async function (api) {
  const stamp = Date.now();
  const absent = "contract-missing"; // PR ids are text, not UUIDs.
  const get = (path, query, expect = 200) => api.call("GET", `/api/pr/${path}`, { query, expect });
  const post = (path, body, expect = 200) => api.call("POST", `/api/pr/${path}`, { body, expect });

  // Spokesperson settings and press desk availability.
  await get("settings");
  await post("settings", { spokesperson: { name: "Acme Test", title: "Founder", email: "press@example.com", bio: "A made-up spokesperson for synthetic contract tests." }, topics: ["record organization"], dailyCap: 5, pitchCap: 10, followUpDays: 4, minFit: 55, category: "record organization" });
  await post("settings", { dailyCap: 17 }, 400);
  await get("desk");
  api.note("/api/pr/desk", "POST provisions an external mail-service pod/inbox; no provider calls are made.");
  api.note("/api/pr/inbox/webhook", "Requires the mail provider's HMAC signature; never forge inbound mail.");
  api.note("/api/pr/requests/[id]/send", "Approves and sends real email; request fixtures require provider-signed inbound mail.");

  // Story idea selected in More tools, then dismiss and restore it.
  await get("angles");
  const angle = await post("angles", { action: "add", title: "Acme Test organizes synthetic company records", url: `https://example.com/news/acme-${stamp}`, outlet: "Acme Test News", by: "Acme Test" });
  await post("angles", { action: "add", title: "", url: "bad" }, 503); // addAngle throws an ordinary Error, mapped to 503 by handle.
  await post(`angles/${angle.json.id}`, {});
  await post(`angles/${angle.json.id}`, { undo: true });
  // Dismiss is an idempotent update, so an unknown text id is a 200 no-op.
  await post(`angles/${absent}`, {});

  // PR data bypasses PROVIDER_MODE and calls treg directly (including a CLI-token fallback).
  api.note("/api/pr/journalists", "POST search calls treg directly even in mock mode; only validation is called.");
  await post("journalists", { topic: "" }, 400);
  await get("journalists", { q: "Acme" });
  // No manual journalist creation API; safe not-found calls cannot reach the data provider.
  await get(`journalists/${absent}`, undefined, 404);
  await post(`journalists/${absent}`, { notes: "Synthetic review only" }, 404);
  await post(`journalists/${absent}/email`, {}, 404);
  const list = await post("lists", { action: "add", name: `Acme Test ${stamp}`, ids: [] });
  await get("lists");
  await post("lists", { action: "notes", listId: list.json.listId, notes: "Local synthetic outreach planning only." });
  await post("lists", { action: "add", listId: absent, ids: [] }, 404);
  await get("dont-pitch");
  await post("dont-pitch", { add: `blocked-${stamp}@example.com` });
  await post("dont-pitch", { add: "bad address" }, 400);

  // Draft campaigns need journalists; the disconnected gateway cannot supply contacts.
  await get("pitches", { kind: "journalists" });
  await post("pitches", { angleId: angle.json.id, kind: "expert", ids: [], title: `Acme Test ${stamp}` }, 400);
  await get(`pitches/${absent}`, undefined, 404);
  await post(`pitches/${absent}`, { action: "edit", title: "Acme Test" }, 404);
  await post(`pitches/${absent}`, { action: "missing" }, 400);
  api.note("/api/pr/pitches/[id]", "Send and followupSend deliver real email; only draft editing/validation is exercised.");

  // Podcast and guest-post searches may return no fixtures without a data gateway.
  for (const route of ["podcasts", "guest-posts"]) {
    api.note(`/api/pr/${route}`, "POST search bypasses mock mode and calls treg, possibly using the local CLI login.");
    await get(route);
    await post(route, { topic: "" }, 400);
    await post(`${route}/${absent}`, route === "podcasts" ? { action: "host", name: "Acme Test", domain: "example.com" } : { action: "editor", name: "Acme Test" }, 404);
    await post(`${route}/${absent}`, { action: "missing" }, 400);
  }

  // Listings drafts and manually entered coverage are local writes (no link fetch in addCoverage).
  await get("listings");
  await post("listings", { action: "askEdit", text: "Please review Acme Test's synthetic workspace." });
  await post("listings", { action: "listState", id: absent, state: "invalid" }, 400);
  await get("coverage");
  await post("coverage", { action: "add", url: `https://example.com/coverage/acme-${stamp}`, title: "Acme Test records coverage" });
  await post("coverage", { action: "add", url: "bad" }, 400);
  await get("overview");

  // Inbound request ids cannot be made through a screen/API without signed provider mail.
  for (const view of ["fit", "open", "hidden", "sent", "skipped"]) await get("requests", { view });
  await post(`requests/${absent}/draft`, {}, 404);
  await post(`requests/${absent}/skip`, {}, 404);
  await post(`requests/${absent}/skip`, "{", 400);

  // Cleanup where an API supports removal; draft/story/list APIs have no DELETE method.
  await post("dont-pitch", { remove: `blocked-${stamp}@example.com` });
  await post(`angles/${angle.json.id}`, {});
  await api.call("DELETE", `/api/pr/journalists/${absent}`, { expect: 404 });
}
