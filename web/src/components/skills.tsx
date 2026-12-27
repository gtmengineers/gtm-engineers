"use client";
// Skills: recipes your own AI follows (Claude Code, Cursor, ChatGPT connected to GTM Engineers). Lives in
// Settings › Your AI: one line each; the steps, Copy setup prompt and Remove in a side panel; admins add the team's own.
import { useCallback, useEffect, useState } from "react";
import { Drawer } from "@/components/shell";
import { List, Row, Section, Status } from "@/components/ui";
import { Icon } from "@/components/icons";

type Skill = { slug: string; title: string; description: string; from: "gtm-engineers" | "team"; version: number; updated_by?: string | null };
const TEMPLATE = `---
name: weekly-linkedin-report
description: Every Monday, sum up last week's LinkedIn ads (spend, leads, cost per lead) and suggest one change. Use when someone asks for the weekly ads report.
---

1. warehouse_overview, then warehouse_query for last week's LinkedIn spend and leads by campaign.
2. …`;
/** The steps as plain reading: no front matter, no Markdown marks, no title line (it is in the header). */
const readable = (md: string) => md.replace(/^---[\s\S]*?---\s*/, "").replace(/^#\s.*\n+/, "").replace(/\*\*|`/g, "").replace(/^#+\s*/gm, "").trim();
const first = (t: string) => t.split(/(?<=\.)\s(?=[A-Z])/)[0]!;

export function SkillsSection() {
  const [d, setD] = useState<{ skills: Skill[]; mcpUrl: string; admin: boolean } | null>(null);
  const [open, setOpen] = useState<Skill | null>(null); const [md, setMd] = useState<string | null>(null);
  const [adding, setAdding] = useState(false); const [draft, setDraft] = useState(TEMPLATE);
  const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null); const [copied, setCopied] = useState(false);
  const load = useCallback(() => fetch("/api/skills", { cache: "no-store" }).then((r) => r.json()).then((j) => j.skills ? setD(j) : setMsg({ bad: true, text: j.error ?? "Couldn't load skills" })).catch(() => setMsg({ bad: true, text: "Couldn't load skills" })), []);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => { if (!open) return; setMd(null); fetch(`/api/skills?slug=${encodeURIComponent(open.slug)}`).then((r) => r.json()).then((j) => setMd(j.markdown ?? "")).catch(() => setMd("")); }, [open]);
  const post = async (body: object) => {
    const r = await fetch("/api/skills", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; if (!r?.ok) { setMsg({ bad: true, text: j.error ?? "Couldn't save" }); return null; } return j;
  };
  const copy = async (s: Skill) => {
    const t = `Use GTM Engineers for this. If it isn't connected yet, run \`claude mcp add --transport http gtm-engineers ${d?.mcpUrl}\`, then /mcp and sign in. Then load the "${s.slug}" skill with the skill_get tool and follow it.`;
    try { await navigator.clipboard.writeText(t); setCopied(true); setTimeout(() => setCopied(false), 1500); } catch { setMsg({ bad: true, text: "Couldn't copy · select the steps instead" }); }
  };
  if (!d) return msg ? <p className="small" role="alert" style={{ color: "var(--er)" }}>{msg.text}</p> : null;
  const team = d.skills.filter((s) => s.from === "team"), ours = d.skills.filter((s) => s.from !== "team");
  const row = (s: Skill) => <Row key={s.slug} icon={<Icon name={s.from === "team" ? "users" : "sparkles"} size={16} />} title={s.title} meta={first(s.description)} onClick={() => setOpen(s)} right={s.from === "team" ? <span className="tiny dim">v{s.version}</span> : undefined} />;
  return (
    <div id="skills" style={{ marginTop: 28 }}>
      <Section title={<span title="Recipes your AI follows when you ask it to. Saving one does nothing by itself, and it can never do more than your AI's sign-in allows.">Skills</span>}
        action={d.admin ? <button className="btn small" onClick={() => { setAdding(true); setMsg(null); }}><Icon name="plus" size={13} />Add a team skill</button> : undefined}>
        {msg && <p className="small" style={{ color: msg.bad ? "var(--er)" : undefined, margin: "0 0 8px" }} role={msg.bad ? "alert" : undefined}>{msg.text}</p>}
        {team.length > 0 && <><div className="tiny dim" style={{ margin: "0 0 6px" }}>Your team's</div><List>{team.map(row)}</List><div style={{ height: 14 }} /></>}
        <div className="tiny dim" style={{ margin: "0 0 6px" }}>From GTM Engineers · ask your AI to "use the static ads skill"</div>
        <List>{ours.map(row)}</List>
      </Section>

      {open && <Drawer onClose={() => setOpen(null)}>
        <div className="spread"><span className="row" style={{ gap: 8 }}><b>{open.title}</b>{open.from === "team" ? <Status tone="acc">Your team's · v{open.version}</Status> : <Status tone="mute">GTM Engineers</Status>}</span>
          <button className="btn ghost small" aria-label="Close" onClick={() => setOpen(null)}><Icon name="x" size={14} /></button></div>
        <span className="small dim">{open.description}</span>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn primary" onClick={() => copy(open)} title="Paste into Claude Code, Cursor or ChatGPT: it connects GTM Engineers and runs this skill">{copied ? "Copied" : "Copy setup prompt"}</button>
          {open.from === "team" && d.admin && <button className="btn ghost" onClick={async () => { if (await post({ action: "archive", slug: open.slug })) { setOpen(null); void load(); } }}>Remove</button>}
        </div>
        <b className="small">Steps</b>
        <div className="small" style={{ whiteSpace: "pre-wrap", margin: 0, padding: 14, borderRadius: 8, background: "var(--n50, rgba(127,127,127,.08))", lineHeight: 1.6 }}>{md === null ? "Loading…" : readable(md)}</div>
      </Drawer>}

      {adding && <Drawer onClose={() => setAdding(false)}>
        <div className="spread"><b>Add a team skill</b><button className="btn ghost small" aria-label="Close" onClick={() => setAdding(false)}><Icon name="x" size={14} /></button></div>
        <span className="small dim" title="The same format Claude Code uses: name and description between the --- lines, then the steps">A name, when to use it, then the steps. Everyone on the team, and every AI app signed in, gets it.</span>
        <textarea className="input" rows={16} value={draft} onChange={(e) => setDraft(e.target.value)} style={{ fontFamily: "var(--mono, ui-monospace, monospace)", fontSize: 12.5 }} aria-label="Skill" />
        {msg?.bad && <p className="small" role="alert" style={{ color: "var(--er)", margin: 0 }}>{msg.text}</p>}
        <div className="row" style={{ gap: 8 }}>
          <button className="btn primary" onClick={async () => { const j = await post({ action: "save", markdown: draft }); if (j) { setMsg({ text: `Saved “${j.slug}” · version ${j.version}` }); setAdding(false); setDraft(TEMPLATE); void load(); } }}>Save skill</button>
          <button className="btn ghost" onClick={() => setAdding(false)}>Cancel</button>
        </div>
      </Drawer>}
    </div>
  );
}
