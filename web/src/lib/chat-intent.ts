// What a typed chat message is: a short command to open something ("open work", "show competitors")
// goes to the screen; a question or anything longer goes to the AI, with the screen offered as a chip.
const COMMAND = /^(please\s+)?(open|show( me)?|go to|take me to|view|see|jump to|switch to)\b/i;
const QUESTION = /^(what|why|how|which|who|whom|whose|when|where|should|shall|can|could|would|will|is|are|am|was|were|do|does|did|has|have|explain|tell me|help me|if|any|summari[sz]e|compare|give me|write|draft|suggest|recommend|pick|walk me)\b/i;

export type ChatIntent = "open" | "ask";

/** "open": the message only asks to open something. "ask": the AI answers it. */
export function chatIntent(text: string): ChatIntent {
  const t = text.trim().replace(/\s+/g, " ");
  if (COMMAND.test(t) && !t.endsWith("?")) return "open";
  if (t.endsWith("?") || QUESTION.test(t)) return "ask";
  // A bare name ("work", "competitors", "brand voice") opens it; a sentence is for the AI.
  return t.split(" ").length <= 4 ? "open" : "ask";
}
