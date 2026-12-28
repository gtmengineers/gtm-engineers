"use client";
// The first open of a new company: a conversation with the Chief of staff, not a form. It shows its work and asks you to confirm rather than fill in: your name, your AI (found on this Mac), your
// website (guessed from a work email), a read of the whole site on your own AI with a line per thing found, one card of
// what it learned to fix in place plus your CRM, whether to start with the Mac, then what matters most this quarter. That
// answer goes to the person's own AI as a normal chat message, and the chat carries on from there: the set-up questions
// here are the app's, everything after them is the AI's. Each set-up line types itself out. Finished or skipped, it's
// saved as chief.welcome. Only a real company sees it; the demo is untouched.
import { useEffect, useRef, useState } from "react";
import { runAction, UserMsg, useView } from "@/components/agent-ui/kit";
import type { SiteFacts, SiteRead, SiteReadProgress } from "@/contracts/frame";
import { everyVisible } from "@/lib/poll";
import { msg, t } from "@/lib/i18n";
import { useSession } from "./frame-api";
import { desktop, useAis } from "./ai-models";
import { AI_NAME, KEY_NAME, useAI } from "@/lib/ai-connections";
import { Primary, Warn } from "./ui";
import { Said, Typed } from "./typing";
import { chip, CRMS, EMPTY_FACTS, field, ReadBack, ReadingLive, ReadLines, ReadProgressCard } from "./first-run/read-back";
import { useKeepFirstRun, useSavedFirstRun, type FirstRunSession } from "./first-run/session";

/** Whose plan the work runs on, in the words people know: Claude for Claude Code, ChatGPT for Codex. */
const planOf = (a?: { id?: string; name?: string }) => (a?.id === "codex" ? "ChatGPT" : a?.id === "claude" ? "Claude" : a?.name ?? "AI");

const settings = (tab: string) => window.dispatchEvent(new CustomEvent("agent-frame:settings", { detail: tab }));

export const ROLES = [msg("Founder or CEO"), msg("Head of marketing"), msg("Marketer"), msg("Sales")] as const;
const PUBLIC_MAIL = /^(gmail|googlemail|outlook|hotmail|live|msn|yahoo|ymail|icloud|me|mac|aol|proton|protonmail|pm|gmx|zoho|yandex|mail|fastmail|hey)\./i;
/** A company domain from a work email; none for a public mailbox or a placeholder (.local, no real top-level domain). */
const workDomain = (email: string) => {
  const d = email.split("@")[1]?.toLowerCase().trim() ?? "";
  return /^[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,24}$/.test(d) && !PUBLIC_MAIL.test(d) && !/\.(local|localhost|internal|test|example|invalid|lan|home)$/.test(d) ? d : "";
};
const bare = (u: string) => u.trim().replace(/^https?:\/\//i, "").replace(/^www\./i, "").replace(/\/.*$/, "");
const fromDomain = (d: string) => { const w = d.split(".")[0] ?? ""; return w ? w[0]!.toUpperCase() + w.slice(1) : ""; };
const noAi = (r: SiteRead) => r.reason === "no-ai" || /no ai|your ai|claude code|codex|api key|signed out|sign in/i.test(r.error ?? "");
/** A title part cut at a word with "…", never mid-word. */
const clip = (s: string, n: number) => { const x = s.trim(); if (x.length <= n) return x; const head = x.slice(0, n - 1); const i = head.lastIndexOf(" "); return `${(i > 0 ? head.slice(0, i) : head).replace(/[\s,;:.\-–—]+$/, "")}…`; };
/** "Clay", "Clay and Apollo", or "Clay, Apollo and others" when the site compares itself with many. */
const rivalsLine = (cs: SiteFacts["competitors"]) => { const n = cs.map((c) => c.name); return n.length <= 2 ? n.join(t(" and ")) : t("{a}, {b} and others", { a: n[0]!, b: n[1]! }); };
const atLimit = (r: SiteRead) => r.reason === "limit" || /limit|quota|rate|usage|too many/i.test(r.error ?? "");

type Item = { kind: "chief"; text: string } | { kind: "you"; text: string } | { kind: "read"; domain: string; lines: string[]; progress?: SiteReadProgress };
type Step = "name" | "ai" | "site" | "reading" | "read-failed" | "pitch" | "card" | "brief" | "goal" | "jobs" | "skipped";
type Goal = { kind: "demos" | "search" | "compete" | "other"; text: string };
type Field = "sell" | "buyers" | "proof" | "competitors" | "tone" | "topics";

/** The Chief's one-line yes to the person's own correction. */
function editedLine(f: SiteFacts, edited: Field[]): string {
  const k = edited[0]; if (!k) return "";
  const v = k === "sell" ? f.sell : k === "tone" ? f.tone : k === "buyers" ? f.buyers.map((b) => b.name).join(", ") : k === "competitors" ? f.competitors.map((c) => c.name).join(", ") : f[k].join(", ");
  return v ? t("Got it: {value}. Every agent uses that now.", { value: clip(v, 90) }) : t("Got it. Every agent uses your version now.");
}

/** The first run, carrying on from its saved progress (first-run/session.ts) after a reload or a restart. */
export function FirstRun() {
  const saved = useSavedFirstRun();
  if (saved === undefined) return null;
  return <FirstRunFlow saved={saved} />;
}

function FirstRunFlow({ saved }: { saved: FirstRunSession | null }) {
  const ses = useView("frame.session");
  const welcome = useView("frame.setup", { agent: "chief", part: "welcome" });
  const { me, company } = useSession();
  const { ais, source, loading: aiLoading, refresh } = useAis();
  // The same store Settings › Your AI saves to (/api/ai: the person's API key or signed-in Claude / ChatGPT).
  const aiConn = useAI();
  const resumed = !!me.name;

  // The conversation so far. Items before `shown` are said; the one at `shown` is typing; later ones wait their turn.
  const hello = t("Hi, I'm your Chief of staff. I run your marketing agents. What should I call you?");
  const [items, setItems] = useState<Item[]>(() => (saved ? saved.items : resumed ? [{ kind: "chief", text: hello }, { kind: "you", text: me.name }] : [{ kind: "chief", text: hello }]));
  const [shown, setShown] = useState(saved ? saved.items.length : resumed ? 2 : 0);
  const [step, setStep] = useState<Step>(saved ? (saved.step as Step) : resumed ? "ai" : "name");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const [name, setName] = useState("");
  const [url, setUrl] = useState(() => saved?.url || bare(company.site) || workDomain(me.email));
  const [readId, setReadId] = useState(saved?.readId ?? "");
  const [lastRead, setLastRead] = useState<SiteRead | null>(null);
  const [facts, setFacts] = useState<SiteFacts>(saved?.facts ? { ...EMPTY_FACTS, ...saved.facts } : EMPTY_FACTS);
  const [edited, setEdited] = useState<Field[]>((saved?.edited ?? []) as Field[]);
  const [crm, setCrm] = useState(saved?.crm ?? "");
  const [goal, setGoal] = useState<Goal | null>((saved?.goal as Goal | null) ?? null);
  const [goalText, setGoalText] = useState("");
  const [pitch, setPitch] = useState("");
  const [pitched, setPitched] = useState(saved?.pitched ?? false);   // "what you sell" typed by the person, not read
  const [aiSaid, setAiSaid] = useState<"" | "found" | "missing">(saved ? "found" : "");
  const [looked, setLooked] = useState(false);
  const [blocked, setBlocked] = useState(false);   // the read said the AI didn't answer: wait for Check again
  const [crmSay, setCrmSay] = useState("");
  const end = useRef<HTMLDivElement>(null);

  useKeepFirstRun({ step, items, url, readId, facts, edited, crm, goal, pitched });

  const say = (...lines: string[]) => setItems((p) => [...p, ...lines.filter(Boolean).map((text): Item => ({ kind: "chief", text }))]);
  const answer = (text: string) => setItems((p) => [...p, { kind: "you", text }]);
  const idle = shown >= items.length;
  // The person's own answers and a finished read don't type; they're on screen at once.
  useEffect(() => { const it = items[shown]; if (it && it.kind !== "chief") setShown((n) => n + 1); }, [items, shown]);
  // Braces: newer browsers return a promise from scrolling, and an effect may only return a clean-up.
  const scroll = () => { end.current?.scrollIntoView({ block: "end" }); };
  useEffect(scroll, [items.length, shown, step]);
  useEffect(() => { setErr(""); }, [step]);

  const first = (name || me.name).split(/\s+/)[0] ?? "";
  const domain = bare(url);
  const companyName = facts.name || (company.name && company.name !== domain ? company.name : "") || fromDomain(domain);

  // Your AI: the one the Mac app found, or a saved API key. In a browser the server's own AI is not yours.
  const key = aiConn.view?.key && !aiConn.view.key.last_error ? aiConn.view.key : null;
  const signedIn = aiConn.view ? (["claude", "chatgpt"] as const).find((p) => aiConn.view![p].status === "connected") : undefined;
  const ready = source === "mac" ? ais.filter((a) => a.installed && a.signedIn).sort((a, b) => (a.id === "claude" ? -1 : b.id === "claude" ? 1 : 0))
    : key ? [{ name: t("your {tool} key", { tool: KEY_NAME[key.provider] }) }] : signedIn ? [{ name: AI_NAME[signedIn] }] : [];
  const engine = ready[0]?.name ?? "";
  const signedOut = source === "mac" ? ais.find((a) => a.installed && !a.signedIn) : undefined;
  const aiKnown = source === "mac" ? !aiLoading : !!aiConn.view || !!aiConn.error;
  const privacy = source === "mac" ? t("Everything stays on this Mac. Your AI reads your site; nothing is sent to us.") : "";
  useEffect(() => {
    if (step !== "ai" || !aiKnown) return;
    if (ready[0] && !blocked) {
      setAiSaid("found");
      say(source === "mac" ? t("Thanks, {name}. I found {ai} on this Mac. I use your {plan} plan to read your site and write for you, at no extra cost.", { name: first, ai: engine, plan: planOf(ready[0]) })
        : t("Thanks, {name}. I'll think with {ai}, on your own plan.", { name: first, ai: engine }),
      privacy,
      url ? t("Is {site} your company website?", { site: url }) : t("What's your company website?"));
      setStep("site");
    } else if (aiSaid !== "missing") {
      setAiSaid("missing");
      say(signedOut ? t("{name} is on this Mac but signed out. Open the {plan} app and sign in, and I'll pick it up.", { name: signedOut.name, plan: planOf(signedOut) })
        : source === "mac" ? t("I work with your own Claude or ChatGPT plan, at no extra cost. Download the Claude or ChatGPT app, open it and sign in. I'll notice when it's ready.")
        : t("I think and write with your own AI, on your own plan, and I can't find one here yet. Add your AI in Settings, then I'll check again."));
    }
  }, [step, aiKnown, ready.length, blocked]);   // eslint-disable-line react-hooks/exhaustive-deps
  // Back from Settings or Terminal: look again when the window comes back into focus.
  useEffect(() => {
    if (step !== "ai" || aiSaid !== "missing") return;
    const f = () => { refresh(); aiConn.reload(); };
    window.addEventListener("focus", f); return () => window.removeEventListener("focus", f);
  }, [step, aiSaid]);   // eslint-disable-line react-hooks/exhaustive-deps

  const act = async (fn: () => Promise<unknown>) => {
    setBusy(true); setErr("");
    try { await fn(); return true; } catch (e) { setErr((e as Error).message || t("That didn't save · try again")); return false; } finally { setBusy(false); }
  };
  const saveWelcome = (value: Record<string, unknown>) => runAction("frame.saveSetup", { agent: "chief", part: "welcome", value: { started: true, ...value, at: new Date().toISOString() } });

  const saveName = () => {
    const n = name.trim(); if (!n || busy) return;
    void act(async () => { await runAction("frame.saveMe", { name: n }); ses.refetch(); answer(n); setStep("ai"); });
  };
  const readSite = (again = false) => {
    if (!domain || busy) return;
    void act(async () => {
      const r = await runAction("frame.readSite", { site: domain });
      if (!again) answer(domain);
      setLastRead(null); setReadId(r.id); setStep("reading");
    });
  };
  const readEnded = (r: SiteRead) => {
    setReadId("");
    // A site that didn't open: no "Read 0 pages" card, only why.
    const nothing = r.state !== "done" && r.progress?.read === 0;
    if (!nothing && (r.lines.length || r.progress)) setItems((p) => [...p, { kind: "read", domain, lines: r.lines, progress: r.progress }]);
    if (r.state === "done" && r.facts) {
      const f = { ...EMPTY_FACTS, ...r.facts, sources: r.facts.sources ?? {} };
      setFacts(f);
      say(t("Here's what I learned about {company}. Fix anything that's off.", { company: f.name || companyName }));
      setStep("card");
    } else if (noAi(r) && !atLimit(r)) {
      say(r.error || t("I need your AI to read your site."));
      setAiSaid("missing"); setBlocked(true); setStep("ai");
    } else {
      setLastRead(r);
      say(r.lines.length && !nothing ? t("I read part of {site}, then stopped: {error}", { site: domain, error: r.error || t("no reason given") })
        : r.error ? t("I couldn't read {site}: {error}", { site: domain, error: r.error }) : t("I couldn't read {site}.", { site: domain }));
      setStep("read-failed");
    }
  };
  const skipRead = () => { answer(t("I'll tell you")); say(t("In one line, what do you sell?")); setStep("pitch"); };
  const savePitch = () => {
    const p = pitch.trim(); if (!p) return;
    answer(p); setFacts({ ...EMPTY_FACTS, sell: p }); setPitched(true);
    say(t("Got it. Fill in what you can, or leave it for later.")); setStep("card");
  };

  const askGoal = () => { say(t("What matters most this quarter?")); setStep("goal"); };
  // Starting with the Mac is asked, never switched on by itself; the menu bar's "Start at login" changes it later.
  const pickBrief = (yes: boolean) => void act(async () => {
    if (yes) await desktop()?.startAtLogin?.(true);
    answer(yes ? t("Yes, every morning") : t("No thanks"));
    askGoal();
  });
  const confirm = () => void act(async () => {
    const real = crm !== "none" && crm !== "other";
    await runAction("frame.confirmProfile", { facts: { ...facts, name: companyName }, edited: pitched && !edited.includes("sell") ? [...edited, "sell"] : edited, crm: crm || null });
    await runAction("frame.saveCompany", { company: { name: companyName, site: domain, pitch: facts.sell } }).catch(() => {});
    ses.refetch();
    const crmName = CRMS.find(([id]) => id === crm)?.[1];
    answer(real && crmName ? t("Looks right. We use {crm}.", { crm: crmName }) : crm === "none" ? t("Looks right. No CRM yet.") : t("Looks right."));
    say(editedLine(facts, edited));
    if (desktop()?.startAtLogin) { say(t("Want a brief ready every morning at 9? I'd open quietly in the menu bar when you log in to your Mac.")); setStep("brief"); }
    else askGoal();
  });

  const named = facts.competitors.filter((c) => !c.guess);
  const goals: Goal[] = [
    facts.buyers[0]?.name ? { kind: "demos", text: t("More demos from {buyer}", { buyer: facts.buyers[0].name }) } : { kind: "demos", text: t("More demos") },
    facts.keywords[0] ? { kind: "search", text: t("Show up in Google and AI answers for {keyword}", { keyword: facts.keywords[0] }) } : { kind: "search", text: t("Show up in Google and AI answers") },
    // Named only when the site compares itself with one or two; with many, no favourite (and never a guess).
    ...(facts.competitors[0] ? [{ kind: "compete" as const, text: named.length && named.length <= 2 ? t("Win more deals against {competitor}", { competitor: rivalsLine(named) }) : t("Win more deals against your competitors") }] : []),
  ];
  // Their goal, in their words, is the chat's first message: their own AI answers it with its tools, like any other.
  const pickGoal = (g: Goal) => void act(async () => {
    setGoal(g);
    await saveWelcome({ done: true, goal: g.text, goalKind: g.kind, crm: crm || null, skipped: false, tz: Intl.DateTimeFormat().resolvedOptions().timeZone });
    ses.refetch(); welcome.refetch();
    setStep("jobs");
    window.dispatchEvent(new CustomEvent("agent-frame:answer", { detail: g.text }));
  });
  // The read names the company as soon as the home page says it: the company switcher picks the name up mid-read.
  const refetchSes = useRef(ses.refetch); refetchSes.current = ses.refetch;
  useEffect(() => (step === "reading" ? everyVisible(() => refetchSes.current(), 4000) : undefined), [step]);
  const skipAll = () => void act(async () => {
    await saveWelcome({ done: true, skipped: true, goal: goal?.text ?? null, goalKind: goal?.kind ?? null, crm: crm || null, tz: Intl.DateTimeFormat().resolvedOptions().timeZone });
    ses.refetch(); welcome.refetch();
    answer(t("Skip setup, I'll look around"));
    say(t("Sure. What should we work on?"));
    setStep("skipped");
  });

  const done = step === "jobs" || step === "skipped";
  return (
    <div className="flex w-full flex-col gap-4">
      {/* One place to answer: while set-up asks its questions here, the chat box below is hidden, so
          the screen never shows two inputs ("What should I call you?" above, "Hi, what do you need today?" below). */}
      {!done && <style>{"[data-composer]{display:none}"}</style>}
      {items.slice(0, shown + 1).map((it, i) => it.kind === "you" ? <UserMsg key={i} text={it.text} />
        : it.kind === "read" ? (it.progress ? <ReadProgressCard key={i} domain={it.domain} p={it.progress} live={false} /> : <ReadLines key={i} domain={it.domain} lines={it.lines} reading={false} />)
        : i < shown ? <Said key={i} text={it.text} />
        : <Typed key={i} text={it.text} instant={i < 1 && resumed} onTick={scroll} onDone={() => setShown((n) => Math.max(n, i + 1))} />)}

      {step === "reading" && readId && idle && <ReadingLive id={readId} domain={domain} engine={engine} onEnd={readEnded} onTick={scroll} />}

      {idle && <div className="flex w-full flex-col gap-3">
        {step === "name" && <form className="flex w-full max-w-[520px] gap-2" onSubmit={(e) => { e.preventDefault(); saveName(); }}>
          <input autoFocus className={field} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Your first name")} aria-label={t("Your name")} />
          <Primary label={t("Save my name")} busy={busy} disabled={!name.trim() || busy} onClick={saveName} />
        </form>}

        {step === "ai" && aiSaid === "missing" && <div className="flex flex-col gap-2">
          <div className="flex flex-wrap gap-2">
            {source === "mac" && !signedOut ? <>
              <Primary label={t("Download Claude")} onClick={() => void desktop()?.ai?.install("claude")} />
              <Primary label={t("Download ChatGPT")} variant="secondary" onClick={() => void desktop()?.ai?.install("codex")} />
            </> : source !== "mac" ? <Primary label={t("Set up your AI")} onClick={() => settings("ai")} /> : null}
            <Primary label={t("Check again")} variant="secondary" onClick={() => { setLooked(true); setBlocked(false); refresh(); aiConn.reload(); }} />
          </div>
          {looked && aiKnown && !ready[0] && !blocked && <p className="text-body-2-regular text-text-tertiary">{t("Still nothing. Open the app and sign in, then check again.")}</p>}
        </div>}

        {step === "site" && <form className="flex w-full max-w-[520px] gap-2" onSubmit={(e) => { e.preventDefault(); readSite(); }}>
          <input autoFocus className={field} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="yourcompany.com" aria-label={t("Your website")} inputMode="url" />
          <Primary label={t("Read it")} busy={busy} disabled={!domain || busy} onClick={() => readSite()} />
        </form>}

        {step === "read-failed" && <div className="flex flex-wrap gap-2">
          <Primary label={t("Try again")} busy={busy} onClick={() => readSite(true)} />
          {lastRead && atLimit(lastRead) && <Primary label={t("Use another AI")} variant="secondary" onClick={() => settings("ai")} />}
          <Primary label={t("Use another address")} variant="secondary" onClick={() => setStep("site")} />
          <Primary label={t("Skip, I'll tell you")} variant="ghost" onClick={skipRead} />
        </div>}

        {step === "pitch" && <form className="flex w-full max-w-[520px] gap-2" onSubmit={(e) => { e.preventDefault(); savePitch(); }}>
          <input autoFocus className={field} value={pitch} onChange={(e) => setPitch(e.target.value)} placeholder={t("Payroll software for restaurants with 5 to 50 staff")} aria-label={t("What you sell")} />
          <Primary label={t("Save what we sell")} disabled={!pitch.trim()} onClick={savePitch} />
        </form>}

        {step === "card" && <ReadBack company={companyName} domain={domain} facts={facts} busy={busy}
          onChange={(f, k) => { setFacts(f); setEdited((e) => (e.includes(k) ? e : [...e, k])); }} crm={crm} onCrm={setCrm} onConfirm={confirm} onMarket={(market) => setFacts((f) => ({ ...f, market, marketGuessed: false }))} />}

        {step === "brief" && <div className="flex flex-wrap gap-2">
          <Primary label={t("Yes, every morning")} busy={busy} disabled={busy} onClick={() => pickBrief(true)} />
          <Primary label={t("No thanks")} variant="secondary" disabled={busy} onClick={() => pickBrief(false)} />
        </div>}

        {step === "goal" && <div className="flex flex-col gap-3">
          <div className="flex flex-wrap gap-2">
            {goals.map((g) => <button key={g.text} type="button" disabled={busy} onClick={() => pickGoal(g)} className={chip()}>{g.text}</button>)}
          </div>
          <form className="flex w-full max-w-[520px] gap-2" onSubmit={(e) => { e.preventDefault(); if (goalText.trim() && !busy) pickGoal({ kind: "other", text: goalText.trim() }); }}>
            <input autoFocus className={field} value={goalText} onChange={(e) => setGoalText(e.target.value)} placeholder={t("Or say it in your own words")} aria-label={t("Your goal this quarter")} />
            <Primary label={t("Send")} busy={busy} disabled={!goalText.trim() || busy} onClick={() => pickGoal({ kind: "other", text: goalText.trim() })} />
          </form>
        </div>}

        {err && <Warn>{err}</Warn>}
      </div>}

      {!done && step !== "reading" && idle && <button type="button" onClick={skipAll} className="w-fit cursor-pointer text-body-2-regular text-text-tertiary hover:text-text-primary">{t("Skip setup, I'll look around")}</button>}
      <div ref={end} />
    </div>
  );
}
