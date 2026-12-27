// @demo-data — LinkedIn's demo "server": answers contracts/linkedin.ts from the demo fixtures (app/agent/linkedin/_ui/data.ts,
// app/agent/linkedin/_shared/profiles.ts). Every count, sum and "next" is worked out here, once.
import * as F0 from "@/app/agent/linkedin/_ui/data";
import { MEDIA_PROFILES } from "./media-profiles";
import { buildLinkedin } from "@/lib/views/linkedin";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildLinkedin({ ...F0, MEDIA_PROFILES }, { page, pageOf, changed }));

// Approving and posting (the live app writes and queues them; the demo answers what would happen).
registerDemo({ actions: { "linkedin.approvePost": () => ({ ok: true, status: "Scheduled" }), "linkedin.publishDue": () => ({ jobId: null }) } });

registerDemo({ actions: { "linkedin.savePost": () => ({ ok: true }), "linkedin.planWeek": () => ({ jobId: null }), "linkedin.writePost": () => ({ jobId: null }) } });
