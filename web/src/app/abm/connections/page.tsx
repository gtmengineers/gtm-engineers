"use client";
// The tools this agent uses, with the same rows, actions and choices as Company › Connections, plus ABM's data
// providers.
import { Shell } from "@/components/shell";
import { Connections } from "@/app/connections/connections-view";
import { DataProviders } from "@/components/outbound-waterfall";
import { AbmSignals } from "@/components/abm-signals";
import { LinkedInLive } from "@/components/abm-flow/setup";

export default function AgentConnections() {
  return <Shell><Connections agent="abm" />
    {/* LinkedIn Ads: the ad-account picker and the sign-in result (live only). */}
    <LinkedInLive />
    <section id="signals" className="sec" style={{ marginTop: 40 }}><div className="sechead"><h2>Signals for plays <span className="dim" style={{ fontWeight: 400, fontSize: "var(--t-md)" }}>what starts the engaged, new team, G2 and event plays</span></h2></div><AbmSignals /></section>
    <section id="data" className="sec" style={{ marginTop: 40 }}><div className="sechead"><h2>Data providers <span className="dim" style={{ fontWeight: 400, fontSize: "var(--t-md)" }}>who ABM’s table columns ask first, second and next</span></h2></div><DataProviders agent="abm" /></section>
  </Shell>;
}
