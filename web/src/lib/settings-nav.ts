// Settings' sections. The shell draws them as the sidebar while you're in /settings; app/settings/[tab]
// renders each. Old ?tab= names and moved pages are mapped here so old links still land right.
import { walletOn } from "@/lib/mode";

export type SettingsTab = "context" | "team" | "plan" | "profile" | "your-ai" | "organization" | "workspaces" | "developers" | "providers";
export const SETTINGS_NAV: { group: string; items: [SettingsTab, string, string][] }[] = [
  // Company context lives under Company › Ideal customer; /settings/context lands there.
  { group: "Workspace", items: [["team", "Team", "users"], ["plan", walletOn() ? "Plan & usage" : "Spend & budgets", "bars"], ["providers", "Providers", "plug"]] },
  { group: "You", items: [["profile", "Profile", "user"], ["your-ai", "Your AI", "chat"]] },
  { group: "Organization", items: [["organization", "Organization", "building"], ["workspaces", "Workspaces", "layers"]] },
];
export const SETTINGS_TABS: SettingsTab[] = ["context", "team", "plan", "profile", "your-ai", "organization", "workspaces", "developers", "providers"];
export const SETTINGS_ALIAS: Record<string, SettingsTab> = { members: "team", billing: "plan", usage: "plan", api: "developers", you: "your-ai", account: "profile", org: "organization" };
export const SETTINGS_MOVED: Record<string, string> = { connections: "/connections", activity: "/activity", sources: "/search/settings?tab=sources", integrations: "/search/connections", competitors: "/search/settings?tab=competitors", prompts: "/search/settings?tab=prompts", rules: "/company/brain?tab=rules", brand: "/company/brand", context: "/company/icp", ai: "/company/icp", icp: "/company/icp" };
