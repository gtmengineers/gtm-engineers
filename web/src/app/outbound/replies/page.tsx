// Replies as its own page. Same screen as /outbound/inbox, which still works.
import { Shell } from "@/components/shell";
import { Inbox } from "@/components/outbound-inbox";

export default function RepliesPage() {
  return <Shell><Inbox /></Shell>;
}
