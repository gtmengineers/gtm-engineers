// Newsletter's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the
// pattern). Moved from lib/data/demo/newsletter.ts unchanged: the demo passes the fixtures, the server passes the company's
// warehouse records of the same names (pipeline/views/areas.ts).

import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { AreaDef, Toolkit } from "./toolkit";
import { mediaKit } from "./media";

export type NewsletterFixtures = Pick<typeof import("@/app/agent/newsletter/_ui/data"), "LINKS" | "MONTHS" | "NL" | "PLAN_ITEMS" | "PREVIEW_TEXT" | "SEGMENTS" | "SENT" | "SUBJECTS" | "WORK"> & { MEDIA_PROFILES: Record<string, ProfileSpec> };

export function buildNewsletter(F: NewsletterFixtures, tk: Toolkit): AreaDef {
  const { LINKS, MONTHS, NL, PLAN_ITEMS, PREVIEW_TEXT, SEGMENTS, SENT, SUBJECTS, WORK, MEDIA_PROFILES } = F;
  const { page } = tk;
  const { col, mediaHome, mediaProfile, tablePage } = mediaKit(tk, MEDIA_PROFILES);
const nl = () => ({ ...NL });
const next = () => ({ n: 8, t: PLAN_ITEMS.find((i) => i.lead)?.t ?? "", d: NL.next.split(",")[0]! });
const SENT_BLANK = { n: 0, t: "", d: "", to: 0, clicks: 0, rate: "0%" };
const rate = (s: (typeof SENT)[number]) => Number(s.rate.replace("%", ""));
const months = (): [string, number][] => MONTHS.map(([m, n]) => [m, n]);

  const def: AreaDef = {
  views: {
    "newsletter.home": () => mediaHome(WORK),
    "newsletter.profile": () => mediaProfile("newsletter"),
    "newsletter.issue": () => page({
      nl: nl(), next: next(), subjects: SUBJECTS.map((s) => ({ ...s })), previewText: PREVIEW_TEXT,
      itemsIn: PLAN_ITEMS.filter((i) => i.on).length, itemsTotal: PLAN_ITEMS.length, lead: PLAN_ITEMS.find((i) => i.lead)?.t ?? null,
    }, PLAN_ITEMS),
    "newsletter.issues": () => page({
      sent: SENT.length, total: SENT.length + 1,
      avgRate: (SENT.reduce((s, x) => s + rate(x), 0) / Math.max(1, SENT.length)).toFixed(1),
      next: next(),
    }, SENT),
    "newsletter.subscribers": () => {
      const rows = SEGMENTS.map(([seg, n, rule]) => ({ seg, n, rule }));
      return page({ total: rows.reduce((s, r) => s + r.n, 0), added: (MONTHS.at(-1)?.[1] ?? 0) - (MONTHS.at(-2)?.[1] ?? 0), segments: rows.length, tool: NL.tool, months: months() }, rows);
    },
    "newsletter.results": () => {
      // A new company has sent nothing yet: an empty issue's numbers, zeros.
      const blank = { ...SENT_BLANK }, last = SENT[0] ?? blank, prev = SENT[1] ?? blank;
      const now = MONTHS.at(-1)?.[1] ?? 0, before = MONTHS.at(-2)?.[1] ?? 0;
      return page({
        subscribers: now, subscribersChange: before ? Math.round(((now - before) / before) * 1000) / 10 : 0, months: months(),
        last, prev, clicksChange: last.clicks - prev.clicks, rateChange: Math.round((rate(last) - rate(prev)) * 10) / 10,
        links: LINKS.map((l) => ({ ...l })), tool: NL.tool,
      }, SENT);
    },
  },
  lists: {
    "newsletter.libraryIssues": () => tablePage(`${NL.name || "Newsletter"} issues`, ["issue", "issues"], [col("n", "#", "number", 60, true), col("t", "Subject", "text", 320), col("d", "Sent", "text", 100), col("to", "Sent to", "number", 100, true), col("clicks", "Clicks", "number", 90, true), col("rate", "Click rate", "number", 100, true)],
      [...(SENT.length ? [{ n: 8, t: "Your clause library is lying to you", d: "Plan waits for you", to: "—", clicks: "—", rate: "—" }] : []), ...SENT.map((s) => ({ n: s.n, t: s.t, d: s.d, to: s.to, clicks: s.clicks, rate: s.rate }))]),
  },
};
  return def;
}
