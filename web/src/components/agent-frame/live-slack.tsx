"use client";
import { t, tx } from "@/lib/i18n";
// Chat with your agents in Slack, on Connections for a real company: Add to Slack (owners and admins),
// which agent answers in each channel, Link my Slack (a code to DM the app, as Rakazo does), Disconnect.
import { useCallback, useEffect, useState } from "react";
import { Done, Group, Primary, Row, ToolLogo, Warn } from "./ui";
import { useFrame } from "@/components/agent-ui/kit";
import { usePublicOrigin } from "@/lib/public-origin";
import { Needs247, useDesktop } from "./always-on";

type View = { ready: boolean; connected: false; admin: boolean } | { ready: true; connected: true; admin: boolean; team: string; by: string | null; channels: { channel_id: string; name: string; agent: string }[]; linked: number; me: boolean; agents: Record<string, string>; post: { id: string; name: string } | null; postable: { id: string; name: string }[] };
async function post(body: object) {
  const r = await fetch("/api/slack", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {};
  if (!r?.ok) throw new Error(j.error ?? t("That didn't work · try again"));
  return j;
}

export function SlackChat() {
  const [v, setV] = useState<View | null>(null); const [err, setErr] = useState(""); const [code, setCode] = useState("");
  const [sure, setSure] = useState(false);
  const load = useCallback(() => fetch("/api/slack", { cache: "no-store" }).then((r) => r.json()).then(setV).catch(() => {}), []);
  useEffect(() => { void load(); const sp = new URLSearchParams(location.search); if (sp.get("slack_error")) setErr(sp.get("slack_error")!); if (sp.get("slack") === "cancelled") setErr(t("You didn't finish adding the app in Slack.")); }, [load]);
  const act = async (body: object) => { setErr(""); try { const j = await post(body); await load(); return j; } catch (e) { setErr((e as Error).message); return null; } };
  if (!v) return null;
  return (
    <Group title={t("Chat in Slack")}>
      {err && <Warn>{tx(err)}</Warn>}
      {!v.connected ? (
        v.ready ? (
        <Row label={<span className="flex items-center gap-2"><ToolLogo name="Slack" size={20} />Slack</span>} sub={t("Ask any agent in a DM or with an @mention; approve its work with a click")}>
          {v.admin && <Primary label={t("Add to Slack")} onClick={async () => { const j = await act({ action: "install" }); if (j?.url) location.assign(j.url); }} />}
        </Row>
      ) : <OwnSlackApp admin={v.admin} save={(b) => act({ action: "save_app", ...b })} />
      ) : (
        <>
          <Row label={<span className="flex items-center gap-2"><ToolLogo name="Slack" size={20} />{t("Slack · {value1}", { value1: v.team })}</span>} sub={t("{value1} {value2} linked{value3} · “@GTM Engineers search: what fell this week?”", { value1: v.linked, value2: v.linked === 1 ? "person" : "people", value3: v.by ? t(" · added by {name}", { name: v.by }) : "" })}>
            {v.admin && (sure
              ? <span className="flex gap-1"><Primary label={t("Disconnect Slack")} variant="danger" onClick={() => { setSure(false); void act({ action: "disconnect" }); }} /><Primary label={t("Keep")} variant="ghost" onClick={() => setSure(false)} /></span>
              : <Primary label={t("Disconnect")} variant="ghost" onClick={() => setSure(true)} />)}
          </Row>
          <Row label={v.me ? t("Your Slack is linked") : t("Link my Slack")} sub={v.me ? t("The agents know it's you") : code ? t("Send the app this in a DM: link {code} (10 minutes)", { code }) : t("Done for you if your Slack email matches; otherwise get a code")}>
            {!v.me && <Primary label={code ? t("New code") : t("Get a code")} variant="secondary" onClick={async () => { const j = await act({ action: "link" }); if (j?.code) setCode(j.code); }} />}
          </Row>
          <Row label={t("Post to")} sub={t("The morning brief, the weekly review and Work items for no one in particular. Items for a person go to their DM.")}>
            <select aria-label={t("Post to")} disabled={!v.admin} value={v.post?.id ?? ""} onChange={(e) => void act({ action: "post_channel", channel: e.target.value || null })}
              className="h-9 rounded-lg bg-background-secondary-default px-2 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default">
              <option value="">{t("Nowhere")}</option>
              {v.post && !v.postable.some((c) => c.id === v.post!.id) && <option value={v.post.id}>#{v.post.name}</option>}
              {v.postable.map((c) => <option key={c.id} value={c.id}>#{c.name}</option>)}
            </select>
          </Row>
          {v.channels.map((c) => (
            <Row key={c.channel_id} label={c.name ? `#${c.name}` : t("A channel")} sub={t("Answers @mentions there unless someone names another agent")}>
              <select aria-label={t("Agent in this channel")} disabled={!v.admin} value={c.agent} onChange={(e) => void act({ action: "channel", channel: c.channel_id, agent: e.target.value })}
                className="h-9 rounded-lg bg-background-secondary-default px-2 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default">
                {Object.entries(v.agents).map(([k, n]) => <option key={k} value={k}>{n}</option>)}
              </select>
            </Row>
          ))}
          {!v.channels.length && <Done>{t("Invite the app to a channel (/invite @GTM Engineers) and mention it; the channel shows here so you can pick its agent.")}</Done>}
        </>
      )}
    </Group>
  );
}

// Your own Slack app: made in one click from our manifest with this server's address filled in, then its
// three codes pasted here. Slack has to reach the server, so on a laptop-only copy it points to Always on first (on the
// desktop app, to a call where we set it up).
function manifestFor(origin: string) {
  return { display_information: { name: "GTM Engineers", description: t("Your go-to-market agents in Slack"), background_color: "#0b1f4b" },
    features: { bot_user: { display_name: "GTM Engineers", always_online: true }, app_home: { messages_tab_enabled: true, messages_tab_read_only_enabled: false } },
    oauth_config: { redirect_urls: [`${origin}/api/slack/oauth`], scopes: { bot: ["app_mentions:read", "chat:write", "chat:write.customize", "im:history", "im:read", "im:write", "users:read", "users:read.email", "channels:read", "groups:read"] } },
    settings: { event_subscriptions: { request_url: `${origin}/api/slack/events`, bot_events: ["app_mention", "message.im", "app_uninstalled", "tokens_revoked"] }, interactivity: { is_enabled: true, request_url: `${origin}/api/slack/interact` }, org_deploy_enabled: false, socket_mode_enabled: false, token_rotation_enabled: false } };
}
const field = "h-9 min-w-0 flex-1 basis-40 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default placeholder:text-text-tertiary";
function OwnSlackApp({ admin, save }: { admin: boolean; save: (b: { clientId: string; clientSecret: string; signingSecret: string }) => Promise<unknown> }) {
  const [f, setF] = useState({ clientId: "", clientSecret: "", signingSecret: "" });
  const { openSettings } = useFrame();
  const origin = usePublicOrigin();
  const reachable = /^https:\/\//.test(origin) && !/localhost|127\.0\.0\.1/.test(origin);
  const { desktop } = useDesktop();
  const label = <span className="flex items-center gap-2"><ToolLogo name="Slack" size={20} />Slack</span>;
  if (!admin) return <Row label={label} sub={t("An owner or admin adds your Slack app here")} />;
  // The desktop app: Slack has to reach this laptop, so we set it up on a call, never a tunnel to build.
  if (!reachable && desktop) return <Needs247 />;
  if (!reachable) return (
    <Row label={label} sub={t("Slack needs Always on first")}>
      <Primary label={t("Set up Always on")} variant="secondary" onClick={() => openSettings("alwayson")} />
    </Row>
  );
  const url = `https://api.slack.com/apps?new_app=1&manifest_json=${encodeURIComponent(JSON.stringify(manifestFor(origin)))}`;
  return (
    <>
      <Row label={label} sub={t("1 · Make your own Slack app, filled in for you")}><Primary label={t("Create the Slack app")} variant="secondary" href={url} /></Row>
      <Row label={t("2 · Paste its codes")} sub={t("Slack › your app › Basic Information")}>
        <span className="flex w-full flex-wrap gap-2">
          <input aria-label={t("Client ID")} spellCheck={false} autoCorrect="off" autoCapitalize="off" autoComplete="off" placeholder={t("Client ID")} value={f.clientId} onChange={(e) => setF({ ...f, clientId: e.target.value })} className={field} />
          <input type="password" autoComplete="off" aria-label={t("Client Secret")} placeholder={t("Client Secret")} value={f.clientSecret} onChange={(e) => setF({ ...f, clientSecret: e.target.value })} className={field} />
          <input type="password" autoComplete="off" aria-label={t("Signing Secret")} placeholder={t("Signing Secret")} value={f.signingSecret} onChange={(e) => setF({ ...f, signingSecret: e.target.value })} className={field} />
          <Primary label={t("Save Slack app")} disabled={!f.clientId || !f.clientSecret || !f.signingSecret} onClick={() => void save(f)} />
        </span>
      </Row>
    </>
  );
}
