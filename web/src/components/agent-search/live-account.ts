// The signed-in account (workspaces, current one, domain) for a real company: start.tsx uses it to replace a company
// name guessed from the site with the workspace's own name.
export type LiveAccount = { workspaces?: { id: string; name?: string }[]; current?: string; domain?: string } | null;
export const liveAccount = (): Promise<LiveAccount> => fetch("/api/account", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null), () => null);
