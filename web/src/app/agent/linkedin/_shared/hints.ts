import { msg } from "@/lib/i18n";
// LinkedIn, Newsletter, Creatives, PR & Media and Ads hover words. Loaded on every agent page.
import { addHints } from "@/components/agent-ui/kit";

addHints({
  "Ideas": msg("Things worth posting about. Pick one to plan it."),
  "Planned": msg("On the calendar, not written yet. It's drafted before its day."),
  "In progress": msg("Being written now."),
  "Your turn": msg("Written and waiting for you to read and approve."),
  "In review": msg("Someone is checking it. It doesn't go out until they approve."),
  "Approved": msg("Yes given. It goes out at its time."),
  "Posted": msg("Live on LinkedIn. Results show after a day."),
  "Published": msg("Live. Results show after a day."),
  "Live": msg("Running now. Pause it any time."),
  "Pitched": msg("Sent to the journalist. Replies come back here."),
});
