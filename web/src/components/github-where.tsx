"use client";
// "Choose where pages go" for GitHub. One panel, on Connections › GitHub and in Search › Settings › Publishing.
// Copied from Vercel's "Import Git Repository": a search box over the repositories, each row with its name, private or
// public, when it was last updated and a Use button. Repositories come website-first (the one whose homepage or name is
// the company's domain, then ones that hold posts or pages); app code is marked Not a website and never picked for them.
// After a pick: a found card in plain words, Change folder, the branch under More, a green Saved tick, and Send a test
// page (a pull request with a short sample page, nothing else). Live only; the pickers read GitHub through our server.
import { useEffect, useMemo, useRef, useState } from "react";
import { act, useStore } from "@/lib/store";
import { saveMerger, sendTestPage, useGithubBranches, usePublishTarget, useRankedRepos, type RankedRepo } from "@/lib/publish-detect";
import type { GithubTarget } from "@/lib/types";
import { Icon } from "./icons";
import { OnePick } from "./multi-pick";

type Find = (x: { repo?: string; branch?: string; folder?: string }) => void;
const ago = (iso: string) => { const t = Date.parse(iso); if (!t) return ""; const d = Math.round((Date.now() - t) / 86_400_000); return d < 1 ? "today" : d === 1 ? "yesterday" : d < 45 ? `${d}d ago` : new Date(t).toLocaleDateString("en-US", { month: "short", year: "numeric" }); };
const at = (iso?: string) => { const t = Date.parse(iso ?? ""); if (!t) return ""; const d = new Date(t); return Date.now() - t < 86_400_000 ? d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }) : d.toLocaleDateString("en-US", { month: "short", day: "numeric" }); };
const REPO_RE = /^[\w.-]+\/[\w.-]+$/;
const asRepo = (t: string) => { const v = t.trim().replace(/^https?:\/\/github\.com\//i, "").replace(/\.git$/, "").replace(/\/$/, ""); return REPO_RE.test(v) ? v : null; };
const asFolder = (t: string) => { const v = t.trim().replace(/^\/+|\/+$/g, ""); return v && /^[\w./ -]+$/.test(v) && !/(^|\/)\.\.(\/|$)/.test(v) ? v : null; };
const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** The found card's line: "HTML site · 2 posts in resources/blog · new pages look like ‘…’". */
export function foundLine(d: GithubTarget): string {
  const where = d.folder || "the top folder";
  const posts = typeof d.posts === "number" ? (d.posts ? `${plural(d.posts, "post")} in ${where}` : `first post goes in ${where}`) : `posts in ${where}`;
  const kind = d.format === "html" ? "HTML site" : `${d.ext === "mdx" ? "MDX" : "Markdown"} blog`;
  return [kind, posts, d.newest ? `new pages look like ‘${d.newest}’` : ""].filter(Boolean).join(" · ");
}

/** The whole panel. `pt` is the page's own usePublishTarget when it has one (Settings); otherwise a quiet copy. */
export function GithubWhere({ pt }: { pt?: ReturnType<typeof usePublishTarget> }) {
  const own = usePublishTarget({ auto: false });
  const { busy, error, find: findKind } = pt ?? own;
  const s = useStore(); const pub = s.connections.publish;
  const d = pub?.detected?.kind === "github" ? pub.detected : undefined;
  const [choosing, setChoosing] = useState(false);
  const find: Find = (x) => { setChoosing(false); void findKind("github", x); };
  const picking = choosing || (!d?.repo && !busy);
  return (
    <div className="ghw col">
      <div className="ghw-label" title="The repository your website is built from. Each approved page is a pull request there; nothing goes live until it's merged.">Website code on GitHub</div>
      {busy === "github" ? <div className="ghw-card row small"><span className="spin" />Reading {d?.repo || "your repositories"}…</div>
        : picking ? <RepoList current={d?.repo} onUse={(repo) => find({ repo })} onCancel={d?.repo ? () => setChoosing(false) : undefined} />
        : d ? <Found d={d} find={find} onChange={() => setChoosing(true)} /> : null}
      {error && !busy && <span className="small" style={{ color: "var(--er)" }}>{error}</span>}
      <Approver />
    </div>
  );
}

/** Vercel's import list: search, then rows (name, private/public, updated, Use). */
function RepoList({ current, onUse, onCancel }: { current?: string; onUse: (repo: string) => void; onCancel?: () => void }) {
  const site = useStore().context?.site ?? "";
  const { repos, error, reload } = useRankedRepos(true, site);
  const [q, setQ] = useState(""); const [all, setAll] = useState(false);
  const shown = useMemo(() => {
    const t = q.trim().toLowerCase();
    return (repos ?? []).filter((r) => !t || r.full.toLowerCase().includes(t));
  }, [repos, q]);
  const typed = asRepo(q);
  const list = all || q ? shown : shown.slice(0, 8);
  return (
    <div className="ghw-list">
      <div className="ghw-search"><Icon name="search" size={14} /><input aria-label="Search repositories" placeholder="Search repositories" value={q} autoFocus={!!onCancel} onChange={(e) => setQ(e.target.value)} />
        {onCancel && <button className="linkbtn small" onClick={onCancel}>Cancel</button>}</div>
      {repos === null ? <div className="ghw-row small dim"><span className="spin" />Finding your website among your repositories…</div>
        : <ul>
          {list.map((r) => <RepoRow key={r.full} r={r} on={r.full === current} onUse={() => onUse(r.full)} />)}
          {!list.length && <li className="ghw-row small dim">{typed ? <>Not in the list. <button className="linkbtn" onClick={() => onUse(typed)}>Use {typed}</button></> : error || (q ? `No repositories match “${q.trim()}”` : "Your GitHub connection can't see any repositories")}</li>}
        </ul>}
      {repos && !q && shown.length > 8 && <button className="linkbtn small ghw-more" onClick={() => setAll(!all)}>{all ? "Show fewer" : `Show all ${shown.length}`}</button>}
      {repos && <div className="tiny dim ghw-foot">Missing one? Type owner/name in the search, or <button className="linkbtn" onClick={() => void reload()}>look again</button>.</div>}
    </div>
  );
}

function RepoRow({ r, on, onUse }: { r: RankedRepo; on: boolean; onUse: () => void }) {
  const [owner, name] = r.full.split("/");
  const notSite = r.look === "app";
  const tag = r.match === "domain" ? <span className="tag good" title={r.homepage ? `Its homepage is ${r.homepage}` : "Named after your website"}>Your website</span>
    : r.look === "html" ? <span className="tag acc" title="An HTML site with pages in folders">Website</span>
    : r.look === "markdown" ? <span className="tag acc" title="Has a blog: Markdown posts">Website · blog</span>
    : r.look === "site" ? <span className="tag mute" title="A site generator with no posts yet">Website · no posts yet</span>
    : notSite ? <span className="tag mute" title="No pages, no blog posts and no site generator: app code. You can still use it and type a folder.">Not a website</span> : null;
  return (
    <li className={`ghw-row${notSite ? " dimmed" : ""}`}>
      <span className="ghw-name"><b>{name}</b><span className="tiny dim">{owner}</span></span>
      <span className="tiny dim ghw-meta">{r.private ? <><Icon name="lock" size={11} />Private</> : "Public"}{r.pushed ? ` · ${ago(r.pushed)}` : ""}</span>
      <span className="ghw-tag">{tag}</span>
      <button className={`btn small${on ? "" : r.match === "domain" ? " primary" : notSite ? " ghost" : ""}`} disabled={on} onClick={onUse}>{on ? "In use" : "Use"}</button>
    </li>
  );
}

/** After a pick: what we found, in plain words. */
function Found({ d, find, onChange }: { d: GithubTarget; find: Find; onChange: () => void }) {
  const [folderOpen, setFolderOpen] = useState(!d.found && d.look !== "app");
  const br = useGithubBranches(d.repo || undefined);
  const [test, setTest] = useState<{ busy?: boolean; prUrl?: string; number?: number | null; error?: string }>({});
  useEffect(() => { setFolderOpen(!d.found && d.look !== "app"); }, [d.repo, d.found, d.look]);
  const opts = [
    ...d.alternatives.map((a) => ({ value: a.folder || "/", label: a.folder || "Top folder", hint: plural(a.count, d.format === "html" ? "page" : "post") })),
    ...(d.found && d.folder && !d.alternatives.some((a) => a.folder === d.folder) ? [{ value: d.folder, hint: "new" }] : []),
    ...(d.suggest && !d.alternatives.some((a) => a.folder === d.suggest) ? [{ value: d.suggest, hint: "new" }] : []),
  ];
  const line = d.found ? foundLine(d)
    : d.look === "app" ? "Not a website: no pages or blog posts in it. Pick your website's repository, or type a folder if posts should go here."
    : "No blog posts in it yet. Pick where new posts go.";
  const send = async () => { setTest({ busy: true }); setTest(await sendTestPage()); };
  return (
    <div className={`ghw-card col${d.found ? "" : " warn"}`}>
      <div className="spread">
        <span className="row" style={{ gap: 8, minWidth: 0 }}><b className="ghw-repo">{d.repo}</b></span>
        <button className="linkbtn small" onClick={onChange}>Change repository</button>
      </div>
      <div className="small">{line}</div>
      <div className="row small ghw-where">
        <span className="dim" title="The folder each new page goes in. Improved pages replace their own file.">Where new posts go</span>
        {d.found && <b>{d.folder || "Top folder"}</b>}
        {!folderOpen && <button className="linkbtn small" onClick={() => setFolderOpen(true)}>Change folder</button>}
      </div>
      {folderOpen && <div className="ghw-pick"><OnePick label="Where new posts go" placeholder="Pick or type a folder" value={d.found ? d.folder : ""} options={opts} free={asFolder} empty="Type a folder, like content/blog"
        onChange={(v) => { setFolderOpen(false); find({ repo: d.repo, branch: d.branch, folder: v === "/" ? "" : v }); }} /></div>}
      <details className="ghw-moreinfo"><summary className="tiny dim">More</summary>
        <div className="row small" style={{ gap: 8, marginTop: 6 }}>
          <span className="dim" title="Pull requests go into this branch">Branch</span>
          <div style={{ minWidth: 200 }}><OnePick label="Branch" placeholder="Loading branches…" value={d.branch} loading={!br}
            options={(br?.branches ?? [d.branch]).map((b) => ({ value: b, hint: b === br?.default ? "default" : undefined }))}
            onChange={(v) => find({ repo: d.repo, branch: v, ...(d.found ? { folder: d.folder } : {}) })} /></div>
        </div>
      </details>
      {d.found && <div className="spread ghw-foot">
        <span className="small ghw-saved" title="Saved for your whole team">{d.savedAt ? <><Icon name="check2" size={12} />Saved {at(d.savedAt)}</> : d.saved ? <><Icon name="check2" size={12} />Saved</> : <span className="dim">Not saved yet</span>}</span>
        <span className="row" style={{ gap: 8 }}>
          {test.prUrl ? <a className="small" href={test.prUrl} target="_blank" rel="noreferrer">Test pull request{test.number ? ` #${test.number}` : ""} is open ↗</a>
            : <button className="btn small" disabled={test.busy} title="Opens a pull request with a short sample page in your layout, so you see where pages go. No AI, no cost. Close it without merging." onClick={() => void send()}>{test.busy ? <><span className="spin" />Opening…</> : "Send a test page"}</button>}
        </span>
      </div>}
      {test.error && <span className="small" style={{ color: "var(--er)" }}>{test.error}</span>}
    </div>
  );
}

/** Who approves changes: we ask them to merge each pull request. Saved for the team. */
function Approver() {
  const pub = useStore().connections.publish;
  const [v, setV] = useState(pub?.merger ?? "");
  const [msg, setMsg] = useState(""); const editing = useRef(false); const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => { if (!editing.current) setV(pub?.merger ?? ""); }, [pub?.merger]);
  const keep = (x: string) => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => { void saveMerger(x.trim()).then((err) => { editing.current = false; setMsg(err || "Saved"); setTimeout(() => setMsg(""), 2500); }); }, 700);
  };
  return (
    <label className="fld" title="We ask them to merge each pull request; the page goes live when they do. Leave it empty if it's you.">
      <span>Who approves changes</span>
      <span className="row" style={{ gap: 8 }}>
        <input className="input" aria-label="Who approves changes" placeholder="dev@company.com (empty if it's you)" value={v}
          onChange={(e) => { editing.current = true; setV(e.target.value); if (pub) act.setPublish({ ...pub, merger: e.target.value }); keep(e.target.value); }} />
        {msg && <span className={`tiny${msg === "Saved" ? " ghw-saved" : " dim"}`}>{msg === "Saved" ? <><Icon name="check2" size={11} />Saved</> : msg}</span>}
      </span>
    </label>
  );
}
