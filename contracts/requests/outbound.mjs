// Outbound screens: settings and reusable assets, an imported table, table tools, then cleanup.
export default async function (api) {
  const stamp = Date.now();
  const absent = "00000000-0000-4000-8000-000000000000";
  const get = (route, query, expect = 200) => api.call("GET", `/api/outbound/${route}`, { query, expect });
  const post = (route, body, expect = 200) => api.call("POST", `/api/outbound/${route}`, { body, expect });

  // Set up the ICP just as the setup form does.
  await get("setup");
  await post("setup", { action: "icp", icp: { industries: ["Software"], countries: ["United States"], titles: ["Founder"], employees_min: 11, employees_max: 50 } });
  await post("setup", { action: "missing" }, 400);
  const icp = await post("icps", { action: "save", icp: { name: `Acme Test ${stamp}`, fields: { industries: ["Software"], countries: ["United States"], titles: ["Founder"] } } });
  await get("icps", { icp: icp.json.id });
  await post("icps", { action: "save", icp: { name: "", fields: {} } }, 400);
  const ctx = await post("contexts", { action: "save", context: { title: `Acme Test ${stamp}`, body: "Acme Test offers synthetic company record organization.", source: "manual" } });
  await get("contexts");
  await post("contexts", { action: "save", context: {} }, 400);
  const offer = await post("offer", { action: "save_offer", offer: { type: "front_end", promise: "Organize your test company records", icp_id: icp.json.id } });
  const proof = await post("offer", { action: "save_proof", proof: { client: "Acme Test", kind: "Software company", result: "organized synthetic records", ok_to_name: true } });
  await get("offer");
  await post("offer", { action: "save_offer", offer: {} }, 400);
  await get("apikeys");
  const key = await post("apikeys", { action: "create", name: `Acme Test ${stamp}`, role: "read", days: 1 });
  await post("apikeys", { action: "create", name: "" }, 400);

  // Build and import: independent tables created by the screen's two entry points.
  const blank = await post("tables", {});
  const draft = await post("tables", { draft: true });
  const t = await post("import", { name: `Acme Test ${stamp}`, rows: [{ company: "Acme Test", domain: "example.com", email: "test@example.com" }, { company: "Acme Test Two", domain: "two.example.com", email: "two@example.com" }] });
  const table_id = t.json.table_id;
  await post("import", { rows: [] }, 400);
  await get("tables");
  const view = await get(`tables/${table_id}`, { offset: 0, limit: 200, filters: "[]", q: "" });
  const row_id = view.json.rows[0].id;
  await get(`agent/${draft.json.thread_id}`);
  await post(`agent/${draft.json.thread_id}`, {}, 400);
  // WRITER=mock returns the scripted setup conversation.
  await post(`agent/${draft.json.thread_id}`, { text: "Summarize Acme Test records" }, 200);

  // Columns, edits, local formula execution and cancellation.
  await get("columns", { table_id });
  await get("columns", { table_id: absent }, 400);
  const col = await post("columns", { table_id, action: "add_manual", name: "Review notes", type: "text" });
  const formula = await post("columns", { table_id, action: "add", item: "formula", text: "{{company}}", name: "Company label", run: "none" });
  await post("columns", { table_id, action: "missing" }, 400);
  await post("tableops", { table_id, action: "set_cell", row_id, col: col.json.key, value: "Synthetic contract record" });
  await post("runs", { table_id, column_keys: [formula.json.key], only_missing: true });
  await api.call("DELETE", "/api/outbound/runs", { body: { table_id }, expect: 200 });
  await post("runs", { table_id: absent, column_keys: ["missing"] }, 400);
  await api.call("DELETE", "/api/outbound/runs", { body: { table_id: absent }, expect: 400 });
  await get(`plays/x/trace`, { table_id, row_id });
  // Retry requires an actual error cell: a deterministic invalid formula creates one locally.
  const broken = await post("columns", { table_id, action: "add", item: "formula", text: "contractMissingFunction()", name: "Broken test formula", run: "none" });
  await post("runs", { table_id, column_keys: [broken.json.key] });
  for (let i = 0; i < 20; i++) {
    const v = await get(`tables/${table_id}`);
    if (v.json.rows.some(r => r.cells[broken.json.key]?.status === "error")) break;
  }
  await post("actions", { table_id, action: "retry_errors", label: "Retry errors" });
  await post("actions", { table_id, action: "missing" }, 400);
  await get("enrich");
  await post("enrich", { table_id, row_ids: [row_id], action: "suggest" });
  await post("enrich", { table_id: absent, row_ids: [], kinds: ["email"] }, 400);
  await get("listscore", { table_id });
  await get("listscore", { table_id: absent }, 400);
  await post("listscore", { table_id, fix: "add_fit" });
  await post("listscore", { table_id, fix: "missing" }, 400);

  // Saved views, comments, templates, and reusable AI prompts; none publish externally.
  await get("tableops", { table_id });
  await get("tableops", { table_id: absent }, 400);
  const savedView = await post("tableops", { table_id, action: "view", name: `Acme view ${stamp}`, spec: { filters: [], hidden: [], sorts: [] } });
  await post("tableops", { table_id, action: "comment", row_id, body: "Please review this synthetic company." });
  await get("tableops", { table_id, comments: row_id });
  await post("tableops", { table_id, action: "missing" }, 400);
  const template = await post("tableops", { table_id, action: "template", name: `Acme template ${stamp}` });
  await get("templates");
  const copied = await post("templates", { id: template.json.id });
  await post("templates", { id: absent }, 400);
  await get("saved");
  const saved = await post("saved", { action: "save_ai", name: `Acme summary ${stamp}`, prompt: "Summarize {{company}} without inventing facts.", outputs: [{ name: "summary", type: "text" }], web: false });
  await post("saved", { action: "save_ai", name: "" }, 400);
  await post("segments", { table_id, action: "save", segments: [{ name: "Acme Test", filters: [{ col: "company", op: "contains", value: "Acme" }] }] });
  await post("segments", { table_id: absent, action: "save", segments: [] }, 400);
  const src = await get("sources", { table_id });
  await get("sources", { table_id: absent }, 400);
  await post("sources", { table_id, action: "dedupe_key", key: "domain" });
  await post("sources", { table_id, action: "missing" }, 400);
  // Table webhook is a local API using the key returned by the screen, no provider signature.
  const hook = `hooks/table/${src.json.key}`;
  await post(hook, { rows: [{ company: "Acme Hook Test", domain: "hook.example.com" }] });
  await get(hook, { offset: 0, limit: 100 });
  await post(hook, [], 400);
  await get("hooks/table/contract-missing", undefined, 404);

  // File cells: production-mode OSS disables local storage without R2.
  const file = await post("columns", { table_id, action: "add_manual", name: "Document", type: "file" });
  await api.call("POST", "/api/outbound/cellfile", { form: { table_id, row_id, col: file.json.key, file: new Blob(["%PDF-1.4\n% synthetic test"], { type: "application/pdf" }) }, expect: 400 });
  await api.call("POST", "/api/outbound/cellfile", { form: {}, expect: 400 });
  await get("cellfile", { k: "../missing" }, 404);

  // Records and audiences; customer imports create local records.
  await post("setup", { action: "customers", rows: [{ company: "Acme Test", domain: "example.com" }] });
  const audience = await post("audiences", { kind: "company", name: `Acme segment ${stamp}`, filters: [] });
  const records = await get("audiences", { kind: "company", filters: JSON.stringify([{ field: "domain", op: "is", value: "example.com" }]) });
  if (records.json.rows[0]) await get(`records/${records.json.rows[0].id}`);
  await post("audiences", { kind: "company", name: "" }, 400);
  await get("recordtable", { kind: "company" });
  await get("recordtable", { kind: "person" });
  // Records have no direct creation endpoint returning an id; use the record-table entity id if available.
  await get(`records/${absent}`, undefined, 404);

  // Read the review/inbox/results panels. Never start campaigns or send mail.
  for (const route of ["review", "inbox", "results", "summary", "cards", "sender", "sending", "ownkeys"]) await get(route);
  const waterfall = await get("waterfall");
  await post("review", { action: "skip", row_id, reason: "Synthetic test" });
  await post("review", { action: "unskip", row_id });
  await post("review", { action: "skip", row_id: absent }, 400);
  await post("inbox", { action: "snooze", id: absent, until: null });
  await post("inbox", { action: "missing" }, 400);
  const bookings = await get("bookings");
  // Booking hooks have no provider signature and only write local rows; use this workspace's generated URL.
  const bookingHook = new URL(bookings.json.hook).pathname;
  const event = { event: "invitee.created", payload: { uri: `contract-${stamp}`, email: `hook-${stamp}@example.com`, name: "Acme Hook Test", scheduled_event: { start_time: new Date(Date.now() + 86400000).toISOString() } } };
  await api.call("POST", bookingHook, { body: event, expect: 200 });
  await api.call("POST", bookingHook, { body: {}, expect: 400 });
  await api.call("POST", bookingHook, { body: { ...event, event: "invitee.canceled" }, expect: 200 });
  await post("hooks/booking/contract-missing", {}, 404);
  const booking = await post("bookings", { action: "add", email: `acme-${stamp}@example.com`, name: "Acme Test", starts_at: new Date(Date.now() + 86400000).toISOString() });
  await post("bookings", { action: "show", id: booking.json.id, showed: true });
  await post("bookings", { action: "missing" }, 400);
  await post("cards", { action: "thresholds", thresholds: {} });
  await post("cards", { action: "missing", id: absent }, 400);
  await post("sending", { action: "plan", input: { perDay: 200, mix: "google", reserve: false, prewarmed: true } });
  await post("sending", { action: "missing" }, 400);
  await post("sender", { action: "disconnect", app: "instantly" });
  // Mock sender accepts an empty key without leaving this machine.
  await post("sender", { api_key: "" });

  await post("ownkeys", { action: "remove", app: "heyreach" });
  await post("ownkeys", { action: "missing" }, 400);
  await post("waterfall", { prefs: {} });
  await post("waterfall", { prefs: { mode: "custom", finders: waterfall.json.finders.map(f => ({ key: f.key, on: false })) } }, 400);
  await get("send", { table_id });
  api.note("/api/outbound/send", "POST sends to Composio/Instantly/Smartlead or LinkedIn tools; GET recorded while disconnected.");
  api.note("/api/outbound/inbox", "Send action delivers a real email reply; only local snooze and validation recorded.");

  // Finder previews use mock data. Empty inputs exercise the form's validation.
  await post("search", { action: "count", filters: { kind: "companies", keywords: ["Acme Test"], countries: ["United States"] }, quick: true });
  await post("search", { action: "count", filters: {} }, 400);
  const find = await post("find", { text: "Acme Test, example.com", personas: ["Founder"], save: false });
  await get("find", { table: find.json.table_id ?? table_id });
  await get("find", undefined, 400);
  await post("find", { text: "" }, 400);
  await get("find-accounts");
  await post("find-accounts", { action: "decide", table_id, rows: [], decision: "keep" });
  await post("find-accounts", { action: "decide", table_id: absent, rows: [] }, 400);
  await get("plan");
  // Planning needs the missing AI key; the handler maps WriterNotConnected to 400.
  await post("plan", { action: "create", offer: "Organize Acme Test records", icp_id: icp.json.id, table_id }, 400);
  await post("plan", { action: "missing" }, 400);
  // More needs a completed search/plan segment; none can be generated without the AI.
  await get("more", { ref: `table:${table_id}` });
  await post("more", { ref: `table:${table_id}` }, 400);

  // Play canvas: create from a template, read, pause, validate, and delete at the end.
  const play = await post("plays", { template: "websites" });
  const play_id = play.json.play_id;
  await get("plays");
  const playView = await get(`plays/${play_id}`);
  await post(`plays/${play_id}`, { action: "pause" });
  await post(`plays/${play_id}`, { action: "missing" }, 400);
  await get(`plays/${absent}`, undefined, 404);
  await post(`plays/${absent}`, { action: "pause" }, 404);
  // The play webhook is safe while paused; records cannot start a sending workflow.
  if (playView.json.webhook_url) await api.call("POST", new URL(playView.json.webhook_url).pathname, { body: { company: "Acme Test", domain: "example.com" }, expect: 409 });
  await post("hooks/contract-missing", {}, 404);
  api.note("/api/outbound/hooks/sender/[token]", "Provider webhook needs sender credentials/shared secret; never connect Instantly or forge provider events.");

  // Destructive actions only touch this script's fixtures.
  await post("bookings", { action: "cancel", id: booking.json.id });
  await post("contexts", { action: "delete", id: ctx.json.id });
  await post("offer", { action: "delete_offer", id: offer.json.offer.id });
  await post("offer", { action: "delete_proof", id: proof.json.proof.id });
  await post("saved", { action: "delete", id: saved.json.id });
  await post("saved", { action: "purge", id: saved.json.id });
  await post("templates", { action: "delete", id: template.json.id });
  await post("apikeys", { action: "revoke", id: key.json.id });
  await api.call("DELETE", "/api/outbound/columns", { body: { table_id, key: col.json.key }, expect: 200 });
  // Delete is idempotent: even a missing column returns 200.
  await api.call("DELETE", "/api/outbound/columns", { body: { table_id, key: "missing" }, expect: 200 });
  await api.call("DELETE", "/api/outbound/rows", { body: { table_id, row_ids: [row_id] }, expect: 200 });
  await api.call("DELETE", "/api/outbound/rows", { body: { table_id: absent, row_ids: [absent] }, expect: 400 });
  await api.call("DELETE", `/api/outbound/plays/${play_id}`, { expect: 200 });
  await api.call("DELETE", `/api/outbound/plays/${absent}`, { expect: 404 });
  await post("tables/manage", { id: table_id, action: "rename", name: "" }, 400);
  await post("tables/manage", { id: table_id, action: "rename", name: `Acme Test updated ${stamp}` });
  for (const id of new Set([table_id, blank.json.table_id, draft.json.table_id, copied.json.table_id])) {
    if (!id) continue;
    await post("tables/manage", { id, action: "trash" });
    await post("tables/manage", { id, action: "purge" });
  }
}
