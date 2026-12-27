"use client";
import { msg } from "@/lib/i18n";

// The agent faces: our own flat 2D "gummy" blobs —
// one silhouette per agent that hints at its job, one fixed tint per agent, and a face that changes with state.
// Never BoardUI's 3D mascots, never the paper-sculpture characters (those stay on the flow picture cards).
// Colours are tokens (--blob-<agent>-*, kit.css), redefined for dark; the face ink is a token too. Always aria-hidden:
// the agent's name and the state in words sit beside every blob.
import { useId, type CSSProperties } from "react";

import { cx } from "@/components/agent-ui/utils/cx";

export type BlobAgent = "chief" | "search" | "abm" | "outbound" | "linkedin" | "newsletter" | "creatives" | "pr" | "ads";
export type BlobState = "idle" | "thinking" | "needs" | "waiting" | "done" | "stopped" | "off";
export type BlobSize = "xs" | "sm" | "md" | "nav" | "lg" | "xl";

export const BLOB_AGENTS: BlobAgent[] = ["chief", "search", "abm", "outbound", "linkedin", "newsletter", "creatives", "pr", "ads"];
export const BLOB_STATES: BlobState[] = ["idle", "thinking", "needs", "waiting", "done", "stopped", "off"];
export const BLOB_SIZES: BlobSize[] = ["xs", "sm", "md", "nav", "lg", "xl"];
export const BLOB_PX: Record<BlobSize, number> = { xs: 20, sm: 32, md: 40, nav: 52, lg: 96, xl: 160 };

/** Bodies on a 100 × 100 grid (blobs.md §6). Extra paths (the lens bump) are part of the body. A soft displacement
 *  (seeded per agent) makes every edge a little hand-pressed, so no shape is a clean geometric curve. */
const SEED: Record<BlobAgent, number> = { chief: 3, search: 7, abm: 11, outbound: 5, linkedin: 13, newsletter: 2, creatives: 17, pr: 19, ads: 23 };
const BODY: Record<BlobAgent, string[]> = {
  chief: [
    "M50 16 C70 16 84 34 84 56 C84 76 70 88 50 88 C30 88 16 76 16 56 C16 34 30 16 50 16 Z",
  ],
  search: ["M48 20 A34 34 0 1 1 47.99 20 Z", "M78 14 A10 10 0 1 1 77.99 14 Z"],
  abm: ["M14 54 C14 30 32 22 50 26 C68 22 86 30 86 54 C86 74 72 84 50 84 C28 84 14 74 14 54 Z"],
  outbound: ["M84 18 C70 18 18 30 18 60 C18 76 32 88 50 88 C70 88 84 74 84 54 Z"],
  linkedin: ["M50 14 C72 14 88 30 88 50 C88 70 72 84 50 84 C44 84 38 83 33 80 L16 88 L22 72 C15 66 12 58 12 50 C12 30 28 14 50 14 Z"],
  newsletter: ["M14 34 C14 22 22 18 32 18 C40 18 45 26 50 26 C55 26 60 18 68 18 C78 18 86 22 86 34 L86 70 C86 80 80 86 70 86 L30 86 C20 86 14 80 14 70 Z"],
  creatives: ["M50 12 C60 12 66 22 64 30 C72 26 84 30 86 40 C88 50 80 56 74 58 C80 64 82 76 72 82 C64 88 56 82 50 76 C44 82 36 88 28 82 C18 76 20 64 26 58 C20 56 12 50 14 40 C16 30 28 26 36 30 C34 22 40 12 50 12 Z"],
  pr: ["M50 10 C68 10 78 24 78 42 L78 66 C78 80 66 90 50 90 C34 90 22 80 22 66 L22 42 C22 24 32 10 50 10 Z"],
  ads: ["M20 44 C20 36 26 32 34 30 L78 16 C84 14 88 18 88 24 L88 78 C88 84 84 88 78 86 L34 72 C26 70 20 64 20 56 Z"],
};
/** Where the face sits: the shape's visual centre of mass (blobs.md §6), nudged so each agent looks a little to one side. */
const ANCHOR: Record<BlobAgent, [number, number]> = {
  chief: [-5, 5], search: [-6, 8], abm: [4, 7], outbound: [-6, 10], linkedin: [-5, 3], newsletter: [5, 9], creatives: [-4, 6], pr: [4, 5], ads: [3, 6],
};

const INK = "var(--blob-ink)";

/** The face for a state. `tiny` (xs): just two big dots, so the face survives at 20 px. */
function Face({ state, tiny }: { state: BlobState; tiny: boolean }) {
  const sw = tiny ? 6 : 4;
  const line = { fill: "none", stroke: INK, strokeWidth: sw, strokeLinecap: "round" as const };
  if (tiny) {
    // Eyes only, 14-unit dots (blobs.md §5); arcs and lines where the state is told by the eyes.
    if (state === "done") return <path d="M32 47 Q39 38 46 47 M54 47 Q61 38 68 47" {...line} />;
    if (state === "off") return <path d="M33 46 Q39 51 45 46 M55 46 Q61 51 67 46" {...line} />;
    if (state === "stopped") return <path d="M33 45 L45 45 M55 45 L67 45" {...line} />;
    const dx = state === "waiting" ? -3 : state === "thinking" ? 2 : 0;
    const dy = state === "thinking" ? -2 : 0;
    return <g fill={INK}><circle cx={39 + dx} cy={44 + dy} r="7" /><circle cx={61 + dx} cy={44 + dy} r="7" /></g>;
  }
  // Matte clay faces: solid dark oval eyes with a small white catch-light, gaze a little off-centre
  // (set per agent by the caller's translate). No mouths, cheeks or shine on the body.
  const hi = (x: number, y: number) => <circle cx={x} cy={y} r="1.9" fill="var(--blob-catch)" />;
  switch (state) {
    case "thinking":
      return <g fill={INK}><ellipse cx="41" cy="42" rx="5.5" ry="9.5" /><ellipse cx="61" cy="42" rx="5.5" ry="9.5" />{hi(42.5, 38)}{hi(62.5, 38)}</g>;
    case "needs":
      return <g fill={INK}><ellipse cx="39" cy="45" rx="6" ry="10.5" /><ellipse cx="59" cy="45" rx="6" ry="10.5" />{hi(40.8, 40.5)}{hi(60.8, 40.5)}</g>;
    case "waiting":
      return <g fill={INK}><ellipse cx="37" cy="44" rx="5.5" ry="9.5" /><ellipse cx="56" cy="44" rx="5.5" ry="9.5" />{hi(35.5, 40)}{hi(54.5, 40)}</g>;
    case "done":
      return <g {...line}><path d="M33 46 Q39 39 45 46 M55 46 Q61 39 67 46" /></g>;
    case "stopped":
      return <g {...line}><path d="M34 45 L44 45 M56 45 L66 45" /></g>;
    case "off":
      return <g {...line}><path d="M34 46 Q39 49 44 46 M56 46 Q61 49 66 46" /></g>;
    default:
      return (
        <g fill={INK}>
          <g className="gtm-blob-eyes"><ellipse cx="40" cy="44" rx="5.5" ry="9.5" /><ellipse cx="60" cy="44" rx="5.5" ry="9.5" />{hi(41.6, 39.8)}{hi(61.6, 39.8)}</g>
        </g>
      );
  }
}

/**
 * `<Blob agent="search" state="needs" size="sm" />`. Detail by size (blobs.md §5): xs flat body + dot eyes; sm and up clay edge + grain;
 * lg/xl add quiet motion (blink, thinking bob, done squash; none under reduced motion).
 * Badges sit beside the face, never on it: thinking = spinner ring, needs = blue dot (with a count), done = green tick,
 * stopped = amber "!", off = desaturated body.
 */
export function Blob({ agent, tone, state = "idle", size = "sm", count: _count, badge = true, className, style }: {
  agent: BlobAgent; /** The colour, when it differs from the shape (an agent added from a skill picks both). */ tone?: BlobAgent; state?: BlobState; size?: BlobSize; count?: number; badge?: boolean; className?: string; style?: CSSProperties;
}) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const px = BLOB_PX[size];
  const tiny = size === "xs";
  const rich = size === "md" || size === "nav" || size === "lg" || size === "xl";
  const motion = size === "lg" || size === "xl";
  const [ax, ay] = ANCHOR[agent];
  const v = (k: string) => `var(--blob-${tone ?? agent}-${k})`;
  const dot = Math.max(8, Math.round(px * 0.22));
  // Grain density follows the drawn size so it reads as clay at 32 px and at 160 px alike.
  const grain = Math.min(2.4, Math.max(0.9, 60 / px));
  return (
    <span
      aria-hidden
      data-blob={agent}
      data-state={state}
      className={cx("gtm-blob relative inline-flex shrink-0", motion && `gtm-blob-motion gtm-blob-${state}`, className)}
      style={{ width: px, height: px, ...style }}
    >
      <svg viewBox="0 0 100 100" width={px} height={px} className={cx("overflow-visible", state === "off" && "gtm-blob-off")}>
        <defs>
          {/* Matte clay: flat body, a darker pressed edge below-right for thickness, fine grain; no gloss,
              no gradient shine, no drop shadow. */}
          <filter id={`w${uid}`} x="-10%" y="-10%" width="120%" height="120%">
            <feTurbulence type="fractalNoise" baseFrequency="0.035" numOctaves="2" seed={SEED[agent]} result="n" />
            <feDisplacementMap in="SourceGraphic" in2="n" scale={tiny ? 0 : 5} xChannelSelector="R" yChannelSelector="G" />
          </filter>
          <filter id={`n${uid}`} x="0" y="0" width="100%" height="100%">
            <feTurbulence type="fractalNoise" baseFrequency={grain} numOctaves="2" seed={SEED[agent]} />
            <feColorMatrix values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1.6 -0.75" />
          </filter>
          <filter id={`m${uid}`} x="0" y="0" width="100%" height="100%">
            <feTurbulence type="fractalNoise" baseFrequency={grain} numOctaves="2" seed={SEED[agent] + 31} />
            <feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 1.6 -0.8" />
          </filter>
          <clipPath id={`b${uid}`}>{BODY[agent].map((d) => <path key={d} d={d} />)}</clipPath>
        </defs>
        {/* Fills the square like the reference faces (~92% of the box), the face rides along. */}
        <g className="gtm-blob-body"><g transform={tiny ? undefined : "translate(50 50) scale(1.14) translate(-50 -51)"}>
          <g filter={`url(#w${uid})`}>
            {/* The pressed edge: the same body, darker, nudged down-right. */}
            {!tiny && <g transform="translate(3 4.5)">{BODY[agent].map((d) => <path key={d} d={d} fill={v("belly")} />)}</g>}
            {BODY[agent].map((d) => <path key={d} d={d} fill={v("body")} />)}
            {!tiny && (
              <g clipPath={`url(#b${uid})`}>
                <rect x="0" y="0" width="100" height="100" filter={`url(#n${uid})`} opacity="0.12" />
                <rect x="0" y="0" width="100" height="100" filter={`url(#m${uid})`} opacity="0.3" />
              </g>
            )}
          </g>
          <g transform={`translate(${ax} ${ay})`}>
            <Face state={state} tiny={tiny} />
          </g>
        </g></g>
      </svg>
      {badge && state === "needs" && (
        <span className="absolute -end-0.5 -top-0.5 flex items-center justify-center rounded-full bg-accent-500 font-medium text-white tabular-nums ring-2 ring-background-secondary-default"
          style={{ width: Math.min(dot, 12), height: Math.min(dot, 12) }} />
      )}
      {badge && state === "done" && rich && (
        <span className="gtm-good-dot absolute -end-0.5 -bottom-0.5 flex items-center justify-center rounded-full text-white ring-2 ring-background-secondary-default" style={{ width: dot, height: dot }}>
          <svg viewBox="0 0 12 12" width={dot * 0.7} height={dot * 0.7}><path d="M2.5 6.2 L5 8.5 L9.5 3.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg>
        </span>
      )}
      {badge && state === "stopped" && (
        <span className="gtm-amber-dot absolute -end-0.5 -top-0.5 flex items-center justify-center rounded-full font-semibold text-white ring-2 ring-background-secondary-default" style={{ width: dot, height: dot, fontSize: Math.max(7, dot * 0.7) }}>
          {dot >= 12 ? "!" : null}
        </span>
      )}
    </span>
  );
}

/** The words that always go with a face (never colour or face alone). */
export const STATE_WORDS: Record<BlobState, string> = {
  idle: msg("Up to date"), thinking: msg("Running"), needs: msg("Needs you"), waiting: msg("Waiting on someone"), done: msg("Done"), stopped: msg("Stopped"), off: msg("Paused"),
};
