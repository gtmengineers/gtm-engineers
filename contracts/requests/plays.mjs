// Request a play from the Plays screen; no external execution.
export default async function (api) {
  await api.call("GET", "/api/plays/who", { expect: 200 });
  await api.call("POST", "/api/plays/requests", { body: { agent: "outbound", text: `Find Acme Test companies for review ${Date.now()}` }, expect: 200 });
  await api.call("GET", "/api/plays/requests", { query: { agent: "outbound" }, expect: 200 });
  await api.call("POST", "/api/plays/requests", { body: "{", expect: 400 });
}
