// Running screen; create a local formula run to exercise Stop.
export default async function (api) {
  const t = await api.call("POST", "/api/outbound/import", { body: { name: `Acme running ${Date.now()}`, rows: [{ company: "Acme Test", domain: "example.com" }] }, expect: 200 });
  const table_id = t.json.table_id;
  await api.call("POST", "/api/outbound/columns", { body: { table_id, action: "add", item: "formula", run: "none", name: "Label", text: "{{company}}" }, expect: 200 });
  const v = await api.call("GET", `/api/outbound/tables/${table_id}`, { expect: 200 });
  const c = v.json.columns.find(c => c.kind === "formula");
  const run = await api.call("POST", "/api/outbound/runs", { body: { table_id, column_keys: [c.key] }, expect: 200 });
  const r = await api.call("GET", "/api/running", { expect: 200 });
  const item = r.json.items.find(x => x.kind === "table" && x.href.endsWith(table_id));
  // A tiny inline run may finish before Stop: the handler explicitly returns 400 then.
  await api.call("POST", "/api/running", { body: { id: item?.id ?? `table:${run.json.run_id ?? "00000000-0000-4000-8000-000000000000"}` }, expect: item ? [200, 400] : 400 });
  await api.call("POST", "/api/running", { body: {}, expect: 400 });
  await api.call("POST", "/api/outbound/tables/manage", { body: { id: table_id, action: "trash" }, expect: 200 });
  await api.call("POST", "/api/outbound/tables/manage", { body: { id: table_id, action: "purge" }, expect: 200 });
}
