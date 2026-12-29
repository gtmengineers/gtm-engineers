"use client";

import { SentFiles, splitFiles } from "./sent-files";
import { Markdown } from "./markdown";
import "./kit.css";

import { RiFileCopyLine, RiThumbDownLine, RiThumbUpLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";

import { cx } from "@/components/agent-ui/utils/cx";
import { t, tn } from "@/lib/i18n";

import { Blob, type BlobAgent, type BlobState } from "./blob";
import { AgentThinking } from "@/components/agent-ui/application/agent-thinking/agent-thinking";


/* ================================================================ avatars */

export type Tint = "blue" | "teal" | "purple" | "pink" | "sky" | "yellow" | "indigo" | "sand" | "peach";
export const TINT_SWATCH: Record<Tint, string> = {
  blue: "bg-chart-6",
  teal: "bg-chart-1",
  purple: "bg-chart-5",
  pink: "bg-chart-3",
  sky: "bg-chart-4",
  yellow: "bg-chart-8",
  indigo: "bg-chart-9",
  sand: "bg-stone-300",
  peach: "bg-orange-300",
};
/** One tint per agent, fixed (blobs.md §3): the tint names the agent's blob. */
export const TINT_AGENT: Record<Tint, BlobAgent> = {
  sand: "chief", sky: "search", blue: "abm", purple: "outbound", pink: "linkedin", teal: "newsletter", yellow: "creatives", indigo: "pr", peach: "ads",
};
const BLOB_IDS = new Set<string>(["chief", "search", "abm", "outbound", "linkedin", "newsletter", "creatives", "pr", "ads"]);
/** The blob for an agent: its id when it is one of ours (so a page's own tint can never draw another agent), else by tint. */
export const blobFor = (tint: Tint, agent?: string): BlobAgent => (agent && BLOB_IDS.has(agent) ? (agent as BlobAgent) : agent === "social" ? "linkedin" : TINT_AGENT[tint]);
const AVATAR_SIZE = { xs: "xs", sm: "sm", md: "md", nav: "nav", lg: "lg", xl: "xl" } as const;

/**
 * The agent's face: our own blob (kit/blob.tsx, phase-a/frame/blobs.md), one silhouette and tint per agent, the
 * expression following its state. Decoration beside the agent's name, so aria-hidden.
 */
export function AgentAvatar({ tint, agent, look, size = "md", state = "idle", count, badge = true, className }: { tint: Tint; /** A picked face (shape + colour) for agents added from a skill. */ look?: AgentFace; /** The agent's id (wins over the tint). */ agent?: string; size?: keyof typeof AVATAR_SIZE; state?: BlobState; count?: number; /** false: the face only, no dot (the sidebar list says needs in words). */ badge?: boolean; className?: string }) {
  return <Blob agent={look?.shape ?? blobFor(tint, agent)} tone={look?.tone} state={state} size={AVATAR_SIZE[size]} count={count} badge={badge} className={className} />;
}

/* ================================================================ data shapes */

export type AgentDef = {
  id: string;
  name: string;
  /** A shorter name for tight spaces (the chat header beside an open panel). */
  short?: string;
  tint: Tint;
  preview: string;
  href: string;
  /** Jobs waiting on the user, and jobs running now. */
  needs?: number;
  running?: number;
  /** Where the counts go: the agent's Work view. */
  workHref?: string;
  /** The second line by priority (flows.md §0): "Stopped: …" (amber) › needs › running › "Waiting for Marcus" › last thing done. */
  stopped?: string;
  waiting?: string;
  last?: string;
  /** "Locked" / "Set up": desaturated, asleep. */
  off?: string;
  /** The row's one plain line, when the page sets it ("Needs you: reconnect LinkedIn"). */
  line?: string;
  /** A picked face (agents added from a skill). */
  look?: AgentFace;
};
/** A face picked on the review screen: one of our shapes and one of our colours. */
export type AgentFace = { shape: BlobAgent; tone: BlobAgent };

/** The face that follows the agent row's priority: Stopped › Needs you › Thinking › Waiting › Done › Idle (blobs.md §4). */
export function agentFace(a: AgentDef): BlobState {
  if (a.off) return "off";
  if (a.stopped) return "stopped";
  if (a.needs) return "needs";
  if (a.running) return "thinking";
  if (a.waiting) return "waiting";
  if (a.last && /^(Published|Sent|Done|Approved|Posted)/.test(a.last)) return "done";
  return "idle";
}

/** A tiny spinner for "running". */
export function RunningDot({ className }: { className?: string }) {
  return <span aria-hidden className={cx("inline-block size-2.5 shrink-0 motion-safe:animate-spin rounded-full border-[1.5px] border-text-tertiary border-t-transparent", className)} />;
}

/** "2 need you · 6 running": needs-you in blue, running in grey with a spinner. */
export function WorkCounts({ needs = 0, running = 0, className }: { needs?: number; running?: number; className?: string }) {
  return (
    <span className={cx("flex min-w-0 items-center gap-1.5 text-body-2-regular tabular-nums", className)}>
      {needs > 0 && (
        <span className="flex shrink-0 items-center gap-1 text-accent-600">
          <span aria-hidden className="size-2 rounded-full bg-accent-500" />
          {tn(needs, "{count} needs you", "{count} need you")}
        </span>
      )}
      {needs > 0 && running > 0 && <span className="text-text-tertiary">·</span>}
      {running > 0 && (
        <span className="flex shrink-0 items-center gap-1 text-text-tertiary">
          <RunningDot />
          {t("{count} running", { count: running })}
        </span>
      )}
    </span>
  );
}
/** The day chip over a thread ("Today"): 13/18 medium, 4px 7px, background tertiary (phase-a/boardui-styles.json chat.today). */
export function DayChip({ children = t("Today") }: { children?: ReactNode }) {
  return <span className="mx-auto w-fit rounded-full bg-background-tertiary-default px-[7px] py-1 text-[13px] leading-[18px] font-medium text-text-secondary">{children}</span>;
}

/** A new, empty chat: centred in the thread, the agent's face large, one bold line, one grey sentence.
 *  `faces` (a group chat) shows a few faces side by side instead of one. */
export function EmptyChat({ agent, title, line, faces }: { agent: AgentDef; title: string; line?: string; faces?: AgentDef[] }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-1 px-6 text-center">
      {faces?.length ? (
        <span className="mb-4 flex -space-x-3">{faces.slice(0, 4).map((f) => <AgentAvatar key={f.id} tint={f.tint} agent={f.id} look={f.look} size="nav" badge={false} />)}</span>
      ) : (
        <AgentAvatar tint={agent.tint} agent={agent.id} look={agent.look} size="lg" badge={false} className="mb-4" />
      )}
      <p className="max-w-[420px] text-[16px] leading-6 font-semibold text-text-primary">{title}</p>
      {line && <p className="max-w-[420px] text-[14px] leading-5 text-text-tertiary">{line}</p>}
    </div>
  );
}

/** The element that holds a chat's messages: a log, so new messages are read out as they arrive (not the whole thread
 *  again). Spread on the thread's message column: `<div {...chatLog("Search chat")} className="…">`, or use <ChatLog>. */
export const chatLog = (label = t("Conversation")) => ({ role: "log", "aria-live": "polite", "aria-relevant": "additions", "aria-label": label } as const);
export function ChatLog({ label, className, children }: { label?: string; className?: string; children: ReactNode }) {
  return <div {...chatLog(label)} className={className}>{children}</div>;
}

/** The user's message: a right-aligned light bubble. */
export function UserMsg({ text }: { text: string }) {
  const { words, files } = splitFiles(text);
  const said = <p data-you="" className="ms-auto w-fit max-w-[min(520px,calc(100%-24px))] rounded-[20px] ring-accent-500 transition-shadow data-found:ring-2 bg-background-primary-default p-3 text-[14px] leading-5 break-words whitespace-pre-line text-text-primary">{words}</p>;
  if (!files.length) return said;
  return <div className="flex w-full flex-col gap-2"><SentFiles files={files} />{words.trim() && said}</div>;
}

/** Thumbs and copy belong to answers: only on a reply that comes after something the person said (never a greeting). */
export const afterYou = (all: readonly object[], i: number) => all.slice(0, i).some((x) => "you" in x);

/**
 * The agent's reply: a soft grey bubble, rich blocks underneath, thumbs and copy on hover. No name or face under it
 * (the header already says who).
 */
export function AgentMsg({ agent, text, children, actions = true, face = "idle", named = false, thinking }: { agent: AgentDef; text?: string | string[]; children?: ReactNode; actions?: boolean; face?: BlobState; /** Say who: only where the speaker isn't the chat's own agent (a team chat, another agent stepping in). */ named?: boolean; /** Working on it: BoardUI's Agent Thinking with this label ("Thinking", "Reading the skill"). */ thinking?: string }) {
  const [vote, setVote] = useState<"up" | "down" | null>(null);
  const paras = (text === undefined ? [] : Array.isArray(text) ? text : [text]).filter((x) => x.trim());
  const btn = (on: boolean) =>
    cx(
      "flex size-11 cursor-pointer items-center justify-center rounded-md bg-background-tertiary-default transition-colors outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring lg:size-[22px]",
      on ? "text-foreground-icon-primary" : "text-foreground-icon-tertiary hover:text-foreground-icon-secondary",
    );
  return (
    <div className="group/msg flex w-full min-w-0 flex-col gap-2">
      {thinking && <div className="flex w-fit rounded-[20px] bg-background-tertiary-default px-3 py-2.5"><AgentThinking variant="wave" label={thinking} shimmer /></div>}
      {paras.length > 0 && (
        <div className="flex w-fit max-w-[520px] min-w-0 flex-col gap-3 rounded-[20px] bg-background-tertiary-default p-3 has-[table]:max-w-full">
          {paras.map((p, i) => <Markdown key={i} text={p} className="text-[14px] leading-5 text-text-primary" />)}
        </div>
      )}
      {children && <div className="flex w-full max-w-[640px] min-w-0 flex-col gap-3">{children}</div>}
      {(actions || named) && (
        <div className="flex w-full max-w-[640px] items-center gap-1.5 ps-1">
          {named && <><AgentAvatar tint={agent.tint} agent={agent.id} look={agent.look} size="xs" state={face} /><span className="text-[13px] leading-[18px] font-medium text-text-secondary">{agent.name}</span></>}
          {/* Thumbs and copy only on hover (the bar), always on touch screens. */}
          {actions && <div className="ms-auto flex items-center opacity-0 transition-opacity group-hover/msg:opacity-100 focus-within:opacity-100 [@media(hover:none)]:opacity-100">
            <button type="button" aria-label={t("Good answer")} className={btn(vote === "up")} onClick={() => setVote(vote === "up" ? null : "up")}>
              <RiThumbUpLine className="size-3" aria-hidden />
            </button>
            <button type="button" aria-label={t("Bad answer")} className={btn(vote === "down")} onClick={() => setVote(vote === "down" ? null : "down")}>
              <RiThumbDownLine className="size-3" aria-hidden />
            </button>
            <button type="button" aria-label={t("Copy")} data-hint={t("Copy")} className={btn(false)} onClick={() => void navigator.clipboard?.writeText(paras.join("\n\n")).catch(() => {})}>
              <RiFileCopyLine className="size-3" aria-hidden />
            </button>
          </div>}
        </div>
      )}
    </div>
  );
}
