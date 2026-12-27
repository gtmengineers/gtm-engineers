// Article editor's uploaded image, a synthetic one-pixel PNG.
export default async function (api) {
  const headers = { origin: "http://localhost:3600" };
  // next start is production: putFile throws without R2, producing 500 even for a valid PNG.
  await api.call("POST", "/api/content/image", { headers, body: { data: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a9X8AAAAASUVORK5CYII=" }, expect: 500 });
  await api.call("POST", "/api/content/image", { headers, body: {}, expect: 400 });
  await api.call("POST", "/api/content/image", { body: {}, expect: 403 });
}
