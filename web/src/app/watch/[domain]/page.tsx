// One competitor lives on its own page under Competitors. Old /watch/<domain> links land there.
import { redirect } from "next/navigation";

export default function One({ params }: { params: { domain: string } }) {
  const { domain } = params;
  return redirect(`/competitors/${encodeURIComponent(domain)}`);
}
