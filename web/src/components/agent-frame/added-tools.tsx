"use client";
// Settings › Connections › Add a tool: any MCP server by address (with a key or a header, kept sealed on
// the server; only names come back) or, in the Mac app, a command that runs on this computer. Test connection lists its tools, each labelled Read (agents use it freely) or Changes things (asks
// first in chat). Per-agent switches, a label can be flipped, remove. Presets are one click (Instantly reuses the saved
// Instantly key). Also the chat card for a change an agent wants to make through an added tool (Approve / Not now).
import { EveryOf, Mark, OnDot } from "./tool-tile";
import { useEffect, useState } from "react";
import { RiCheckLine } from "@remixicon/react";
import { runAction } from "@/components/agent-ui/kit";
import { ConfirmButton, LiveStatus } from "@/components/agent-ui/kit/a11y";
import { toast } from "@/components/agent-ui/base/toast/toast";
import type { AddedTool, AddedToolFound, AddedToolForm, AddedToolsView, ChiefAsk } from "@/contracts/frame";
import { t, tn, tx } from "@/lib/i18n";
import { AGENTS } from "./registry";
import { Card, Done, Group, Line, Primary, Row, Toggle, Warn } from "./ui";

const inputCls = "h-10 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
const errOf = (e: unknown) => (e instanceof Error && e.message ? e.message : t("That didn't work · try again"));
const agentName = (k: string) => AGENTS.find((g) => g.key === k)?.name ?? k;

function Input({ label, value, onChange, ph, secret }: { label: string; value: string; onChange: (v: string) => void; ph?: string; secret?: boolean }) {
  return (
    <label className="flex flex-col gap-1.5">
      <span className="text-body-2-medium text-text-secondary">{tx(label)}</span>
      <input type={secret ? "password" : "text"} autoComplete="off" spellCheck={false} value={value} onChange={(e) => onChange(e.target.value)} className={inputCls} placeholder={ph ? tx(ph) : undefined} />
    </label>
  );
}

const kindLabel = (k: "read" | "change") => (k === "read" ? t("Read") : t("Changes things"));
const kindHint = (k: "read" | "change") => (k === "read" ? t("Agents use it without asking") : t("Agents ask you in chat first"));

function FoundList({ tools }: { tools: AddedToolFound[] }) {
  return (
    <ul className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2" aria-label={t("Tools found")}>
      {tools.map((x) => (
        <li key={x.name} className="flex items-baseline gap-3 text-body-2-regular">
          <span className="min-w-0 flex-1 truncate text-text-primary" title={tx(x.description || "")}>{tx(x.title || x.name)}</span>
          <span className="shrink-0 text-text-tertiary" title={kindHint(x.kind)}>{kindLabel(x.kind)}</span>
        </li>
      ))}
    </ul>
  );
}

function AgentSwitches({ on, set, disabled }: { on: string[]; set: (next: string[]) => void; disabled?: boolean }) {
  return (
    <fieldset className="flex flex-col gap-1">
      <legend className="pb-1 text-body-2-medium text-text-secondary">{t("Which agents can use it")}</legend>
      {AGENTS.map((a) => (
        <div key={a.key} className="flex items-center justify-between gap-3 py-0.5">
          <span className="text-body-2-regular text-text-primary">{tx(a.name)}</span>
          <Toggle label={tx(a.name)} on={on.includes(a.key)} disabled={disabled} onChange={(v) => set(v ? [...on, a.key] : on.filter((x) => x !== a.key))} />
        </div>
      ))}
    </fieldset>
  );
}

/** The form: a preset in one click, or any tool by address (or command, in the Mac app). */
function AddForm({ view, done }: { view: AddedToolsView; done: () => void }) {
  const [mode, setMode] = useState<"url" | "command">("url");
  const [preset, setPreset] = useState<string | null>(null);
  const [name, setName] = useState(""); const [url, setUrl] = useState(""); const [command, setCommand] = useState("");
  const [key, setKey] = useState(""); const [hName, setHName] = useState(""); const [hValue, setHValue] = useState("");
  const [agents, setAgents] = useState<string[]>(["chief"]);
  const [busy, setBusy] = useState<"" | "test" | "add">(""); const [err, setErr] = useState("");
  const [found, setFound] = useState<AddedToolFound[] | null>(null);
  const pre = view.presets.find((p) => p.id === preset);
  const form = (): AddedToolForm => ({
    ...(preset ? { preset } : {}), name: name.trim(), key: key.trim(),
    ...(mode === "url" || preset ? { url: url.trim() } : { command: command.trim() }),
    ...(hName.trim() && hValue.trim() ? { headers: [{ name: hName.trim(), value: hValue.trim() }] } : {}),
  });
  const ready = pre ? (pre.hasKey || !!key.trim()) : !!name.trim() && (mode === "url" ? !!url.trim() : !!command.trim());
  const reset = () => { setFound(null); setErr(""); };
  const test = async () => {
    setBusy("test"); reset();
    try {
      const r = await runAction("tools.test", form());
      if (r.ok) setFound(r.tools ?? []); else setErr(r.error ?? t("That didn't work · try again"));
    } catch (e) { setErr(errOf(e)); }
    setBusy("");
  };
  const add = async () => {
    setBusy("add"); setErr("");
    try { await runAction("tools.add", { ...form(), agents }); toast(t("Tool added")); done(); }
    catch (e) { setErr(errOf(e)); }
    setBusy("");
  };
  const pick = (id: string | null) => { setPreset(id); reset(); setAgents(id === "instantly" ? ["chief", "outbound"] : ["chief"]); };
  return (
    <div className="flex flex-col gap-3 py-3">
      <div className="flex flex-wrap gap-2" role="group" aria-label={t("What to add")}>
        <Primary compact label={t("Any tool")} variant={preset ? "ghost" : "secondary"} onClick={() => pick(null)} />
        {view.presets.map((p) => <Primary key={p.id} compact label={p.name} variant={preset === p.id ? "secondary" : "ghost"} onClick={() => pick(p.id)} />)}
      </div>
      {pre ? (
        <>
          <Line>{pre.hasKey ? t("Uses your saved {tool} key. Agents can read from it, and ask before they change anything.", { tool: pre.name })
            : t("Paste your {tool} API key.", { tool: pre.name })}</Line>
          {!pre.hasKey && <Input label={t("API key")} value={key} onChange={(v) => { setKey(v); reset(); }} ph={t("Paste the key")} secret />}
        </>
      ) : (
        <>
          <Input label={t("Name")} value={name} onChange={setName} ph={t("e.g. Notion")} />
          {view.desktop && (
            <div className="flex flex-wrap gap-2" role="group" aria-label={t("Where it runs")}>
              <Primary compact label={t("By address")} variant={mode === "url" ? "secondary" : "ghost"} onClick={() => { setMode("url"); reset(); }} />
              <Primary compact label={t("On this computer")} variant={mode === "command" ? "secondary" : "ghost"} onClick={() => { setMode("command"); reset(); }} />
            </div>
          )}
          {mode === "url"
            ? <Input label={t("Address")} value={url} onChange={(v) => { setUrl(v); reset(); }} ph="https://example.com/mcp" />
            : <Input label={t("Command")} value={command} onChange={(v) => { setCommand(v); reset(); }} ph="npx -y @example/mcp-server" />}
          <Input label={t("API key (optional)")} value={key} onChange={(v) => { setKey(v); reset(); }} ph={t("Sent as Authorization: Bearer …")} secret />
          {mode === "url" && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <Input label={t("Header name (optional)")} value={hName} onChange={(v) => { setHName(v); reset(); }} ph="x-api-key" />
              <Input label={t("Header value")} value={hValue} onChange={(v) => { setHValue(v); reset(); }} secret />
            </div>
          )}
        </>
      )}
      <AgentSwitches on={agents} set={setAgents} />
      <LiveStatus assertive={!!err}>{err ? <Warn>{err}</Warn> : found ? <Done>{tn(found.length, "Connected · {count} tool found", "Connected · {count} tools found")}</Done> : null}</LiveStatus>
      {found && found.length > 0 && <FoundList tools={found} />}
      <div className="flex flex-wrap gap-2">
        <Primary label={t("Test connection")} variant="secondary" busy={busy === "test"} disabled={!!busy || !ready} onClick={() => void test()} />
        <Primary label={t("Add tool")} busy={busy === "add"} disabled={!!busy || !ready} onClick={() => void add()} />
      </div>
    </div>
  );
}

function ToolRow({ x, reload }: { x: AddedTool; reload: () => void }) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const act = async (f: () => Promise<unknown>, ok?: string) => {
    setBusy(true);
    try { await f(); if (ok) toast(ok); } catch (e) { toast(t("Didn't go through"), { description: errOf(e), status: "error" }); }
    setBusy(false); reload();
  };
  const reads = x.tools.filter((tl) => tl.kind === "read").length;
  const sub = x.status === "failed" ? t("Not answering: {why}", { why: x.error ?? "" })
    : x.transport === "app" ? t("Reads freely, asks before changing anything · {agents}", { agents: x.agents.length === AGENTS.length ? t("every agent") : x.agents.length ? x.agents.map(agentName).join(", ") : t("no agent yet") })
    : t("{tools} · {read} read, {change} change things · {agents}", { tools: tn(x.tools.length, "{count} tool", "{count} tools"), read: String(reads), change: String(x.tools.length - reads), agents: x.agents.length ? x.agents.map(agentName).join(", ") : t("no agents yet") });
  return (
    <>
      <Row label={<span className="flex items-center gap-2"><Mark name={x.name} size={24} />{x.name}</span>} sub={x.status === "failed" ? sub : <><OnDot />{sub}</>}>
        <div className="flex flex-wrap items-center gap-1">
          {x.transport === "app" && <EveryOf name={x.name} />}
          <Primary compact variant="ghost" label={open ? t("Hide tools") : t("Show tools")} onClick={() => setOpen(!open)} />
          <Primary compact variant="ghost" label={t("Test connection")} busy={busy} disabled={busy} onClick={() => void act(async () => { const r = await runAction("tools.test", { id: x.id }); if (!r.ok) throw new Error(r.error); }, t("Connected"))} />
          <ConfirmButton label={t("Remove tool")} question={t("Remove {name}?", { name: x.name })} yes={t("Remove")} disabled={busy} onConfirm={() => void act(() => runAction("tools.remove", { id: x.id }), t("Removed"))} />
        </div>
      </Row>
      {open && (
        <div className="flex flex-col gap-3 rounded-xl bg-background-secondary-default px-3 py-3">
          <AgentSwitches on={x.agents} disabled={busy} set={(agents) => void act(() => runAction("tools.setAgents", { id: x.id, agents }))} />
          <ul className="flex flex-col gap-1" aria-label={t("Its tools")}>
            {x.tools.map((tl) => (
              <li key={tl.name} className="flex flex-wrap items-center gap-x-3 gap-y-1 py-0.5 text-body-2-regular">
                <span className="min-w-0 flex-1 truncate text-text-primary" title={tx(tl.description || "")}>{tx(tl.title || tl.name)}</span>
                <span className="shrink-0 text-text-tertiary" title={kindHint(tl.kind)}>{kindLabel(tl.kind)}{tl.flipped ? ` · ${t("you changed this")}` : ""}</span>
                <Primary compact variant="ghost" disabled={busy} label={tl.kind === "read" ? t("Ask first") : t("Let agents use freely")}
                  onClick={() => void act(() => runAction("tools.setKind", { id: x.id, tool: tl.name, kind: tl.kind === "read" ? "change" : "read" }))} />
              </li>
            ))}
            {!x.tools.length && <li className="text-body-2-regular text-text-tertiary">{t("No tools yet. Test connection to list them.")}</li>}
          </ul>
        </div>
      )}
    </>
  );
}

/** Settings › Connections: the tools the company added, Add a tool, and the latest calls. */
export function AddedTools({ adding: addingProp, onAdding }: { adding?: boolean; onAdding?: (v: boolean) => void } = {}) {
  const [view, setView] = useState<AddedToolsView | null>(null);
  const [err, setErr] = useState("");
  const [addingSelf, setAddingSelf] = useState(false);
  const controlled = addingProp !== undefined;
  const adding = addingProp ?? addingSelf; const setAdding = onAdding ?? setAddingSelf;
  const [n, setN] = useState(0);
  const reload = () => setN((x) => x + 1);
  useEffect(() => { let live = true; runAction("tools.added", {}).then((v) => { if (live) { setView(v); setErr(""); } }).catch((e) => { if (live) setErr(errOf(e)); }); return () => { live = false; }; }, [n]);
  if (!view) return err ? <Warn>{err}</Warn> : null;
  // Inside Connections the button sits in the title row: this group shows only once a tool is added or the form is open.
  const show = !controlled || adding || view.tools.length > 0;
  return (
    <>
      {show && <Group title={t("Added tools")} action={adding ? <Primary compact label={t("Cancel")} variant="ghost" onClick={() => setAdding(false)} /> : !controlled ? <Primary label={t("Add a tool")} variant="ghost" onClick={() => setAdding(true)} /> : undefined}>
        {view.tools.map((x) => <ToolRow key={x.id} x={x} reload={reload} />)}
        {!view.tools.length && !adding && <Row label={t("No added tools yet.")} sub={t("Connect any tool that speaks MCP, by its address.")} />}
        {adding && <div className="pe-3"><AddForm view={view} done={() => { setAdding(false); reload(); }} /></div>}
      </Group>}
      {view.calls.length > 0 && (
        <Group title={t("Latest tool calls")}>
          {view.calls.slice(0, 8).map((c) => (
            <Row key={c.id} label={`${c.server} › ${c.tool}`} sub={`${agentName(c.agent)} · ${callState(c.state)} · ${new Date(c.at).toLocaleString()}${c.error ? ` · ${c.error}` : ""}`} />
          ))}
        </Group>
      )}
    </>
  );
}

// An approval's end states too: an expired card, one no longer current (its plan step was
// started again), and one the app stopped in the middle of (it may have run: check). Only "running" says Running.
const callState = (s: string) => (s === "done" ? t("Done") : s === "failed" ? t("Didn't work") : s === "declined" ? t("Not run") : s === "asked" ? t("Waiting for your yes")
  : s === "expired" ? t("Expired") : s === "superseded" ? t("No longer current") : s === "unknown" ? t("May have run: check before trying again") : t("Running"));

/** "$5", "$5.50": a plan's "spend without asking" amount. */
const dollars = (x: number) => (x >= 1 && Number.isInteger(x) ? `$${x}` : x > 0 && x < 0.01 ? `$${x.toFixed(3)}` : `$${x.toFixed(2)}`);
/** A card the plan's "spend up to $X a month without asking" switch approved. */
export const autoLine = (usd: number) => t("Approved automatically (within your {usd}/month)", { usd: dollars(usd) });
/** Yes or not now on an Approve card (in a chat, or a plan's step). A late yes is checked first: when the
 *  price, the plan or what it acts on is different, nothing runs and the card says what changed. */
export async function decideCard(a: NonNullable<ChiefAsk["approve"]>, yes: boolean) {
  if (!yes) { await runAction(a.kind === "action" ? "chief.declineCall" : "tools.declineCall", { callId: a.callId }); return; }
  const r = a.kind === "action" ? await runAction("chief.runCall", { callId: a.callId, seen: a.rev ?? 0 }) : await runAction("tools.runCall", { callId: a.callId });
  if (r.changed) toast(t("Not run yet"), { description: r.changed, status: "information" });
}

/** In an agent's chat: work that sends, posts or spends (or a change through an added tool) waits for a yes. */
export function ToolAskCard({ a, from }: { a: NonNullable<ChiefAsk["cards"]>[number]; from?: ChiefAsk["agent"] }) {
  const [busy, setBusy] = useState<"" | "yes" | "no" | "again">("");
  const decide = async (yes: boolean) => {
    setBusy(yes ? "yes" : "no");
    try { await decideCard(a, yes); }
    catch (e) { toast(t("Didn't go through"), { description: errOf(e), status: "error" }); }
    setBusy("");
  };
  const again = async () => {
    setBusy("again");
    try { await runAction("chief.prepareAgain", { callId: a.callId }); }
    catch (e) { toast(t("Can't prepare it again"), { description: errOf(e), status: "error" }); }
    setBusy("");
  };
  // A yes that started a job: the card says how that job went, never "Done" over work that's going or stopped.
  const shown = a.state === "done" && a.jobId ? (a.work ?? "started") : a.state;
  return (
    <Card title={tx(a.title)} from={from}>
      <div className="flex flex-col gap-2">
        {a.line && <Line>{tx(a.line ?? "")}</Line>}
        {a.state === "asked" && a.autoNote && <Line className="text-text-secondary">{tx(a.autoNote)}</Line>}
        {a.state !== "asked" && a.auto != null && <Line className="text-text-secondary">{autoLine(a.auto)}</Line>}
        {a.changed && a.state !== "done" && a.state !== "running" && <Warn>{tx(a.changed)}</Warn>}
        {a.state === "asked" ? (
          <div className="flex flex-wrap gap-2">
            <Primary compact label={t("Approve and run")} busy={busy === "yes"} disabled={!!busy} onClick={() => void decide(true)} />
            <Primary compact variant="secondary" label={t("Not now")} busy={busy === "no"} disabled={!!busy} onClick={() => void decide(false)} />
          </div>
        ) : a.state === "expired" ? (
          <div className="flex flex-wrap items-center gap-2">
            <p role="status" className="text-body-2-regular text-text-secondary">{t("Nobody answered in 30 days")}</p>
            <Primary compact variant="secondary" label={t("Prepare again")} busy={busy === "again"} disabled={!!busy} onClick={() => void again()} />
          </div>
        ) : (
          <p role="status" className="flex items-center gap-1.5 text-body-2-regular text-text-secondary">{shown === "done" && <RiCheckLine className="size-4" aria-hidden />}{shown === "started" ? t("Started") : a.jobId && shown === "failed" ? t("Stopped") : tx(callState(shown))}</p>
        )}
        {a.said && <Line>{a.said}</Line>}
      </div>
    </Card>
  );
}
