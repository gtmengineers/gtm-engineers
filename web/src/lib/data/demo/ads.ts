// @demo-data — Ads' demo "server": answers contracts/ads.ts from the Ads fixtures (Fernway US on Google Ads, two Meta
// ad sets) and works out every number the Ads screens show.
import * as F0 from "@/app/agent/ads/_ui/data";
import { MEDIA_PROFILES } from "./media-profiles";
import { buildAds } from "@/lib/views/ads";
import { changed, page, pageOf, registerDemo } from "./registry";

registerDemo(buildAds({ ...F0, MEDIA_PROFILES }, { page, pageOf, changed }));
