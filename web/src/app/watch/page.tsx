// Competitors live on one page. Old /watch links land there.
import { redirect } from "next/navigation";

export default function Watch() { return redirect("/competitors"); }
