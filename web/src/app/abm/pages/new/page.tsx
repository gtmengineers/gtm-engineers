// ABM › New page opens the shared New page gallery with the ABM accounts start picked.
import { redirect } from "next/navigation";

export default function Page() { return redirect("/pages/new?from=abm"); }
