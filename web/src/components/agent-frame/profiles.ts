import { t, tx } from "@/lib/i18n";
// @demo-data — Chief of staff's profile and the profile of an agent added from a skill: the kit ProfileCard's data.
import type { ProfileSpec } from "@/components/agent-ui/kit";
import type { CustomAgent } from "@/contracts/frame";
import { TOOL_WORDS } from "./frame-api";

export const CHIEF_PROFILE: ProfileSpec = {
  job: "Sees every agent's work, tells you what needs you, and writes the Monday review.",
  budget: { approved: 10, used: 1.2, by: "Sarah Kim", atLimit: "stops and asks you" },
  onOwn: ["Gather what needs you from every agent", "Write the Monday review with 3 moves", "Remind people about approvals"],
  asks: [{ what: "Start another agent's paid flow", who: "Sarah" }, { what: "Invite a teammate", who: "Sarah" }],
  never: ["Spend past an agent's budget", "Approve anything for you"],
  skills: [{ name: "Weekly review", source: "GTM Engineers" }, { name: "Marketing plan", source: "marketingskills · Corey Haines (MIT)" }],
  tools: [{ name: "Slack", state: "later", for: "the Monday review in a channel" }, { name: "Gmail", state: "connected", for: "Reminders" }],
  schedules: [{ what: "Monday review", when: "Mondays 7:00", price: "$0.15 a run" }],
  settings: { notifications: "What needs you · every morning 8:00", voice: "Short, plain, no hype · from Company › Voice" },
  alerts: { events: ["Something needs you", "An agent stops", "Spend passes a budget"], rules: [{ id: "needs", event: "Something needs you", timing: "In the morning summary", where: ["app", "email"], on: true }] },
};

/** An added agent's profile from what was approved on its review screen. */
export function customProfile(a: CustomAgent): ProfileSpec {
  return {
    job: a.does[0] ?? t("Added from a skill."),
    budget: { approved: 5, used: 0, by: t("You"), atLimit: t("stops and asks you") },
    onOwn: a.does.slice(0, 3),
    asks: [{ what: t("Anything that writes, posts or sends"), who: t("You") }, ...(a.update ? [{ what: t("Use version {value1} of its skill", { value1: a.update.version }), who: t("You") }] : [])],
    never: [t("Use a tool you didn't allow"), t("Run anywhere but its own agent computer")],
    skills: a.skill ? [{ name: a.name, source: `${a.skill.author} · ${a.skill.version}` }] : [],
    tools: a.tools.map((t) => ({ name: tx(TOOL_WORDS[t].label), state: "connected" as const, for: tx(TOOL_WORDS[t].line) })),
    schedules: [],
    settings: { notifications: t("When it finishes · in the app"), voice: t("Short, plain, no hype · from Company › Voice") },
  };
}
