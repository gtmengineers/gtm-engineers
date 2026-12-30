"use client";
// Data: the tools your numbers come from (when each was last updated, what went wrong), what is inside down to the
// rows, and your posts. The agents answer from these same rows.
import { useState, type ReactNode } from "react";
import type { DataInside, DataTool } from "@/contracts/frame";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { runAction } from "@/lib/data/hooks";
import { msg, t, tn, tx } from "@/lib/i18n";
import { PostsView } from "./posts-view";
import { Empty, Group, LoadFailed, Primary, Row, Skeleton, Tabs, ToolLogo } from "./ui";

const n0 = (x: number) => x.toLocaleString("en-US", { maximumFractionDigits: 2 });
const LOGO: Record<string, string> = { "Bing Webmaster Tools": "Bing", "Newsletter issues": "Mailchimp" };
const logoOf = (name: string) => LOGO[name] ?? name.replace(/ posts$/, "");
const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();
/** "today, 10:15 AM" or "Dec 28". */
function when(iso?: string | null) {
  if (!iso) return "";
  const d = new Date(iso);
  return sameDay(d, new Date()) ? t("today, {time}", { time: d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }) }) : d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
}
const day = (d?: string | null) => (d ? new Date(`${d}T12:00:00`).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" }) : "");

function ToolRow({ x }: { x: DataTool }) {
  const [busy, setBusy] = useState(false);
  const { openSettings } = useFrame();
  const update = async () => {
    setBusy(true);
    try {
      const r = await runAction("frame.dataUpdate", { id: x.id });
      if (r.upToDate) toast(t("{name} is up to date", { name: x.name }), { status: "success" }); else toast(t("Not updated yet"), { description: r.note ? tx(r.note) : undefined, status: "error" });
    } catch (e) { toast(t("Couldn't update it"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  // How much is kept is under What's inside: a count here too gave two totals that didn't match (this one also counted the
  // whole-site numbers no table lists). Only while its history comes in, to show it's moving.
  const at = x.updatedAt ? t("Updated {when}", { when: when(x.updatedAt) }) : "";
  const line = x.state === "off" ? t("Not connected now. What it brought in is kept") : x.state === "loading" ? t("Its history is coming in") : x.daily ? [at, t("once a day")].filter(Boolean).join(" · ") : at;
  return (
    <div data-tool={x.id}>
      <Row label={<span className="flex items-center gap-2"><ToolLogo name={logoOf(x.name)} size={24} />{x.name}</span>}
        sub={<>{x.error && <span className="block text-text-primary">{tx(x.error)}</span>}{[line, x.state !== "loading" || !x.records ? "" : tn(x.records, "{count} record", "{count} records", { count: n0(x.records) })].filter(Boolean).join(" · ")}</>}>
        {x.state === "failing" || x.state === "off" ? <Primary compact variant="ghost" label={t("Open Connections")} onClick={() => openSettings("connections")} /> : null}
        {x.canUpdate && <Primary compact variant="ghost" label={t("Update now")} busy={busy} disabled={busy} onClick={() => void update()} />}
      </Row>
    </div>
  );
}

const TOOLS_WORDS: Record<string, string> = { date_day: msg("Day"), is_won: msg("Won"), is_closed: msg("Closed"), url_path: msg("Page"), page_url: msg("Address"), ctr: "CTR", avg_position: msg("Position"), stuck_on: msg("Stuck on"), recording_url: msg("Recording"),
  date_week: msg("Week"), created_timestamp: msg("Posted"), post_message: msg("Post"), post_url: msg("Address"), send_timestamp: msg("Sent"), subject_line: msg("Subject"),
  start_time: msg("Call starts"), end_time: msg("Call ends"), is_canceled: msg("Canceled"), is_rescheduled: msg("Rescheduled"), is_no_show: msg("Didn't show up"), invitee_email: msg("Booked by"), invitee_domain: msg("Company"),
  is_mentioned: msg("Names you"), mention_position: msg("Your place"), is_cited: msg("Links to you"), is_own_site: msg("Your site"), hostname: msg("Site"), lead_email: msg("Email"), company_domain: msg("Website") };
const head = (c: string) => (TOOLS_WORDS[c] ? tx(TOOLS_WORDS[c]!) : (c.charAt(0).toUpperCase() + c.slice(1)).replace(/_/g, " "));
function cell(c: string, v: unknown): ReactNode {
  if (v == null || v === "") return "";
  if (typeof v === "boolean") return v ? t("Yes") : t("No");
  if (typeof v === "number") return n0(v);
  const s = typeof v === "string" ? v : JSON.stringify(v);
  if (/^https?:\/\//.test(s)) return <a href={s} target="_blank" rel="noreferrer" className="hover:underline">{c === "recording_url" ? t("Watch") : s.replace(/^https?:\/\/(www\.)?/, "")}</a>;
  if (/^\d{4}-\d\d-\d\d$/.test(s)) return day(s);
  if (/^\d{4}-\d\d-\d\dT/.test(s)) return new Date(s).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  return s;
}

function Rows({ x, back }: { x: DataInside; back: () => void }) {
  const [offset, setOffset] = useState(0);
  const v = useView("frame.dataRows", { table: x.table, offset: String(offset) });
  const d = v.data;
  return (
    <section className="flex min-w-0 flex-col gap-3" aria-label={tx(x.name)}>
      <div className="flex flex-wrap items-center gap-2">
        <Primary compact variant="secondary" label={t("Back")} onClick={back} />
        <h2 className="text-headline-medium text-text-primary">{tx(x.name)}</h2>
        <span className="text-body-2-regular text-text-secondary">{t("Each row is {what}", { what: tx(x.what) })}</span>
      </div>
      {v.error && !d ? <LoadFailed onRetry={() => void v.refetch()} /> : !d ? <Skeleton rows={6} /> : (
        <>
          <div className="min-w-0 overflow-x-auto rounded-2xl border border-separator-border" tabIndex={0} role="region" aria-label={t("Rows")}>
            <table className="w-full border-collapse text-body-2-regular">
              <thead><tr>{d.summary.columns.map((c) => <th key={c} scope="col" className="whitespace-nowrap border-b border-separator-border bg-background-secondary-default px-3 py-2 text-start text-body-2-medium text-text-secondary">{head(c)}</th>)}</tr></thead>
              <tbody>{d.rows.map((r, i) => (
                <tr key={i} className="border-b border-separator-border last:border-b-0">
                  {d.summary.columns.map((c) => <td key={c} className="max-w-[280px] truncate whitespace-nowrap px-3 py-2 tabular-nums text-text-primary" title={typeof r[c] === "string" ? (r[c] as string) : undefined}>{cell(c, r[c])}</td>)}
                </tr>))}</tbody>
            </table>
          </div>
          <div className="flex items-center gap-2">
            <span className="flex-1 text-body-2-regular tabular-nums text-text-secondary">{t("{from} to {to} of {all}", { from: n0(offset + 1), to: n0(offset + d.rows.length), all: n0(x.rows) })}</span>
            <Primary compact variant="secondary" label={t("Newer")} disabled={!offset} onClick={() => setOffset(Math.max(0, offset - 50))} />
            <Primary compact variant="secondary" label={t("Older")} disabled={!d.summary.more} onClick={() => setOffset(offset + 50)} />
          </div>
        </>
      )}
    </section>
  );
}

function Everything() {
  const v = useView("frame.data");
  const { openSettings } = useFrame();
  const [open, setOpen] = useState<string>();
  const d = v.data;
  if (v.error && !d) return <LoadFailed onRetry={() => void v.refetch()} />;
  if (!d) return <Skeleton rows={6} />;
  const s = d.summary;
  const x = s.inside.find((i) => i.table === open);
  if (x) return <Rows key={x.table} x={x} back={() => setOpen(undefined)} />;
  const connect = <Primary compact={d.rows.length > 0} variant={d.rows.length ? "ghost" : "primary"} label={d.rows.length ? t("Connect another") : t("Connect your tools")} onClick={() => openSettings("connections")} />;
  return (
    <div className="flex flex-col gap-6">
      {d.rows.length ? <Group title={t("Where it comes from")} action={connect}>{d.rows.map((r) => <ToolRow key={r.id} x={r} />)}</Group>
        : <Empty title={t("No tools connected yet")} line={t("Connect Google Ads, Search Console, your CRM and the rest. Their numbers are kept here, on your computer, and your agents answer from them.")} action={connect} />}
      {s.live.length > 0 && <p className="px-1 text-body-2-regular text-text-secondary">{t("Asked directly each time, not kept here: {tools}", { tools: s.live.join(", ") })}</p>}
      {s.inside.length > 0 && (
        <Group title={t("What's inside")}>
          {s.inside.map((i) => <Row key={i.table} label={tx(i.name)} onClick={() => setOpen(i.table)} value={<span className="tabular-nums">{tn(i.rows, "{count} row", "{count} rows", { count: n0(i.rows) })}</span>}
            sub={i.from && i.to ? (i.from === i.to ? day(i.from) : t("{from} to {to}", { from: day(i.from), to: day(i.to) })) : undefined} />)}
        </Group>
      )}
    </div>
  );
}

export function DataView({ start = "all" }: { start?: "all" | "posts" }) {
  const [tab, setTab] = useState<string>(start);
  return (
    <div className="flex min-w-0 flex-col gap-6">
      <header className="flex flex-col gap-3">
        <span className="flex flex-col gap-1">
          <h1 className="text-headline-medium text-text-primary">{t("Data")}</h1>
          <p className="text-body-regular text-text-secondary">{t("Everything your agents know from your tools, in one place. They update it before they answer.")}</p>
        </span>
        <Tabs label={t("Data")} items={[["all", t("Everything")], ["posts", t("Your posts")]]} value={tab} onChange={setTab} />
      </header>
      {tab === "posts" ? <PostsView inside /> : <Everything />}
    </div>
  );
}
