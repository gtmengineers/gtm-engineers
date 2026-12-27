// What the account page and the accounts selection bar hand to the slots: the plays builder
// (account-plays-slot.tsx), Ads and Pages (account-ads-slot.tsx, account-assets-slot.tsx).

/** One account, as every slot receives it. */
export type SlotAccount = {
  /** The Outbound company record id (the URL /outbound/accounts/[entityId]). Always set. */
  entityId: string;
  /** ABM's own id when the account is an ABM target: demo = entityId; live = abm_accounts.id. Null when it isn't a target. */
  abmAccountId: string | null;
  name: string;
  domain: string;
  tier: 1 | 2 | 3 | null;
  industry: string | null;
  employees: number | null;
};

/** The selection bar's dialogs ("Run a play", "Add to ads", "Make page versions"): the chosen accounts and a close. */
export type SlotDialogProps = { accounts: SlotAccount[]; onClose: () => void };
