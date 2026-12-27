// Top-bar alerts.
export default async function (api) {
  await api.call("GET", "/api/alerts", { expect: 200 });
}
