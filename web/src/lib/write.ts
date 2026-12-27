"use client";
// Write one format with the customer's own AI on the server (pipeline/write): start it, then wait for it.
export type FormatId = "linkedin-post" | "carousel" | "short-video" | "newsletter-section" | "newsletter-issue" | "x-thread" | "x-to-linkedin" | "blog-image" | "ai-prompts" | "talking-points" | "content-atoms" | "ship-post" | "comment-picks" | "post-review" | "ad-groups" | "ad-group-names" | "rsa";
export type WriteSource = { kind: "page" | "post" | "x" | "idea" | "text"; title?: string; text: string; url?: string; author?: string; ageHours?: number };
export type Written = { out: any; failed: string[]; facts: string[] };

export async function writeFormat(format: FormatId, source: WriteSource, o: { account?: "page" | "profile"; extra?: string; /** The source is their own draft: change only what `extra` says. */ edit?: boolean; signal?: AbortSignal } = {}): Promise<Written> {
  const r = await fetch("/api/write", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ format, source, account: o.account, extra: o.extra, edit: o.edit }), signal: o.signal });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || "Couldn't start writing");
  for (let i = 0; i < 300; i++) {   // up to ~10 minutes
    await new Promise((res) => setTimeout(res, 2000));
    if (o.signal?.aborted) throw new Error("Stopped");
    const g = await fetch(`/api/write?job=${encodeURIComponent(j.job)}`, { cache: "no-store" }).then((x) => x.json()).catch(() => null);
    if (g?.state === "done") return { out: g.out, failed: g.failed ?? [], facts: g.facts ?? [] };
    if (g?.state === "failed") throw new Error(g.error || "Couldn't write it");
  }
  throw new Error("Your AI hasn't answered for 10 minutes. Nothing was lost · try again");
}
