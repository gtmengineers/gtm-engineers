// More tools: catalog, input validation, a local sample run and reopening history.
export default async function (api) {
  const r = await api.call("GET", "/api/tools", { query: { agent: "outbound", q: "company" }, expect: 200 });
  await api.call("GET", "/api/tools", { query: { runs: 1, agent: "outbound" }, expect: 200 });
  // Pick the actual catalog definition; populate exactly its required fields.
  const t = r.json.tools.find(t => t.fields?.every(f => !f.required || ["domain", "url", "q", "query"].includes(f.key)));
  if (!t) throw new Error("No company tool available in the local catalog");
  const input = Object.fromEntries(t.fields.filter(f => f.required || ["domain", "url", "website"].includes(f.key)).map(f => [f.key, ["domain", "website"].includes(f.key) ? "example.com" : f.key === "url" ? "https://example.com" : "Acme Test"]));
  const run = await api.call("POST", "/api/tools", { body: { id: t.id, input }, expect: 200 });
  if (run.json.run_id) await api.call("GET", "/api/tools", { query: { run: run.json.run_id }, expect: 200 });
  await api.call("GET", "/api/tools", { query: { tables_for: t.id }, expect: 200 });
  await api.call("POST", "/api/tools", { body: { id: "contract-missing", input: {} }, expect: 404 });
}
