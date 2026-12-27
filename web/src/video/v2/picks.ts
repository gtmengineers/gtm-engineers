// Claude's other picks for a moment: what fits what's being said. Shared by the editor (the tiles)
// and the engine (drawing them on the video while Claude plans, so they're ready when the draft opens).
import type { Shot } from "./kit";

const FACE = new Set(["story", "aside", "promise"]);
export const isFaceShot = (s: Shot) => FACE.has(s.role ?? "") || !s.pieces.some((p) => p.kind !== "grade");
/** The id of what a moment shows now: a library piece's name, a built-in move ("k-behind"), or "you" / "colour". */
export function currentId(s: Shot): string {
  if (isFaceShot(s)) return s.stage === "isolate" ? "colour" : "you";
  const p = s.pieces.find((x) => x.kind !== "grade")!;
  return p.kind === "use" ? (p as { name: string }).name : p.kind === "type" ? "k-room" : `k-${p.kind}`;
}
/** Three picks for a line: two effects that suit it (numbers get number moves) and the plain option. */
export function picksFor(s: Shot, line: string): string[] {
  const order = /\d/.test(line) ? ["count-up", "slot-machine-roll", "k-behind", "k-room", "headline-slam"] : ["k-behind", "k-room", "word-pop-line", "headline-slam", "k-masthead"];
  const now = currentId(s);
  return [...order.filter((id) => id !== now).slice(0, 2), isFaceShot(s) ? (s.stage === "isolate" ? "you" : "colour") : "you"];
}
