import { redirect } from "next/navigation";
// Redirects to the workspace's Company section: one brand and one list of what you sell for every agent.
export default function Moved() { return redirect("/company/brand"); }
