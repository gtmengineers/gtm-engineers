// Settings usage, chart granularity and history CSV.
export default async function (api) {
  await api.call("GET", "/api/usage", { expect: 200 });
  for (const by of ["day", "week", "month"])
    await api.call("GET", "/api/usage/daily", { query: { by }, expect: 200 });
  await api.call("GET", "/api/usage/history", { expect: 200 });
  await api.call("GET", "/api/usage/history", { query: { before: new Date().toISOString(), csv: 1 }, expect: 200 });
}
