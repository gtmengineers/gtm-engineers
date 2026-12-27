// @demo-data — ABM's demo "server": answers contracts/abm.ts from components/agent-abm/data.ts (Fernway's made-up
// program) and works out every count, price and greeting the ABM screens show.
import * as ABM from "@/components/agent-abm/data";
import { ABM_PROFILE } from "@/components/agent-abm/profile-data";
import { buildAbm } from "@/lib/views/abm";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildAbm({ ...ABM, ABM_PROFILE }, { page, pageOf, changed }));

// Target accounts from an ICP, HubSpot or a spreadsheet (the live app writes them; the demo has its accounts).
registerDemo({ actions: {
  "abm.buildAccounts": () => ({ jobId: null }),
  "abm.importHubspot": () => ({ jobId: null }),
  "abm.uploadAccounts": ({ csv }) => { const n = Math.max(0, String(csv).trim().split(/\r?\n/).length - 1); return { added: n, skipped: 0 }; },
} });
