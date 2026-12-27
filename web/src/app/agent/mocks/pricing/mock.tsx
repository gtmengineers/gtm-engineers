"use client";
// "the pricing is being very strongly mentioned … soften this whole thing". Today on the left, the softer
// way on the right, for the five places money shows: the Plays grid, a play's page, the ask before a bigger run, what
// it cost afterwards, and the budget.
import { useState, type ReactNode } from "react";
import { RiCheckLine, RiInformationLine, RiArrowRightSLine } from "@remixicon/react";
import { AgentAvatar } from "@/components/agent-ui/kit";

const pill = "flex h-[30px] w-full items-center justify-center gap-1.5 rounded-full bg-background-primary-default text-[14px] font-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default";
const box = "flex min-w-0 flex-col gap-3 rounded-2xl bg-background-secondary-default p-3";
const PLAYS = [
  { name: "Check competitors", who: "Search", tint: "sky", agent: "search", line: "Who beats you, on what, and the gaps to write", price: "$0.22 a site" },
  { name: "Find leads", who: "Outbound", tint: "purple", agent: "outbound", line: "People who fit who you sell to, with emails", price: "$0.40 a person" },
  { name: "Plan my week", who: "LinkedIn", tint: "pink", agent: "linkedin", line: "Five posts in your voice, ready to approve", price: "$0.08 a run" },
] as const;

function Side({ title, tone, children }: { title: string; tone: "now" | "soft"; children: ReactNode }) {
  return <div className="flex min-w-0 flex-1 flex-col gap-3"><span className={`w-fit rounded-full px-2.5 py-0.5 text-[13px] font-medium ${tone === "now" ? "bg-background-tertiary-default text-text-secondary" : "bg-accent-500/10 text-accent-600"}`}>{title}</span>{children}</div>;
}
function Place({ n, title, line, now, soft }: { n: number; title: string; line: string; now: ReactNode; soft: ReactNode }) {
  return (
    <section className="flex flex-col gap-4 border-t border-separator-border pt-8">
      <div className="flex flex-col gap-1"><h2 className="text-[20px] font-medium text-text-primary">{n}. {title}</h2><p className="text-[15px] text-text-tertiary">{line}</p></div>
      <div className="flex flex-col gap-6 lg:flex-row"><Side title="Today" tone="now">{now}</Side><Side title="Softer" tone="soft">{soft}</Side></div>
    </section>
  );
}
function PlayBox({ p, price }: { p: (typeof PLAYS)[number]; price?: string }) {
  return (
    <div className={box}>
      <span className="flex items-center gap-3"><span className="flex size-[35px] items-center justify-center rounded-xl bg-background-primary-default ring-1 ring-inset ring-border-button-default"><AgentAvatar tint={p.tint as never} agent={p.agent as never} size="xs" /></span><span className="flex min-w-0 flex-col"><span className="truncate text-[14px] font-medium text-text-primary">{p.name}</span><span className="text-[14px] text-text-tertiary">{p.who}</span></span></span>
      <span className="line-clamp-2 min-h-[40px] text-[14px] leading-5 text-text-secondary">{p.line}</span>
      <span className={pill}>Run{price && <span className="text-[13px] font-normal text-text-tertiary">{price}</span>}</span>
    </div>
  );
}

export function PricingMock() {
  const [hover, setHover] = useState(false);
  return (
    <main className="mx-auto flex max-w-[1100px] flex-col gap-10 px-6 py-10">
      <header className="flex flex-col gap-2">
        <h1 className="text-[28px] font-medium text-text-primary">How prices show: today and softer</h1>
        <p className="max-w-[720px] text-[16px] leading-[1.6] text-text-secondary">Same numbers, said once, at the moment you commit. The budget does the protecting. Copied from how Apify, Clay, Zapier and Cursor handle it.</p>
      </header>

      <Place n={1} title="Plays" line="Browsing what agents can do." now={<div className="grid grid-cols-1 gap-3 sm:grid-cols-3 lg:grid-cols-1 xl:grid-cols-3">{PLAYS.map((p) => <PlayBox key={p.name} p={p} price={p.price} />)}</div>}
        soft={<div className="grid grid-cols-1 gap-3 sm:grid-cols-3 lg:grid-cols-1 xl:grid-cols-3">{PLAYS.map((p) => <PlayBox key={p.name} p={p} />)}</div>} />

      <Place n={2} title="A play's page" line="Check competitors, with 3 competitors saved." now={
        <div className="flex flex-col gap-3"><p className="text-[15px] text-text-secondary">It checks Ironclad, Juro and SpotDraft.</p><div className="max-w-[260px]"><span className={pill}>Run<span className="text-[13px] font-normal text-text-tertiary">$0.22 a site</span></span></div></div>
      } soft={
        <div className="flex flex-col gap-3"><p className="text-[15px] text-text-secondary">It checks Ironclad, Juro and SpotDraft.</p>
          <div className="flex max-w-[360px] items-center gap-3"><span className={`${pill} max-w-[200px]`}>Check 3 competitors</span>
            <span className="relative" onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)}><RiInformationLine className="size-4 text-foreground-icon-tertiary" aria-label="What it costs" />
              {hover && <span className="absolute start-6 top-[-8px] z-10 w-[240px] rounded-xl bg-background-primary-default p-3 text-[13px] leading-5 text-text-secondary shadow-lg ring-1 ring-border-button-default">$0.66 for these 3, from your Search budget ($41 left this month).</span>}
            </span></div>
          <p className="text-[13px] text-text-tertiary">Under $1 and inside the budget, so it just runs. The price is on the ⓘ for anyone who wants it.</p></div>
      } />

      <Place n={3} title="A bigger run" line="Find leads for 120 people: over $1, so it asks once." now={
        <div className="flex flex-col gap-3"><div className="max-w-[300px]"><span className={pill}>Find leads<span className="text-[13px] font-normal text-text-tertiary">$0.40 a person</span></span></div><p className="text-[13px] text-text-tertiary">You work out 120 × $0.40 yourself.</p></div>
      } soft={
        <div className={`${box} max-w-[460px]`}><p className="text-[15px] leading-6 text-text-primary">This uses about <b className="font-medium">$48</b> of Outbound&apos;s $300 for December. You&apos;d have $116 left.</p>
          <div className="flex gap-2"><span className="flex h-[30px] w-full max-w-[180px] items-center justify-center rounded-full bg-[#1f6bff] text-[14px] font-medium text-white">Find 120 people</span><span className={`${pill} max-w-[120px]`}>Find 40</span></div>
          <p className="text-[13px] text-text-tertiary">One sentence, in the budget&apos;s words. A smaller option sits next to it.</p></div>
      } />

      <Place n={4} title="After it runs" line="What it cost, where you look back." now={
        <div className="flex flex-col gap-1 text-[14px] text-text-secondary"><span>Check competitors · done · $0.66 · DataForSEO $0.48, Ahrefs (backup) $0.18</span><span>Plan my week · done · $0.08</span></div>
      } soft={
        <div className="flex flex-col"><div className="flex items-center gap-3 border-b border-separator-border py-2"><RiCheckLine className="size-4 text-foreground-icon-tertiary" /><span className="flex-1 text-[14px] text-text-primary">Checked 3 competitors · 12 gaps found</span><span className="text-[13px] text-text-tertiary tabular-nums">$0.66</span><RiArrowRightSLine className="size-4 text-foreground-icon-tertiary" /></div>
          <div className="flex items-center gap-3 py-2"><RiCheckLine className="size-4 text-foreground-icon-tertiary" /><span className="flex-1 text-[14px] text-text-primary">Planned 5 posts</span><span className="text-[13px] text-text-tertiary tabular-nums">$0.08</span><RiArrowRightSLine className="size-4 text-foreground-icon-tertiary" /></div>
          <p className="pt-2 text-[13px] text-text-tertiary">What it found leads; the cost sits quietly on the right. Open the row for which tools ran and a backup&apos;s cost.</p></div>
      } />

      <Place n={5} title="The budget" line="The one place you think about money." now={
        <div className="flex flex-col gap-1 text-[14px] text-text-secondary"><span>Wallet $87.70</span><span>Outbound $136 of $300 · Search $59 of $100</span></div>
      } soft={
        <div className={`${box} max-w-[460px]`}>
          {[["Outbound", 136, 300], ["Search", 59, 100], ["LinkedIn", 4, 30]].map(([n, u, c]) => (
            <div key={n as string} className="flex flex-col gap-1.5"><span className="flex text-[14px]"><span className="flex-1 text-text-primary">{n} can spend up to ${c} a month</span><span className="text-text-tertiary tabular-nums">${u} used</span></span><span className="h-1.5 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${((u as number) / (c as number)) * 100}%` }} /></span></div>
          ))}
          <p className="text-[13px] text-text-tertiary">We tell you at 80% and stop at 100%. You raise it here.</p></div>
      } />
    </main>
  );
}
