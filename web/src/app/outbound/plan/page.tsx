// Plan a list is one of a table's sources: an old link opens a new table with it ready. Plans already made keep
// their page (/outbound/plan/<id>) and their table.
import { Shell } from "@/components/shell";
import { NewTableFrom } from "@/components/outbound-landing";

export default function Page() { return <Shell><NewTableFrom source="plan" /></Shell>; }
