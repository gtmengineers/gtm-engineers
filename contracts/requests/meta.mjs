// Disconnected Meta settings: local writes only.
export default async function (api) {
  await api.call("GET", "/api/meta", { expect: 200 });
  await api.call("POST", "/api/meta", { body: { action: "disconnect" }, expect: 200 });
  await api.call("POST", "/api/meta", { body: { action: "missing" }, expect: 400 });
  api.note("/api/meta", "Connect/options/choose, ad decisions and buyer/CAPI execution call Meta; no real credentials or social publishing.");
}
