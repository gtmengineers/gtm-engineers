// Shared document autosave: use the loaded version and exercise conflict handling.
export default async function (api) {
  for (const key of ["search", "gtm", "swipe"]) {
    const r = await api.call("GET", "/api/state", { query: { key }, expect: 200 });
    const body = { key, doc: r.json.doc ?? {}, version: r.json.version, company: r.json.company };
    await api.call("PUT", "/api/state", { body, expect: 200 });
    await api.call("PUT", "/api/state", { body, expect: 409 });
  }
  await api.call("GET", "/api/state", { query: { key: "missing" }, expect: 400 });
  await api.call("PUT", "/api/state", { body: { key: "search", doc: null }, expect: 400 });
}
