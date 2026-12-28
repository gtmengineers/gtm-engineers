"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Add an agent: from a skill (a skills.sh or GitHub link, or search skills.sh) or described in words.
// Nothing runs before the review: what it says it does, the skill's full text, the tools it asks for (each a switch),
// where it comes from, its name and face. It runs only on its own agent computer with the tools you allow; every write
// still needs your yes; a new version of the skill waits for a yes too. A skill that asks for every connection or tells
// the agent to send data elsewhere can't be added until it's trimmed.
// Address: ?open=add-agent | add-agent:skill | add-agent:describe | add-agent:reading:<slug> | add-agent:review:<slug> |
// add-agent:trimmed:<slug> | add-agent:blocked | add-agent:added:<id> | add-agent:update:<id>.
import { RiAlertLine, RiArrowLeftSLine, RiCheckLine, RiCloseLine, RiGithubFill, RiLinkM, RiQuillPenLine, RiShieldCheckLine } from "@remixicon/react";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { Blob, type AgentFace, type BlobAgent } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Dialog } from "@/components/agent-ui/kit/a11y";
import { addCustomAgent, customById, FACE_SHAPES, skillBySlug, skillFromLink, skills, TOOL_WORDS, updateCustomAgent, useCustomAgents, useSkills } from "./frame-api";
import type { Skill, SkillTool } from "@/contracts/frame";
import { Primary } from "./ui";
import { AddAgentLive } from "./add-agent-live";
import { isLive } from "@/lib/data/api";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { agentOf } from "./registry";
import { Accordion, AccordionItem } from "@/components/agent-ui/base/accordion/accordion";
import { SearchField } from "@/components/agent-ui/base/search-field/search-field";
import { SpinnerGlyph } from "@/components/agent-ui/base/spinner/spinner";
import { Textarea } from "@/components/agent-ui/base/textarea/textarea";

export const box = "flex flex-col rounded-2xl bg-background-secondary-default";
export const h4 = "px-1 text-[14px] leading-5 font-medium text-text-primary";

export function Shell({ title, onBack, onClose, children, footer }: { title: string; onBack?: () => void; onClose: () => void; children: ReactNode; footer?: ReactNode }) {
  return (
    <Dialog label={title} onClose={onClose} overlayClassName="gtm-agent fixed inset-0 z-[100] flex items-center justify-center bg-black/50 sm:p-4" className="relative flex h-dvh w-full flex-col overflow-clip bg-background-full shadow-xs sm:h-[614px] sm:max-h-[calc(100dvh-32px)] sm:w-[871px] sm:max-w-[calc(100vw-32px)] sm:rounded-3xl">
        <div className="flex shrink-0 items-center gap-2 px-4 pt-[max(1.25rem,env(safe-area-inset-top))] pb-3 sm:px-8 sm:pt-8">
          {onBack && <button type="button" aria-label={t("Back")} onClick={onBack} className="-ms-2 flex size-8 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiArrowLeftSLine className="size-5" aria-hidden /></button>}
          <h2 className="min-w-0 flex-1 truncate text-title-3-medium text-text-primary">{title}</h2>
          <button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover sm:size-6"><RiCloseLine className="size-4" aria-hidden /></button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-6 sm:px-8"><div className="flex flex-col gap-5">{children}</div></div>
        {footer && <div className="flex shrink-0 flex-wrap items-center gap-3 border-t border-border-table px-4 py-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:px-8">{footer}</div>}
    </Dialog>
  );
}

export function AddAgentModal({ id, onNav, onClose }: { id: string; onNav: (id: string) => void; onClose: () => void }) {
  const parts = id.split(":");
  const step = parts[1] ?? "start";
  const arg = parts.slice(2).join(":");
  if (typeof document === "undefined") return null;
  // A real company: the skill as it really is, saved on the server (add-agent-live.tsx). The rest here is the demo.
  if (isLive("frame.session")) return <AddAgentLive id={id} onNav={onNav} onClose={onClose} />;
  const [slugArg, , forAgent] = arg.split(":");
  if (step === "addskill") return <FindSkill onNav={onNav} onClose={onClose} forAgent={arg} />;
  if (step === "skill") return <FindSkill onNav={onNav} onClose={onClose} />;
  if (step === "describe") return <Describe onNav={onNav} onClose={onClose} />;
  if (step === "reading") return <Reading slug={slugArg ?? arg} forAgent={forAgent} onNav={onNav} onClose={onClose} />;
  if (step === "review" || step === "trimmed") return <Review key={id} skill={slugArg === "described" ? DESCRIBED : skillBySlug(slugArg) ?? skills()[0]!} trimmed={step === "trimmed"} forAgent={forAgent} onNav={onNav} onClose={onClose} />;
  if (step === "blocked") return <Review key={id} skill={skillBySlug("lead-exporter")!} onNav={onNav} onClose={onClose} />;
  if (step === "added") return <Added id={arg} onClose={onClose} onNav={onNav} />;
  if (step === "update") return <Update id={arg || "x-case-study-writer"} onClose={onClose} onNav={onNav} />;
  return (
    <Shell title={t("Add an agent")} onClose={onClose}>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <Start icon={<RiLinkM className="size-5" aria-hidden />} title={t("From a skill")} line={t("Paste a skill link, or search for one.")} onClick={() => onNav("add-agent:skill")} />
        <Start icon={<RiQuillPenLine className="size-5" aria-hidden />} title={t("Describe it")} line={t("Say what it should do. Your AI drafts the skill; you check it.")} onClick={() => onNav("add-agent:describe")} />
      </div>
      <Safety />
    </Shell>
  );
}

export function Start({ icon, title, line, onClick }: { icon: ReactNode; title: string; line: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="flex min-h-[132px] cursor-pointer flex-col items-start gap-3 rounded-2xl bg-background-secondary-default p-4 text-start transition-colors hover:bg-background-secondary-hover">
      <span className="flex size-9 items-center justify-center rounded-xl bg-background-primary-default text-foreground-icon-secondary ring-1 ring-inset ring-border-button-default">{icon}</span>
      <span className="text-[15px] leading-5 font-medium text-text-primary">{title}</span>
      <span className="text-[14px] leading-5 text-text-tertiary">{line}</span>
    </button>
  );
}

/** The three promises, said once, wherever an agent is added or updated. */
function Safety() {
  return (
    <div className={cx(box, "gap-2 p-4")}>
      <p className="flex items-center gap-2 text-[14px] leading-5 font-medium text-text-primary"><RiShieldCheckLine className="size-4 text-foreground-icon-secondary" aria-hidden />{t("How added agents run")}</p>
      {[msg("It works in its own private space, using only the tools you allow."), msg("Every write (a post, an email, a change to a tool) still waits for your yes."), msg("A new version of the skill waits for your yes before it's used.")].map((l) => (
        <p key={l} className="flex gap-2 text-[14px] leading-5 text-text-secondary"><RiCheckLine className="mt-0.5 size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />{tx(l)}</p>
      ))}
    </div>
  );
}

function FindSkill({ onNav, onClose, forAgent }: { onNav: (id: string) => void; onClose: () => void; forAgent?: string }) {
  const tail = forAgent ? `:for:${forAgent}` : "";
  const [link, setLink] = useState("");
  const [q, setQ] = useState("");
  const all = useSkills();
  const hits = all.filter((s) => !q || `${s.name} ${s.does.join(" ")} ${s.author}`.toLowerCase().includes(q.toLowerCase()));
  const ok = /skills\.sh|github\.com/.test(link);
  return (
    <Shell title={forAgent ? t("Add a skill to {value1}", { value1: agentName(forAgent) }) : t("Add an agent from a skill")} onBack={forAgent ? undefined : () => onNav("add-agent")} onClose={onClose}>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Paste a link")}</h4>
        <div className="flex flex-col gap-2 sm:flex-row">
          <input aria-label={t("Skill link")} type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" value={link} onChange={(e) => setLink(e.target.value)} placeholder="https://skills.sh/… or https://github.com/…/SKILL.md"
            className="h-10 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
          <Primary label={t("Read the skill")} disabled={!ok} onClick={() => onNav(`add-agent:reading:${skillFromLink(link).slug}${tail}`)} />
        </div>
        {link && !ok && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Paste a link to a skill page.")}</p>}
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Or search for a skill")}</h4>
        <SearchField aria-label={t("Search skills")} placeholder={t("Competitors, case studies, leads…")} value={q} onChange={setQ} shape="rounded" />
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          {hits.map((s) => (
            <button key={s.slug} type="button" onClick={() => onNav(`add-agent:reading:${s.slug}${tail}`)} className="flex min-w-0 cursor-pointer flex-col gap-2 rounded-2xl bg-background-secondary-default p-3 text-start transition-colors hover:bg-background-secondary-hover">
              <span className="flex items-center gap-2"><span className="truncate text-[14px] leading-5 font-medium text-text-primary">{s.name}</span><span className="ms-auto shrink-0 text-[13px] text-text-tertiary">{s.installs}</span></span>
              <span className="line-clamp-2 text-[14px] leading-5 text-text-secondary">{s.does[0]}</span>
              <span className="truncate text-[13px] text-text-tertiary">{s.author} · {s.version}</span>
            </button>
          ))}
        </div>
      </section>
    </Shell>
  );
}

const DESCRIBED: Skill = {
  slug: "described", name: "Webinar follow-up", source: "Described by Sarah · drafted by your AI", author: "Sarah Kim", version: "draft",
  does: ["Sorts webinar sign-ups into came, left early and no-show", "Writes a follow-up email for each group", "Adds the hot ones to Outbound's list for Jordan"],
  asks: ["files", "connections"],
  text: `---
name: webinar-follow-up
description: After a webinar, sort sign-ups and draft follow-ups by group.
version: draft
---

# Webinar follow-up

1. Read the sign-up and attendance export the user shares.
2. Group: came (stayed 30+ min), left early, no-show.
3. Draft one follow-up email per group (120 words, the recording link, one ask).
4. People who asked a question: add them to Outbound's list "Webinar Dec 18 · hot" for Jordan.
5. Nothing is sent: the emails wait for approval in Outbound.`,
};

function Describe({ onNav, onClose }: { onNav: (id: string) => void; onClose: () => void }) {
  const [translationValue, setT] = useState("");
  return (
    <Shell title={t("Describe an agent")} onBack={() => onNav("add-agent")} onClose={onClose}
      footer={<Primary label={t("Draft the agent")} disabled={translationValue.trim().length < 12} onClick={() => onNav("add-agent:review:described")} />}>
      <Textarea aria-label={t("What should it do?")} value={translationValue} onChange={setT} rows={6} placeholder={"After each webinar, sort sign-ups into came, left early and no-show, write a follow-up for each, and give Jordan the hot ones."} />
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Your AI writes it as a skill. You see the full text and its tools before anything runs.")}</p>
    </Shell>
  );
}

function Reading({ slug, forAgent, onNav, onClose }: { slug: string; forAgent?: string; onNav: (id: string) => void; onClose: () => void }) {
  const s = skillBySlug(slug) ?? skills()[0]!;
  const [n, setN] = useState(0);
  const lines = [msg("Fetching the skill"), msg("Reading what it says it does"), msg("Listing the tools it asks for"), msg("Checking for anything that sends your data elsewhere")];
  useEffect(() => {
    if (n < lines.length) { const t = setTimeout(() => setN(n + 1), 450); return () => clearTimeout(t); } // ui-timer: steps through the reading lines (Phase B: the read's own progress)
    const t = setTimeout(() => onNav(s.risk && !forAgent ? "add-agent:blocked" : `add-agent:review:${s.slug}${forAgent ? `:for:${forAgent}` : ""}`), 350); return () => clearTimeout(t); // ui-timer: a short pause on the last line before the review opens
  }, [n]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <Shell title={t("Reading the skill")} onBack={() => onNav("add-agent:skill")} onClose={onClose}>
      <p className="flex items-center gap-2 px-1 text-[14px] text-text-secondary">{s.source.includes("github") ? <RiGithubFill className="size-4" aria-hidden /> : <RiLinkM className="size-4" aria-hidden />}<span className="truncate">{s.source}</span></p>
      <div className={cx(box, "px-4 py-1")}>
        {lines.map((l, i) => (
          <p key={l} className={cx("flex min-h-11 items-center gap-3 border-b border-separator-border py-2 text-[14px] last:border-b-0", i < n ? "text-text-secondary" : i === n ? "text-text-primary" : "text-text-tertiary")}>
            <span className="flex size-5 items-center justify-center">{i < n ? <RiCheckLine className="size-4 text-foreground-icon-secondary" aria-hidden /> : i === n ? <SpinnerGlyph size="xs" /> : <span className="size-1.5 rounded-full bg-foreground-icon-tertiary/50" />}</span>
            {tx(l)}{i === n ? "…" : ""}
          </p>
        ))}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Nothing runs yet. You review it first.")}</p>
    </Shell>
  );
}

const TONES: BlobAgent[] = ["search", "abm", "outbound", "linkedin", "newsletter", "creatives", "pr", "ads", "chief"];
export function FacePicker({ face, setFace }: { face: AgentFace; setFace: (f: AgentFace) => void }) {
  return (
    <div className="flex flex-col gap-3">
      <div role="radiogroup" aria-label={t("Shape")} className="flex flex-wrap gap-1.5">
        {FACE_SHAPES.map((sh) => (
          <button key={sh} type="button" role="radio" aria-checked={face.shape === sh} aria-label={t("Shape {value1}", { value1: FACE_SHAPES.indexOf(sh) + 1 })} onClick={() => setFace({ ...face, shape: sh })}
            className={cx("flex size-11 cursor-pointer items-center justify-center rounded-xl transition-colors", face.shape === sh ? "bg-background-primary-default ring-2 ring-border-focus-ring" : "hover:bg-background-secondary-hover")}>
            <Blob agent={sh} tone={face.tone} size="sm" badge={false} />
          </button>
        ))}
      </div>
      <div role="radiogroup" aria-label={t("Colour")} className="flex flex-wrap gap-2 px-1">
        {TONES.map((translationValue) => (
          <button key={translationValue} type="button" role="radio" aria-checked={face.tone === translationValue} aria-label={t("Color {value1}", { value1: TONES.indexOf(translationValue) + 1 })} onClick={() => setFace({ ...face, tone: translationValue })}
            className={cx("size-7 cursor-pointer rounded-full ring-offset-2 ring-offset-background-secondary-default", face.tone === translationValue && "ring-2 ring-border-focus-ring")} style={{ background: `var(--blob-${translationValue}-body)` }} />
        ))}
      </div>
    </div>
  );
}

function Review({ skill, trimmed = false, forAgent, onNav, onClose }: { skill: Skill; trimmed?: boolean; forAgent?: string; onNav: (id: string) => void; onClose: () => void }) {
  const [tools, setTools] = useState<Set<SkillTool>>(() => new Set(skill.asks.filter((t) => !(trimmed && t === "browser"))));
  const [textOpen, setTextOpen] = useState(!!skill.risk);
  const [cut, setCut] = useState(false);
  const [name, setName] = useState(skill.name);
  const [face, setFace] = useState<AgentFace>({ shape: "creatives", tone: "newsletter" });
  const router = useRouter();
  const off = skill.asks.filter((t) => !tools.has(t));
  const risky = !!skill.risk && (skill.risk.tools.some((t) => tools.has(t)) || (!!skill.risk.quote && !cut));
  const text = useMemo(() => (cut && skill.risk?.quote ? skill.text.split("\n").filter((l) => !l.includes(skill.risk!.quote!.slice(0, 30))).join("\n") : skill.text), [cut, skill]);
  const addSkill = () => { toast(t("{value1} added to {value2}", { value1: skill.name, value2: agentName(forAgent!) }), { description: t("It uses {value1} of {value2} tools; writes still wait for your yes.", { value1: tools.size, value2: skill.asks.length }), status: "success" }); onClose(); };
  const add = async () => {
    const made = await addCustomAgent({ name: name.trim() || skill.name, face, does: skill.does, tools: [...tools], skill: { source: skill.source, author: skill.author, version: skill.version, slug: skill.slug } });
    onNav(`add-agent:added:${made.id}`);
    void router;
  };
  return (
    <Shell title={skill.risk ? t("Check this skill") : forAgent ? t("Add {value1} to {value2}", { value1: skill.name, value2: agentName(forAgent) }) : t("Review before adding")} onBack={() => onNav(forAgent ? `add-agent:addskill:${forAgent}` : skill.slug === "described" ? "add-agent:describe" : "add-agent:skill")} onClose={onClose}
      footer={<>
        {forAgent ? <Primary label={t("Add skill")} disabled={risky} onClick={addSkill} /> : <Primary label={t("Add agent")} disabled={risky || !name.trim()} onClick={() => { void add(); }} />}
        <span className="text-body-2-regular text-text-tertiary">{risky ? t("Trim what's flagged to add it.") : t("Runs with {value1} of {value2} tools · writes wait for your yes", { value1: tools.size, value2: skill.asks.length })}</span>
      </>}>
      {skill.risk && (
        <div role="alert" className="flex flex-col gap-2 rounded-2xl bg-background-tertiary-default p-4">
          <p className="flex items-center gap-2 text-[14px] leading-5 font-medium text-text-primary"><RiAlertLine className="size-4 shrink-0" aria-hidden />{t("Not safe to add as it is")}</p>
          <p className="text-[14px] leading-5 text-text-secondary">{skill.risk.line}</p>
          <ul className="flex flex-col gap-1 text-[14px] leading-5 text-text-secondary">
            <li className="flex items-center gap-2">{skill.risk.tools.every((t) => !tools.has(t)) ? <RiCheckLine className="size-4 shrink-0" aria-hidden /> : <span className="size-4 shrink-0 text-center">·</span>}{t("Turn off:")} {skill.risk.tools.map((t) => TOOL_WORDS[t].label).join(", ")}</li>
            {skill.risk.quote && <li className="flex items-center gap-2">{cut ? <RiCheckLine className="size-4 shrink-0" aria-hidden /> : <span className="size-4 shrink-0 text-center">·</span>}{t("Remove the line that sends data to another address")} {!cut && <button type="button" onClick={() => { setCut(true); setTextOpen(true); }} className="cursor-pointer font-medium text-text-primary underline underline-offset-2">{t("Remove it")}</button>}</li>}
          </ul>
        </div>
      )}
      <div className="flex items-center gap-4">
        {!forAgent && <Blob agent={face.shape} tone={face.tone} size="lg" badge={false} />}
        <div className="flex min-w-0 flex-col gap-1">
          <h3 className="text-title-3-medium text-text-primary">{name || skill.name}</h3>
          <p className="text-[14px] text-text-tertiary">{t("{value1} · version {value2}", { value1: skill.author, value2: skill.version })}</p>
        </div>
      </div>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("What it says it does")}</h4>
        <div className={cx(box, "px-4 py-1")}>{skill.does.map((d) => <p key={d} className="flex min-h-11 items-center border-b border-separator-border py-2 text-[14px] leading-5 text-text-secondary last:border-b-0">{d}</p>)}</div>
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Tools it asks for")}</h4>
        <div className={cx(box, "px-4 py-1")}>
          {skill.asks.map((translationValue) => (
            <div key={translationValue} className="flex min-h-14 items-center gap-3 border-b border-separator-border py-2 last:border-b-0">
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-[14px] leading-5 font-medium text-text-primary">{tx(TOOL_WORDS[translationValue].label)}{skill.risk?.tools.includes(translationValue) && tools.has(translationValue) ? t(" · flagged") : ""}</span><span className="text-[14px] leading-5 text-text-tertiary">{translationValue === "connections" && skill.risk ? t("Every connected tool at once") : TOOL_WORDS[translationValue].line}</span></span>
              <Switch aria-label={tx(TOOL_WORDS[translationValue].label)} isSelected={tools.has(translationValue)} onChange={(on) => setTools((p) => { const n = new Set(p); if (on) n.add(translationValue); else n.delete(translationValue); return n; })} />
            </div>
          ))}
        </div>
        {off.length > 0 && !skill.risk && <p className="px-1 text-body-2-regular text-text-tertiary">{"Trimmed:"} {off.map((t) => TOOL_WORDS[t].label.toLowerCase()).join(", ")} {t("off. If it needs one, it asks you in its chat.")}</p>}
      </section>
      <section className="flex flex-col gap-2">
        <Accordion variant="contained" expandedKeys={textOpen ? ["text"] : []} onExpandedChange={(k) => setTextOpen([...k].includes("text"))}>
          <AccordionItem id="text" title={t("The skill's full text")} description={tn(text.split("\n").length, "{count} line · SKILL.md", "{count} lines · SKILL.md")}>
        <pre className="max-h-72 overflow-auto rounded-2xl bg-background-secondary-default p-4 font-mono text-[13px] leading-5 whitespace-pre-wrap text-text-secondary">{text.split("\n").map((l, i) => <span key={i} className={cx("block", skill.risk?.quote && l.includes(skill.risk.quote.slice(0, 30)) && "rounded bg-background-tertiary-hover font-semibold text-text-primary")}>{l || " "}</span>)}</pre>
          </AccordionItem>
        </Accordion>
      </section>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Where it comes from")}</h4>
        <div className={cx(box, "px-4 py-1 text-[14px] leading-5")}>
          <p className="flex min-h-11 items-center gap-3 border-b border-separator-border py-2"><span className="w-20 shrink-0 text-text-tertiary">{t("Link")}</span><span className="min-w-0 truncate text-text-secondary">{skill.source}</span></p>
          <p className="flex min-h-11 items-center gap-3 border-b border-separator-border py-2"><span className="w-20 shrink-0 text-text-tertiary">{t("Author")}</span><span className="text-text-secondary">{skill.author}</span></p>
          <p className="flex min-h-11 items-center gap-3 py-2"><span className="w-20 shrink-0 text-text-tertiary">{t("Version")}</span><span className="text-text-secondary">{skill.version}</span></p>
        </div>
      </section>
      {!forAgent && (<section className="flex flex-col gap-2">
        <h4 className={h4}>{t("Name and face")}</h4>
        <div className={cx(box, "gap-4 p-4")}>
          <input aria-label={t("Agent name")} value={name} onChange={(e) => setName(e.target.value)} className="h-10 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
          <FacePicker face={face} setFace={setFace} />
        </div>
      </section>)}
      <Safety />
    </Shell>
  );
}

function Added({ id, onClose, onNav }: { id: string; onClose: () => void; onNav: (id: string) => void }) {
  useCustomAgents();
  const a = customById(id);
  const router = useRouter();
  if (!a) return <Shell title={t("Add an agent")} onClose={onClose}><p className="text-body-regular text-text-secondary">{t("That agent isn't here any more.")}</p></Shell>;
  return (
    <Shell title={t("Added")} onClose={onClose} footer={<><Primary label={t("Open {value1}", { value1: a.name })} onClick={() => { onClose(); router.push(`/agent/${a.id}`); }} /><Primary variant="secondary" label={t("Add it to a team chat")} onClick={() => { onClose(); router.push("/agent/chat/launch-plan?open=members"); }} /><Primary variant="ghost" label={t("Add another")} onClick={() => onNav("add-agent")} /></>}>
      <div className="flex flex-col items-center gap-2 py-6 text-center">
        <Blob agent={a.face.shape} tone={a.face.tone} size="lg" badge={false} />
        <p className="text-[16px] leading-6 font-semibold text-text-primary">{t("{value1} is on your team.", { value1: a.name })}</p>
        <p className="max-w-[440px] text-[14px] leading-5 text-text-tertiary">{t("In your sidebar and in Flows › Agents. @{value1} in any team chat asks it something.", { value1: a.name })}</p>
      </div>
      <Safety />
    </Shell>
  );
}

function Update({ id, onClose, onNav }: { id: string; onClose: () => void; onNav: (id: string) => void }) {
  useCustomAgents();
  const a = customById(id);
  const [allowWeb, setAllowWeb] = useState(false);
  if (!a?.update) return <Shell title={t("Up to date")} onClose={onClose}><p className="text-body-regular text-text-secondary">{a ? t("{value1} is on the newest version.", { value1: a.name }) : t("That agent isn't here any more.")}</p></Shell>;
  const up = a.update;
  return (
    <Shell title={t("Update {value1}?", { value1: a.name })} onClose={onClose}
      footer={<><Primary label={t("Update to {value1}", { value1: up.version })} onClick={() => { updateCustomAgent(a.id, { update: undefined, tools: allowWeb ? [...a.tools, "web"] : a.tools, skill: a.skill ? { ...a.skill, version: up.version } : undefined }); onNav(`add-agent:added:${a.id}`); }} /><Primary variant="secondary" label={t("Keep {value1}", { value1: a.skill?.version ?? t("this version") })} onClick={onClose} /></>}>
      <p className="px-1 text-[14px] leading-5 text-text-secondary">{t("{value1} published version {value2}. Nothing changes until you say yes.", { value1: a.skill?.author, value2: up.version })}</p>
      <section className="flex flex-col gap-2">
        <h4 className={h4}>{t("What changed")}</h4>
        <div className={cx(box, "px-4 py-1")}>{up.changed.map((c) => <p key={c} className="flex min-h-11 items-center border-b border-separator-border py-2 text-[14px] leading-5 text-text-secondary last:border-b-0">{c}</p>)}</div>
      </section>
      <div className={cx(box, "px-4 py-1")}>
        <div className="flex min-h-14 items-center gap-3 py-2">
          <span className="flex min-w-0 flex-1 flex-col"><span className="text-[14px] leading-5 font-medium text-text-primary">{t("{value1} · new", { value1: TOOL_WORDS.web.label })}</span><span className="text-[14px] leading-5 text-text-tertiary">{t("Off unless you allow it")}</span></span>
          <Switch aria-label={tx(TOOL_WORDS.web.label)} isSelected={allowWeb} onChange={setAllowWeb} />
        </div>
      </div>
      <Safety />
    </Shell>
  );
}

/** The agent's name for "Add a skill to …" (one of ours or an added one). */
function agentName(id: string): string { return agentOf(id)?.name ?? customById(id)?.name ?? t("this agent"); }
