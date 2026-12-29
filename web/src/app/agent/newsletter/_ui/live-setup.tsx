"use client";
import { msg, t, tn, tx } from "@/lib/i18n";
// Newsletter's set-up and settings on a real company, in LinkedIn's panel pattern. Everything the old /newsletter set-up and
// /newsletter/settings did, on the same store and routes: pick the tool (Mailchimp signs in on the company's own
// connection; Kit on the old Connections page; any other tool is copy and paste), the list read from that tool, then how it goes out
// (how often, day and time, what goes in, from, send or draft). "Plan the first issue" finishes set-up (gtm.confirmNl
// plans it) and opens it. Once set up the same panel is the settings, saved as you type.
import { useEffect, useState } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { runAction } from "@/lib/data/hooks";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { useConnect } from "@/components/agent-frame/live-jobs";
import { ToolLogo } from "@/components/agent-frame/ui";
import { cx } from "@/components/agent-ui/utils/cx";
import { flushState } from "@/lib/state-sync";
import { gtm, gtmSnapshot, useGtm } from "@/lib/gtm";
import { NL_SECTIONS, NL_TOOLS } from "@/lib/gtm-kit";
import { loadAudiences, takeTool, type NlAudiences } from "@/lib/gtm/nlsend";
import { Group, PanelTitle, Primary, Row, Toggle } from "../../linkedin/_shared/panels";
import { Warn } from "../../linkedin/_shared/cards";

const WEEKDAYS = [msg("Sunday"), msg("Monday"), msg("Tuesday"), msg("Wednesday"), msg("Thursday"), msg("Friday"), msg("Saturday")];
const CADENCES = [msg("twice a week"), msg("weekly"), msg("every 2 weeks"), msg("monthly")] as const;
const SENDS = new Set(["Mailchimp", "Kit"]);
const sel = "h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none";
const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
const cap = (s: string) => s[0]!.toUpperCase() + s.slice(1);

/** Pills to pick one (or several) from, as the frame's set-up forms draw them. */
function Pills<T extends string | number>({ label, options, on, pick }: { label: string; options: [T, string][]; on: (v: T) => boolean; pick: (v: T) => void }) {
  return (
    <span role="group" aria-label={label} className="flex flex-wrap gap-1.5">
      {options.map(([v, l]) => <button key={String(v)} type="button" aria-pressed={on(v)} onClick={() => pick(v)}
        className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset", on(v) ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-secondary-hover")}>{tx(l)}</button>)}
    </span>
  );
}

/** The connected Mailchimp or Kit and its lists (undefined while reading). Read again when this tab comes back, so a
 *  sign-in finished in the tool's own tab shows here without a reload. */
function useAudiences(): [NlAudiences | undefined, () => Promise<void>] {
  const [a, setA] = useState<NlAudiences | undefined>(undefined);
  useEffect(() => {
    let on = true;
    const read = (force: boolean) => void loadAudiences(force).then((x) => on && setA(x));
    read(false);
    const back = () => { if (document.visibilityState === "visible") read(true); };
    document.addEventListener("visibilitychange", back);
    return () => { on = false; document.removeEventListener("visibilitychange", back); };
  }, []);
  return [a, async () => setA(await loadAudiences(true))];
}

export function LiveNlSetup() {
  const g = useGtm(); const nl = g.newsletter; const localT = nl.tool; const { openArtifact } = useFrame();
  const [a, readAgain] = useAudiences(); const mc = useConnect(); const [more, setMore] = useState(false); const [busy, setBusy] = useState(false);
  // A Mailchimp or Kit connected on the company's connection moves set-up on, with its real lists (as the old set-up).
  useEffect(() => { if (a?.tool && (nl.setup === "connect" || (localT?.key !== "copy" && localT?.key !== a.tool))) takeTool(a); }, [a, nl.setup, localT?.key]);
  // Signed out for real first: only clearing it here left the sign-in on, and the next look connected it again.
  const disconnect = async (name: string) => {
    try { await runAction("frame.removeConnection", { id: name.toLowerCase() }); await readAgain(); gtm.disconnectTool(); }
    catch (e) { toast(t("Couldn't disconnect: {value1}", { value1: e instanceof Error && e.message ? tx(e.message) : t("try again") }), { status: "error" }); }
  };
  const done = nl.setup === "done";
  const lists = a?.lists ?? [];
  const finish = async () => {
    setBusy(true); gtm.confirmNl();
    // The issue opens in its own screen, which reads the saved newsletter: save first.
    await flushState(); setBusy(false);
    const id = gtmSnapshot().newsletter.issues[0]?.id;
    openArtifact(id ? `issue:${id}` : "issues");
  };
  // Mailchimp signs in from here; Kit isn't in this frame's Connections yet, so its old Connections page opens in a new
  // tab (this panel reads the list again when you come back); any other tool is copy and paste.
  const connect = (name: string) => (name === "Mailchimp" ? void mc.go("mailchimp") : name === "Kit" ? void window.open("/connections#kit", "_blank", "noopener") : gtm.connectTool(name));
  const tools = more ? NL_TOOLS : NL_TOOLS.slice(0, 4);
  const sections = nl.sections.split(",").map((x) => x.trim()).filter(Boolean);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={done ? t("Newsletter settings") : t("Set up the newsletter")} sub={done ? t("Saved as you type") : t("Sent from your own tool, to your own list")}
        right={!done ? <Primary busy={!!busy} label={busy ? t("Planning…") : t("Plan the first issue")} disabled={!localT || busy} title={localT ? undefined : t("Pick your newsletter tool first")} onClick={() => void finish()} /> : undefined} />

      <Group title={t("Newsletter tool")}>
        {localT ? (
          <Row label={localT.name} sub={localT.key === "copy" ? t("Copy and paste") : t("Drafts, scheduling, tests and results")}
            value={localT.key === "copy" ? <Primary label={t("Pick another tool")} variant="ghost" onClick={() => gtm.disconnectTool()} />
              : <span className="flex items-center gap-2"><Status size="sm">{t("Connected")}</Status><Primary label={t("Disconnect")} variant="ghost" onClick={() => void disconnect(localT.name)} /></span>} />
        ) : (
          <>
            {tools.map((x) => {
              const sends = SENDS.has(x.name);
              return <Row key={x.name} label={<span className="flex items-center gap-2"><ToolLogo name={x.name} size={24} />{x.name}</span>}
                sub={sends ? (x.note ?? t("Drafts, scheduling, tests and results")) : <span title={t("We give you each issue to paste into it")}>{t("Copy and paste for now")}</span>}
                value={a === undefined && sends ? <span className="text-body-2-regular text-text-tertiary">{t("Checking…")}</span>
                  : <Primary label={x.name === "Mailchimp" && mc.busy ? t("Connecting…") : sends ? t("Connect {value1}", { value1: x.name }) : t("Use {value1}", { value1: x.name })} variant={x.name === "Mailchimp" ? "primary" : "secondary"} disabled={x.name === "Mailchimp" && mc.busy} onClick={() => connect(x.name)} />} />;
            })}
            {!more && NL_TOOLS.length > 4 && <Row label={<button type="button" className="cursor-pointer text-text-secondary hover:underline" onClick={() => setMore(true)}>{t("More tools ({value1})", { value1: NL_TOOLS.length - 4 })}</button>} />}
          </>
        )}
      </Group>
      {mc.say && !localT && <Group><Row label={tx(mc.say)} value={<Primary label={t("Open Connections")} variant="secondary" onClick={() => openArtifact("connections")} />} /></Group>}
      {a?.error && !localT && <Warn>{tx(a.error)}</Warn>}

      {localT && localT.key !== "copy" && (
        <Group title={t("Your list")}>
          <Row label={localT.audience || t("Your list")} sub={t("From {value1}", { value1: localT.name })}
            value={lists.length > 1
              ? <select aria-label={t("List")} className={sel} value={localT.listId ?? ""} onChange={(e) => a && takeTool(a, e.target.value)}>{lists.map((l) => <option key={l.id} value={l.id}>{l.name}{l.count !== null ? ` · ${l.count.toLocaleString("en-US")}` : ""}</option>)}</select>
              : localT.count ? tn(localT.count, "{count} subscriber", "{count} subscribers") : undefined} />
        </Group>
      )}

      {localT && (
        <Group title={t("How it goes out")}>
          <Row label={t("How often")} value={<Pills label={t("How often")} options={CADENCES.map((c) => [c, cap(tx(c))])} on={(c) => nl.cadence === c} pick={(c) => gtm.editNl({ cadence: c })} />} />
          <Row label={t("Day and time")} sub={<span title={t("In each subscriber's time zone")}>{t("Their time zone")}</span>} value={<span className="flex flex-wrap items-center gap-2">
            <select aria-label={t("Day")} className={sel} value={nl.day} onChange={(e) => gtm.editNl({ day: +e.target.value })}>{[1, 2, 3, 4, 5, 6, 0].map((d) => <option key={d} value={d}>{tx(WEEKDAYS[d])}</option>)}</select>
            {nl.cadence === "twice a week" && <span className="text-body-2-regular text-text-secondary">{t("and {day}", { day: tx(WEEKDAYS[(nl.day + 3) % 7]!) })}</span>}
            <input aria-label={t("Time")} type="time" className={sel} value={nl.time} onChange={(e) => gtm.editNl({ time: e.target.value })} />
          </span>} />
          <Row label={t("What goes in")}>
            <span className="w-full pb-1"><Pills label={t("What goes in")} options={NL_SECTIONS.map((s) => [s, tx(s)])} on={(s) => sections.includes(s)}
              pick={(s) => gtm.editNl({ sections: (sections.includes(s) ? sections.filter((x) => x !== s) : [...sections, s]).join(", ") })} /></span>
          </Row>
          <Row label={t("From")}>
            <span className="flex w-full flex-wrap gap-2 pb-1">
              <input aria-label={t("From name")} placeholder={t("Name")} className={cx(input, "w-44")} value={nl.fromName} onChange={(e) => gtm.editNl({ fromName: e.target.value })} />
              <input aria-label={t("From email")} type="email" autoComplete="email" spellCheck={false} autoCapitalize="off" placeholder="you@company.com" className={cx(input, "w-60 flex-1")} value={nl.fromEmail} onChange={(e) => gtm.editNl({ fromEmail: e.target.value })} />
            </span>
          </Row>
          {localT.key !== "copy" && <Row label={t("Send it for me on schedule")} sub={nl.draftOnly ? t("Off: saved as a draft in {value1}, you send it", { value1: localT.name }) : t("Scheduled in {value1} once you approve", { value1: localT.name })}
            value={<Toggle label={t("Send it for me on schedule")} on={!nl.draftOnly} onChange={(v) => gtm.editNl({ draftOnly: !v })} />} />}
        </Group>
      )}
    </div>
  );
}
