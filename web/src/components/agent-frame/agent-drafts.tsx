"use client";
// Drafts written in a chat, on the agent's own tab: a newsletter issue the Chief wrote shows on
// Newsletter › Issues, an email sequence on Outbound › Campaigns, and so on. It reads the same drafts the chat's
// save_draft writes (view chief.drafts; the server says which agent's tab each belongs on: `place`). Nothing when
// there are none, so each tab's own empty state stays the one thing it shows.
import { useView } from "@/lib/data/hooks";
import { msg, t, tn, tx } from "@/lib/i18n";
import { Status, useFrame } from "@/components/agent-ui/kit";
import type { AgentKey, ChiefDraft } from "@/contracts/frame";
import { Group, Primary, Row } from "@/app/agent/linkedin/_shared/panels";

const when = (iso: string) => { const d = new Date(iso); return Number.isNaN(d.getTime()) ? "" : d.toLocaleDateString(undefined, { month: "short", day: "numeric" }); };
const KIND: Record<ChiefDraft["kind"], string> = { email: msg("Email"), plan: msg("Plan"), post: msg("Post"), other: msg("Draft") };

/** This agent's chat drafts, newest first. */
export function useAgentDrafts(agent: AgentKey): ChiefDraft[] {
  const rows = useView("chief.drafts").data?.rows ?? [];
  return rows.filter((d) => (d.place ?? d.agent) === agent).sort((a, b) => b.at.localeCompare(a.at));
}

/** "From your chats": each draft with a Draft badge and one Review button. */
export function AgentDrafts({ agent, title }: { agent: AgentKey; title?: string }) {
  const { openArtifact } = useFrame();
  const rows = useAgentDrafts(agent);
  if (!rows.length) return null;
  return (
    <Group title={title ?? tn(rows.length, "{count} draft from your chats", "{count} drafts from your chats")}>
      {rows.map((d) => (
        <Row key={d.id} label={d.title || t("Draft")} sub={`${tx(KIND[d.kind] ?? msg("Draft"))} · ${when(d.at)} · ${t("read it, edit or copy it")}`}
          value={<span className="flex items-center gap-2"><Status size="sm">{t("Draft")}</Status><Primary label={t("Review")} variant="secondary" onClick={() => openArtifact(`draft:${d.id}`)} /></span>} />
      ))}
    </Group>
  );
}
