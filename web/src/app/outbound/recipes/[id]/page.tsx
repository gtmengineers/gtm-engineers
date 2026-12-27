import { Shell } from "@/components/shell";
import { RecipeEditor } from "@/components/outbound-recipes";

// A recipe in edit mode: a draft run on real and test inputs, then Review changes.
export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><RecipeEditor id={id} /></Shell>;
}
