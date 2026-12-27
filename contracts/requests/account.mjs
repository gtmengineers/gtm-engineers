// Sidebar workspace switcher in local mode.
export default async function (api) {
  const me = await api.call("GET", "/api/account", { expect: 200 });
  await api.call("POST", "/api/account", { body: { workspace: me.json.current }, expect: 200 });
  // Local mode answers {ok:false} for an unknown workspace.
  await api.call("POST", "/api/account", { body: { workspace: "contract-missing" }, expect: 200 });
}
