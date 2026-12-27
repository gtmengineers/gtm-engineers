// Writer popup starts a job and polls it. Missing AI is reflected in job state.
export default async function (api) {
  const r = await api.call("POST", "/api/write", { headers: { origin: "http://localhost:3600" }, body: { format: "linkedin-post", source: { kind: "idea", title: "Acme Test", text: "Acme Test helps example.com teams organize their made-up records." }, account: "profile" }, expect: 200 });
  await api.call("GET", "/api/write", { query: { job: r.json.job }, expect: 200 });
  await api.call("GET", "/api/write", { query: { job: "contract-missing" }, expect: 404 });
  await api.call("POST", "/api/write", { headers: { origin: "http://localhost:3600" }, body: { format: "missing" }, expect: 400 });
  await api.call("POST", "/api/write", { headers: { origin: "http://localhost:3600" }, body: { format: "linkedin-post", source: { text: "" } }, expect: 400 });
}
