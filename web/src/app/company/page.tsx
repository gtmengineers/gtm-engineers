// /company?tab=brand|knowledge|icp opens that tab; plain /company opens Brand.
import { redirect } from "next/navigation";

const TO: Record<string, string> = { brand: "/company/brand", knowledge: "/company/brain", brain: "/company/brain", icp: "/company/icp", "ideal-customer": "/company/icp" };

export default function Company({ searchParams }: { searchParams: { tab?: string } }) {
  const { tab } = searchParams;
  return redirect(TO[tab ?? ""] ?? "/company/brand");
}
