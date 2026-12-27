// Load balancer probe.
export default async function (api) {
  await api.call("GET", "/api/health", { expect: 200 });
}
