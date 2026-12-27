// Company Brand upload, private preview and public logo URL.
export default async function (api) {
  const bytes = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a9X8AAAAASUVORK5CYII=", "base64");
  const r = await api.call("POST", "/api/brand/logo", { form: { file: new Blob([bytes], { type: "image/png" }) }, expect: 503 });
  // next start uses NODE_ENV=production: storageReady rejects local writes without R2.
  const key = r.json.key ?? "brand/contract/logo-missing.png";
  await api.call("GET", "/api/brand/logo", { query: { k: key }, expect: 404 });
  await api.call("GET", "/api/brand/logo/public", { query: { k: key }, expect: 404 });
  await api.call("POST", "/api/brand/logo", { form: { file: "missing" }, expect: 400 });
  await api.call("GET", "/api/brand/logo", { query: { k: "../missing" }, expect: 404 });
  await api.call("GET", "/api/brand/logo/public", { query: { k: "../missing" }, expect: 404 });
}
