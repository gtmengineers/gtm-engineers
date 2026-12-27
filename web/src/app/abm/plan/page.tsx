import { redirect } from "next/navigation";
// Redirects old links to Settings › Plan and sign-off.
export default function Page() { return redirect("/abm/settings?tab=plan"); }
