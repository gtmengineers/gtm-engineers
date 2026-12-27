import { redirect } from "next/navigation";
// Product in context is removed for now; old links go to Make.
export default function Page() { return redirect("/creatives/make"); }
