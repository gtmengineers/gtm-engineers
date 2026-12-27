"use client";
import { t, tn, tx } from "@/lib/i18n";
// Settings › Your AI › On this computer: every AI the Mac app found — Claude Code, Codex, Antigravity (or
// Gemini) CLI, OpenCode and a pasted OpenRouter key — with its state, models and the one step that makes it ready (sign in,
// install, start it, paste a key), plus how Auto picks a model for each kind of job. Keys stay on the Mac.
import { AiHostAndPlans, OwnServer } from "./ai-host";
import { useState } from "react";
import { autoPick, desktop, INSTALL, TIER_HINT, TIER_NAME, useAis, type MacAi, type Tier } from "./ai-models";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { Group, Line, Primary, Row, ToolLogo } from "./ui";

const inputCls = "h-9 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
// Claude Code and Codex: sign in without a Terminal; the sign-in is the maker's own page in
// the browser, so the step waits for it and then looks again.
type Step = { label: string; busy?: string; run: () => Promise<unknown> | void };
function step(a: MacAi): Step | null {
  const d = desktop()?.ai;
  const open = () => (d ? d.install(a.id) : void window.open(INSTALL[a.id], "_blank", "noopener"));
  if (a.kind === "key") return null;
  // Every AI installs from its maker's own page (the app doesn't run an install script it can't check).
  if (!a.installed) return { label: t("Install"), run: open };
  if (!a.signedIn && (a.id === "claude" || a.id === "codex")) return { label: t("Sign in"), busy: t("Approve in your browser…"), run: () => d?.login(a.id) };
  if (!a.signedIn && a.id === "gemini") return { label: t("Sign in"), run: () => void d?.login(a.id) };
  if (!a.signedIn) return { label: t("How to set it up"), run: open };
  return null;
}
function StepButton({ s, done }: { s: Step; done: () => void }) {
  const [busy, setBusy] = useState(false);
  if (busy && s.busy) return <span className="text-body-2-regular text-text-secondary">{tx(s.busy)}</span>;
  return <Primary label={tx(s.label)} variant="secondary" onClick={() => { setBusy(true); void Promise.resolve(s.run()).finally(() => { setBusy(false); done(); }); }} />;
}

function KeyRow({ a, onSaved }: { a: MacAi; onSaved: () => void }) {
  const [key, setKey] = useState(""), [err, setErr] = useState(""), [open, setOpen] = useState(false);
  const d = desktop()?.ai;
  const label = <span className="flex items-center gap-2"><ToolLogo name={a.name} size={24} />{a.name}</span>;
  if (a.signedIn) return <Row label={label} sub={tn(a.models.length, "{line} · {count} model", "{line} · {count} models", { line: tx(a.line) })}><ConfirmButton label={t("Remove key")} question={t("Remove the {value1} key?", { value1: a.name })} onConfirm={() => void d?.removeKey(a.id).then(onSaved)} /></Row>;
  return (
    <Row label={label} sub={open ? undefined : tx(a.line)}>
      {open ? (
        <span className="flex w-full max-w-sm items-center gap-2">
          <input type="password" autoComplete="off" value={key} onChange={(e) => { setKey(e.target.value); setErr(""); }} placeholder={t("Paste the key")} className={inputCls} aria-label={t("{value1} key", { value1: a.name })} />
          <Primary label={t("Save key")} compact onClick={() => void d?.setKey(a.id, key).then((r) => { if (r && !r.signedIn) setErr(r.line); else { setKey(""); setOpen(false); onSaved(); } }).catch((e: Error) => setErr(e.message.replace(/^.*Error: /, "")))} />
          {err && <span className="text-body-2-regular text-text-secondary">{tx(err)}</span>}
        </span>
      ) : (
        <span className="flex items-center gap-1"><Primary label={t("Get a key")} variant="secondary" href={INSTALL[a.id]} />{d && <Primary label={t("Paste key")} variant="secondary" onClick={() => setOpen(true)} />}</span>
      )}
    </Row>
  );
}

export function MacAis() {
  const { ais, refresh, source, loading } = useAis();
  // A server copy: where Claude Code runs and each person's plan sign-in, then the Mac app note.
  if (source === "server") return <><AiHostAndPlans /><Group title={t("On your computer")}><Line>{t("The desktop app finds Claude Code, Codex, Antigravity and OpenCode on your Mac and answers on your own plans.")}</Line></Group><OwnServer /></>;
  const tools = ais.filter((a) => a.kind !== "key"), keys = ais.filter((a) => a.kind === "key");
  return (
    <>
      <Group title={t("Auto picks")} action={<Primary label={t("Check again")} variant="ghost" compact onClick={refresh} />}>
        {(["deep", "everyday", "quick"] as Tier[]).map((translationValue) => <Row key={translationValue} label={tx(TIER_NAME[translationValue])} sub={tx(TIER_HINT[translationValue])} value={loading ? t("Looking for your AIs…") : autoPick(ais, translationValue)} />)}
      </Group>
      <Group title={t("On this computer")}>
        {tools.map((a) => {
          const s = step(a);
          return (
            <Row key={a.id} label={<span className="flex items-center gap-2"><ToolLogo name={a.name} size={24} />{a.name}</span>} sub={a.installed && a.signedIn ? tn(a.models.length, "{line} · {count} model", "{line} · {count} models", { line: tx(a.line) }) : tx(a.line)}>
              {s ? <StepButton s={s} done={refresh} /> : <span className="text-body-2-regular text-text-secondary">{t("Ready")}</span>}
            </Row>
          );
        })}
      </Group>
      {keys.length > 0 && <Group title={t("Your key")}><Line>{t("Stays on this computer. We never see it.")}</Line>{keys.map((a) => <KeyRow key={a.id} a={a} onSaved={refresh} />)}</Group>}
    </>
  );
}
