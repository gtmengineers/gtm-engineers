"use client";
// The personalized hero preview: the customer's page in a browser frame, slots that swap marked. Shared by
// Pages and the account's Assets tab.
export function Hero({ site, h1, sub, logos, proof, cta, on }: { site: string; h1: string; sub: string; logos: string[]; proof: string; cta: string; on?: boolean }) {
  return (
    <div className={`abmhero${on ? " on" : ""}`} aria-label="Preview">
      <div className="abmbar"><i /><i /><i /><span>{site}</span></div>
      <div className="abmbody">
        <h3 className={on ? "abmslot" : ""}>{h1}</h3>
        <p className={on ? "abmslot" : ""}>{sub}</p>
        <span className={`abmcta${on ? " abmslot" : ""}`}>{cta}</span>
        <div className={`abmlogos${on ? " abmslot" : ""}`}>{logos.map((l) => <span key={l}>{l}</span>)}</div>
        {proof && <div className="abmcase abmslot">{proof}</div>}
      </div>
    </div>
  );
}
export const DEFAULT_HERO = { h1: "Contract management for small teams", sub: "Every contract in one place, with a reminder before anything renews.", cta: "Book a demo" };
