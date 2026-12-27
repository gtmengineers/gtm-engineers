// Public API client with temporary edit/read keys created through Settings.
export default async function (api) {
  const name = `Acme API ${Date.now()}`;
  const key = await api.call("POST", "/api/outbound/apikeys", { body: { action: "create", name, role: "edit", days: 1 }, expect: 200 });
  const headers = { authorization: `Bearer ${key.json.token}` };
  const t = await api.call("POST", "/api/outbound/import", { body: { name, rows: [{ company: "Acme Test", domain: "example.com" }] }, expect: 200 });
  const id = t.json.table_id;
  await api.call("GET", "/api/v1/tables", { headers, expect: 200 });
  await api.call("GET", "/api/v1/tables", { expect: 401 });
  await api.call("POST", `/api/v1/tables/${id}/rows`, { headers, body: { rows: [{ company: "Acme Test Two", domain: "two.example.com" }] }, expect: 200 });
  await api.call("GET", `/api/v1/tables/${id}/rows`, { headers, query: { offset: 0, limit: 100 }, expect: 200 });
  await api.call("POST", `/api/v1/tables/${id}/rows`, { headers, body: { rows: [] }, expect: 400 });
  await api.call("GET", "/api/v1/tables/00000000-0000-4000-8000-000000000000/rows", { headers, expect: 404 });
  await api.call("POST", "/api/outbound/columns", { body: { table_id: id, action: "add", item: "formula", run: "none", name: "Label", text: "{{company}}" }, expect: 200 });
  const v = await api.call("GET", `/api/outbound/tables/${id}`, { expect: 200 });
  const column = v.json.columns.find(c => c.kind === "formula").key;
  await api.call("POST", `/api/v1/tables/${id}/run`, { headers, body: { column, which: "empty" }, expect: 200 });
  await api.call("POST", `/api/v1/tables/${id}/run`, { headers, body: { column: "missing" }, expect: 400 });
  await api.call("POST", "/api/outbound/apikeys", { body: { action: "revoke", id: key.json.id }, expect: 200 });
  await api.call("GET", "/api/v1/tables", { headers, expect: 401 });
  await api.call("POST", "/api/outbound/tables/manage", { body: { id, action: "trash" }, expect: 200 });
  await api.call("POST", "/api/outbound/tables/manage", { body: { id, action: "purge" }, expect: 200 });
}
