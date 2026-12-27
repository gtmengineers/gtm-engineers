"use client";
// One way every agent chat shows an answer: Markdown (lists, bold, headings, tables, code, links) through `marked`
// (MIT), made safe here instead of trusting the text: raw HTML in an answer is shown as text, never run; links go only
// to web pages, email or the app itself, and outside links open in a new tab. Pictures show only from the app's own files.
import { Marked, type Tokens } from "marked";
import { useMemo } from "react";

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const safeHref = (h: string) => (/^(https?:|mailto:|\/(?!\/)|#)/i.test(h.trim()) ? h.trim() : "");

const md = new Marked({
  gfm: true,
  breaks: true,
  renderer: {
    html(t: Tokens.HTML | Tokens.Tag) { return esc(t.text); },
    link(this: { parser: { parseInline: (x: Tokens.Generic[]) => string } }, t: Tokens.Link) {
      const href = safeHref(t.href);
      const label = this.parser.parseInline(t.tokens);
      if (!href) return label;
      // A file of the app's (a made picture or clip) opens on its own, like an outside page.
      const out = /^(https?:|mailto:|\/api\/)/i.test(href);
      return `<a href="${esc(href)}"${out ? ' target="_blank" rel="noopener noreferrer"' : ""}>${label}</a>`;
    },
    // Pictures only from the app's own files (a picture an agent made), opening full size; any other
    // address shows as its words.
    image(t: Tokens.Image) {
      const src = t.href.trim();
      if (!/^\/api\/ads\/file\?k=[\w.%-]+$/.test(src)) return esc(t.text || "");
      return `<a href="${esc(src)}" target="_blank" rel="noopener"><img src="${esc(src)}" alt="${esc(t.text || "")}" loading="lazy" class="inline-block max-h-48 max-w-[45%] rounded-xl me-2 my-1 align-top ring-1 ring-separator-border" /></a>`;
    },
  },
});

/** Markdown as HTML that is safe to show (see above). */
export function markdownHtml(text: string): string {
  return md.parse(text ?? "", { async: false }) as string;
}

const LOOK = [
  "break-words",
  "[&_p]:my-0 [&_p+p]:mt-3 [&_p+ul]:mt-2 [&_p+ol]:mt-2 [&_ul+p]:mt-3 [&_ol+p]:mt-3",
  "[&_ul]:list-disc [&_ol]:list-decimal [&_ul]:ps-5 [&_ol]:ps-5 [&_li]:my-1",
  "[&_h1]:text-body-1-medium [&_h2]:text-body-1-medium [&_h3]:text-body-1-medium [&_h1]:mt-3 [&_h2]:mt-3 [&_h3]:mt-3 [&_h1]:mb-1 [&_h2]:mb-1 [&_h3]:mb-1",
  "[&_strong]:font-semibold [&_a]:text-accent-600 [&_a]:underline [&_a]:underline-offset-2",
  "[&_code]:rounded [&_code]:bg-background-tertiary-default [&_code]:px-1 [&_code]:text-[0.9em]",
  "[&_pre]:my-2 [&_pre]:overflow-x-auto [&_pre]:rounded-lg [&_pre]:bg-background-tertiary-default [&_pre]:p-3 [&_pre_code]:bg-transparent [&_pre_code]:p-0",
  "[&_table]:my-2 [&_table]:block [&_table]:max-w-full [&_table]:overflow-x-auto [&_table]:border-collapse [&_th]:border-b [&_th]:border-border-button-default [&_th]:px-2 [&_th]:py-1 [&_th]:text-start [&_th]:font-medium [&_td]:border-b [&_td]:border-border-button-default [&_td]:px-2 [&_td]:py-1",
  "[&_blockquote]:border-s-2 [&_blockquote]:border-border-button-default [&_blockquote]:ps-3 [&_blockquote]:text-text-secondary",
].join(" ");

/** An agent's answer, rendered from Markdown with the kit's type. */
export function Markdown({ text, className }: { text: string; className?: string }) {
  const html = useMemo(() => markdownHtml(text), [text]);
  // A link to a screen of the app (a draft the AI saved) opens it here, without reloading the app.
  const inApp = (e: React.MouseEvent<HTMLDivElement>) => {
    const a = (e.target as HTMLElement).closest("a"); const href = a?.getAttribute("href") ?? "";
    if (!a || a.target === "_blank" || !/^\/(?!\/)/.test(href) || e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return;
    e.preventDefault();
    // A play's link (`?run=`, from the agent's plays tool): the app starts it here, or opens its agent with it; with
    // nothing listening, the page loads with it.
    if (/[?&]run=/.test(href)) { if (window.dispatchEvent(new CustomEvent("gtm:run-play", { detail: href, cancelable: true }))) window.location.assign(href); return; }
    window.history.pushState(window.history.state, "", href);
    window.dispatchEvent(new PopStateEvent("popstate", { state: window.history.state }));
  };
  return <div onClick={inApp} className={`${LOOK} ${className ?? "text-body-1 text-text-primary"}`} dangerouslySetInnerHTML={{ __html: html }} />;
}
