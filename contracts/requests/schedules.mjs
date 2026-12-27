// Activity schedules: add, disable, inspect and remove a synthetic watch without running it.
export default async function (api) {
  await api.call("GET", "/api/schedules", { expect: 200 });
  const r = await api.call("POST", "/api/schedules", { body: { add: { type: "search.watch_competitor", params: { domain: "example.com", market: "United States" }, cadence: { every: "week", time: "10:30", day: 1 } } }, expect: 200 });
  await api.call("POST", "/api/schedules", { body: { key: r.json.key, enabled: false }, expect: 200 });
  await api.call("GET", "/api/schedules", { expect: 200 });
  await api.call("POST", "/api/schedules", { body: { key: r.json.key, cadence: { every: "week", time: "bad" } }, expect: 400 });
  await api.call("POST", "/api/schedules", { body: { key: r.json.key, remove: true }, expect: 200 });
  await api.call("POST", "/api/schedules", { body: { add: { type: "missing" } }, expect: 400 });
}
