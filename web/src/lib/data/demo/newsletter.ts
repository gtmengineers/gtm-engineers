// @demo-data — Newsletter's demo "server": answers contracts/newsletter.ts from app/agent/newsletter/_ui/data.ts.
import * as F0 from "@/app/agent/newsletter/_ui/data";
import { MEDIA_PROFILES } from "./media-profiles";
import { buildNewsletter } from "@/lib/views/newsletter";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildNewsletter({ ...F0, MEDIA_PROFILES }, { page, pageOf, changed }));

registerDemo({ actions: { "newsletter.send": () => ({ jobId: null }), "newsletter.plan": () => ({ jobId: null }) } });
