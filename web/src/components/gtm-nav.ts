// Which of the browser-side agents a page belongs to: Social, Newsletter, or Creatives (Social posts and Newsletter
// issues open their images there). The menus themselves live in shell.tsx.
type GtmAgent = "social" | "newsletter" | "creatives";
export function agentOf(path: string): GtmAgent | null {
  if (path.startsWith("/social")) return "social";
  if (path.startsWith("/newsletter")) return "newsletter";
  return path.startsWith("/creatives") ? "creatives" : null;
}
// `last` (the agent visited before) is kept in the signature for callers; every page now has one home agent.
export const gtmAgentLabel = (path: string, _last?: "social" | "newsletter") => ({ social: "LinkedIn", newsletter: "Newsletter", creatives: "Creatives" } as const)[agentOf(path) ?? ("x" as GtmAgent)] ?? null;
