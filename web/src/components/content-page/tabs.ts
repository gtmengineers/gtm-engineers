// The record page's tabs: which ones a page shows at its stage.
import type { Page } from "@/lib/types";
import { canRepurpose } from "./repurpose";

export type Tab = "brief" | "draft" | "repurpose" | "performance" | "history";

export const TAB_LABEL: Record<Tab, string> = { brief: "Brief", draft: "Draft", repurpose: "Repurpose", performance: "Performance", history: "History" };
/** Only the tabs that have something in them at this stage. */
export function tabsFor(p: Page): Tab[] {
  const t: Tab[] = ["brief"];
  if (p.versions.length > 0 || ["writing", "review", "changes", "approved", "pr", "published"].includes(p.state)) t.push("draft");
  if (canRepurpose(p)) t.push("repurpose");
  if (p.state === "published") t.push("performance");
  t.push("history");
  return t;
}
