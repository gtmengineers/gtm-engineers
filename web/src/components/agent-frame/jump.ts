"use client";
// From a run in Activity to where it was said: the chat opens, then goes to that message, reading earlier pages until
// it is there. It works on what's on screen, so it is the same in every agent's chat (each draws its own thread).
import { splitFiles } from "@/components/agent-ui/kit/sent-files";

const norm = (s: string) => s.replace(/\s+/g, " ").trim();
const TRIES = 60;

/** `later`: how many times the same words were said again after it (0 = the last time). */
export function jumpToMessage(text: string, later = 0) {
  const want = norm(splitFiles(text).words).slice(0, 160);
  if (!want) return;
  let left = TRIES, at = 0;
  const look = () => {
    const said = [...document.querySelectorAll<HTMLElement>("[data-you]")].filter((e) => norm(e.textContent ?? "").startsWith(want));
    const el = said.at(-1 - later);
    if (el) {
      // The chat itself goes to its newest message as it lays out: go to this one once that has settled.
      if (++at >= 6) { el.scrollIntoView({ block: "center" }); el.dataset.found = ""; setTimeout(() => delete el.dataset.found, 2500); /* ui-timer: the ring fades */ return; }
    } else {
      at = 0;
      const more = document.querySelector<HTMLButtonElement>("[data-earlier] button:not(:disabled)");
      if (more && left < TRIES - 4) more.click();
    }
    if (--left > 0) setTimeout(look, 250); // ui-timer: the chat is loading
  };
  setTimeout(look, 250); // ui-timer: the chat is opening
}
