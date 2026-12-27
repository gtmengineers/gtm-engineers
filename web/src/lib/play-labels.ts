const WEBHOOK_LABEL: Record<string,string> = { precall: "When a meeting is booked", inbound: "When a form is filled", visitors: "When a visitor is identified" };
import type { Trigger } from "@/pipeline/plays/templates";
export const triggerLabel = (t: Trigger | null | undefined, template?: string) => !t ? "" :
  t.type === "manual" ? "Run when you start it" : t.type === "csv" ? "When you upload a CSV" : t.type === "webhook" ? WEBHOOK_LABEL[template ?? ""] ?? "When a form is filled or a meeting is booked" :
  t.type === "schedule" ? `Every ${t.every === "daily" ? "day" : t.every === "monthly" ? "month" : "week"}` :
  `${t.only_new ? "New members of" : "Every " + (t.every === "daily" ? "day" : t.every === "monthly" ? "month" : "week") + " over"} a segment`;
export function templateNeeds(t: { questions?: { field: string }[] }): string[] {
  const f = new Set((t.questions ?? []).map((q) => q.field));
  return [f.has("send") && "Smartlead or Instantly", f.has("slack") && "Slack", f.has("crm") && "HubSpot or Salesforce"].filter(Boolean) as string[];
}