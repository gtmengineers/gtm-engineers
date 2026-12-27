"use client";
// A draft the person's AI wrote in a chat and saved (save_draft: an email, a plan, other text): its words in full, to
// read and copy. A chat answer links here ("/agent?open=draft:<id>"), so written work is never only in the chat.
import { useState } from "react";
import { useView } from "@/lib/data/hooks";
import { t } from "@/lib/i18n";
import { Markdown } from "@/components/agent-ui/kit/markdown";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { Line, LoadFailed, Primary, Skeleton } from "./ui";

const when = (iso: string) => { const d = new Date(iso); return Number.isNaN(d.getTime()) ? "" : d.toLocaleDateString(undefined, { month: "short", day: "numeric" }); };

export function DraftPanel({ id }: { id?: string }) {
  const v = useView("chief.drafts", id ? { id } : undefined);
  const rows = v.data?.rows;
  const [copied, setCopied] = useState("");
  if (v.error && !rows) return <LoadFailed what={t("this draft")} onRetry={v.refetch} />;
  if (!rows) return <Skeleton rows={4} />;
  if (!rows.length) return <Line>{id ? t("This draft is gone.") : t("No drafts yet. Ask any agent to write something and it's kept here.")}</Line>;
  return (
    <div className="flex flex-col gap-6">
      {rows.map((d) => (
        <div key={d.id} className="flex flex-col gap-3">
          <PanelTitle title={d.title || t("Draft")} sub={`${when(d.at)} · ${d.kind}`} right={<Primary label={copied === d.id ? t("Copied") : t("Copy text")} variant="secondary" onClick={() => { void navigator.clipboard?.writeText(d.body).then(() => setCopied(d.id)); }} />} />
          <Markdown text={d.body} />
        </div>
      ))}
    </div>
  );
}
