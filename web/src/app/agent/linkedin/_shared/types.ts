// Shared shapes for the five media agents' chat-first screens (Phase A, demo data): LinkedIn, Newsletter, Creatives,
// PR & Media and Ads. They live under app/agent/** so the agent CSS (Tailwind @source "app/agent") builds their classes;
// LinkedIn holds the shared pieces because it is first in the build order. Phase B can move them to components/ once the
// shared CSS sources components/agent-<media>/ (phase-a/requests-media.md).
import type { ReactNode } from "react";
import type { AgentDef, AttachItem, BlobState, FrameArtifact } from "@/components/agent-ui/kit";
import type { CardSpec } from "@/components/agent-frame/cards";
import type { AgentKey } from "@/components/agent-frame/registry";
import type { MediaWorkRow } from "@/contracts/linkedin";

export type MediaKey = "linkedin" | "newsletter" | "creatives" | "pr" | "ads";

/** One chat message: the user's words, or an agent run (words, a kit card or our own card, its face). */
export type MMsg = { you: string } | { from?: AgentKey; say?: string | string[]; card?: CardSpec; node?: ReactNode; face?: BlobState; /** The ask job whose answer `node` shows. */ job?: string };

/** A flow the agent runs (Run a flow menu, Flows panel, picture cards, composer chips). */
export type MFlow = {
  id: string; group: string; name: string; line: string;
  /** Usual price of the first paid step ("$0.12"); none = free. */
  price?: string;
  /** The words posted in the chat when it starts. */
  ask: string;
  /** Paper-sculpture picture (public/cards). */
  /** Legacy: paper pictures are gone (calm pass). */
  img?: string; pic?: string;
  steps: { name: string; price?: string }[];
  /** Turned off for the workspace (shown with Request access). */
  locked?: boolean;
  /** Started by asking the agent's AI in words (its tools make it), not a scripted card. */
  toAi?: boolean;
};

/** One work row (Work panel, Waiting-on-you card). The rows come from the `<agent>.home` view (contracts/linkedin.ts). */
export type MWork = MediaWorkRow;

/** Every state has its own address: /agent/<agent>?state=<id>[&open=…&on=…&x=1&profile=1]. */
export type MScene = {
  id: string;
  /** Gallery group (the flow or "Shared states"). */
  flow: string;
  title: string;
  msgs?: MMsg[];
  /** full = greeting + Waiting on you · short = greeting line only · fresh = new chat with picture cards · none. */
  greeting?: "full" | "short" | "fresh" | "none";
  open?: string[]; on?: string; x?: boolean; profile?: boolean;
  role?: "editor" | "viewer";
  offline?: boolean;
  /** This agent's row in the agents list for this state. */
  row?: Partial<AgentDef>;
  /** Shoot dark too in the gallery. */
  dark?: boolean;
  /** A page outside the chat (e.g. a teammate's public connect page): its own address. */
  href?: string;
};

export type MediaSpec = {
  key: MediaKey;
  /** Run a flow groups, in order. */
  groups: string[];
  flows: MFlow[];
  /** Legacy (calm pass: no picture cards). */
  pictures?: string[];
  /** A fresh chat's 3 quiet suggestions (flow ids; their `ask` is shown). */
  chips: string[];
  /** Legacy: work now comes from the `<agent>.home` view; kept only until every media agent serves one. */
  work?: MWork[];
  scenes: MScene[];
  /** Legacy: the opening is built by MediaApp now (calm pass); kept so specs still type-check. */
  greeting?: (scene?: MScene) => MMsg[];
  /** A fresh chat's one question ("What should we post?"). */
  fresh?: string;
  /** A state whose opening differs (Ads not set up); null = the usual opening. */
  opening?: (scene?: MScene) => MMsg[] | null;
  /** What a started flow posts after the user's words. */
  start: (flowId: string) => MMsg[];
  /** Typed words → messages (demo routing); null = "closest flows". */
  route: (text: string) => MMsg[] | null;
  /** The agent's own artifacts; anything else falls back to the shared frame's (company, connections, results…). */
  resolve: (id: string, expanded: boolean) => FrameArtifact | null;
  profile: ReactNode;
  /** Default row status in the agents list (needs comes from work). */
  row: Partial<AgentDef>;
  placeholder?: string;
  /** This agent's own items in the prompt bar's "+" menu (after file, spreadsheet, picture). */
  attach?: AttachItem[];
  /** What the agent says when something is attached (by item kind). */
  onAttach?: (kinds: string[]) => string | undefined;
};
