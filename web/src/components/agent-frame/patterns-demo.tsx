"use client";
// Demo uses of patterns 4 (a thing's page) and 7 (recipe editor) so every agent can open them by id until each agent
// wires its own: ?open=thing:ironclad (a competitor) and ?open=recipe:legal-ops-q1 (an Outbound campaign).
import { ClayTable, libraryItem, ListTable, Logo, RecipeEditor, ThingPage, useView } from "@/components/agent-ui/kit";
import { Group, Row } from "./ui";

export function CompetitorThing({ slug = "ironclad" }: { slug?: string }) {
  const rows = useView("frame.competitors").data?.rows ?? [];
  const c = rows.find((x) => x.slug === slug) ?? rows[0];
  const item = libraryItem("kw-tracked");
  if (!c) return null;
  return (
    <ThingPage title={c.name} sub={`${c.domain} · competitor`} mark={<Logo name={c.name} domain={c.domain} size="lg" />}
      tabs={[
        { id: "overview", label: "Overview", content: <Group><Row label="Keywords you share" value={String(c.shared)} /><Row label="Where they beat you" value={String(c.beats)} /><Row label="AI answers that name them" value={c.ai} /><Row label="New pages this month" value="9" /></Group> },
        { id: "keywords", label: "Keywords", content: <div className="min-h-[360px]">{item?.list ? <ListTable list={item.list} params={item.params} decorate={(k) => ({ ...k, name: `${c.name} · keywords` })} /> : item?.table ? <ClayTable spec={{ ...item.table(), name: `${c.name} · keywords` }} /> : null}</div> },
        { id: "pages", label: "Pages", content: <Group><Row label="/clause-library-software" sub="Ranks 2 for clause library" /><Row label="/blog/auto-renewal" sub="Ranks 3 for auto renewal clause" /></Group> },
        { id: "ai", label: "AI answers", content: <Group><Row label="ChatGPT" value="Named in 5 of 12" /><Row label="Perplexity" value="Cited in 4 of 12" /><Row label="AI Overview" value="Cited in 2 of 12" /></Group> },
        { id: "backlinks", label: "Backlinks", content: <Group><Row label="Linking sites" value="1,240" /><Row label="New this month" value="38" /></Group> },
        { id: "ads", label: "Ads", content: <Group><Row label="Google Ads" sub="Bidding on 'contract management software'" /></Group> },
        { id: "changes", label: "Changes", content: <Group><Row label="Pricing page changed" sub="Dec 3 · added a Starter plan" /></Group> },
      ]} />
  );
}


export function CampaignRecipe() {
  const steps = useView("frame.recipe").data?.rows ?? [];
  return <RecipeEditor name="Legal ops Q1 · campaign" steps={steps} testPrice="$0.05" versions={[{ id: "v3", label: "Version 3", when: "Today", by: "Sarah" }, { id: "v2", label: "Version 2", when: "Dec 2", by: "Jordan" }, { id: "v1", label: "Version 1", when: "Nov 28", by: "Sarah" }]} />;
}
