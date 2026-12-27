import { msg } from "@/lib/i18n";
// Outbound's hover words. Loaded on every agent page.
import { addHints } from "@/components/agent-ui/kit";

addHints({
  "Replied": msg("They wrote back. Answer them from Replies; the sequence stops for them."),
  "Booked": msg("A meeting is on the calendar. The sequence stops for them."),
  "Bounced": msg("The email didn't arrive. They're taken off the list."),
  "Opted out": msg("They asked not to hear from you. They're never emailed again."),
  "Warm": msg("They opened or clicked. A short follow-up usually works."),
  "Verified and a fit": msg("Email checked and the person matches your ideal customer. Ready to write to."),
  "No email": msg("No tool found a work email. Try another tool or skip them."),
  "Sequence": msg("The emails and when they go. Steps after the first stop when someone replies."),
  "Catch-all": msg("The company accepts every address, so we can't be sure it delivers."),
});
