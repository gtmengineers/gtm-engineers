"use client";
// Creatives › Connections: the tools this agent uses (the image & video key), with the same rows, actions and
// choices as Company › Connections, plus who pays for pictures and video.
import { Shell } from "@/components/shell";
import { Connections } from "@/app/connections/connections-view";
import { OwnKeys } from "@/components/own-keys";
import { Section } from "@/components/ui";
import { walletOn } from "@/lib/mode";

export default function AgentConnections() {
  return (
    <Shell>
      <Connections agent="creatives" />
      <div id="who-pays" className="pgnarrow" style={{ marginTop: 24 }}>
        <Section title="Pictures and video: who pays" action={walletOn() ? <span className="tiny dim" title="Everything that makes pictures or video is paid from your wallet, at cost, or on your own key">Wallet or your own key</span> : undefined}>
          <OwnKeys />
        </Section>
      </div>
    </Shell>
  );
}
