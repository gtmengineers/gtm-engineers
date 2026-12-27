// The ebook editor: an ebook's blocks and its editions (Base, Manufacturing…), opened from Company › Brand › Proof.
// Workspace-level, next to the landing pages that hand the editions out.
import { Shell } from "@/components/shell";
import { EbookEditor } from "@/components/ebook-editor";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><EbookEditor id={id} /></Shell>;
}
