// Redirects the old Find people / Find companies address to Find leads › People or Companies.
import { redirect } from "next/navigation";

export default function Page({ searchParams }: { searchParams: { kind?: string } }) {
  const { kind } = searchParams;
  return redirect(`/outbound/find/${kind === "companies" ? "companies" : "people"}`);
}
