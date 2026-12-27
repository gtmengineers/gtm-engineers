"use client";
// ABM, the demo: targets are Outbound's account records with ABM fields (tier, owner, stage, score, program) and
// buying committees are Outbound's person records; only the ABM layer is kept here. Live uses the /api/abm routes.
// The store is split by job under lib/abm/; this file is the entry point, so importers keep using "@/lib/abm".
export { ROLES, ROLE_LABEL, OWNERS, industryOf } from "./abm-kit";
export { CUSTOMERS, FOUNDER_POSTS } from "./demo-lazy";
export type { AbmSettings, AbmState, Account, Asset, AssetKind, Campaign, Draft, PageVersion, Person, Play, PlayKind, Program, Provider, Role, Run, Signal, SignalKind, Stage, Task, Tier, Touch, Visitor, WeightKey } from "./abm/types";
export { KIND_LABEL, MAX_COMPANIES, MIN_AUDIENCE, MIN_DAILY, SENIORITY, STAGE_LABEL, STAGES, WEIGHT_LABEL } from "./abm/types";
export { abmLoaded, abmOffline, abmSnapshot, syncDemo } from "./abm/state";
export { accOf, activePrograms, agoLabel, daysAgo, money, personOf, programOf, reachable, shortDate, targets } from "./abm/helpers";
export { committee, daysInStage, decay, decayLabel, moved, points, scoreAt, stageAt, topSignal, trend, type Move } from "./abm/score";
export { blockedWhy, draftChecks, fill, MAX_WORDS, proofLine, words } from "./abm/guard";
export { abmTodos, type Todo } from "./abm/todos";
export { accountReach, accountResults, audience, CLUSTER_MAX, CLUSTER_MIN, clusterCampaign, clusterOf, committeeTitles, oneCampaign } from "./abm/ads";
export { assetChecks, pageOf, pageScopeOf } from "./abm/pages";
export { engagedSince, programCheck, programExit } from "./abm/programs";
export { abm, isFinding } from "./abm/actions";
export { useAbm } from "./abm/hooks";
