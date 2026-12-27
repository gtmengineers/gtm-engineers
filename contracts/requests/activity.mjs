// Activity screen, with the same agent and reason filters.
export default async function (api) {
  await api.call("GET", "/api/activity", { expect: 200 });
  await api.call("GET", "/api/activity", { query: { agent: "outbound", why: "manual" }, expect: 200 });
}
