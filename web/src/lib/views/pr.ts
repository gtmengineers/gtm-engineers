// Pr's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the
// pattern). Moved from lib/data/demo/pr.ts unchanged: the demo passes the fixtures, the server passes the company's
// warehouse records of the same names (pipeline/views/areas.ts).
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { PrJournalistCard } from "@/contracts/pr";
import type { TablePage } from "@/contracts/shape";
import type { Journalist } from "@/app/agent/pr/_ui/data";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { AreaDef, Toolkit } from "./toolkit";
import { mediaKit } from "./media";

export type PrFixtures = Pick<typeof import("@/app/agent/pr/_ui/data"), "COVERAGE" | "GUEST" | "IDEAS" | "JOURNALISTS" | "LISTS" | "MORE_JOURNALISTS" | "PITCH" | "PITCHES" | "PODCASTS" | "SPOKES" | "WORK"> & { MEDIA_PROFILES: Record<string, ProfileSpec>; DISMISSED?: string[] };

export function buildPr(F: PrFixtures, tk: Toolkit): AreaDef {
  const { COVERAGE, GUEST, IDEAS, JOURNALISTS, LISTS, MORE_JOURNALISTS, PITCH, PITCHES, PODCASTS, SPOKES, WORK, MEDIA_PROFILES } = F;
  const { page, changed } = tk;
  const { mediaHome, mediaProfile } = mediaKit(tk, MEDIA_PROFILES);
const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, isNum = false): TCol => ({ id, label, kind, width, num: isNum });
function tablePage(name: string, noun: [string, string], columns: TCol[], list: Record<string, string | number>[]): TablePage {
  const rows: TRow[] = list.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
  return page({ name, noun, total: rows.length, columns }, rows);
}

const opening = (j: Journalist) => PITCH.openings.find((o) => o.jid === j.id) ?? null;
const won = (j: Journalist) => COVERAGE.find((c) => c.pitch.includes(`(${j.name})`));
const emailText = (j: Journalist) => (j.email === "found" ? "found" : j.email === "none" ? "none found · not charged" : "not looked up · $0.01 to find");
const firstName = (j: Journalist) => j.name.split(" ")[0]!;
const emailOf = (j: Journalist) => `${firstName(j).toLowerCase()}@${j.outlet.toLowerCase().replace(/[^a-z]/g, "")}.com`;

function card(j: Journalist): PrJournalistCard {
  const o = opening(j), w = won(j);
  return {
    ...j,
    facts: [
      { label: "Latest", text: `${j.latest} · ${j.latestDate}` },
      { label: "Email", text: emailText(j) },
      { label: "Pitched", text: o ? (o.approved ? "EU AI Act · opening approved" : "EU AI Act · needs your look") : j.cool ? `cool-down until ${j.cool}` : "not yet" },
      ...(w ? [{ label: "Coverage", text: `${w.outlet} · ${w.date}` }] : []),
    ],
  };
}

// Dismissed story ideas: the company's own list (records `pr.DISMISSED`); the demo starts with none and keeps them here.
  let dismissed = new Set<string>(F.DISMISSED ?? []);

  const def: AreaDef = {
  views: {
    "pr.home": () => mediaHome(WORK),
    "pr.profile": () => mediaProfile("pr"),
    "pr.ideas": () => {
      const shown = IDEAS.filter((i) => !dismissed.has(i.id));
      return page({ total: IDEAS.length, shown: shown.length, freshest: shown[0]?.fresh ?? null, outlets: new Set(shown.map((i) => i.outlet)).size, topics: "contract AI, legal ops, procurement", findPrice: "$0.01" },
        IDEAS.map((i) => ({ ...i, dismissed: dismissed.has(i.id) })));
    },
    "pr.journalists": () => {
      const rows = JOURNALISTS.map(card);
      return page({ total: rows.length, emails: rows.filter((j) => j.email === "found").length, inPitch: rows.filter((j) => opening(j)).length, following: rows.filter((j) => j.lists.length > 0).length, findPrice: "$0.03", emailPrice: "$0.01 a found email" }, rows);
    },
    "pr.pitches": () => {
      const sent = PITCHES.filter((p) => p.sent !== "Not sent");
      const draft = PITCHES.find((p) => p.sent === "Not sent");
      return page({ total: PITCHES.length, sent: sent.length, to: sent.reduce((s, p) => s + p.n, 0), opened: sent.reduce((s, p) => s + p.opened, 0), replied: sent.reduce((s, p) => s + p.replied, 0), waiting: draft ? 1 : 0, draftTitle: draft?.title ?? null }, PITCHES);
    },
    "pr.coverage": () => {
      const articles = COVERAGE.filter((c) => c.kind === "Article").length;
      return page({ total: COVERAGE.length, articles, podcasts: COVERAGE.length - articles, latestOutlet: COVERAGE[0]?.outlet ?? "", latestDate: COVERAGE[0]?.date ?? "", checkPrice: "$0.02" }, COVERAGE);
    },
    "pr.find": () => page({ ideas: IDEAS, journalists: JOURNALISTS, more: MORE_JOURNALISTS, podcasts: PODCASTS, lists: LISTS, coverage: COVERAGE }),
    "pr.pitch": () => page({ subject: PITCH.subject, body: PITCH.body, openings: PITCH.openings, journalists: JOURNALISTS, pitches: PITCHES, guest: GUEST, spokes: [...SPOKES] }),
    "pr.spokes": () => page({ count: SPOKES.length }, [...SPOKES]),
  },
  things: {
    "pr.journalist": (id) => {
      const j = JOURNALISTS.find((x) => x.id === id) ?? JOURNALISTS[0]!;
      const o = opening(j);
      const open = o ? [{ id: "pc1", title: PITCHES[0]!.title, sent: "Not sent", status: o.approved ? "Opening approved" : "Needs your look" }] : [];
      const sent = PITCHES.slice(1).filter((p) => j.lists.includes(p.list)).map((p) => ({ id: p.id, title: p.title, sent: p.sent, status: p.next }));
      return page({
        journalist: j, email: j.email === "found" ? emailOf(j) : j.email === "none" ? "none found · not charged" : "not looked up · $0.01 to find", opening: o,
        articles: [{ id: "a1", t: j.latest, date: j.latestDate }, { id: "a2", t: "How small legal teams buy software now", date: "Nov 19" }, { id: "a3", t: "The year contract AI got a budget line", date: "Nov 4" }],
        pitches: [...open, ...sent],
        coverage: COVERAGE.filter((c) => c.pitch.includes(`(${j.name})`)),
      });
    },
  },
  lists: {
    "pr.legalPress": () => tablePage("Legal tech press", ["journalist", "journalists"], [col("name", "Journalist", "person", 170), col("outlet", "Outlet", "text", 160), col("beat", "Beat", "text", 200), col("latest", "Latest article", "text", 300), col("email", "Email", "pick", 100)],
      JOURNALISTS.map((j) => ({ name: j.name, outlet: j.outlet, beat: j.beat, latest: j.latest, email: j.email === "found" ? "Found" : "None" }))),
  },
  actions: {
    "pr.dismissIdea": ({ id }) => { dismissed = new Set([...dismissed, id]); changed(["view", "pr.ideas"]); return { dismissed: id }; },
    "pr.restoreIdea": ({ id }) => { dismissed = new Set([...dismissed].filter((x) => x !== id)); changed(["view", "pr.ideas"]); return { restored: id }; },
    "pr.checkCoverage": () => ({ checking: true, readyIn: "about a minute" }),
    "pr.tool.news": (v) => tablePage(`News · ${v.q}`, ["article", "articles"], [col("title", "Headline", "text", 360), col("outlet", "Outlet", "text", 150), col("fresh", "When", "text", 90)],
      IDEAS.map((i) => ({ title: i.headline, outlet: i.outlet, fresh: i.fresh }))),
  },
};
  return def;
}
