"use client";
// Company › Ideal customer: the one place the ideal customer is edited. Every agent reads it; ABM setup and
// Outbound's AI context link here. /settings/context redirects here.
import { AgentPage } from "@/components/gtm-ui";
import { CompanyHead } from "@/components/company-head";
import { CompanyContextSettings } from "@/components/settings-context";

export default function IdealCustomerPage() {
  return (
    <AgentPage>
      <div className="pgnarrow">
        <CompanyHead at="icp" />
        <CompanyContextSettings />
      </div>
    </AgentPage>
  );
}
