// Your AI apps. Grants require OAuth and cannot be created by this local script.
export default async function (api) {
  await api.call("GET", "/api/agent-access", { expect: 200 });
  await api.call("POST", "/api/agent-access", { body: {}, expect: 400 });
  await api.call("POST", "/api/agent-access", { body: { action: "disconnect", id: "00000000-0000-4000-8000-000000000000" }, expect: 404 });
}
