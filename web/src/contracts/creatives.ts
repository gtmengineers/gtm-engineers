// Contracts for the Creatives area: the response types its screens read (augmenting contracts/shape.ts) and the
// runtime list used by check:contracts, check:data and -endpoint-list.md.
import type { AdSpec } from "@/app/agent/linkedin/_shared/visuals";
import type { LibAd } from "@/app/agent/creatives/_ui/adlib";
import type { MediaHomeView, MediaProfileView } from "./linkedin";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

export type { LibAd };
export type CrApproved = { id: string; ad: AdSpec; ratio: "1:1" | "4:5" | "1.91:1" | "9:16"; where: string; kind: "Picture" | "Video"; when: string };
export type CrSwipe = { id: string; title: string; board: string; tags: string[]; from: string; why: string };
export type CrIdea = { id: string; title: string; why: string; quote: string; on: boolean };
export type CrPic = { idea: string; ad: AdSpec; check?: "spelling" | "logo" };
export type CrSize = { id: string; label: string; ratio: "1:1" | "4:5" | "1.91:1" | "9:16" };

/** The maker's data: ideas, pictures, sizes and the library ads it can start from. */
/** The ad maker and the Make view's focus line in one response (one request when Make opens). */
export type CrMakerView = Page<{ ideas: CrIdea[]; pics: CrPic[]; sizes: CrSize[]; chartStart: LibAd; proven: LibAd[]; approved: number; approvedSizes: number; picPrice: string }>;
export type CrLibraryView = Page<{
  total: number; companies: number; groups: Record<string, number>; stages: Record<string, number>;
  consideration: number; shown: number; proven: number;
}, LibAd>;
export type CrApprovedView = Page<{ total: number; pictures: number; videos: number; places: number; latest: string }, CrApproved>;
export type CrSwipesView = Page<{ total: number; boards: number; sources: number; examples: Record<string, LibAd[]>; fallback: LibAd }, CrSwipe>;
export type CrVideoView = Page<{
  shots: { t: string; who: string; line: string; big: string; how: string; img: string }[];
  moments: { t: string; line: string; fx: string; img: string }[];
  clips: { t: string; at: string; len: string; keep: boolean; img: string }[];
  presenters: { name: string; sub: string; photo: string }[];
  looks: { t: string; s: string; img: string }[];
  credit: string;
}>;

declare module "./shape" {
  interface ViewContracts {
    "creatives.home": MediaHomeView;
    "creatives.profile": MediaProfileView;
    "creatives.maker": CrMakerView;
    "creatives.library": CrLibraryView;
    "creatives.approved": CrApprovedView;
    "creatives.swipes": CrSwipesView;
    "creatives.video": CrVideoView;
  }
  interface ListContracts {
    "creatives.approvedList": TablePage;
  }
  interface ActionContracts {
    "creatives.tool.adlib": Action<Record<string, string>, TablePage>;
    "creatives.tool.resize": Action<Record<string, string>, TablePage>;
    /** Approve in the maker: the ideas, the pictures, or one creative (it joins Approved creatives). */
    "creatives.approve": Action<{ what: "ideas" | "pictures" | "creative"; ad?: CrApproved["ad"]; ratio?: CrApproved["ratio"]; where?: string; kind?: CrApproved["kind"] }, { ok: true; approvedId?: string }>;
  }
}

export const creativesContracts: AreaContracts = {
  area: "creatives",
  views: {
    "creatives.home": { summary: ["needs", "running", "waiting", "scheduled", "done", "total"], note: "Creatives's Work rows and counts (agents list, Waiting on you, Work panel)" },
    "creatives.profile": { summary: ["profile"], note: "Creatives's profile card" },
    "creatives.maker": { summary: ["ideas", "pics", "sizes", "chartStart", "proven", "approved", "approvedSizes", "picPrice"], note: "The ad maker's ideas, pictures, sizes and library starts" },
    "creatives.library": { summary: ["total", "companies", "groups", "stages", "consideration", "shown", "proven"], note: "Creatives › Ad library (params: group, stage, proven)" },
    "creatives.approved": { summary: ["total", "pictures", "videos", "places", "latest"], note: "Creatives › Approved" },
    "creatives.swipes": { summary: ["total", "boards", "sources", "examples", "fallback"], note: "Creatives › Swipe files" },
    "creatives.video": { summary: ["shots", "moments", "clips", "presenters", "looks", "credit"], note: "Video editor, presenter and webinar clips" },
  },
  lists: {
    "creatives.approvedList": { summary: ["name", "noun", "total", "columns"], note: "Library › Creatives: approved creatives" },
  },
  actions: {
    "creatives.approve": { note: "Approve ideas, pictures or a creative in the maker" },
    "creatives.tool.adlib": { price: "Included", note: "Tool: ad library search", sample: { q: "security", stage: "Any" } },
    "creatives.tool.resize": { price: "$0.01 a size", note: "Tool: resize to every size", sample: { pic: "SOC 2 in a day, not a quarter" } },
  },
};
