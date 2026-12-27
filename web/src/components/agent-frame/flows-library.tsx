"use client";
import { t, tx } from "@/lib/i18n";
// The one Flows library: every agent's
// flows from the registry, the current agent's first, a search box, one compact row each (face · name · one line ·
// price inside Run). Run starts it in that agent's chat: on this page by event, on another agent's page by ?run=<id>.
import { RiSearchLine } from "@remixicon/react";
import { useState } from "react";
import { AgentAvatar } from "@/components/agent-ui/kit";
import { AGENTS, allFlows, flowName, type FlowDef } from "./registry";
import { isLive } from "@/lib/data/api";
import { Primary } from "./ui";

/** Starts a flow: in this page's chat when it's this agent's, else on that agent's page. */
export function runFlowAnywhere(f: FlowDef, current?: string) {
  const local = f.id.slice(f.agent.length + 1);
  if (f.agent === current) {
    window.dispatchEvent(new CustomEvent("agent:run-flow", { detail: { id: f.id, agent: f.agent, local, ask: f.ask } }));
    window.dispatchEvent(new CustomEvent("agent-frame:flow", { detail: f.id }));
    if (f.agent === "search") window.dispatchEvent(new CustomEvent("agent-search:flow", { detail: local }));
    return;
  }
  const a = AGENTS.find((x) => x.key === f.agent);
  if (a) window.location.assign(`${a.href}?run=${encodeURIComponent(local)}`);
}

/** A play's link in an answer (`/agent/<agent>?run=<play>`, the plays tool): started as the Flows library starts it. */
if (typeof window !== "undefined") window.addEventListener("gtm:run-play", (e) => {
  const u = new URL((e as CustomEvent<string>).detail, window.location.origin);
  const agent = u.pathname.match(/^\/agent\/([\w-]+)/)?.[1] ?? "chief";
  const run = u.searchParams.get("run") ?? "";
  const f = allFlows().find((x) => x.id === `${agent}.${run}` || x.id === run);
  if (!f) return;
  e.preventDefault();
  runFlowAnywhere(f, window.location.pathname.match(/^\/agent\/([\w-]+)/)?.[1] ?? "chief");
});

export function FlowsLibrary({ current }: { current?: string }) {
  const [q, setQ] = useState("");
  const order = [...AGENTS].sort((x, y) => (x.key === current ? -1 : y.key === current ? 1 : 0));
  const match = (f: FlowDef) => !q || `${f.name} ${f.line}`.toLowerCase().includes(q.toLowerCase());
  return (
    <div className="flex flex-col gap-5">
      <label className="mx-1 flex h-11 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10">
        <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
        <input aria-label={t("Search flows")} placeholder={t("Search flows")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
      </label>
      {order.map((a) => {
        const list = a.flows.filter(match);
        if (!list.length) return null;
        return (
          <section key={a.key} className="flex flex-col gap-1.5">
            <p className="px-1 text-body-medium text-text-secondary">{tx(a.name)}</p>
            <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
              {list.map((f) => (
                <div key={f.id} className="flex min-h-14 items-center gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
                  <AgentAvatar tint={a.tint} agent={a.key} size="sm" state={a.demo.off ? "off" : "idle"} />
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate text-body-medium text-text-primary">{tx(flowName(f, isLive("frame.session")))}</span>
                    <span className="truncate text-body-2-regular text-text-tertiary">{tx(f.line ?? "")}</span>
                  </span>
                  {a.demo.off ? <span className="text-body-2-regular text-text-tertiary">{tx(a.demo.off)}</span>
                    : <Primary compact label={t("Run")} price={f.price} variant="secondary" onClick={() => runFlowAnywhere(f, current)} />}
                </div>
              ))}
            </div>
          </section>
        );
      })}
      {AGENTS.every((a) => !a.flows.some(match)) && <p className="px-1 text-body-regular text-text-secondary">{t("No flow called that.")}</p>}
    </div>
  );
}
