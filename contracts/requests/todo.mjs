// Board Your turn: no API creates AI suggestion cards, so an absent card is a safe no-op.
export default async function (api) {
  await api.call("GET", "/api/todo", { expect: 200 });
  await api.call("POST", "/api/todo", { body: { id: "00000000-0000-4000-8000-000000000000", status: "dismissed" }, expect: 200 });
  await api.call("POST", "/api/todo", { body: {}, expect: 400 });
}
