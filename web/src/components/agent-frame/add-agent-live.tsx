"use client";
// Add an agent, on a real company. A skill is a job written down step by step (SKILL.md, Claude Code's format): read
// from a GitHub or skills.sh link, pasted, or written here in plain words. The person sees its whole text before it's
// saved (/api/skills); then the agent is on the team, and asking it something opens the Chief of staff's chat, which
// reads the skill and follows it (the chat's `skills` tool).
// Address: ?open=add-agent | add-agent:skill | add-agent:describe | add-agent:added:<id>.
import { useRouter } from "next/navigation";
import { useState } from "react";
import { RiCheckLine, RiLinkM, RiQuillPenLine, RiShieldCheckLine } from "@remixicon/react";
import { Blob, type AgentFace } from "@/components/agent-ui/kit";
import { Textarea } from "@/components/agent-ui/base/textarea/textarea";
import { cx } from "@/components/agent-ui/utils/cx";
import { t, tn, tx, msg } from "@/lib/i18n";
import { box, FacePicker, h4, Shell, Start } from "./add-agent";
import { addCustomAgent, customById, useCustomAgents } from "./frame-api";
import { Primary } from "./ui";

interface Read { slug: string; title: string; description: string; markdown: string; source: string; back: "skill" | "describe" }
const field = "h-10 w-full min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";

async function post<T>(body: object): Promise<T> {
  const r = await fetch("/api/skills", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => null) : null;
  if (!r?.ok || !j) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j as T;
}

function HowItRuns() {
  return (
    <div className={cx(box, "gap-2 p-4")}>
      <p className="flex items-center gap-2 text-[14px] leading-5 font-medium text-text-primary"><RiShieldCheckLine className="size-4 text-foreground-icon-secondary" aria-hidden />{t("How added agents run")}</p>
      {[msg("Your Chief of staff follows the skill, with your company's data and tools."), msg("Anything it sends, posts or spends waits for your yes.")].map((l) => (
        <p key={l} className="flex gap-2 text-[14px] leading-5 text-text-secondary"><RiCheckLine className="mt-0.5 size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />{tx(l)}</p>
      ))}
    </div>
  );
}

export function AddAgentLive({ id, onNav, onClose }: { id: string; onNav: (id: string) => void; onClose: () => void }) {
  const [read, setRead] = useState<Read | null>(null);
  const [, step = "start", arg = ""] = id.split(":");
  if (step === "added") return <Added id={arg} onNav={onNav} onClose={onClose} />;
  if (read && step === "review") return <Review skill={read} onNav={onNav} onClose={onClose} />;
  const got = (r: Read) => { setRead(r); onNav("add-agent:review"); };
  if (step === "describe" || (step === "review" && read?.back === "describe")) return <Write onRead={got} onNav={onNav} onClose={onClose} />;
  if (step !== "start") return <Find onRead={got} onNav={onNav} onClose={onClose} />;
  return (
    <Shell title={t("Add an agent")} onClose={onClose}>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <Start icon={<RiLinkM className="size-5" aria-hidden />} title={t("From a skill")} line={t("Paste a skill's link or its text.")} onClick={() => onNav("add-agent:skill")} />
        <Start icon={<RiQuillPenLine className="size-5" aria-hidden />} title={t("Write your own")} line={t("Say how your team does the job, step by step.")} onClick={() => onNav("add-agent:describe")} />
      </div>
      <HowItRuns />
    </Shell>
  );
}

type Step = { onRead: (r: Read) => void; onNav: (id: string) => void; onClose: () => void };

function Find({ onRead, onNav, onClose }: Step) {
  const [link, setLink] = useState("");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const go = async () => {
    if (busy) return;
    setBusy(true); setError("");
    const pasted = text.trim();
    try { onRead({ ...await post<Read>({ action: "read", ...(pasted ? { markdown: pasted } : { url: link.trim() }) }), source: pasted ? t("Pasted by you") : link.trim(), back: "skill" }); }
    catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  };
  return (
    <Shell title={t("Add an agent from a skill")} onBack={() => onNav("add-agent")} onClose={onClose}
      footer={<Primary label={busy ? t("Reading…") : t("Read the skill")} disabled={busy || !(link.trim() || text.trim())} onClick={() => { void go(); }} />}>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Paste a link")}</h4>
        <input aria-label={t("Skill link")} type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" value={link} onChange={(e) => setLink(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && link.trim()) void go(); }} placeholder="https://github.com/…/SKILL.md" className={field} />
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Or paste its text")}</h4>
        <Textarea aria-label={t("Skill text")} value={text} onChange={setText} rows={8} placeholder={"---\nname: weekly-report\ndescription: …\n---"} />
      </section>
      {error && <p role="alert" className="px-1 text-[14px] leading-5 text-text-primary">{error}</p>}
    </Shell>
  );
}

function Write({ onRead, onNav, onClose }: Step) {
  const [name, setName] = useState("");
  const [use, setUse] = useState("");
  const [steps, setSteps] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const missing = !name.trim() ? t("Give it a name.") : use.trim().length < 20 ? t("Say when to use it, in a sentence.") : steps.trim().length < 40 ? t("Write the steps, a sentence or two at least.") : "";
  const go = async () => {
    if (busy) return;
    if (missing) { setError(missing); return; }
    setBusy(true); setError("");
    // The saved name needs plain letters; a name in another script keeps its own words on the agent (Review's name).
    const plain = /[a-z0-9]{2}/i.test(name) ? name.trim() : `skill ${Date.now().toString(36)}`;
    try {
      const r = await post<Read>({ action: "read", markdown: `---\nname: ${plain.replace(/\s+/g, " ")}\ndescription: ${use.trim().replace(/\s+/g, " ")}\n---\n\n${steps.trim()}` });
      onRead({ ...r, title: name.trim(), source: t("Written by you"), back: "describe" });
    } catch (e) { setError((e as Error).message); } finally { setBusy(false); }
  };
  return (
    <Shell title={t("Write your own")} onBack={() => onNav("add-agent")} onClose={onClose}
      footer={<Primary label={t("Review it")} disabled={busy} onClick={() => { void go(); }} />}>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Name")}</h4>
        <input aria-label={t("Name")} value={name} maxLength={48} onChange={(e) => setName(e.target.value)} placeholder={t("Webinar follow-up")} className={field} />
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("When to use it")}</h4>
        <input aria-label={t("When to use it")} value={use} maxLength={500} onChange={(e) => setUse(e.target.value)} placeholder={t("After a webinar, to write a follow-up for each group.")} className={field} />
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("The steps")}</h4>
        <Textarea aria-label={t("The steps")} value={steps} onChange={setSteps} rows={7} placeholder={t("1. Sort the sign-ups into came, left early and no-show.\n2. Write one short email for each group.")} />
      </section>
      {error && <p role="alert" className="px-1 text-[14px] leading-5 text-text-primary">{error}</p>}
    </Shell>
  );
}

function Review({ skill, onNav, onClose }: { skill: Read; onNav: (id: string) => void; onClose: () => void }) {
  const [name, setName] = useState(skill.title);
  const [face, setFace] = useState<AgentFace>({ shape: "creatives", tone: "newsletter" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const add = async () => {
    if (busy) return;
    setBusy(true); setError("");
    try {
      const saved = await post<{ slug: string; version: number }>({ action: "save", markdown: skill.markdown });
      const made = await addCustomAgent({ name: name.trim(), face, does: [skill.description], tools: [], skill: { source: skill.source, author: t("Your team"), version: String(saved.version), slug: saved.slug } });
      onNav(`add-agent:added:${made.id}`);
    } catch (e) { setError((e as Error).message); setBusy(false); }
  };
  return (
    <Shell title={t("Review before adding")} onBack={() => onNav(`add-agent:${skill.back}`)} onClose={onClose}
      footer={<><Primary label={t("Add agent")} disabled={busy || !name.trim()} onClick={() => { void add(); }} />{error && <span role="alert" className="text-[14px] leading-5 text-text-primary">{error}</span>}</>}>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Name and face")}</h4>
        <div className={cx(box, "gap-4 p-4")}>
          <div className="flex items-center gap-4">
            <Blob agent={face.shape} tone={face.tone} size="lg" badge={false} />
            <input aria-label={t("Agent name")} value={name} maxLength={80} onChange={(e) => setName(e.target.value)} className={field} />
          </div>
          <FacePicker face={face} setFace={setFace} />
        </div>
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("The skill's full text")} <span className="font-normal text-text-tertiary">· {tn(skill.markdown.split("\n").length, "{count} line", "{count} lines")} · {skill.source}</span></h4>
        <pre className="max-h-80 overflow-auto rounded-2xl bg-background-secondary-default p-4 font-mono text-[13px] leading-5 whitespace-pre-wrap text-text-secondary">{skill.markdown}</pre>
      </section>
      <HowItRuns />
    </Shell>
  );
}

function Added({ id, onNav, onClose }: { id: string; onNav: (id: string) => void; onClose: () => void }) {
  useCustomAgents();
  const a = customById(id);
  const router = useRouter();
  if (!a) return <Shell title={t("Add an agent")} onClose={onClose}><p className="text-body-regular text-text-secondary">{t("That agent isn't here any more.")}</p></Shell>;
  return (
    <Shell title={t("Added")} onClose={onClose} footer={<><Primary label={t("Open {value1}", { value1: a.name })} onClick={() => { onClose(); router.push(`/agent/${a.id}`); }} /><Primary variant="ghost" label={t("Add another")} onClick={() => onNav("add-agent")} /></>}>
      <div className="flex flex-col items-center gap-2 py-6 text-center">
        <Blob agent={a.face.shape} tone={a.face.tone} size="lg" badge={false} />
        <p className="text-[16px] leading-6 font-semibold text-text-primary">{t("{value1} is on your team.", { value1: a.name })}</p>
        <p className="max-w-[440px] text-[14px] leading-5 text-text-tertiary">{t("Open it to ask for something. You can also name its skill in any chat.")}</p>
      </div>
    </Shell>
  );
}
