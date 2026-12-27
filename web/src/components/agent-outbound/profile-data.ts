// @demo-data — Outbound's profile: one kit ProfileCard, filled from here. Demo data for Fernway.
import type { ProfileSpec } from "@/components/agent-ui/kit";

export const OUTBOUND_PROFILE: ProfileSpec = {
  job: "Finds the right people, writes to them in your voice, and books meetings for Jordan's team.",
  budget: { approved: 20, used: 6.4, by: "Jordan Lee", atLimit: "stops and asks you" },
  onOwn: ["Sort replies into interested, not now and opt-outs", "Check sending domains every morning", "Remove duplicates and people already in HubSpot", "Verify emails before anything is sent"],
  asks: [{ what: "Send emails", who: "Sarah" }, { what: "Turn on a play", who: "Jordan" }, { what: "Spend outside a plan", who: "Sarah" }, { what: "Add a new inbox", who: "Jordan" }],
  never: ["Name a competitor without your yes", "Send from an unwarmed inbox", "Email someone who opted out", "Write to more than 50 people a day from one inbox"],
  skills: [
    { name: "Cold email", source: "marketingskills · Corey Haines (MIT)" },
    { name: "Email sequence", source: "marketingskills · Corey Haines (MIT)" },
    { name: "Reply sorting", source: "GTM Engineers" },
  ],
  tools: [
    { name: "Instantly", state: "connected", for: "Sends the sequences" },
    { name: "HubSpot", state: "connected", for: "Checks who's already a contact; logs meetings" },
    { name: "Apollo", state: "connected", for: "Finds people and work emails" },
    { name: "LinkedIn", state: "connected", for: "Checks job titles" },
    { name: "Smartlead", state: "later", for: "a second sender" },
  ],
  schedules: [
    { what: "Hiring-signal outbound", when: "Mondays 8:00", price: "$1.10 a run" },
    { what: "Domain check", when: "Every day 5:30" },
    { what: "Reply sorting", when: "Every hour, 8:00–18:00" },
  ],
  settings: { notifications: "Replies and approvals · email and in the app", voice: "Short, plain, no hype · from Company › Voice" },
  alerts: { events: ["A hot reply arrives", "A domain check fails", "Emails are held for fixes", "A meeting is booked"], rules: [{ id: "hot", event: "A hot reply arrives", timing: "Within 5 min", where: ["app", "email"], on: true }, { id: "domain", event: "A domain check fails", timing: "Right away", where: ["email"], on: true }] },
};
