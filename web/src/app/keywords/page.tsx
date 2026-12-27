// Redirects the old keyword page to Tools › Keyword research.
import { redirect } from "next/navigation";

export default function Keywords() { return redirect("/tools/keywords"); }
