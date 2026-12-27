// Settings: writer availability without an AI key.
export default async function (api) {
  await api.call("GET", "/api/ai", { expect: 200 });
}
