// The last answer each panel's route gave, kept in memory for this window: coming back to a panel shows it at once,
// then it reads the route again and quietly updates. Never written to disk.
const last = new Map<string, unknown>();
export const lastRead = <T,>(url: string | null): T | null => (url ? ((last.get(url) as T | undefined) ?? null) : null);
export const keepRead = (url: string, v: unknown) => { last.set(url, v); };
