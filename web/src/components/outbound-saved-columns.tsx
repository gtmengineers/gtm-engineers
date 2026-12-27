// Saved columns (the Outbound sidebar's "Saved columns" opens /outbound/agents): AI columns
// and recipes on one page. /outbound/saved shows the same; /outbound/recipes still lists recipes alone.
import { PageHeader } from "@/components/ui";
import { AgentsPage } from "@/components/outbound-agents";
import { RecipesPage } from "@/components/outbound-recipes";

export function SavedColumns() {
  return <><PageHeader title="Saved columns" sub="Add any of them to a table from Add column" /><div className="col" style={{ gap: 28 }}><AgentsPage /><RecipesPage /></div></>;
}
