"use client";
// Settings → Your AI → "Use GTM Engineers from your AI". The customer's own Claude Code, Cursor or ChatGPT
// connects to our remote MCP and works in this company: tables, lists, plays. One address, a copyable setup per app,
// the apps signed in (Disconnect), and the last things they did.
import { useCallback, useEffect, useState } from "react";
import type React from "react";
import { SSection, SRow } from "@/components/settings-ui";
import { isLive } from "@/lib/mode";

type App = { id: string; app: string; email: string; scopes: string[]; last_used_at: string | null; created_at: string };
type Act = { actor: string; via: string; tool: string; writes: boolean; ok: boolean; error: string | null; created_at: string };
type Data = { mcpUrl: string; apps: App[]; actions: Act[]; me: string; admin: boolean };

const APPS = ["Claude Code", "Cursor", "ChatGPT"] as const;
type AppName = (typeof APPS)[number];

function setup(app: AppName, url: string): string {
  if (app === "Claude Code") return `Connect GTM Engineers: run \`claude mcp add --transport http gtm-engineers ${url}\`, then run /mcp, pick gtm-engineers and sign in. Then check my GTM Engineers status.`;
  if (app === "Cursor") return `{\n  "mcpServers": {\n    "gtm-engineers": { "url": "${url}" }\n  }\n}`;
  return url;
}
const HOW: Record<AppName, string> = {
  "Claude Code": "Paste into Claude Code. It adds the connection and asks you to sign in once.",
  Cursor: "Cursor → Settings → MCP → Add, paste this, then click Sign in.",
  ChatGPT: "ChatGPT → Settings → Connectors → Create, paste this address, then sign in.",
};

/** What each tool did, in plain words (the log shows these, not tool names). */
const DID: Record<string, string> = {
  list_tables: "Looked at your tables", create_table: "Made a table", describe_table: "Read a table", set_brief: "Saved a table's brief",
  list_operations: "Looked at data options", search_companies: "Searched for companies", add_rows: "Added rows", add_column: "Added a column",
  update_column: "Changed a column", delete_column: "Removed a column", run_columns: "Ran columns", delete_rows: "Removed rows",
  get_run: "Checked a run", query_rows: "Read rows", list_play_templates: "Looked at the play library", create_play: "Started a draft play",
  set_play_inputs: "Answered a play's questions", describe_play: "Read a play", update_play_steps: "Changed a draft play", test_play: "Tested a play",
  list_segments: "Looked at segments", query_audience: "Read Audiences",
  status: "Checked status", review_list: "Looked at what's waiting for you", company_get: "Read the company", company_update: "Changed company details",
  competitors_add: "Added competitors", competitors_remove: "Removed competitors", search_keyword_research: "Researched keywords", search_plan: "Read the content plan",
  search_plan_add: "Added pages to the plan", search_brief: "Read a page's brief", search_draft_save: "Saved a draft for review", social_get: "Read Social",
  social_post_save: "Saved a LinkedIn post for review", newsletter_get: "Read the newsletter", newsletter_issue_save: "Saved an issue for review",
  abm_accounts: "Looked at ABM accounts", abm_add_accounts: "Added ABM accounts", abm_account: "Read an ABM account", abm_remove_account: "Removed an ABM account",
  pr_story_ideas: "Read PR story ideas", pr_pitches: "Read PR pitches", list_plays: "Looked at plays", get_play_run: "Checked a play run",
  trash_table: "Moved a table to the Trash", restore_table: "Restored a table", pause_play: "Paused a play", ad_ask_approval: "Asked you to approve ad ideas",
  creative_ask_approval: "Asked you to approve creatives", abm_pages: "Looked at ABM pages", abm_page_draft: "Wrote an ABM page version for review",
  pr_journalists: "Looked at journalists", pr_find_journalists: "Found journalists", pr_pitch_draft: "Wrote a pitch for review",
};
const line: React.CSSProperties = { display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, flexWrap: "wrap" };

const ago = (iso: string | null) => {
  if (!iso) return "";
  const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000);
  return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`;
};
const DEMO: Data = {
  mcpUrl: "https://app.example.com/api/mcp", me: "owner@example.com", admin: true,
  apps: [{ id: "d1", app: "Claude Code", email: "owner@example.com", scopes: ["read", "draft"], last_used_at: new Date(Date.now() - 18 * 60_000).toISOString(), created_at: new Date().toISOString() }],
  actions: [
    { actor: "owner@example.com", via: "app:Claude Code", tool: "create_table", writes: true, ok: true, error: null, created_at: new Date(Date.now() - 18 * 60_000).toISOString() },
    { actor: "owner@example.com", via: "app:Claude Code", tool: "list_tables", writes: false, ok: true, error: null, created_at: new Date(Date.now() - 20 * 60_000).toISOString() },
  ],
};

export function AgentAccess() {
  const [d, setD] = useState<Data | null>(null);
  const [app, setApp] = useState<AppName>("Claude Code");
  const [copied, setCopied] = useState("");
  const [err, setErr] = useState("");
  const load = useCallback(() => {
    if (!isLive()) { setD(DEMO); return; }
    fetch("/api/agent-access", { cache: "no-store" }).then((r) => r.json()).then((j) => j.error ? setErr(j.error) : setD(j)).catch(() => setErr("Couldn't load your AI apps"));
  }, []);
  useEffect(() => { load(); }, [load]);
  const copy = async (what: string, text: string) => {
    try { await navigator.clipboard.writeText(text); setCopied(what); setTimeout(() => setCopied(""), 1500); } catch { setErr("Couldn't copy · select the text instead"); }
  };
  const disconnect = async (id: string) => {
    if (!isLive()) { setD((x) => x && { ...x, apps: x.apps.filter((a) => a.id !== id) }); return; }
    const r = await fetch("/api/agent-access", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "disconnect", id }) });
    const j = await r.json().catch(() => ({})); if (!r.ok) setErr(j.error ?? "Couldn't disconnect"); load();
  };
  if (!d) return err ? <p className="small errtext">{err}</p> : null;
  const text = setup(app, d.mcpUrl);

  return (
    <>
      <SSection title="Use GTM Engineers from your AI" sub="Your own Claude Code, Cursor or ChatGPT works in this company: research, plans, drafts, lists and accounts. Nothing goes live, gets sent or is approved without you.">
        <SRow label="Address" hint="The MCP address your AI app connects to. Each person signs in with their own account.">
          <code className="small">{d.mcpUrl}</code>
          <button type="button" className="btn ghost small" onClick={() => copy("url", d.mcpUrl)}>{copied === "url" ? "Copied" : "Copy address"}</button>
        </SRow>
        <SRow label="Set up in">
          <span className="row" style={{ gap: 6 }}>
            {APPS.map((a) => <button key={a} type="button" className={`btn small ${a === app ? "" : "ghost"}`} aria-pressed={a === app} onClick={() => setApp(a)}>{a}</button>)}
          </span>
        </SRow>
        <div className="sxrow" style={{ display: "flex", flexDirection: "column", alignItems: "stretch", gap: 8 }}>
          <span className="small dim" style={{ minWidth: 0 }}>{HOW[app]}</span>
          <pre className="small" style={{ margin: 0, whiteSpace: "pre-wrap", wordBreak: "break-all", padding: 10, borderRadius: 6, background: "var(--bg-2, rgba(127,127,127,.08))" }}>{text}</pre>
          <span><button type="button" className="btn primary small" onClick={() => copy("setup", text)}>{copied === "setup" ? "Copied" : app === "Claude Code" ? "Copy setup prompt" : app === "Cursor" ? "Copy settings" : "Copy address"}</button></span>
        </div>
        <SRow label="Guide" hint="What it can do, example asks, and what it never does. Public, so your AI can read it too.">
          <a className="btn ghost small" href="/guides/use-with-your-ai" target="_blank" rel="noreferrer">Open the guide</a>
        </SRow>
      </SSection>

      <SSection title="Connected AI apps">
        {d.apps.length === 0 ? <div className="sxrow small dim">None yet · connect one above</div> : d.apps.map((a) => (
          <div key={a.id} className="sxrow" style={line}>
            <span style={{ minWidth: 0 }} title={`Connected ${new Date(a.created_at).toLocaleDateString()}`}>
              <b>{a.app}</b> <span className="small dim">· {a.email} · {a.scopes.includes("draft") ? "can make drafts" : "read only"}</span>
            </span>
            <span className="row" style={{ gap: 10 }}>
              <span className="small dim">{a.last_used_at ? `Used ${ago(a.last_used_at)}` : "Not used yet"}</span>
              {(d.admin || a.email === d.me) && <button type="button" className="btn ghost small" onClick={() => disconnect(a.id)}>Disconnect</button>}
            </span>
          </div>
        ))}
      </SSection>

      {d.actions.length > 0 && (
        <SSection title="What they did lately">
          {d.actions.map((x, i) => (
            <div key={i} className="sxrow" style={line} title={x.error ?? undefined}>
              <span style={{ minWidth: 0 }}>{DID[x.tool] ?? x.tool} <span className="small dim">· {x.via.replace(/^app:|^key:/, "")} · {x.actor}</span></span>
              <span className={`small ${x.ok ? "dim" : "errtext"}`}>{x.ok ? "" : "Failed · "}{ago(x.created_at)}</span>
            </div>
          ))}
        </SSection>
      )}
      {err && <p className="small errtext">{err}</p>}
    </>
  );
}
