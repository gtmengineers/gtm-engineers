// Redirects old "Check one page" links to Content audit's "Checked pages" view, keeping a shared check (?check=…).
import { redirect } from "next/navigation";

export default function ToolAudit({ searchParams }: { searchParams: { check?: string } }) {
  const { check } = searchParams;
  return redirect(`/audit?view=check${check ? `&check=${encodeURIComponent(check)}` : ""}`);
}
