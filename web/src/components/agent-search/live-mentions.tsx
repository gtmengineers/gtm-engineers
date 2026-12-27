"use client";
import { t, msg, tx } from "@/lib/i18n";

// Earn mentions (PR) and Link outreach (Search) for a real company: one list, one draft. Targets are sites AI answers cite that name a competitor and not you
// (Search's AI answers check, already paid for). The company's own AI drafts one email per site (Search's outreach job,
// pipeline/search/write.ts), PR's version pointing to one page of yours. Nothing is sent by us: the draft opens in your
// own email, you send it, then mark it sent. At most 10 a week, so a new domain doesn't look like a spammer.
import { RiMailSendLine } from "@remixicon/react";
import { useState } from "react";
import { EmptyState, PanelSection, RunningDot, Status, useFrame } from "@/components/agent-ui/kit";
import { useStore } from "@/lib/store";
import { useSite } from "./site";
import { act, SearchWorkspace } from "./workspace";
import { useVis } from "@/lib/use-vis";
import { SiteLogo } from "./logos";
import { AutoTextarea, PanelTitle, Primary, Quiet } from "./ui";

export const WEEK_CAP = 10;
const WEEK = 7 * 86_400_000;

/** Sent in the last 7 days (the 10-a-week cap). */
export function sentThisWeek(o: { state: string; sentAt?: string; at: string }[]) {
  return o.filter((x) => x.state === "sent" && Date.now() - new Date(x.sentAt ?? `${x.at}T12:00:00`).getTime() < WEEK).length;
}

export function LiveMentions({ from, domain }: { from: "search" | "pr"; domain?: string }) {
  const s = useStore(); const vis = useVis(s); const { openArtifact } = useFrame();
  const [open, setOpen] = useState<string | undefined>(domain);
  const site = useSite();
  // PR points the email to one page: a published page of yours, or the home page.
  const pages = [...new Set([...s.pages.filter((p) => p.state === "published" || p.publish?.liveUrl).map((p) => p.publish?.liveUrl ?? (p.url ? `https://${site}${p.url}` : "")), site ? `https://${site}/` : ""].filter(Boolean))];
  const [page, setPage] = useState(pages[0] ?? "");
  const outreach = s.outreach ?? [];
  const sent = sentThisWeek(outreach);
  const full = sent >= WEEK_CAP;
  const targets = vis.gap.slice(0, 20);
  // Drafts for sites no longer in the list (or opened by name) still show.
  const extra = outreach.filter((o) => !targets.some((t) => t.domain === o.domain)).map((o) => ({ domain: o.domain, brand: o.brand ?? "", times: 0 }));
  const rows = [...targets, ...extra];
  const title = from === "pr" ? msg("Earn mentions") : msg("Link outreach");
  if (!site) return <div className="flex flex-col gap-4"><PanelTitle title={title} right={<Primary label={t("Set up Search")} href="/agent?settings=setup" />} /><EmptyState icon={RiMailSendLine} title={t("Add your website first")} hint={t("Search finds the sites to ask from your own AI answers check.")} /></div>;
  if (!rows.length) return <div className="flex flex-col gap-4"><PanelTitle title={title} right={<Primary label={t("Check AI answers")} onClick={() => openArtifact("ai")} />} /><EmptyState icon={RiMailSendLine} title={t("No sites to ask yet")} hint={t("These come from AI answers: sites ChatGPT, Gemini and AI Overview cite that name a competitor, not you.")} /></div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={title} sub={t("Sites AI answers cite that name a competitor, not you · your AI drafts, you send from your own email")}
        right={<Status tone={full ? "neutral" : "good"}>{t("{sent} of {WEEK_CAP} this week", { sent, WEEK_CAP })}</Status>} />
      {from === "pr" && pages.length > 0 && (
        <label className="flex flex-wrap items-center gap-2 px-1 text-body-2-regular text-text-tertiary">{t("Ask them to mention")}<select aria-label={t("Page")} value={page} onChange={(e) => setPage(e.target.value)} className="max-w-full rounded-lg bg-background-secondary-default px-2 py-1 text-body-2-regular text-text-primary">{pages.map((p) => <option key={p} value={p}>{p.replace(/^https?:\/\//, "")}</option>)}</select>
        </label>
      )}
      <PanelSection title={t("{value1} {value2}", { value1: rows.length, value2: rows.length === 1 ? "site" : "sites" })}> {/* not-a-count: counts the rows this panel shows */}
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {rows.map((g) => { const o = outreach.find((x) => x.domain === g.domain); const isOpen = open === g.domain; return (
            <div key={g.domain} className="flex flex-col gap-2 rounded-xl px-3 py-1.5">
              <div className="flex flex-col gap-1.5 @md:flex-row @md:items-center">
                <span className="flex min-w-0 flex-1 items-center gap-2.5"><SiteLogo domain={g.domain} size={20} /><span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{g.domain}</span><span className="text-body-2-regular text-text-tertiary">{g.times ? t("AI answers cite it {value1}× · ", { value1: g.times }) : ""}{g.brand ? t("names {value1}, not you", { value1: g.brand }) : t("drafted earlier")}</span></span></span>
                {!o ? <Primary label={t("Draft the email")} variant="secondary" title={t("Your AI writes it from your company facts; nothing is sent")} onClick={() => { act.draftOutreach(g.domain, g.brand, { from, ...(from === "pr" && page ? { page } : {}) }); setOpen(g.domain); }} />
                  : o.state === "writing" ? <span className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RunningDot />{t("Your AI is writing")}</span>
                  : o.state === "sent" ? <span className="flex items-center gap-2"><Status size="sm" tone="good">{t("Sent {value1}", { value1: o.at })}</Status><Quiet onClick={() => act.unmarkOutreachSent(g.domain)}>{t("Undo")}</Quiet></span>
                  : <Quiet onClick={() => setOpen(isOpen ? undefined : g.domain)}>{isOpen ? t("Hide") : o.error ? t("Didn't write") : t("Read the email")}</Quiet>}
              </div>
              {isOpen && o && o.state === "draft" && <Draft o={o} from={from} page={from === "pr" ? page : undefined} full={full} />}
            </div>); })}
        </div>
      </PanelSection>
    </div>
  );
}

function Draft({ o, from, page, full }: { o: NonNullable<ReturnType<typeof useStore>["outreach"]>[number]; from: "search" | "pr"; page?: string; full: boolean }) {
  const [copied, setCopied] = useState(false);
  if (o.error && !o.body) return (
    <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3">
      <p className="text-body-2-regular text-text-secondary">{o.error ? tx(o.error) : o.error}</p>
      <div><Primary label={t("Write it again")} variant="secondary" onClick={() => act.draftOutreach(o.domain, o.brand ?? "", { from, page, again: true })} /></div>
    </div>
  );
  const mail = `mailto:?subject=${encodeURIComponent(o.subject)}&body=${encodeURIComponent(o.body)}`;
  return (
    <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3">
      <span className="text-body-2-medium text-text-secondary">{o.subject}</span>
      {o.page && <span className="text-body-2-regular text-text-tertiary">{t("Points to {value1}", { value1: o.page.replace(/^https?:\/\//, "") })}</span>}
      <AutoTextarea value={o.body} onChange={(e) => act.editOutreach(o.domain, e.target.value)} aria-label={t("Email")} className="w-full resize-none rounded-xl bg-background-secondary-default p-3 text-body-regular text-text-primary outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
      <div className="flex flex-wrap items-center gap-2">
        <Primary label={t("Open in your email")} href={mail} title={t("Opens a new email with this text; add who it goes to and send it yourself")} />
        <Primary label={copied ? t("Copied") : t("Copy the email")} variant="secondary" onClick={() => { void navigator.clipboard?.writeText(`${o.subject}\n\n${o.body}`); setCopied(true); }} />
        <Primary label={t("Mark as sent")} variant="secondary" disabled={full} title={full ? t("{WEEK_CAP} this week already: a new sender sending more looks like spam", { WEEK_CAP }) : undefined} onClick={() => act.markOutreachSent(o.domain)} />
        <Quiet onClick={() => act.draftOutreach(o.domain, o.brand ?? "", { from, page, again: true })}>{t("Write it again")}</Quiet>
        <Quiet onClick={() => act.dropOutreach(o.domain)}>{t("Not this site")}</Quiet>
      </div>
    </div>
  );
}

/** PR's Earn mentions: the same list, with Search's workspace loaded (PR's page doesn't load it on its own). */
export function PrMentions({ domain }: { domain?: string }) {
  return <SearchWorkspace><LiveMentions from="pr" domain={domain} /></SearchWorkspace>;
}
