// Who can do what: checked in the browser (with "View as" to preview each person) and, live, the same rules on the
// server (Supabase Auth) for every Outbound call.
import type { Access, AgentId, Member, RoleCard, State } from "./types";

export const AGENTS: [AgentId, string][] = [["search", "Search & AI"], ["social", "LinkedIn"], ["newsletter", "Newsletter"], ["outbound", "Outbound"], ["abm", "ABM"], ["creatives", "Creatives"], ["pr", "PR & Media"], ["ads", "Ads"]];
export const LEVELS: [Access, string, string][] = [["none", "No access", "Can't open it"], ["view", "View", "Sees everything, changes nothing"], ["edit", "Edit", "Does the work; can't approve"], ["approve", "Approve", "Also approves drafts, posts, issues and messages"]];
const RANK: Record<Access, number> = { none: 0, view: 1, edit: 2, approve: 3 };

/** The person using the app: you (the Owner), or the member you're viewing as. */
export function me(s: State): Member {
  const list = s.members ?? [];
  return (s.viewAs && list.find((m) => m.email === s.viewAs)) || list.find((m) => m.role === "Owner") || { email: "you", role: "Owner", state: "active" };
}
export function level(s: State, agent: AgentId): Access {
  const m = me(s);
  if (m.role !== "Member") return "approve";
  // ABM is a section of Outbound: whoever can work Outbound can work ABM. An older "abm" grant still counts.
  if (agent === "abm") { const a = m.access?.abm ?? "none", o = m.access?.outbound ?? "none"; return RANK[a] > RANK[o] ? a : o; }
  if (agent === "outbound") { const a = m.access?.abm ?? "none", o = m.access?.outbound ?? "none"; return RANK[a] > RANK[o] ? a : o; }
  return m.access?.[agent] ?? "none";
}
export const can = (s: State, agent: AgentId, need: Access) => RANK[level(s, agent)] >= RANK[need];

// ---- Role cards, a plain-words summary, and invite tokens --------------------------------------------------------
type Map = Partial<Record<AgentId, Access>>;
const all = (l: Access): Map => Object.fromEntries(AGENTS.map(([id]) => [id, l])) as Map;

/** What each card gives. "freelancer" starts with Search edit and is meant to be customized. */
export const CARDS: { key: RoleCard; name: string; line: string; access: Map }[] = [
  { key: "marketing", name: "Marketing lead", line: "Approves Search, LinkedIn and Newsletter; sees the rest", access: { ...all("view"), search: "approve", social: "approve", newsletter: "approve" } },
  { key: "sdr", name: "SDR", line: "Works and approves Outbound", access: { outbound: "approve" } },
  { key: "designer", name: "Designer", line: "Makes and approves Creatives", access: { creatives: "approve", social: "view" } },
  { key: "freelancer", name: "Freelancer", line: "Edits only what you pick; can't approve", access: { search: "edit" } },
  { key: "viewer", name: "Viewer", line: "Sees everything, changes nothing", access: all("view") },
  { key: "admin", name: "Admin", line: "Everything, plus the team and billing", access: {} },
];
export const cardOf = (k?: RoleCard) => CARDS.find((c) => c.key === k);

/** "Maya can approve Search & AI before it goes live, and can see LinkedIn." */
export function accessSentence(m: Member): string {
  const who = m.email === "you" ? "You" : (m.name?.split(" ")[0] ?? m.email.split("@")[0]!.replace(/^./, (c) => c.toUpperCase()));
  if (m.role === "Owner") return `${who} own the workspace and can do everything.`;
  if (m.role === "Admin") return `${who} can do everything, including the team and billing.`;
  const by = (l: Access) => AGENTS.filter(([id]) => m.access?.[id] === l).map(([, n]) => n);
  const list = (xs: string[]) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs.at(-1)}`);
  const parts: string[] = [];
  const ap = by("approve"), ed = by("edit"), vi = by("view");
  if (ap.length) parts.push(`can approve ${list(ap)} before anything goes live`);
  if (ed.length) parts.push(`can work in ${list(ed)}`);
  if (vi.length) parts.push(vi.length >= 4 ? "can see the other agents" : `can see ${list(vi)}`);
  return parts.length ? `${who} ${parts.join(", and ")}.` : `${who} has no agents yet.`;
}

/** A random invite token (128 bits) and its SHA-256 hash. Only the hash is stored; the link is shown once, to copy.
 * Real enforcement (single use, expiry, workspace, revoke) happens on the server with Supabase Auth.
 */
export async function newInviteToken(): Promise<{ token: string; hash: string }> {
  const b = new Uint8Array(16); crypto.getRandomValues(b);
  const token = Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
  return { token, hash: await hashToken(token) };
}
export async function hashToken(token: string): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(token));
  return Array.from(new Uint8Array(d), (x) => x.toString(16).padStart(2, "0")).join("");
}
/** Company domains only: free-mail domains can never be used for "anyone at … can join". */
export const FREE_MAIL = ["gmail.com", "googlemail.com", "outlook.com", "hotmail.com", "live.com", "yahoo.com", "icloud.com", "me.com", "aol.com", "proton.me", "protonmail.com", "gmx.com", "yandex.com", "zoho.com", "mail.com"];
export const companyDomain = (site?: string) => (site ?? "").replace(/^https?:\/\//, "").replace(/^www\./, "").split("/")[0]!.toLowerCase();
export const domainAllowed = (d: string) => !!d && /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(d) && !FREE_MAIL.includes(d);
