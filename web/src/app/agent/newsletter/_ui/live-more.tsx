"use client";
import { msg, t, tn, tx } from "@/lib/i18n";
// Newsletter's Subscribers, Report and New newsletter on a real company, in LinkedIn's panel pattern. Same store and routes as the old pages: the list and segments
// read from the company's own Mailchimp or Kit (app/newsletter/audience), each sent issue's numbers from that tool
// (app/newsletter/reports), and a second newsletter with its own list, rhythm and sections (app/newsletter/new). A tool
// that isn't connected is one "Connect <tool>" row, never the Connections page.
import { useState } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { useConnect } from "@/components/agent-frame/live-jobs";
import { cx } from "@/components/agent-ui/utils/cx";
import { withCredits } from "@/components/credits";
import { useCredits } from "@/lib/credits-store";
import { gtm, gtmSnapshot, useGtm, type NlList } from "@/lib/gtm";
import { NL_SECTIONS } from "@/lib/gtm-kit";
import { useNlAudiences, useNlSync } from "@/lib/gtm/nlsend";
import { flushState, serverReady } from "@/lib/state-sync";
import { Empty, Group, PanelTitle, Primary, Row, Skeleton } from "../../linkedin/_shared/panels";
import { Warn } from "../../linkedin/_shared/cards";
import { centsPrice } from "@/lib/job-price";

const sel = "h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none";
const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
const n0 = (n: number | null | undefined) => (n === null || n === undefined ? "–" : n.toLocaleString("en-US"));
const date = (d: string) => new Date(`${d.slice(0, 10)}T12:00:00`).toLocaleDateString("en-US", { month: "short", day: "numeric" });

function Pills<T extends string | number>({ label, options, on, pick }: { label: string; options: [T, string][]; on: (v: T) => boolean; pick: (v: T) => void }) {
  return (
    <span role="group" aria-label={tx(label)} className="flex flex-wrap gap-1.5">
      {options.map(([v, l]) => <button key={String(v)} type="button" aria-pressed={on(v)} onClick={() => pick(v)}
        className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset", on(v) ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-secondary-hover")}>{l}</button>)}
    </span>
  );
}

/** One row per newsletter tool we read from (Mailchimp signs in here; Kit on its connection page, in a new tab). */
function ConnectRows({ only }: { only?: string }) {
  const mc = useConnect();
  const tools = (only === "Mailchimp" || only === "Kit" ? [only] : ["Mailchimp", "Kit"]) as ("Mailchimp" | "Kit")[];
  return (
    <>
      <Group>
        {tools.map((localT) => <Row key={localT} label={localT} sub={t("Subscribers, segments and results come from here")}
          value={<Primary busy={localT === "Mailchimp" && !!mc.busy} label={localT === "Mailchimp" && mc.busy ? t("Connecting…") : t("Connect {localT}", { localT })} variant={localT === tools[0] ? "primary" : "secondary"} disabled={localT === "Mailchimp" && mc.busy}
            onClick={() => (localT === "Mailchimp" ? void mc.go("mailchimp") : void window.open("/connections#kit", "_blank", "noopener"))} />} />)}
      </Group>
      {mc.say && <Warn>{tx(mc.say)}</Warn>}
    </>
  );
}

/* ================================================================ Subscribers */

export function LiveSubscribers() {
  const g = useGtm(); const localT = g.newsletter.tool; const a = useNlAudiences();
  if (a === undefined) return <Skeleton rows={3} />;
  if (!a?.tool) {
    if (localT?.key === "copy") return <div className="flex flex-col gap-4"><PanelTitle title={t("Subscribers")} /><Group><Row label={localT.name} sub={t("Your list stays in {value1} for now", { value1: localT.name })} /></Group></div>;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Subscribers")} />
        {a?.error && <Warn>{a.error}</Warn>}
        <ConnectRows only={localT?.name} />
      </div>
    );
  }
  const lists = a.lists ?? []; const segs = a.segments ?? [];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Subscribers")} sub={t("Read from {value1} · today's numbers", { value1: a.name ?? t("your tool") })} />
      <Group title={t("Lists · {value1}", { value1: lists.length })}>
        {lists.length ? lists.map((l) => <Row key={l.id} label={l.name} sub={localT?.listId === l.id ? t("The newsletter sends to this one") : undefined} value={l.count === null ? t("{count} subscribers", { count: n0(l.count) }) : tn(l.count, "{count} subscriber", "{count} subscribers")} />)
          : <Row label={t("No lists in {value1} yet", { value1: a.name })} />}
      </Group>
      <Group title={t("Segments · {value1}", { value1: segs.length })}>
        {segs.length ? segs.map((x) => <Row key={x.id} label={x.name} value={x.count === null ? t("{count} people", { count: n0(x.count) }) : tn(x.count, "{count} person", "{count} people")} />) : <Row label={t("No segments in {value1} yet", { value1: a.name })} sub={t("Make them in your tool; issues can then go to one")} />}
      </Group>
    </div>
  );
}

/* ================================================================ Report */

export function LiveReport({ id }: { id?: string }) {
  const g = useGtm(); const nl = g.newsletter; const { openArtifact } = useFrame(); useNlSync();
  const [pick, setPick] = useState(id ?? "");
  const sent = nl.issues.filter((i) => i.state === "sent" && i.stats).sort((a, b) => b.sendAt.localeCompare(a.sendAt));
  const i = sent.find((x) => x.id === pick) ?? sent[0];
  if (!serverReady("gtm")) return <Skeleton rows={4} />;
  if (!i) {
    const copy = nl.tool?.key === "copy";
    if (!nl.tool) return <div className="flex flex-col gap-4"><PanelTitle title={t("Report")} /><ConnectRows /></div>;
    return <Empty agent="newsletter" title={t("No reports yet")} line={copy ? t("Results stay in {value1} for now", { value1: nl.tool.name }) : t("They show here after your first send from {value1}.", { value1: nl.tool.name })} action={<Primary label={t("Open issues")} variant="secondary" onClick={() => openArtifact("issues")} />} />;
  }
  const st = i.stats!;
  const rate = (x: { stats?: typeof st }) => (x.stats ? x.stats.clicks / Math.max(1, x.stats.delivered) : 0);
  const avg = sent.reduce((s, x) => s + rate(x), 0) / sent.length;
  const pct = (n: number) => `${((n / Math.max(1, st.delivered)) * 100).toFixed(1)}%`;
  const marks = i.blocks.filter((b) => b.kind === "heading" || b.kind === "button");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={`#${i.no} ${i.subject}`} sub={t("Sent {value1} · from {value2}", { value1: date(i.sendAt), value2: nl.tool?.name ?? "your tool" })}
        right={sent.length > 1 ? <select aria-label={t("Issue")} className={cx(sel, "max-w-72")} value={i.id} onChange={(e) => setPick(e.target.value)}>{sent.map((x) => <option key={x.id} value={x.id}>#{x.no} · {date(x.sendAt)} · {x.subject}</option>)}</select> : undefined} />
      <Group>
        <Row label={t("Delivered")} value={n0(st.delivered)} />
        <Row label={<span title={t("Clicks are reliable; opens are inflated by Apple Mail")}>{t("Click rate")}</span>} sub={t("Your average {value1}%", { value1: (avg * 100).toFixed(1) })} value={<span className={rate(i) >= avg ? "text-[var(--color-success-600,#15803d)]" : "text-text-primary"}>{pct(st.clicks)}</span>} />
        <Row label={t("Clicks")} value={n0(st.clicks)} />
        <Row label={<span title={t("Apple Mail opens every email it receives, so this is higher than the real number. Use click rate instead.")}>{t("Open rate")}</span>} sub={t("Overstated by Apple Mail")} value={pct(st.opens)} />
        <Row label={t("Unsubscribed")} value={n0(st.unsubs)} />
      </Group>
      {st.first24.length > 0 && (
        <Group title={<span title={t("Share of the first day's clicks, in 3-hour blocks after sending")}>{t("Clicks in the first 24 hours")}</span>}>
          <div className="flex h-28 items-end gap-2 px-3 pt-3 pb-2">
            {st.first24.map((v, k) => <span key={k} className="flex flex-1 flex-col items-center gap-1" title={t("{value1}h: {value2}%", { value1: k * 3, value2: Math.round(v * 100) })}>
              <span className="w-full rounded-t bg-accent-500/70" style={{ height: `${Math.max(2, Math.round(v * 80))}px` }} />
              <span className="text-[11px] text-text-tertiary">{t("{value1}h", { value1: k * 3 })}</span>
            </span>)}
          </div>
        </Group>
      )}
      <Group title={t("Clicks per link")}>
        {st.links.length ? st.links.map((l) => <Row key={l.url} label={<span className="break-all">{l.url}</span>} value={n0(l.clicks)} />) : <Row label={t("{value1} doesn't give clicks per link here", { value1: nl.tool?.name ?? "Your tool" })} />}
      </Group>
      {marks.length > 0 && (
        <Group title={<span title={t("Share of the issue's clicks on each button")}>{t("Click map")}</span>}>
          {marks.map((b) => { const l = st.links.find((x) => x.url === b.href); return <Row key={b.id} label={b.text} sub={b.kind === "button" ? t("Button") : t("Heading")} value={b.kind === "button" && l ? `${Math.round((l.clicks / Math.max(1, st.clicks)) * 100)}%` : undefined} />; })}
        </Group>
      )}
    </div>
  );
}

/* ================================================================ New newsletter */

const DAYS = [msg("Sunday"), msg("Monday"), msg("Tuesday"), msg("Wednesday"), msg("Thursday"), msg("Friday"), msg("Saturday")];
const CADENCES: NlList["cadence"][] = [msg("twice a week"), "weekly", msg("every 2 weeks"), "monthly"];

export function LiveNewNewsletter() {
  const g = useGtm(); const tool = g.newsletter.tool; const { openArtifact } = useFrame();
  const price = useCredits()?.prices?.["newsletter.research"];
  const lists = tool ? [{ name: t("All subscribers"), count: tool.count }, { name: t("New list in {value1}", { value1: tool.name }), count: 0 }] : [];
  const [name, setName] = useState(""); const [list, setList] = useState(0); const [cadence, setCadence] = useState<NlList["cadence"]>("monthly");
  const [day, setDay] = useState(2); const [time, setTime] = useState("09:00"); const [sections, setSections] = useState<string[]>([msg("One lead piece"), msg("Customer story"), msg("One call to action")]);
  const [topic, setTopic] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  if (!tool) return <div className="flex flex-col gap-4"><PanelTitle title={t("New newsletter")} /><Group><Row label={t("Your newsletter tool")} sub={t("Issues go out from your own Mailchimp, Kit or similar")} value={<Primary label={t("Set up the newsletter")} onClick={() => openArtifact("setup")} />} /></Group></div>;
  const ok = name.trim().length > 1 && sections.length > 0;
  const create = async () => {
    setBusy(true); setErr("");
    try {
      const done = await withCredits("newsletter.research", () => {
        const l = lists[list]!;
        gtm.createNewsletter({ name: name.trim(), audience: l.name, count: l.count, cadence, day, time, sections: sections.join(", ") }, topic.trim());
        return true;
      });
      if (!done) { setErr(t("Not enough in your wallet · add money in Settings › Plan & usage")); return; }
      await flushState();
      const issue = gtmSnapshot().newsletter.issues[0];
      openArtifact(issue ? `issue:${issue.id}` : "issues");
    } catch (e) { setErr((e as Error)?.message || t("That didn't work · try again")); } finally { setBusy(false); }
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("New newsletter")} sub={t("Sent from {value1}, to the list you pick", { value1: tool.name })}
        right={<Primary busy={!!busy} label={busy ? t("Creating…") : t("Create and draft issue #1")} price={price ? centsPrice(price) : undefined} disabled={!ok || busy}
          title={ok ? t("Your AI drafts issue #1; you review it before anything is scheduled") : name.trim().length > 1 ? t("Pick at least one section") : t("Name it first")} onClick={() => void create()} />} />
      {err && <Warn>{tx(err)}</Warn>}
      <Group>
        <Row label={t("Name")} value={<input aria-label={t("Newsletter name")} placeholder={t("Newsletter name")} className={cx(input, "w-60")} value={name} onChange={(e) => setName(e.target.value)} />} />
        <Row label={<span title={t("Lists in your {value1} account", { value1: tool.name })}>{t("Send to")}</span>} value={<select aria-label={t("List")} className={sel} value={list} onChange={(e) => setList(+e.target.value)}>{lists.map((l, k) => <option key={l.name} value={k}>{l.name}{l.count ? ` · ${n0(l.count)}` : ""}</option>)}</select>} />
      </Group>
      <Group title={t("How it goes out")}>
        <Row label={t("How often")} value={<Pills label={t("How often")} options={CADENCES.map((c) => [c, c[0]!.toUpperCase() + c.slice(1)])} on={(c) => cadence === c} pick={setCadence} />} />
        <Row label={t("Day and time")} sub={<span title={t("In each subscriber's time zone")}>{t("Their time zone")}</span>} value={<span className="flex flex-wrap items-center gap-2">
          <select aria-label={t("Day")} className={sel} value={day} onChange={(e) => setDay(+e.target.value)}>{[1, 2, 3, 4, 5, 6, 0].map((d) => <option key={d} value={d}>{DAYS[d]}</option>)}</select>
          {cadence === "twice a week" && <span className="text-body-2-regular text-text-secondary">{t("and {day}", { day: tx(DAYS[(day + 3) % 7]!) })}</span>}
          <input aria-label={t("Time")} type="time" className={sel} value={time} onChange={(e) => setTime(e.target.value)} />
        </span>} />
        <Row label={<span title={t("Every issue follows this; you change it per issue")}>{t("What goes in")}</span>}>
          <span className="w-full pb-1"><Pills label={t("What goes in")} options={NL_SECTIONS.map((s) => [s, s])} on={(s) => sections.includes(s)} pick={(s) => setSections(sections.includes(s) ? sections.filter((x) => x !== s) : [...sections, s])} /></span>
        </Row>
        <Row label={<span title={t("Optional. Empty: your AI picks from your recent pages and posts")}>{t("First topic")}</span>}>
          <span className="w-full pb-1"><input aria-label={t("First topic")} placeholder={t("Optional")} className={cx(input, "w-full")} value={topic} onChange={(e) => setTopic(e.target.value)} /></span>
        </Row>
      </Group>
    </div>
  );
}
