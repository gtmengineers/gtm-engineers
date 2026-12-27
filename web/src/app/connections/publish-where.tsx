"use client";
// Connections › GitHub / Webflow: where approved Search pages go. GitHub opens the same "Choose where pages go" panel as
// Search › Settings › Publishing, right here; Webflow links to its pickers there. The team's saved place
// (lib/publish-detect.ts) is taken in by the page's usePublishTarget.
import { useState } from "react";
import Link from "next/link";
import { useStore } from "@/lib/store";
import { GithubWhere, foundLine } from "@/components/github-where";

export function PublishWhere({ kind }: { kind: "github" | "webflow" }) {
  const p = useStore().connections.publish;
  const [open, setOpen] = useState(false);
  const d = p?.detected?.kind === kind ? p.detected : undefined;
  const other = !d && p && p.kind !== kind ? (p.kind === "export" ? "Export only" : p.kind === "github" ? "GitHub" : p.kind === "wordpress" ? "WordPress" : "Webflow") : null;
  const line = other ? <span className="dim">Search publishes with {other} now</span>
    : !d?.found ? <span>Pick where approved pages go</span>
    : d.kind === "github" ? <span title={foundLine(d)}>Pages go to <b>{d.folder || "the top folder"}</b> in <b>{d.repo}</b></span>
    : <span>Pages go to <b>{d.collectionName || "Blog"}</b> on <b>{d.siteName}</b></span>;
  return (
    <>
      <div className="liwho">
        <div className="liwho-txt"><span className="small">{line}{d?.found && p?.kind !== kind ? <span className="dim"> · not in use (Publish to is {p?.kind === "export" ? "Export only" : p?.kind === "github" ? "GitHub" : p?.kind === "wordpress" ? "WordPress" : "Webflow"})</span> : null}</span></div>
        {kind === "github"
          ? <button className={`btn small${d?.found ? " ghost" : " primary"}`} aria-expanded={open} onClick={() => setOpen(!open)}>{open ? "Done" : "Choose where pages go"}</button>
          : <Link className="btn ghost small" href="/search/settings?tab=publish">{d?.found || other ? "Change where pages go" : "Pick where pages go"}</Link>}
      </div>
      {kind === "github" && open && <div className="liwho-panel"><GithubWhere /></div>}
    </>
  );
}
