"use client";
// Who a chat's local copies belong to: the company's id and the
// signed-in person's id. Anything this computer keeps for a chat (which chat is open, a draft, a send on its way,
// Search's copy of a thread) is kept under it, so it never shows for another company or person, even one whose
// company has the same name.
import { peekView, useView } from "@/lib/data/hooks";

/** "<company id>:<person id>", or "" before the session loads (and in the demo). */
export function chatOwner(): string {
  const s = peekView("frame.session")?.summary as { company?: { id?: string }; me?: { id?: string } } | undefined;
  return s?.company?.id && s?.me?.id ? `${s.company.id}:${s.me.id}` : "";
}

/** `chatOwner()`, read again when the session loads or changes. */
export function useChatOwner(): string {
  const s = useView("frame.session").data?.summary as { company?: { id?: string }; me?: { id?: string } } | undefined;
  return s?.company?.id && s?.me?.id ? `${s.company.id}:${s.me.id}` : "";
}
