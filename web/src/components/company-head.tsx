"use client";
// Company: Brand, Knowledge and Ideal customer in one item that every agent reads. One header with three tabs, so the
// three pages read as one place. Other areas link here for the ideal customer: /company/icp (or /company?tab=icp).
import Link from "next/link";
import type { ReactNode } from "react";
import { Icon } from "@/components/icons";
import { PageHeader } from "@/components/ui";

const TABS: [string, string, string, string][] = [["brand", "/company/brand", "Brand", "palette"], ["knowledge", "/company/brain", "Knowledge", "sparkles"], ["icp", "/company/icp", "ICP", "users"]];

export function CompanyHead({ at, sub, actions }: { at: "brand" | "knowledge" | "icp"; sub?: ReactNode; actions?: ReactNode }) {
  return (
    <>
      <PageHeader title="Company" sub={sub ?? "Used by: Search, Outbound, ABM, LinkedIn, Newsletter, PR, Creatives"} actions={actions} />
      <nav className="tabs cohtabs" aria-label="Company">
        {TABS.map(([k, href, label, icon]) => <Link key={k} href={href} className={at === k ? "on" : ""} aria-current={at === k ? "page" : undefined}><Icon name={icon} size={14} />{label}</Link>)}
      </nav>
    </>
  );
}
