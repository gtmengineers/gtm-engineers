import { Shell } from "@/components/shell";
import { RecordView } from "@/components/outbound-pages";

export default async function Person({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><RecordView id={id} kind="person" /></Shell>;
}
