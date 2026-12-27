// A stateless MCP HTTP client; only a freshly created local read key is used, then revoked.
export default async function (api) {
  const key = await api.call("POST", "/api/outbound/apikeys", { body: { action: "create", name: `Acme MCP ${Date.now()}`, role: "read", days: 1 }, expect: 200 });
  const headers = { authorization: `Bearer ${key.json.token}`, accept: "application/json, text/event-stream" };
  const rpc = (id, method, params) => api.call("POST", "/api/mcp", { headers, body: { jsonrpc: "2.0", id, method, params }, expect: 200 });
  await rpc(1, "initialize", { protocolVersion: "2025-03-26", capabilities: {}, clientInfo: { name: "acme-contract", version: "1.0.0" } });
  await api.call("POST", "/api/mcp", { headers, body: { jsonrpc: "2.0", method: "notifications/initialized" }, expect: 202 });
  await rpc(2, "tools/list", {});
  await rpc(3, "tools/call", { name: "list_tables", arguments: {} });
  await api.call("POST", "/api/mcp", { body: { jsonrpc: "2.0", id: 4, method: "tools/list" }, expect: 401 });
  // This SDK returns empty 200 responses for GET and DELETE in stateless mode.
  await api.call("GET", "/api/mcp", { headers, expect: 200 });
  await api.call("DELETE", "/api/mcp", { headers, expect: 200 });
  await api.call("POST", "/api/outbound/apikeys", { body: { action: "revoke", id: key.json.id }, expect: 200 });
}
