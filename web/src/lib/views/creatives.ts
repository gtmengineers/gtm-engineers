// Creatives's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the
// pattern). Moved from lib/data/demo/creatives.ts unchanged: the demo passes the fixtures, the server passes the company's
// warehouse records of the same names (pipeline/views/areas.ts).
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { TablePage } from "@/contracts/shape";

import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { AreaDef, Toolkit } from "./toolkit";
import { mediaKit } from "./media";

export type CreativesFixtures = Pick<typeof import("@/app/agent/creatives/_ui/adlib"), "LIB" | "LIB_COMPANIES" | "LIB_GROUPS" | "LIB_STAGES" | "LIB_TOTAL"> & Pick<typeof import("@/app/agent/creatives/_ui/data"), "APPROVED" | "CLIPS" | "FX_CREDIT" | "IDEAS" | "MOMENTS" | "PICS" | "PRESENTERS" | "SHOTS" | "SIZES" | "SWIPES" | "WORK"> & { MEDIA_PROFILES: Record<string, ProfileSpec> };

export function buildCreatives(F: CreativesFixtures, tk: Toolkit): AreaDef {
  const { LIB, LIB_COMPANIES, LIB_GROUPS, LIB_STAGES, LIB_TOTAL, APPROVED, CLIPS, FX_CREDIT, IDEAS, MOMENTS, PICS, PRESENTERS, SHOTS, SIZES, SWIPES, WORK, MEDIA_PROFILES } = F;
  const { page } = tk;
  const { mediaHome, mediaProfile } = mediaKit(tk, MEDIA_PROFILES);
const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, isNum = false): TCol => ({ id, label, kind, width, num: isNum });
function tablePage(name: string, noun: [string, string], columns: TCol[], list: Record<string, string | number>[]): TablePage {
  const rows: TRow[] = list.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
  return page({ name, noun, total: rows.length, columns }, rows);
}
const PROVEN = 10;
/** The video editor's "start from a look" choices. */
const LOOKS_VIDEO = [
  { t: "Like a reel I love", s: "Paste a link · $0.0015 to read it", img: "/video/fx/kinetic-type-swap.jpg" },
  { t: "Like my last video", s: "Renewals in 42 seconds", img: "/video/fx/word-pop-line.jpg" },
  { t: "Let Claude decide", s: "From your clip and brand", img: "/video/fx/k-masthead.jpg" },
  { t: "Saved look: Fernway bold", s: "Navy boxes, word pop", img: "/video/fx/headline-slam.jpg" },
];
const LOOKS = ["Data / chart", "Photo of people", "Text only", "Illustration", "Product UI"];

  const def: AreaDef = {
  views: {
    "creatives.home": () => mediaHome(WORK),
    "creatives.profile": () => mediaProfile("creatives"),
    "creatives.maker": () => page({
      ideas: IDEAS, pics: PICS, sizes: SIZES,
      chartStart: LIB.find((a) => a.look === "Data / chart") ?? LIB[0]!,
      proven: LIB.filter((a) => a.runsAs >= PROVEN).slice(0, 6),
      approved: APPROVED.length, approvedSizes: new Set(APPROVED.map((a) => a.ratio)).size, picPrice: "$0.01",
    }),
    "creatives.library": (params) => {
      const group = String(params.group ?? "All"), stage = String(params.stage ?? "All"), proven = !!params.proven;
      const list = LIB.filter((a) => (group === "All" || a.group === group) && (stage === "All" || a.stage === stage) && (!proven || a.runsAs >= PROVEN));
      return page({ total: LIB_TOTAL, companies: LIB_COMPANIES, groups: LIB_GROUPS, stages: LIB_STAGES, consideration: LIB_STAGES.Consideration ?? 0, shown: LIB.length, proven: LIB.filter((a) => a.runsAs >= PROVEN).length }, list);
    },
    "creatives.approved": () => {
      const pictures = APPROVED.filter((a) => a.kind === "Picture").length;
      return page({ total: APPROVED.length, pictures, videos: APPROVED.length - pictures, places: new Set(APPROVED.flatMap((a) => a.where.split(" · "))).size, latest: APPROVED[0]?.when ?? "" }, APPROVED);
    },
    "creatives.swipes": () => page({
      total: SWIPES.length, boards: new Set(SWIPES.map((s) => s.board)).size, sources: new Set(SWIPES.map((s) => s.from.split(" · ")[0])).size,
      examples: Object.fromEntries(LOOKS.map((l) => [l, LIB.filter((a) => a.look === l).slice(0, 2)])), fallback: LIB[0]!,
    }, SWIPES),
    "creatives.video": () => page({ shots: SHOTS, moments: MOMENTS, clips: CLIPS, presenters: PRESENTERS, looks: CLIPS.length || APPROVED.length ? LOOKS_VIDEO : LOOKS_VIDEO.filter((l) => !/^(Saved look|Like my last video)/.test(l.t)), credit: FX_CREDIT }),
  },
  lists: {
    "creatives.approvedList": () => tablePage("Approved creatives", ["creative", "creatives"], [col("name", "Creative", "text", 280), col("kind", "Kind", "pick", 100), col("size", "Size", "text", 90), col("where", "Where it runs", "text", 180), col("when", "Approved", "text", 100)],
      APPROVED.map((a) => ({ name: a.ad.headline, kind: a.kind, size: a.ratio, where: a.where, when: a.when }))),
  },
  actions: {
    "creatives.tool.adlib": (v) => tablePage(`Ads · ${v.q}`, ["ad", "ads"], [col("company", "Company", "text", 150), col("headline", "Headline", "text", 340), col("stage", "Stage", "pick", 130), col("runs", "Ran as", "number", 90, true)],
      ([["1Password", "Govern AI agents with intent-based access", "Consideration", 24], ["Okta", "Deploy secure AI agents fast", "Awareness", 18], ["Vanta", "SOC 2 in weeks, not months", "Conversion", 31], ["Drata", "Continuous compliance, explained", "Consideration", 12]] as [string, string, string, number][]).map(([company, headline, stage, runs]) => ({ company, headline, stage, runs }))),
    "creatives.tool.resize": (v) => tablePage(`Sizes · ${v.pic}`, ["size", "sizes"], [col("size", "Size", "text", 120), col("where", "Where", "text", 200), col("state", "State", "pick", 120)],
      [["1:1", "LinkedIn · Meta feed", "Made"], ["4:5", "LinkedIn · Meta feed", "Made"], ["1.91:1", "LinkedIn · Google display", "Made"], ["9:16", "Meta stories", "Made"]].map(([size, where, state]) => ({ size: size!, where: where!, state: state! }))),
  },
};
  return def;
}
