"use client";
// A Connect button in an answer: starts that tool's own sign-in. A tool that needs a key, or one we can't match by
// name, opens Settings › Connections, where it is, with the reason said.
import { adapter } from "@/lib/data";
import { runAction } from "@/lib/data/hooks";
import { t, tx } from "@/lib/i18n";
import { connectTool } from "./all-tools";
import { toast } from "@/components/agent-ui/base/toast/toast";

const plain = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

export async function connectFromChat(name: string, openSettings: (tab: string) => void) {
  const want = plain(name);
  try {
    const rows = (await adapter.view("frame.connections")).rows;
    const row = rows.find((r) => plain(r.id) === want || plain(r.tool) === want) ?? rows.find((r) => want.length > 3 && plain(r.tool).startsWith(want));
    if (!row) {
      const all = await runAction("tools.directory", { q: name });
      const hit = all.rows.find((x) => plain(x.name) === want || plain(x.slug) === want);
      if (hit?.on) { toast(t("{name} is already connected", { name: hit.name }), { status: "success" }); return; }
      if (hit && hit.how !== "own-app") { await connectTool(hit); return; }
      openSettings("connections");
      if (!all.ready) { toast(t("Connect Composio first: click Connections in the sidebar.")); return; }
      toast(t("{name} can't be connected in the app yet", { name }), { description: t("Search All tools for one like it.") });
      return;
    }
    if (row.state === "on") { toast(t("{name} is already connected", { name: row.tool }), { status: "success" }); return; }
    const r = await runAction("frame.connectTool", { id: row.id });
    if (r.state === "link" && r.url) { window.open(r.url, "_blank", "noopener"); toast(t("Sign in to {name} in the page that opened, then come back", { name: row.tool })); return; }
    openSettings("connections");
    if (r.say) toast(tx(r.say));
  } catch (e) {
    openSettings("connections");
    toast(t("Couldn't start the sign-in"), { description: e instanceof Error ? e.message : undefined, status: "error" });
  }
}
