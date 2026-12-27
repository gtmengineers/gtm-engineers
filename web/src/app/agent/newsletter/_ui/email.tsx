"use client";
import { t, tx } from "@/lib/i18n";
// The issue as the reader sees it: a white email in Fernway's brand (logo, navy, coral, Inter), 600px like a real
// newsletter. It stays white in dark mode (email look). Blocks are clickable when `edit` is on (Ghost-style: hover shows
// ↑ ↓ ✕, "+" adds a block). `clicks` overlays the click map (share of clicks per link).
import { RiAddLine, RiArrowDownLine, RiArrowUpLine, RiCloseLine } from "@remixicon/react";
import type { ReactNode } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { BRAND } from "../../linkedin/_shared/rows";
import { ProductShot } from "../../linkedin/_shared/visuals";

const FONT = "var(--font-inter), Inter, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif";

function Block({ children, edit, flag }: { children: ReactNode; edit?: boolean; flag?: string }) {
  return (
    <div className={cx("group/b relative", edit && "cursor-text rounded-md outline-offset-4 hover:outline hover:outline-1 hover:outline-[#155dfc]/40", flag && "rounded-md outline outline-2 outline-offset-4 outline-[#b45309]/70")}>
      {children}
      {flag && <span className="absolute -top-3 right-0 rounded bg-[#fffbeb] px-1.5 py-0.5 text-[11px] font-medium text-[#b45309]">{tx(flag)}</span>}
      {edit && (
        <span className="absolute -right-11 top-0 hidden flex-col gap-1 group-hover/b:flex">
          {[RiArrowUpLine, RiArrowDownLine, RiCloseLine].map((I, i) => <span key={i} className="flex size-7 items-center justify-center rounded-md bg-white text-[#555] shadow ring-1 ring-black/10"><I className="size-4" aria-hidden /></span>)}
        </span>
      )}
    </div>
  );
}

function Pct({ v }: { v: string }) {
  return <span className="ms-2 inline-flex items-center rounded-full bg-[#155dfc] px-2 py-0.5 align-middle text-[11px] font-semibold text-white tabular-nums">{v}</span>;
}

export function IssueEmail({ device = "desktop", edit, clicks, blocked, issue = 8, subject = "Your clause library is lying to you" }: { device?: "desktop" | "phone"; edit?: boolean; clicks?: boolean; blocked?: boolean; issue?: number; subject?: string }) {
  const phone = device === "phone";
  const h = (t: string) => <h2 style={{ fontSize: phone ? 20 : 24, lineHeight: 1.25, fontWeight: 750, letterSpacing: "-0.015em", color: BRAND.ink, margin: 0 }}>{t}</h2>;
  const p = (t: ReactNode) => <p style={{ fontSize: 16, lineHeight: 1.65, color: "#3b4054", margin: 0 }}>{t}</p>;
  const label = (t: string) => <p style={{ fontSize: 12, fontWeight: 700, letterSpacing: "0.08em", textTransform: "uppercase", color: BRAND.coral, margin: 0 }}>{t}</p>;
  return (
    <div className="rounded-xl bg-[#eef0f4] py-6" style={{ fontFamily: FONT }}>
      <div className="mx-auto overflow-hidden rounded-lg bg-white shadow-[0_1px_3px_rgba(16,20,40,.08)]" style={{ maxWidth: phone ? 375 : 600 }}>
        <div className="flex items-center justify-between px-7 py-5" style={{ background: BRAND.navy }}>
          <span className="flex items-center gap-2.5"><span className="flex size-8 items-center justify-center rounded-md text-[15px] font-extrabold text-white" style={{ background: BRAND.coral }}>F</span><span className="text-[17px] font-bold tracking-tight text-white">The Clause</span></span>
          <span className="text-[12px] text-[#b8c0e0]">Issue #{issue} · {issue === 8 ? "Dec 15, 2026" : "Dec 1, 2026"}</span>
        </div>
        <div className={cx("flex flex-col gap-7", phone ? "px-5 py-6" : "px-9 py-8")}>
          <Block edit={edit}>{p(<>Hi {"{first name}"}, two weeks of renewals news. The short version: most clause libraries drift, and nobody notices until a renewal goes wrong.</>)}</Block>
          <Block edit={edit}>
            <div className="flex flex-col gap-3">
              {label("This week")}
              <div className="flex justify-center overflow-hidden rounded-lg p-6" style={{ background: BRAND.navy }}><div style={{ width: phone ? 240 : 300 }}><ProductShot /></div></div>
              {h(subject)}
              {p("We read 4,000 clauses across 60 customer libraries. One in five no longer matched what was actually signed. Here's how to find the drift in an afternoon, and the three questions that keep it from coming back.")}
              <span className="self-start rounded-full px-5 py-2.5 text-[15px] font-semibold text-white" style={{ background: BRAND.coral }}>Read the full piece{clicks && <Pct v="24%" />}</span>
            </div>
          </Block>
          <hr style={{ border: 0, borderTop: "1px solid #ebe8f0", margin: 0 }} />
          <Block edit={edit}>
            <div className="flex flex-col gap-4">
              {label("Three reads")}
              {[["Brightwell Legal: 0 missed renewals in 3 months", "How one ops lead put every renewal date in one list.", "13%"], ["Fernway in TechCrunch", "On why small legal teams are buying software again.", "9%"], ["5 clauses to check before a contract renews", "Our most saved LinkedIn post this year, as a checklist.", "17%"]].map(([t, s, c], i) => (
                <div key={t} className="flex gap-4">
                  <span className="text-[22px] font-extrabold tabular-nums" style={{ color: BRAND.coral, lineHeight: 1.1 }}>{i + 1}</span>
                  <span className="flex flex-col gap-1"><span className="text-[16px] font-semibold underline decoration-[#ffb4a8] underline-offset-4" style={{ color: BRAND.ink }}>{t}{clicks && <Pct v={c!} />}</span><span className="text-[15px] leading-6 text-[#5d6275]">{s}</span></span>
                </div>
              ))}
            </div>
          </Block>
          <hr style={{ border: 0, borderTop: "1px solid #ebe8f0", margin: 0 }} />
          <Block edit={edit} flag={blocked ? "Links outside fernway.io" : undefined}>
            <div className="flex flex-col gap-3 rounded-lg p-5" style={{ background: BRAND.cream }}>
              {label("New in Fernway")}
              <p className="text-[16px] font-semibold" style={{ color: BRAND.ink, margin: 0 }}>Clause search and renewal emails are live</p>
              {p("Search every contract by what it says, not its file name. Owners now get an email 60 days before a notice window closes.")}
              <span className="self-start text-[15px] font-semibold underline underline-offset-4" style={{ color: BRAND.navy }}>{blocked ? "See the changelog on notion.so" : "See what's new"}{clicks && <Pct v="10%" />}</span>
            </div>
          </Block>
          <Block edit={edit}>{p(<>Reply to this email if a renewal surprised you this year. I read every one.<br />— Sarah</>)}</Block>
        </div>
        <div className="px-9 py-6 text-center text-[12px] leading-5 text-[#8a8fa3]" style={{ background: "#f7f7fa" }}>
          Fernway · 85 Broad St, New York, NY 10004<br />You get this because you signed up at fernway.io. <span className="underline">Unsubscribe</span>
        </div>
      </div>
      {edit && <div className="mx-auto mt-3 flex items-center justify-center gap-1.5 text-[13px] font-medium text-[#155dfc]" style={{ maxWidth: 600 }}><RiAddLine className="size-4" aria-hidden />{t("Add a block · heading, text, picture, button, divider")}</div>}
    </div>
  );
}
