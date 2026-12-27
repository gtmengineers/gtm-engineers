import { Shell } from "@/components/shell";
import { PlaysList } from "@/components/outbound-plays";
import { TEMPLATES } from "@/pipeline/plays/templates";
import { triggerLabel, templateNeeds } from "@/lib/play-labels";


export default function Plays() {
  const templates = TEMPLATES.filter((t) => !t.hidden).map((t) => ({ key: t.key, name: t.name, job: t.job, description: t.description, trigger: triggerLabel(t.trigger, t.key), needs: t.needs, uses: templateNeeds(t) }));
  return <Shell><PlaysList templates={templates} /></Shell>;
}
