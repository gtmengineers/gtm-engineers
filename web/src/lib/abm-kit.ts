// ABM helpers that are real logic, not demo data: live uses them too, so they never sit in lib/abm-demo.ts, which
// only demo mode downloads (lib/demo-lazy.ts). No "use client": the server imports roleFromTitle.
import type { Role } from "./abm";

export const DAY = 864e5;

export const ROLES: Role[] = ["Champion", "Economic buyer", "Technical", "Legal / procurement", "User"];
export const ROLE_LABEL: Record<Role, string> = { Champion: "Champion", "Economic buyer": "Economic buyer", Technical: "Technical", "Legal / procurement": "Procurement", User: "User" };
/** A role from a title, for Outbound people that weren't added as committee members (same rule as the server's judge). */
export function roleFromTitle(t = ""): Role | undefined {
  if (/\b(ceo|founder|cfo|coo|vp|chief|finance director)\b/i.test(t)) return "Economic buyer";
  if (/counsel|legal|procure/i.test(t)) return "Legal / procurement";
  if (/\b(cto|it|engineer|systems|security)\b/i.test(t)) return "Technical";
  if (/head of|director|lead/i.test(t)) return "Champion";
  return t ? "User" : undefined;
}

const IND: Record<string, string> = { Logistics: "Logistics", Health: "Healthcare", Capital: "Financial services", Software: "Software", Labs: "Software", Systems: "Software", Group: "Professional services", Partners: "Professional services", Works: "Manufacturing", Studio: "Agencies" };
/** A record's industry, or one read from its name when it has none ("Copper Logistics" → Logistics). */
export const industryOf = (name: string, given?: string | null) => given || IND[name.split(" ").at(-1) ?? ""] || "Software";

/** The demo workspace's account owners. Kept here, not in abm-demo, because ABM's starting settings (lib/abm.tsx, built
 *  on every page, live too) list them. */
export const OWNERS = ["Dana O.", "Marcus L.", "Ivy K."];
