"use client";
import { t, tx } from "@/lib/i18n";
// Settings › Your AI on a server copy. Hosting choices are not shown: where Claude runs is
// set with us (Book a call). Then each person signs in with their own Claude or ChatGPT plan; the
// sign-in stays on their own private machine. Reads /api/install (on or not) and /api/ai (each person's sign-in).
import { useCallback, useEffect, useState } from "react";
import { everyVisible } from "@/lib/poll";
import { BookCall } from "./always-on";
import { Done, Group, Line, LoadFailed, Primary, Row, Skeleton, Warn } from "./ui";


type Opt = { id: string; name: string; cost: string; keys: ("token" | "teamId" | "projectId" | "apiUrl")[]; where: string };
type AiPart = { host: string | null; saved: boolean; fromEnv: boolean; hasToken: boolean; teamId: string; projectId: string; apiUrl: string; options: Opt[] };
type Inst = { canSet: boolean; ai: AiPart; said?: string; error?: string };
type Conn = { status: string; plan: string | null; account: string | null; login_url: string | null; login_code: string | null; last_error: string | null };
type Ai = { ready: boolean; claude: Conn; chatgpt: Conn; writer: string | null };

const input = "h-9 min-w-0 flex-1 rounded-lg border border-border-primary bg-background-primary px-3 text-body-regular text-text-primary";
async function post(url: string, body: Record<string, unknown>) {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  return r ? r.json().catch(() => ({ error: t("That didn't work · try again") })) : { error: t("Couldn't reach the server") };
}

export function AiHostAndPlans() {
  const [inst, setInst] = useState<Inst | null>(null); const [failed, setFailed] = useState(false);
  const load = () => { setFailed(false); void fetch("/api/install", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => j?.ai && setInst(j)).catch(() => setFailed(true)); };
  useEffect(load, []); // eslint-disable-line react-hooks/exhaustive-deps
  if (!inst) return failed ? <LoadFailed what={t("where your AI runs")} onRetry={load} /> : <Skeleton rows={2} />;
  // Where Claude runs is never a choice on screen. Once it is set on the
  // server, each person signs in to their own plan here.
  return inst.ai.host ? <Plans /> : null;
}

/** Running on a server of their own: through a call, never a list of hosts. */
export function OwnServer() {
  return <Group><Row label={t("Run it on your own server")} sub={t("We set it up with you")}><BookCall topic="Run it on our own server" /></Row></Group>;
}

const NAME = { claude: "Claude", chatgpt: "ChatGPT" } as const;
function Plans() {
  const [v, setV] = useState<Ai | null>(null); const [err, setErr] = useState(""); const [failed, setFailed] = useState(false);
  const load = useCallback(() => { void fetch("/api/ai", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => { setFailed(false); if (j?.claude) setV(j); }).catch(() => setFailed(true)); }, []);
  useEffect(() => { load(); }, [load]);
  const waiting = v && (v.claude.status === "signing_in" || v.chatgpt.status === "signing_in");
  useEffect(() => (waiting ? everyVisible(() => { void post("/api/ai", { action: "check", provider: v!.claude.status === "signing_in" ? "claude" : "chatgpt" }).then(load); }, 3000) : undefined), [waiting, v, load]);
  if (!v) return failed ? <LoadFailed what={t("your AI plans")} onRetry={load} /> : <Skeleton rows={2} />;
  const act = async (body: Record<string, unknown>) => { setErr(""); const j = await post("/api/ai", body); if (j.error) setErr(j.error); load(); };
  return (
    <Group title={t("Your Claude or ChatGPT plan")}>
      <Line>{t("Sign in once with your own plan. It stays on your own private machine; we never see it.")}</Line>
      {err && <Warn>{err}</Warn>}
      {(["claude", "chatgpt"] as const).map((p) => <PlanRow key={p} p={p} c={v[p]} act={act} />)}
    </Group>
  );
}

function PlanRow({ p, c, act }: { p: "claude" | "chatgpt"; c: Conn; act: (b: Record<string, unknown>) => Promise<void> }) {
  const [code, setCode] = useState("");
  if (c.status === "connected") return <Row label={NAME[p]} sub={[c.plan, c.account].filter(Boolean).join(" · ") || t("Signed in")}><Primary label={t("Sign out")} variant="ghost" onClick={() => void act({ action: "logout", provider: p })} /></Row>;
  if (c.status === "signing_in") return (
    <Row label={NAME[p]} sub={c.login_url ? (c.login_code ? t("Open the sign-in page and enter {value1}", { value1: c.login_code }) : t("Open the sign-in page, then paste the code it shows")) : t("Getting your machine ready · the first time takes a minute or two")}>
      <div className="flex flex-wrap items-center gap-2">
        {c.login_url && <Primary label={t("Open sign-in")} href={c.login_url} />}
        {c.login_url && p === "claude" && !c.login_code && <>
          <input className={`${input} w-48 flex-none`} aria-label={t("Code from the sign-in page")} spellCheck={false} autoCorrect="off" autoCapitalize="off" autoComplete="off" value={code} onChange={(e) => setCode(e.target.value)} placeholder={t("Paste the code")} />
          <Primary label={t("Send code")} variant="secondary" disabled={code.trim().length < 6} onClick={() => void act({ action: "code", code: code.trim() }).then(() => setCode(""))} />
        </>}
        <Primary label={t("Cancel")} variant="ghost" onClick={() => void act({ action: "cancel", provider: p })} />
      </div>
    </Row>
  );
  return <Row label={NAME[p]} sub={tx(c.last_error ?? t("Not signed in"))}><Primary label={t("Sign in to {value1}", { value1: NAME[p] })} variant="secondary" onClick={() => void act({ action: "start", provider: p })} /></Row>;
}
