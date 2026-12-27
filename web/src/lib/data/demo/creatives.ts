// @demo-data — Creatives' demo "server": answers contracts/creatives.ts from the Creatives fixtures (approved ads, swipe
// files, the maker's ideas and pictures) and the ad library slice.
import * as F0 from "@/app/agent/creatives/_ui/adlib";
import * as F1 from "@/app/agent/creatives/_ui/data";
import { MEDIA_PROFILES } from "./media-profiles";
import { buildCreatives } from "@/lib/views/creatives";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildCreatives({ ...F0, ...F1, MEDIA_PROFILES }, { page, pageOf, changed }));

// Approvals in the maker (the live app saves them; the demo keeps the maker's own state).
registerDemo({ actions: { "creatives.approve": () => ({ ok: true }) } });
