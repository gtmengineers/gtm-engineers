// @demo-data — Outbound's demo "server": answers contracts/outbound.ts from the demo fixtures
// (components/agent-outbound/data.ts, profile-data.ts) and works out every count, rate and price the screens show.
import * as OB from "@/components/agent-outbound/data";
import { OUTBOUND_PROFILE } from "@/components/agent-outbound/profile-data";
import { buildOutbound } from "@/lib/views/outbound";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildOutbound({ ...OB, OUTBOUND_PROFILE, DEMO_PLAN: true }, { page, pageOf, changed }));

// The sending loop's actions (the live app runs them as jobs; the demo just says what would happen).
registerDemo({ actions: {
  "outbound.enrich": () => ({ jobId: null }),
  "outbound.approveDrafts": ({ ids }) => ({ approved: ids?.length ?? OB.DRAFTS.filter((d) => d.state === "ready").length }),
  "outbound.send": () => ({ jobId: null }),
  "outbound.pollReplies": () => ({ jobId: null }),
} });

registerDemo({ actions: {
  "outbound.saveCampaignPlan": () => ({ ok: true, version: "v3" }),
  "outbound.approveCampaignPlan": () => ({ ok: true }),
} });

// Finding leads and saving them (the live app runs a job; the demo already shows its leads).
registerDemo({ actions: {
  "outbound.findLeads": () => ({ jobId: null }),
  "outbound.saveFound": ({ name }) => ({ ok: true, listId: String(name).toLowerCase().replace(/[^a-z0-9]+/g, "-"), rows: 14 }),
} });
