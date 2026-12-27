"use client";
// The account page's Plays tab: plays run on ABM's canvas, so the tab points there.
import Link from "next/link";
import { Empty } from "./ui";
import type { SlotAccount } from "./account-slot-types";

export function AccountPlays({ account }: { account: SlotAccount }) {
  return <Empty icon="zap" title="Plays run in ABM › Plays" text={`Each play's Runs tab shows what it did on ${account.name}, including runs from before the move.`} action={<Link className="btn small" href="/abm/plays">Open ABM plays</Link>} />;
}
