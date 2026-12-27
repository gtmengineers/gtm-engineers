// What the media agents (LinkedIn, Newsletter, Creatives, PR & Media, Ads) share in their view builders: `<agent>.home`
// from Work rows, `<agent>.profile` from the media profiles, and the small table answer. Moved from lib/data/demo/
// linkedin.ts.
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { MediaHomeView, MediaWorkRow } from "@/contracts/linkedin";
import type { TablePage } from "@/contracts/shape";
import type { Toolkit } from "./toolkit";

export function mediaKit({ page }: Toolkit, profiles: Record<string, ProfileSpec>) {
  /** `<agent>.home` from an agent's Work rows. */
  function mediaHome(work: MediaWorkRow[]): MediaHomeView {
    const n = (g: MediaWorkRow["group"]) => work.filter((w) => w.group === g).length;
    return page({ needs: n("needs"), running: n("running"), waiting: n("waiting"), scheduled: n("scheduled"), done: n("done"), total: work.length }, work);
  }
  /** `<agent>.profile` from the shared media profiles. */
  const mediaProfile = (key: string) => page({ profile: profiles[key]! });
  const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, num = false): TCol => ({ id, label, kind, width, num });
  /** A table endpoint's answer (TablePage) from columns and plain rows. */
  function tablePage(name: string, noun: [string, string], columns: TCol[], rows: Record<string, string | number>[], total = rows.length): TablePage {
    const r: TRow[] = rows.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
    return page({ name, noun, total, columns }, r);
  }
  return { mediaHome, mediaProfile, col, tablePage };
}
