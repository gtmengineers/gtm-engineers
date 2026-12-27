"use client";
// State and actions for the Social agent, the Newsletter agent and the shared Creatives studio. Kept apart from
// Search's store (lib/store.tsx); reads it only for the company context, competitors and whether their Claude is
// connected. The store is split by job under lib/gtm/; this file is the entry point (importers use "@/lib/gtm").
import { brandActions } from "./gtm/brand";
import { coreActions } from "./gtm/core";
import { creativeActions } from "./gtm/creatives";
import { infographicActions } from "./gtm/infographics";
import { newsletterActions } from "./gtm/newsletter";
import { socialActions } from "./gtm/social";
import { postFlags } from "./gtm/shared";
import { slotsAhead } from "./gtm/schedule";
import type { Gtm } from "./gtm/types";
import { linkedinAnalytics } from "./gtm-kit";

export type { Brand, Campaign, Creative, Flag, Gtm, ImageGen, Issue, MadeAd, NlList, Person, Post, Product, Shoot, SizeId, Viral } from "./gtm/types";
export { atLabel, gtmLoaded, gtmNow, gtmSnapshot, today } from "./gtm/state";
export { ideaPool } from "./gtm/shared";
export { nextFreeSlot } from "./gtm/schedule";
export { allSlots, cantSend, consistency, dayLabel, fromLabel, kindLabel, slidesOfPost, slotLabel, team, whoOf, type CWeek } from "./gtm/schedule";
export { useGtm } from "./gtm/hooks";

// ---- actions ------------------------------------------------------------------------------------------------------
export const gtm = { ...coreActions, ...brandActions, ...socialActions, ...infographicActions, ...creativeActions, ...newsletterActions };

export const helpersGtm = { postFlags, slotsAhead: (g: Gtm) => slotsAhead(g, 2) };
export { linkedinAnalytics };
