// @demo-data — Each agent's own data, read by the shared frame (coordinator decision 3–4, 6 Dec): full flow lists for the registry
// (Run a flow, Flows panel, "start another agent's flow"), each agent row's demo status, and every agent's Work items so
// Chief of staff's Work and every needs-you count use one source. Read lazily (functions), never at module load: some
// of these modules import the frame back.
import type { AgentDef } from "@/components/agent-ui/kit";
import { ABM_FLOWS, ABM_WORK } from "@/components/agent-abm/data";
import { OB, OB_FLOWS, OB_WORK } from "@/components/agent-outbound/data";
import { FLOWS as SEARCH_FLOWS } from "@/components/agent-search/flows";
import { MEDIA_ROWS } from "@/app/agent/linkedin/_shared/rows";
import type { MFlow, MWork } from "@/app/agent/linkedin/_shared/types";
import { FLOWS as LI_FLOWS } from "@/app/agent/linkedin/_ui/spec";
import { WORK as LI_WORK } from "@/app/agent/linkedin/_ui/data";
import { FLOWS as NL_FLOWS } from "@/app/agent/newsletter/_ui/spec";
import { WORK as NL_WORK } from "@/app/agent/newsletter/_ui/data";
import { FLOWS as CR_FLOWS } from "@/app/agent/creatives/_ui/spec";
import { WORK as CR_WORK } from "@/app/agent/creatives/_ui/data";
import { FLOWS as PR_FLOWS } from "@/app/agent/pr/_ui/spec";
import { WORK as PR_WORK } from "@/app/agent/pr/_ui/data";
import { FLOWS as AD_FLOWS } from "@/app/agent/ads/_ui/spec";
import { WORK as AD_WORK } from "@/app/agent/ads/_ui/data";
import type { WorkRow } from "./fixtures";
import type { AgentKey, FlowDef } from "./registry";
import { shownPrice, tidyPrice } from "@/lib/job-price";

/** "$0.04" (Q48: no "About" / "~"; the usual range lives in the hover). "Free" counts as no price. */
export const plainPrice = (p?: string): string | undefined => {
  if (!p) return undefined;
  const t = p.replace(/^(about|from about)\s+/i, (m) => (/from/i.test(m) ? "From " : "")).replace(/~\s*/g, "").trim();
  return /^free$/i.test(t) ? undefined : t;
};
const steps = (xs: { name: string; price?: string }[]) => xs.map((x) => ({ name: x.name, price: plainPrice(x.price) }));

type MediaKey = "linkedin" | "newsletter" | "creatives" | "pr" | "ads";
const MEDIA_FLOWS: Record<MediaKey, () => MFlow[]> = { linkedin: () => LI_FLOWS, newsletter: () => NL_FLOWS, creatives: () => CR_FLOWS, pr: () => PR_FLOWS, ads: () => AD_FLOWS };
const MEDIA_WORK: Record<MediaKey, () => MWork[]> = { linkedin: () => LI_WORK, newsletter: () => NL_WORK, creatives: () => CR_WORK, pr: () => PR_WORK, ads: () => AD_WORK };
const isMedia = (k: AgentKey): k is MediaKey => k in MEDIA_FLOWS;

/** One price per job: the flow and its paid step read the price list (lib/job-price), else the agent's own. */
function priced(f: FlowDef): FlowDef {
  const p = shownPrice(f.id, f.price);
  let first = true;
  const steps = f.steps.map((x) => { if (!x.price) return x; const out = { ...x, price: first && p ? p : tidyPrice(x.price) }; first = false; return out; });
  return { ...f, price: p, steps };
}

export function agentFlows(k: AgentKey): FlowDef[] {
  return ownFlows(k).map(priced);
}

function ownFlows(k: AgentKey): FlowDef[] {
  if (k === "search") return SEARCH_FLOWS.map((f) => ({ id: `search.${f.id}`, agent: k, name: f.name, line: f.line, group: f.group, ask: f.ask, steps: steps(f.steps), price: plainPrice(f.short) }));
  if (k === "abm") return ABM_FLOWS.map((f) => ({ id: `abm.${f.id}`, agent: k, name: f.name, line: f.line, group: f.group, ask: f.ask, steps: [{ name: f.line, price: plainPrice(f.price) }], price: plainPrice(f.price) }));
  if (k === "outbound") return OB_FLOWS.map((f) => ({ id: `outbound.${f.id}`, agent: k, name: f.name, line: f.line, group: f.group, ask: f.ask, steps: steps(f.steps), price: plainPrice(f.price) }));
  if (isMedia(k)) return MEDIA_FLOWS[k]().map((f) => ({ id: `${k}.${f.id}`, agent: k, name: f.name, line: f.line, group: f.group, ask: f.ask, steps: steps(f.steps), price: plainPrice(f.price) }));
  return [];
}

/** The agent row's demo status, from the agent's own data. Counts are added by frameAgents from agentWork(). */
export function agentRow(k: AgentKey): Pick<AgentDef, "needs" | "running" | "stopped" | "waiting" | "last" | "off"> {
  if (k === "abm") return {};
  if (k === "outbound") return { waiting: `Waiting for ${OB.repFirst} since Tue` };
  if (isMedia(k)) { const r = MEDIA_ROWS[k]; return { stopped: r.stopped, waiting: r.waiting, last: r.last, off: r.off, running: r.running }; }
  return {};
}

/** Every agent's Work items that the agent's own data exports, as the frame's rows (Chief of staff's Work). */
export function agentWork(): WorkRow[] {
  const rows: WorkRow[] = [];
  for (const w of ABM_WORK) rows.push({ id: `abm.${w.id}`, agent: "abm", group: w.group, title: w.title, sub: w.sub, who: w.who, primary: w.primary ? { label: w.primary, price: plainPrice(w.price) ?? w.price } : undefined, secondary: w.secondary ? { label: w.secondary } : undefined });
  for (const w of OB_WORK) rows.push({ id: `outbound.${w.id}`, agent: "outbound", group: w.group, title: w.title, sub: w.meta, primary: w.action ? { label: w.action, price: plainPrice(w.price) } : undefined });
  for (const k of Object.keys(MEDIA_WORK) as MediaKey[]) {
    for (const w of MEDIA_WORK[k]()) rows.push({ id: `${k}.${w.id}`, agent: k, group: w.group, title: w.title, sub: w.sub, who: w.who, urgent: w.urgent ? "stopped" : undefined, primary: w.primary ? { label: w.primary.label, price: plainPrice(w.primary.price) ?? w.primary.price } : undefined, secondary: w.secondary ? { label: w.secondary.label, price: plainPrice(w.secondary.price) } : undefined });
  }
  return rows;
}
