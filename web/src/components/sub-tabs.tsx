"use client";
// Pages that moved inside another sidebar item keep their routes and show as tabs of that item: Performance ·
// Keywords (Search Console searches by position) · Tracked (the rank tracker), AI visibility · Site check.
import Link from "next/link";
import { usePathname } from "next/navigation";

export const PERFORMANCE_TABS: [string, string][] = [["/rankings", "Performance"], ["/rankings/keywords", "Keywords"], ["/tools/rank-tracker", "Tracked"]];
export const AI_TABS: [string, string][] = [["/ai/overview", "AI visibility"], ["/tools/ai-readiness", "Site check"]];

export function SubTabs({ items }: { items: [string, string][] }) {
  const path = usePathname();
  return <nav className="tabs cohtabs" aria-label="Views">{items.map(([href, label]) => <Link key={href} href={href} className={path === href ? "on" : ""} aria-current={path === href ? "page" : undefined}>{label}</Link>)}</nav>;
}
