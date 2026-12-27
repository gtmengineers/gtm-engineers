"use client";
// The tools this agent uses, with the same rows, actions and choices as Company › Connections, then the customer's
// own-key accounts (HeyReach, lemlist, Attio, Luma), which Review & send links to (#own).
import { Shell } from "@/components/shell";
import { Section } from "@/components/ui";
import { Connections } from "@/app/connections/connections-view";
import { OwnAccounts } from "@/components/own-accounts";

export default function AgentConnections() {
  return (
    <Shell>
      <Connections agent="outbound" />
      <div id="own" style={{ marginTop: 24 }}>
        <Section title="Your own accounts"><OwnAccounts /></Section>
      </div>
    </Shell>
  );
}
