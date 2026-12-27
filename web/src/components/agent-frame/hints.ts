import { msg } from "@/lib/i18n";
// The frame's and every agent's hover words, registered once with the kit's HintLayer. Each agent's own
// words live in its folder (agent-abm/hints.ts, agent-outbound/hints.ts, agent-search/hints.ts, app/agent/linkedin/_shared/hints.ts)
// and are imported here so they load on every agent page.
import { addHints } from "@/components/agent-ui/kit";
import "@/components/agent-abm/hints";
import "@/components/agent-outbound/hints";
import "@/components/agent-search/hints";
import "@/app/agent/linkedin/_shared/hints";

addHints({
  "Chat with your team": msg("Starts a chat with people and agents together. @ someone to bring them in."),
  "Add an agent": msg("Adds a teammate from a skill or from a description. Nothing runs until you review it."),
  "Members": msg("Who's in this chat. Add or remove people and agents."),
  "Approve": msg("Says yes. It goes ahead now; you can undo for a few seconds."),
  "Needs your yes": msg("An agent is waiting on you before it can go on."),
  "Hand-off": msg("One agent passed work to another. Open it to see what was handed over."),
  "Win": msg("Something good came out of the work. Open it to see where it came from."),
  "Reply in thread": msg("Answers this message on the right without filling the main chat."),
  "Run now": msg("Runs it once, now, instead of waiting for its time."),
  "Skip next": msg("Skips the next run only; the schedule stays on."),
  "Pause": msg("Stops the schedule until you turn it back on."),
  "Turn on": msg("Starts the schedule again from the next run time."),
  "Owner": msg("Can do everything, including money and team access."),
  "Admin": msg("Can approve and change settings, not billing."),
  "Member": msg("Can work with the agents they're given."),
  "Viewer": msg("Can see results only."),
});
