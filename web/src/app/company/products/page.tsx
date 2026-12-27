// Redirects old Company › What you sell links to Brand's Products section.
import { redirect } from "next/navigation";
export default function Moved() { return redirect("/company/brand#products"); }
