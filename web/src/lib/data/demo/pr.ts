// @demo-data — PR & Media's demo "server": answers contracts/pr.ts from the PR fixtures and owns their state
// (dismissed story ideas).
import * as F0 from "@/app/agent/pr/_ui/data";
import { MEDIA_PROFILES } from "./media-profiles";
import { buildPr } from "@/lib/views/pr";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildPr({ ...F0, MEDIA_PROFILES }, { page, pageOf, changed }));

// Ideas, journalists and podcasts (the live app runs jobs; the demo shows its own).
registerDemo({ actions: { "pr.findIdeas": () => ({ jobId: null }), "pr.findJournalists": () => ({ jobId: null }), "pr.findPodcasts": () => ({ jobId: null }) } });
