// The one-sentence opening, as plain text (no React), so scene lists and scripts can use it too.
import { t } from "@/lib/i18n";
/** "Morning", "Afternoon" or "Evening" for a time (America/New_York unless the caller passes a time already local). */
export function dayPart(now: Date = new Date()): "Morning" | "Afternoon" | "Evening" {
  const h = now.getHours();
  return h < 12 ? "Morning" : h < 18 ? "Afternoon" : "Evening";
}

/** The one-sentence opening. `needs`: a list of what's waiting follows it, named one by one; never only a count, which
 *  says nothing about what they are. */
export function greetingLine(first: string, needs = 0, now?: Date): string {
  const part = dayPart(now);
  const hi = first
    ? part === "Morning" ? t("Morning, {name}.", { name: first }) : part === "Afternoon" ? t("Afternoon, {name}.", { name: first }) : t("Evening, {name}.", { name: first })
    : part === "Morning" ? t("Morning.") : part === "Afternoon" ? t("Afternoon.") : t("Evening.");
  return needs ? `${hi} ${t("This is waiting for you:")}` : hi;
}
