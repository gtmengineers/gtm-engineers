// Every area's contracts in one list (check:contracts, check:data and the endpoint list read it).
import type { AreaContracts } from "./shape";
import { abmContracts } from "./abm";
import { adsContracts } from "./ads";
import { creativesContracts } from "./creatives";
import { frameContracts } from "./frame";
import { linkedinContracts } from "./linkedin";
import { newsletterContracts } from "./newsletter";
import { outboundContracts } from "./outbound";
import { prContracts } from "./pr";
import { searchContracts } from "./search";

export * from "./shape";
export const ALL_CONTRACTS: AreaContracts[] = [frameContracts, searchContracts, abmContracts, outboundContracts, linkedinContracts, newsletterContracts, creativesContracts, prContracts, adsContracts];
