// Organization settings. Local mode owns the current workspace.
export default async function (api) {
  const r = await api.call("GET", "/api/org", { expect: 200 });
  await api.call("POST", "/api/org", { body: { action: "update", name: `Acme Test ${Date.now()}` }, expect: 200 });
  await api.call("GET", "/api/org", { expect: 200 });
  await api.call("POST", "/api/org", { body: { action: "unknown" }, expect: 400 });
}
