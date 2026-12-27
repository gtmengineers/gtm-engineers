"use client";
// The prompt bar's "+" adds an attachment, like BoardUI's (coordinator, 7 Dec): a file goes to the panel that reads it.
// A sheet, PDF, slides or a picture is a content plan (Upload a plan); a document or page is an article (Bring in).
// The file waits here until that panel takes it, so opening the panel and handing the file over never race.
let pending: { file: File; for: "upload" | "import" } | null = null;
const ARTICLE = /\.(docx|md|markdown|txt|html?)$/i;
export const ATTACH_ACCEPT = ".csv,.tsv,.xlsx,.xlsm,.pdf,.pptx,.png,.jpg,.jpeg,.webp,.docx,.md,.markdown,.txt,.html,.htm";
/** Which panel a file opens. */
export function attachTarget(f: File): "upload" | "import" { return ARTICLE.test(f.name) ? "import" : "upload"; }
export function attach(f: File) { pending = { file: f, for: attachTarget(f) }; window.dispatchEvent(new Event("agent-search:attached")); return pending.for; }
/** The attached file for this panel, once. */
export function takeAttached(forPanel: "upload" | "import"): File | null {
  if (!pending || pending.for !== forPanel) return null;
  const f = pending.file; pending = null; return f;
}
