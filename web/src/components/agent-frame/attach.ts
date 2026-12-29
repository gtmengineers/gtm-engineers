// A file attached in any agent's chat. Each file goes to the app first
// (POST /api/chat/attach reads its text and keeps it); the question then carries one short line per file,
// "Attached: <name> · <id>", and the agent reads it with its `attachment` tool. Pictures are for the desktop app, where
// the person's own Claude Code or Codex sees them (noPictures).
import type { Attached } from "@/components/agent-ui/kit";
import { fitPicture } from "@/lib/fit-picture";
import { t } from "@/lib/i18n";
import { desktop } from "./ai-models";

/** A real company's chat outside the desktop app: its AI can't see pictures. */
export const noPictures = (live: boolean) => live && !desktop();

/** Sends the files and returns the lines to add to the question ("\n\nAttached: report.pdf · att-…"). Throws with
 *  what to tell the person (too big, no text, a picture). */
export async function attachForAi(att: Attached[]): Promise<string> {
  const lines: string[] = [];
  for (const a of att) {
    if (!a.file) continue;
    const file = await fitPicture(a.file);
    const r = await fetch("/api/chat/attach", { method: "POST", body: file, headers: { "x-file-name": encodeURIComponent(file.name || a.name), "content-type": "application/octet-stream" } });
    const j = await r.json().catch(() => null) as { id?: string; name?: string; error?: string } | null;
    if (!r.ok || !j?.id) throw new Error(j?.error || t("I couldn't read {name}. Try again, or paste the text.", { name: a.name }));
    lines.push(t("Attached: {name} · {id}", { name: j.name ?? a.name, id: j.id }));
  }
  return lines.length ? `\n\n${lines.join("\n")}` : "";
}

/** The question to send with files: the words typed (or a plain ask to read them) and the files' lines. */
export const withFiles = (text: string, lines: string) => `${text.trim() || t("Read the attached file and tell me what matters in it.")}${lines}`;
