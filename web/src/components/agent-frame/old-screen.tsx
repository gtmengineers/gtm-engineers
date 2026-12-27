"use client";
import { t } from "@/lib/i18n";
// An old screen shown whole inside a new-look panel, for a job too large to rebuild here. The old Shell
// sees it's framed and draws only the page (components/shell.tsx). Newsletter, PR and Ads use it; Creatives and ABM keep
// their own copies.
import { RiLoader4Line } from "@remixicon/react";
import { useState } from "react";

/** fill: the panel is full width (bleed), so the screen takes all of it with no frame of its own. */
export function OldScreen({ path, title, fill }: { path: string; title: string; fill?: boolean }) {
  const [loaded, setLoaded] = useState(false);
  return (
    <div {...(fill ? { "data-full-tool": path } : { "data-old-screen": path })} className={fill ? "relative h-full min-h-[max(32rem,calc(100dvh-9rem))] overflow-hidden" : "relative -mx-1 h-[calc(100dvh-9rem)] min-h-[32rem] overflow-hidden rounded-2xl ring-1 ring-separator-border"}>
      {!loaded && <span className="absolute inset-0 flex items-center justify-center text-body-2-regular text-text-tertiary"><RiLoader4Line className="me-2 size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Opening…")}</span>}
      <iframe key={path} src={path} title={title} onLoad={() => setLoaded(true)} className="absolute inset-0 size-full border-0 bg-background-primary-default" />
    </div>
  );
}
