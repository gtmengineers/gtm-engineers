"use client";
// Connections › Microsoft Clarity: visitor recordings and clicks, kept with the company's other data. Connect
// opens its sign-in in the browser; several projects ask which one is this company's; then every agent can look.
import { Fragment, useCallback, useEffect, useRef, useState } from "react";
import { runAction } from "@/components/agent-ui/kit";
import type { ClarityState } from "@/contracts/frame";
import { t, tx } from "@/lib/i18n";
import { everyVisible } from "@/lib/poll";
import { EveryOf, ToolTile } from "./tool-tile";
import { Primary, Warn } from "./ui";

const NAME = "Microsoft Clarity";
type Ask = { start?: boolean; other?: boolean; stop?: boolean; project?: string };

export function ClarityRow({ onChange }: { onChange?: () => void }) {
  const [d, setD] = useState<ClarityState | null>(null);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState("");
  const opening = useRef(false);
  const run = useCallback(async (body: Ask = {}) => {
    if (body.start) opening.current = true;
    try {
      const r = await runAction("tools.clarity", body);
      setD(r); setErr("");
      // Its sign-in page, once per Connect.
      if (r.state !== "starting") { if (opening.current && r.state === "waiting" && r.url) window.open(r.url, "_blank", "noopener"); opening.current = false; }
    }
    catch (e) { setErr(e instanceof Error && e.message ? e.message : t("That didn't work · try again")); }
  }, []);
  useEffect(() => { let live = true; runAction("tools.clarity", {}).then((r) => { if (live) setD(r); }).catch(() => {}); return () => { live = false; }; }, []);
  const going = d?.state === "starting" || d?.state === "waiting";
  useEffect(() => (going ? everyVisible(() => void run(), 2000) : undefined), [going, run]);
  const on = d?.state === "on";
  const go = async (k: string, body: Ask) => { setBusy(k); await run(body); setBusy(""); if (body.project) onChange?.(); };
  if (!d?.can) return null;
  const sub = on ? (d.project ? t("Connected · {project}", { project: d.project }) : t("Connected · agents can look at recordings and clicks"))
    : d.state === "starting" ? t("Opening the sign-in page")
    : d.state === "waiting" ? t("Sign in with Microsoft Clarity in the page that opened")
    : d.state === "pick" ? ((d.projects ?? []).length === 1 && d.current ? t("This is the only project in the account you signed in with") : t("Which project is this company's?"))
    : t("Visitor recordings: where people get stuck on your pages");
  const below = [d.state === "pick" && <Fragment key="pick">{d.state === "pick" && (
        <div className="flex flex-wrap gap-2" role="group" aria-label={t("Which project is this company's?")}>
          {(d.projects ?? []).map((p) => <Primary key={p.id} label={p.id.toLowerCase() === d.current?.toLowerCase() ? t("{project} · in use", { project: p.name }) : p.name} variant="secondary" busy={busy === p.id} disabled={!!busy} onClick={() => void go(p.id, { project: p.id })} />)}
          <Primary label={t("Use another account")} variant="ghost" busy={busy === "other"} disabled={!!busy} onClick={() => void go("other", { start: true, other: true })} />
        </div>
      )}</Fragment>, !!(err || (d.state === "failed" && d.error)) && <Fragment key="err">{(err || (d.state === "failed" && d.error)) && <div><Warn>{tx(err || d.error || "")}</Warn></div>}</Fragment>].filter(Boolean);
  return (
    <div className="contents" data-clarity={d.state}>
      <ToolTile name={NAME} line={sub} on={on} busy={going || d.state === "pick"} foot={on ? <EveryOf name={NAME} /> : undefined} below={below.length ? <>{below}</> : undefined}>
        {going ? (
          <div className="flex flex-wrap gap-1">
            {d.url && <Primary label={t("Open the page again")} variant="ghost" onClick={() => window.open(d.url ?? "", "_blank", "noopener")} />}
            <Primary label={t("Cancel")} variant="ghost" onClick={() => void go("stop", { stop: true })} />
          </div>
        ) : d.state === "pick" ? <Primary label={t("Cancel")} variant="ghost" disabled={!!busy} onClick={() => void go("stop", { stop: true })} />
          : <Primary label={on ? t("Change project") : t("Connect")} variant={on ? "ghost" : "secondary"} busy={busy === "start"} disabled={!!busy} onClick={() => void go("start", { start: true })} />}
      </ToolTile>
    </div>
  );
}
