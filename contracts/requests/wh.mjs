// Warehouse refresh settings; sources require a provider connection unavailable locally.
export default async function (api) {
  await api.call("GET", "/api/wh/schedule", { expect: 200 });
  // Pause is a local update and is idempotent even without a connection.
  await api.call("POST", "/api/wh/schedule", { body: { source: "search_console", action: "pause" }, expect: 200 });
  await api.call("POST", "/api/wh/schedule", { body: { source: "search_console", every: 17 }, expect: 400 });
  await api.call("POST", "/api/wh/schedule", { body: { source: "missing", every: 60 }, expect: 400 });
  api.note("/api/wh/schedule", "Sync now/resume requires a connected provider; would schedule outside warehouse reads.");
}
