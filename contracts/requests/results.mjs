// Results date selector; unknown ranges fall back to 90d.
export default async function (api) {
  for (const range of ["30d", "90d", "12m", "invalid"])
    await api.call("GET", "/api/results", { query: { range }, expect: 200 });
}
