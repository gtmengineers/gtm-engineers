// Provider default picker; reset a real catalog job to best.
export default async function (api) {
  const r = await api.call("GET", "/api/providers", { expect: 200 });
  if (r.json.jobs[0]) await api.call("POST", "/api/providers", { body: { job: r.json.jobs[0].job, provider: null, fallback: true }, expect: 200 });
  await api.call("POST", "/api/providers", { body: { job: "missing", provider: "missing" }, expect: 400 });
}
