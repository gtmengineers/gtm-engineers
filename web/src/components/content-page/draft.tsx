"use client";
import { ImageSlot } from "./image-slot";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { fmt, fmtDate, Modal, Ring, soFar, Tip } from "@/components/shell";
import { act, checkingTop, helpers, useStore } from "@/lib/store";
import { SearchCost } from "@/components/search-cost";
import { demoFacts, demoSitePages, questionVolume } from "@/lib/demo-lazy";
import { pageKind } from "@/lib/search-kit";
import { liveScore } from "@/lib/score";
import { isLive } from "@/lib/mode";
import { useSharedPublish } from "@/lib/publish-detect";
import { detectAi } from "@/lib/humanize";
import { BlockBody } from "@/components/blocks";
import { Icon } from "@/components/icons";
import { Status } from "@/components/ui";
import type { Note, Page } from "@/lib/types";
import { UsedFacts } from "@/components/used-facts";
import { CompetitorsModal, HumanizeModal, OptimizeModal, proposals, VersionsModal } from "./draft-modals";
import { Check, Sentence, SourceChip, Thread } from "./draft-parts";
import { AskStatus, AskTeammate } from "./reviews";
import { useMyEmail } from "@/components/first-name";
import { NO_TEXT, leftoverLine, leftovers } from "@/lib/article";
import { mustFix as mustFixCount, namedCompetitors } from "@/lib/page-review";
import { previewPublish } from "@/lib/store/publish";
import { pagePath } from "@/lib/store/page-kit";
import type { Tab } from "./tabs";
import type { ReactNode } from "react";
import { RiAddLine, RiArrowRightSLine, RiChat3Line, RiCloseLine, RiDeleteBinLine, RiHeading, RiImageLine, RiLayoutRightLine, RiListUnordered, RiText } from "@remixicon/react";

// ---------------------------------------------------------------------------------------------------------- Draft
// Content Editor: a top bar (title, status, Edit/Comment, Request changes, Approve), the page
// in the middle, and on the right one score card ("what would raise it") over four tabs: Guidelines, Checks, Comments, History.
type PTab = "guide" | "topics" | "facts" | "brief" | "checks" | "comments" | "history" | "home" | "seo";
/**: exactly what goes onto their site, read from their repository before anything is sent. */
function WhatGetsAdded({ p }: { p: Page }) {
  const s0 = useStore();
  const [pv, setPv] = useState<Awaited<ReturnType<typeof previewPublish>> | "loading">("loading");
  useEffect(() => { let on = true; void previewPublish(p).then((x) => { if (on) setPv(x); }); return () => { on = false; }; }, [p.id]); // eslint-disable-line react-hooks/exhaustive-deps
  // Not on GitHub (or the demo): still say plainly where it goes and that nothing is replaced.
  if (pv === null) return <div>✓ {p.action === "improve" && p.url ? <>Replaces your article at <b>{p.url}</b> once you confirm below</> : <>A new page on your site{s0.context?.site ? <>, for example <b>{s0.context.site.replace(/^https?:\/\//, "").replace(/\/$/, "")}{pagePath(p, s0.connections)}</b></> : null}. Nothing already on your site is replaced.</>}</div>;
  if (pv === "loading") return <div className="dim"><span className="spin" /> Checking what goes onto your site…</div>;
  if ("error" in pv) return <div style={{ color: "var(--bad)" }}>{pv.error}</div>;
  const extra = pv.changes.filter((c) => c !== pv.path);
  return <div className="col" style={{ gap: 2 }}>
    <div>✓ {p.action === "improve" ? "Replaces" : "Adds"} <code>{pv.path}</code>{pv.liveUrl ? <> · live at <b>{pv.liveUrl}</b> once you merge</> : null}</div>
    {extra.length > 0 && <div className="dim" style={{ paddingLeft: 16 }}>Also adds its line to {extra.join(", ")}. Nothing already there is changed or removed.</div>}
    {!extra.length && p.action !== "improve" && <div className="dim" style={{ paddingLeft: 16 }}>Nothing else on your site changes.</div>}
  </div>;
}

/** `compact` (the agent frame): what's left to fix is a short chip that opens Checks, so the top bar fits a
 *  panel. Off by default: the Content screen is unchanged. */
export function Draft({ p, full = false, onTab, nav, compact = false, banner }: { p: Page; full?: boolean; onTab?: (t: Tab) => void; nav?: { i: number; n: number; prev?: string; next?: string }; compact?: boolean; /** Ghost view, read only: the next step (publish, merge, live) under the top bar. */ banner?: ReactNode }) {
  const s = useStore(); const me = useMyEmail() || undefined;
  const [pop, setPop] = useState<{ blockId: string; quote?: string; x: number; y: number } | null>(null);
  const [text, setText] = useState("");
  const [general, setGeneral] = useState("");
  const [mode, setMode] = useState<"comment" | "edit">("edit");  // edit by default, comment second
  const [live, setLive] = useState<Record<string, string>>({});
  const [focus, setFocus] = useState<string | null>(null);
  const [active, setActive] = useState<string | null>(null);
  const [showChanges, setShowChanges] = useState(true);
  const [confirm, setConfirm] = useState(false);
  const [showResolved, setShowResolved] = useState(false);
  const [hl, setHl] = useState<string | null>(null);
  const [modal, setModal] = useState<null | "optimize" | "versions" | "competitors" | "share" | "humanize" | "assign" | "angle">(null);
  // Opens on Checks when anything must be fixed, blanks and a too-short draft included.
  const required0 = mustFixCount(p, s.competitors.map((c) => c.domain)).total;
  useSharedPublish(); // the team's saved place to publish, so Approve says where it goes
  const [pv, setPv] = useState<PTab>(required0 ? "checks" : "guide");
  // Phone (compact): the guidelines are a bottom sheet, closed to one bar so the article gets the screen.
  const [sheet, setSheet] = useState(false);
  const [menu, setMenu] = useState(false);
  const [seoOpen, setSeoOpen] = useState(false);
  const seoRef = useRef<HTMLDivElement>(null);
  const [pvPicked, setPvPicked] = useState(false);
  // Ghost-style editor (the agent frame's full view): the settings sidebar opens by itself only when
  // something must be fixed; a floating toolbar on selected text; a "+" card menu on the line you're in; an outline popover.
  // Phones: closed until asked (the article first); wide screens: open on Checks when something must be fixed.
  const [side, setSide] = useState(() => required0 > 0 && !banner && (typeof window === "undefined" || window.innerWidth >= 1024));
  const [bar, setBar] = useState<{ blockId: string; quote: string; x: number; y: number } | null>(null);
  const [cards, setCards] = useState(false);
  const [toc, setToc] = useState(false);
  useEffect(() => { setCards(false); }, [focus]);
  // The floating toolbar closes on a click elsewhere or Escape.
  useEffect(() => { if (!bar) return; const f = (e: MouseEvent) => { if (!(e.target as HTMLElement).closest?.(".gh-bar")) setBar(null); }; const k = (e: KeyboardEvent) => { if (e.key === "Escape") setBar(null); };
    addEventListener("mousedown", f); addEventListener("keydown", k); return () => { removeEventListener("mousedown", f); removeEventListener("keydown", k); }; }, [bar]);
  useEffect(() => { if (required0 && !pvPicked) setPv("checks"); }, [required0, pvPicked]);
  // Opening a dialog closes the ⋯ menu behind it; Escape closes it too.
  useEffect(() => { if (modal) setMenu(false); }, [modal]);
  useEffect(() => { if (!menu) return; const k = (e: KeyboardEvent) => { if (e.key === "Escape") setMenu(false); }; addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, [menu]);
  const [tq, setTq] = useState(""); const [tf, setTf] = useState<"all" | "missing" | "low" | "ok" | "high">("all");
  // The outline follows your place in the draft: the section whose heading was last scrolled past.
  const [atSec, setAtSec] = useState<string | null>(null);
  useEffect(() => {
    if (!full) return; const doc = document.querySelector(".cedoc"); if (!doc) return;
    const on = () => { const hs = [...document.querySelectorAll<HTMLElement>("article.paper h2[id^='b-']")]; const top = doc.getBoundingClientRect().top + 80;
      const cur = hs.filter((h) => h.getBoundingClientRect().top <= top).pop() ?? hs[0]; setAtSec(cur ? cur.id.slice(2) : null); };
    on(); doc.addEventListener("scroll", on, { passive: true }); return () => doc.removeEventListener("scroll", on);
  }, [full, p.versions.length]);
  if (!p.versions.length) {
    return <div className="card col" style={{ gap: 8 }}><h2 style={{ margin: 0 }}>No draft yet</h2><div className="sub">{p.state === "writing" ? `Your AI is writing it from the brief${soFar(p.t)}. Usually a few minutes.` : p.state === "waiting_claude" ? "Connect your AI and it writes the draft from the brief." : "The draft is written after the brief is done."}</div></div>;
  }
  const v = helpers.current(p);
  const review = p.state === "review";
  const busy = p.state === "changes";
  const editing = review && mode === "edit";
  const blocks = v.blocks.map((b) => (live[b.id] !== undefined ? { ...b, text: live[b.id]! } : b));
  const kind = pageKind(p.keyword, p.action, p.url);
  // Live: no demo facts or benchmark; the score is measured against the real top pages only.
  const facts = isLive() ? [] : demoFacts(p.keyword, kind);
  const L = liveScore(p, blocks, facts, p.basisTop ?? 5, isLive() ? undefined : demoSitePages().find((x) => x.keyword === p.keyword)?.topAvg);
  const checks = p.flags.filter((f) => f.state === "open").sort((a, b) => (a.level === "red" ? 0 : 1) - (b.level === "red" ? 0 : 1));
  const reds = checks.filter((f) => f.level === "red");
  // blanks ("[NEED: …]") and leftover filler ("New heading") can't go out. They count as required, ahead of
  // every check, and Approve says how many are left.
  // A blank that already has its own required check is listed once (lib/page-review mustFix).
  const left = leftovers(blocks).filter((l) => l.text === NO_TEXT || !p.flags.some((f) => f.level === "red" && f.state === "open" && f.blockId === l.blockId));
  // Same count as the chat and Work (lib/page-review mustFix): required checks plus leftovers in the current text.
  // Naming a competitor needs the customer's yes (product rule): one more thing to fix until they say so.
  const named = namedCompetitors(p, s.competitors.map((c) => c.domain));
  const required = reds.length + (review || busy ? left.length : 0) + (named.length ? 1 : 0);
  const checkNo = new Map(checks.map((f, i) => [f.id, i + 1]));
  const comments = p.notes;
  const unsent = comments.filter((n) => n.status === "draft");
  const open = comments.filter((n) => !["ok", "draft"].includes(n.status));
  const resolved = comments.filter((n) => n.status === "ok");
  const byBlock = new Map<string, { flags: typeof checks; notes: Note[] }>();
  checks.forEach((f) => { const e = byBlock.get(f.blockId) ?? { flags: [], notes: [] }; e.flags.push(f); byBlock.set(f.blockId, e); });
  comments.filter((n) => n.blockId && n.status === "draft").forEach((n) => { const e = byBlock.get(n.blockId!) ?? { flags: [], notes: [] }; e.notes.push(n); byBlock.set(n.blockId!, e); });
  const addComment = () => { if (!pop || !text.trim()) return; act.addNote(p.id, text, pop.blockId, pop.quote); setText(""); setPop(null); };
  // Never "a pull request on undefined": with no place picked yet (live: nothing found or saved), say so.
  const pub = s.connections.publish;
  const noPlace = (pub?.kind === "github" && (!pub.repo || (isLive() && !pub.detected?.found))) || (pub?.kind === "webflow" && (isLive() ? !pub.detected?.found : !pub.site)) || (pub?.kind === "wordpress" && !pub.wpSite);
  // Say what's missing: no repository yet, or a repository where we found no blog folder (they pick or type one).
  const missing = pub?.kind === "wordpress" ? "connect your WordPress site." : pub?.kind === "webflow" ? "pick the Webflow site and collection your pages go to." : !pub?.repo && !(pub?.detected?.kind === "github" && pub.detected.repo) ? "pick the GitHub repository your pages go to." : `we didn't find a blog folder in ${pub?.repo || (pub?.detected?.kind === "github" ? pub.detected.repo : "your repository")}. Pick the folder your pages go to.`;
  const target = noPlace ? <>Pick where to publish first, in <Link className="lnk" href="/search/settings?tab=publish">Search › Settings</Link></> : pub?.kind === "github" ? `We open a pull request on ${pub.repo}${pub.folder ? ` (${pub.folder}${pub.branch && pub.branch !== "main" ? `, ${pub.branch}` : ""})` : ""}. It goes live when it's merged.` : pub?.kind === "webflow" ? `We publish it live to ${pub.collection || "Blog"} on ${pub.site} (Webflow).` : pub?.kind === "wordpress" ? `We save it as a draft post on ${(pub.wpSite ?? "").replace(/^https?:\/\//, "").replace(/\/$/, "")}. You publish it in WordPress.` : "Next, we open a pull request on your site's GitHub (connect it once), or you download it.";
  const blockReason = named.length && !left.length && !reds.length ? `Say yes to naming ${named.join(" and ")} in this page first` : left.length ? `${left.length} to fix before approving: ${leftoverLine(left[0]!)}${left.length > 1 ? ` (+${left.length - 1} more)` : ""}` : required ? `Resolve “${reds[0]!.kind}” first${required > 1 ? ` (+${required - 1} more required)` : ""}` : unsent.length ? `Send or delete your ${unsent.length} unsent comment${unsent.length > 1 ? "s" : ""} first` : busy ? "Your AI is still working on your comments" : "";
  const props = L ? proposals(p, blocks, L) : [];
  const commit = (id: string) => { if (live[id] !== undefined) { act.editBlock(p.id, id, live[id]!); setLive((x) => { const y = { ...x }; delete y[id]; return y; }); } };
  const jump = (id: string) => document.getElementById(`b-${id}`)?.scrollIntoView({ block: "center", behavior: "smooth" });
  const asked = (q: string) => blocks.some((b) => b.text.toLowerCase().includes(q.toLowerCase().replace(/\?$/, ""))) || comments.some((n) => n.text.includes(q));
  const questions = p.research?.questions ?? [];
  // (owner: the writer is "still very basic", like Ahrefs): the topics the top pages cover, how well this draft
  // covers each (a section of its own, mentioned, or missing), and one click to ask your AI to cover it.
  const STOP = new Set(["the", "and", "for", "with", "your", "you", "how", "what", "why", "are", "can", "does", "into", "from", "that", "this", "when", "a", "an", "to", "of", "in", "on", "is", "it", "or", "do", "vs"]);
  const words = (t: string) => t.toLowerCase().replace(/[^a-z0-9 ]/g, " ").split(/\s+/).filter((w) => w.length > 2 && !STOP.has(w));
  const h2s = blocks.filter((b) => b.kind === "h2"); const body = blocks.filter((b) => b.kind !== "h2" && b.kind !== "h1").map((b) => b.text.toLowerCase()).join(" ");
  const topics = (p.research?.headings ?? []).slice(0, 10).map((x) => {
    const w = words(x.h); const lead = x.h.trim().split(/\s+/)[0]!.toLowerCase();
    // "What it is", "Why it matters": no words of their own, so a section asking the same question counts.
    const inH = h2s.some((h) => { const hw = words(h.text); return w.length ? w.filter((y) => hw.includes(y)).length >= Math.max(1, Math.ceil(w.length * 0.6)) : h.text.trim().toLowerCase().startsWith(lead); });
    const hit = w.length ? w.filter((y) => body.includes(y)).length / w.length : 0;
    const state = inH ? "section" : hit >= 0.6 ? "mentioned" : "missing";
    return { h: x.h, share: x.share, state, score: state === "section" ? 100 : state === "mentioned" ? 60 : Math.round(hit * 40) };
  });
  const readN = (p.research?.serp ?? []).filter((x) => x.readable && !x.excluded).length || 1;
  const topicScore = topics.length ? Math.round(topics.reduce((n, t) => n + t.score, 0) / topics.length) : 0;
  // The outline rail: each section with its words, thin ones marked.
  const sections = blocks.reduce<{ id: string; text: string; words: number }[]>((acc, b) => { if (b.kind === "h2") acc.push({ id: b.id, text: b.text, words: 0 }); else if (acc.length && b.kind !== "h1") acc[acc.length - 1]!.words += b.text.split(/\s+/).filter(Boolean).length; return acc; }, []);
  // Add: after the paragraph you're in; else at the end of the section you're reading; else at the end.
  const addBlock = (k: "h2" | "p" | "list" | "image", t: string) => {
    let after = focus;
    if (!after) { const all = v.blocks; const at = atSec ? all.findIndex((b) => b.id === atSec) : -1;
      let i = at >= 0 ? at : all.length - 1; if (at >= 0) while (i + 1 < all.length && all[i + 1]!.kind !== "h2") i++; after = all[i]?.id ?? null; }
    if (!after) return;
    const before = new Set(v.blocks.map((b) => b.id)); act.insertBlock(p.id, after, k, t);
    setTimeout(() => { const nb = helpers.current(p).blocks.find((b) => !before.has(b.id)) ?? [...document.querySelectorAll("article.paper [id^='b-']")].map((e) => ({ id: e.id.slice(2) })).find((b) => !before.has(b.id));
      if (!nb) return; setFocus(nb.id); const el = document.getElementById(`b-${nb.id}`); el?.scrollIntoView({ block: "center", behavior: "smooth" });
      const ed = el?.querySelector<HTMLElement>("[contenteditable]"); if (ed) { ed.focus(); const r = document.createRange(); r.selectNodeContents(ed); const sel = getSelection(); sel?.removeAllRanges(); sel?.addRange(r); } }, 150);
  };
  const avgSec = sections.length ? sections.reduce((n, x) => n + x.words, 0) / sections.length : 0;
  const changedN = v.blocks.filter((b) => b.changed).length;
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;

  // The score: aim for 70+, or a little above the top pages' average.
  const aim = L ? Math.max(70, Math.ceil((L.topAvg + 2) / 5) * 5) : 70;
  // What would raise it: the biggest gaps first, one line each, from the same numbers the score is made of.
  const fixes: { text: string; tab: PTab; run?: () => void }[] = [];
  if (L) {
    const termGap = L.terms.filter((t) => t.state === "missing" || t.state === "low").length;
    const factGap = L.facts.filter((f) => !f.covered).length;
    const secGap = L.ranges.headings[0] - L.headings;
    const imgGap = L.ranges.images[0] - L.images;
    const q = questions.find((x) => !asked(x));
    const meta = p.outline?.meta.length ?? 0;
    if (termGap) fixes.push({ text: `Add ${plural(termGap, "key term")}`, tab: "guide" });
    if (factGap) fixes.push({ text: `Cover ${plural(factGap, "fact")} AI answers mention`, tab: "facts" });
    if (!L.upfront) fixes.push({ text: "Answer the search in the first paragraph", tab: "guide" });
    if (secGap > 0) fixes.push({ text: `Add ${plural(secGap, "section")}`, tab: "guide" });
    if (q) fixes.push({ text: `Answer “${q.replace(/\?$/, "")}”`, tab: "guide" });
    if (!L.keywordInTitle) fixes.push({ text: `Put “${p.keyword}” in the title`, tab: "guide" });
    if (meta && (meta < 120 || meta > 160)) fixes.push({ text: `Description to 120–160 characters (now ${meta})`, tab: "guide" });
    // this fix adds the image slots (one per section without one, after its first paragraph), each with Upload / Make one.
    if (imgGap > 0) fixes.push({ text: `Add ${plural(imgGap, "image")}`, tab: "guide", run: () => {
      const bl = v.blocks; const spots: { after: string; head: string }[] = [];
      bl.forEach((b, i) => { if (b.kind !== "h2" || /^faq|frequently/i.test(b.text)) return; let e = i + 1; while (e < bl.length && bl[e]!.kind !== "h2") e++; const sec = bl.slice(i + 1, e);
        if (sec.some((x) => x.kind === "image")) return; const first = sec.find((x) => x.kind === "p"); if (first) spots.push({ after: first.id, head: b.text }); });
      spots.slice(0, imgGap).forEach((x) => act.insertBlock(p.id, x.after, "image", `${x.head}: a picture that explains this section`));
      setTimeout(() => document.querySelector(".imgslot")?.scrollIntoView({ block: "center", behavior: "smooth" }), 200);
    } });
  }
  const ai = detectAi(v.blocks);
  const statusEl = busy ? <Status tone="acc">Your AI is revising</Status>
    : !review ? <Status tone="good">{p.state === "published" ? "Published" : "Approved"}</Status>
    : required ? <Status tone="warn">Needs your review</Status>
    : unsent.length ? <Status tone="acc">{plural(unsent.length, "comment")} to send</Status>
    : open.length ? <Status tone="acc">Your AI replied</Status>
    : L && L.total < aim ? <Status tone="mute">Below target · {L.total} of {aim}</Status>
    : <Status tone="good">Ready to approve</Status>;
  const titleLen = p.outline?.title.length ?? 0; const metaLen = p.outline?.meta.length ?? 0;
  const lenNote = (n: number, lo: number, hi: number) => (n > hi ? "too long" : n < lo ? "too short" : "");

  const scoreCard = L && (
    <div className="cs">
      <div className="cs-head">
        <Ring score={L.total} size={64} />
        <div className="grow">
          <div className="spread"><b><Tip text="0–100, this draft against the top pages you chose. Updates as you edit.">Content Score</Tip></b><span className={`tag ${L.total >= aim ? "good" : "mute"}`}><Tip text={`Top pages: average ${L.topAvg}, best ${L.topHigh}. Yours: ${L.total}.`}>Target {aim}+</Tip></span></div>
          {([["SEO", L.seo, "Terms, structure, keyword in title and headings, description"], ["AI search", L.ai, L.ai === null ? "Not scored: the research found no facts to check, so it's left out of the Content Score" : "Facts the top pages and AI answers state, and whether the first paragraph answers the search"]] as const).map(([k, val, tip]) => (
            <div key={k} className="cs-bar" title={tip}><span>{k}</span><div className="cs-track">{val !== null && <i className={val >= 70 ? "ok" : val >= 50 ? "wn" : "er"} style={{ width: `${val}%` }} />}</div><b className={val === null ? "tiny dim" : undefined}>{val ?? "not scored"}</b></div>
          ))}
        </div>
      </div>
      {!review && !busy ? null : fixes.length > 0 ? <div className="cs-next">
        <span className="cs-label">Next:</span>
        <button className="cs-fix" title={fixes.length > 1 ? `Then: ${fixes.slice(1, 4).map((f) => f.text).join(" · ")}` : undefined} onClick={() => (fixes[0]!.run ? fixes[0]!.run() : setPv(fixes[0]!.tab))}><span className="grow">{fixes[0]!.text}</span>{fixes.length > 1 && <span className="tiny dim">· {fixes.length - 1} more</span>}</button>
        {review && props.length > 0 && <button className="btn small" title="Your AI suggests additions you accept one by one; saved as a new version" onClick={() => setModal("optimize")}><Icon name="sparkles" size={13} />Fix with your AI</button>}
      </div> : <div className="cs-next"><span className="cs-label">Next</span><span className="small">Nothing left to raise · approve when it reads right</span></div>}
    </div>
  );

  // No research yet (your own article): one line on what the score needs, and the priced button that gets it.
  const top10 = !L && !p.research && <div className="cs">
    <div className="cs-head"><div className="grow col" style={{ gap: 6 }}>
      <b><Tip text="0–100, this page against the top pages for its keyword. Updates as you edit.">Content Score</Tip></b>
      <span className="small dim">{checkingTop(s, p) ? <><span className="spin" /> Reading the top 10 for “{p.keyword}”…</> : `Needs the top 10 for “${p.keyword}” to set targets and terms.`}</span>
      {!checkingTop(s, p) && <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => act.checkTop(p.id)}>Check it against the top 10<SearchCost /></button>}
    </div></div>
  </div>;

  const structure = L ? ([["Words", L.words, L.ranges.words], ["Sections", L.headings, L.ranges.headings], ["Paragraphs", L.paragraphs, L.ranges.paragraphs], ["Images", L.images, L.ranges.images]] as const) : [];
  const farNote = (k: string, val: number, rg: readonly [number, number]) => {
    if (val >= rg[0] * 0.6 && val <= rg[1] * 1.5) return null;
    if (val > rg[1]) return "Above the top pages";
    if (k === "Words") return "Demo drafts are short · not scored";
    if (k === "Sections") return `Add ${rg[0] - val} · comment where, or Edit → + Heading`;
    if (k === "Images") return `Add ${rg[0] - val} · Edit → + Image`;
    return `Add ${rg[0] - val} · comment where, or Edit → + Paragraph`;
  };

  const guide = L && <div className="ctab">
    <div className="ctab-h"><b>Content structure</b><span className="tiny dim">vs the top pages</span></div>
    <div className="cg-struct">
      {structure.map(([k, val, rg]) => { const ok = val >= rg[0] && val <= rg[1]; const dir = val < rg[0] ? "↑" : val > rg[1] ? "↓" : ""; const note = farNote(k, val, rg); return (
        <div key={k} className={`cg-cell ${ok ? "ok" : "wn"}`} title={note ?? (ok ? "In range" : dir === "↑" ? "Add more" : "Fewer than this")}>
          <span className="tiny dim">{k.toUpperCase()}</span>
          <span className="cg-val">{fmt(val)}{dir && <i>{dir}</i>}</span>
          <span className="tiny dim">{fmt(rg[0])}–{fmt(rg[1])}</span>
        </div>); })}
    </div>
    <div className="ctab-h"><b><Tip text="Words and phrases the top pages use. Click one to highlight it in the page.">Terms</Tip></b><span className="tiny dim">{L.terms.filter((t) => t.state === "ok").length}/{L.terms.length} in range</span></div>
    <div className="row" style={{ flexWrap: "nowrap", gap: 8 }}><input aria-label="Search terms" className="input small grow" placeholder="Search terms" value={tq} onChange={(e) => setTq(e.target.value)} />
      <select className="input small" aria-label="Which terms" style={{ width: "auto" }} value={tf === "all" ? "all" : "fix"} onChange={(e) => setTf(e.target.value === "all" ? "all" : "missing")} title="Show every term, or only the ones to add"><option value="all">All terms</option><option value="fix">To add</option></select></div>
    <div className="termkey tiny dim"><span><i className="missing" />To add</span><span><i className="ok" />In range</span><span><i className="high" />Too often</span></div>
    <div className="termlist">{L.terms.filter((t) => (tf === "all" || t.state === "missing" || t.state === "low") && (!tq || t.term.includes(tq.toLowerCase()))).sort((a, b) => ["missing", "low", "high", "ok"].indexOf(a.state) - ["missing", "low", "high", "ok"].indexOf(b.state)).map((t) => { const inH = blocks.some((b) => (b.kind === "h2" || b.kind === "h1") && b.text.toLowerCase().includes(t.term)); return <button key={t.term} className={`trow ${t.state}${hl === t.term ? " hl" : ""}`} title={`${t.count} in the page · aim for ${t.min === t.max ? t.min : `${t.min}–${t.max}`}${t.state === "high" ? ` · used too often, cut ${t.count - t.max}` : t.state === "missing" ? " · not used yet" : t.state === "low" ? ` · add ${t.min - t.count} more` : ""}${inH ? " · used in a heading" : ""} · click to ${hl === t.term ? "clear the" : ""} highlight`} onClick={() => setHl(hl === t.term ? null : t.term)}><i /><span className="grow">{t.term}{inH && <b className="termh">H</b>}</span><span className="trc">{t.count} / {t.min === t.max ? t.min : `${t.min}–${t.max}`}</span></button>; })}</div>
    {hl && <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => setHl(null)}>Clear highlight</button>}

  </div>;

  const topicsTab = <div className="ctab">
    <div className="ctab-h"><b><Tip text="What the top pages cover, from their headings. A section of its own covers a topic best.">Topics</Tip></b><span className="tiny dim">{topics.filter((t) => t.state !== "missing").length}/{topics.length} covered · {topicScore}</span></div>
    {!topics.length ? <div className="tiny dim">Topics show once the top pages are read.</div> : topics.sort((a, b) => a.score - b.score).map((t) => (
      <div key={t.h} className="trow2">
        <div className="grow col" style={{ gap: 4, minWidth: 0 }}><span className="row" style={{ gap: 8 }}><span className="small grow">{t.h}</span><span className="tiny dim">{t.share}/{readN} top pages</span></span>
          <span className="covbar"><i className={t.score >= 100 ? "ok" : t.score >= 60 ? "wn" : "er"} style={{ width: `${Math.max(4, t.score)}%` }} /></span>
          <span className="row" style={{ gap: 8 }}><span className="tiny dim grow">{t.state === "section" ? "Its own section" : t.state === "mentioned" ? "Mentioned, no section of its own" : "Not covered yet"}</span>
            {review && t.state !== "section" && <button className="linkbtn tiny" title="Adds a comment for your AI; Request changes sends it" onClick={() => act.addNote(p.id, t.state === "missing" ? `Add a section on: ${t.h}` : `Give “${t.h}” its own section (it's only mentioned now)`)}>Ask your AI to cover it</button>}</span></div>
      </div>))}
  </div>;

  const factsTab = L && <div className="ctab">
    <div className="ctab-h"><b><Tip text="What the top pages and AI answers state about this topic. Covering them helps AI assistants quote you.">Facts</Tip></b><span className="tiny dim">{L.facts.filter((f) => f.covered).length}/{L.facts.length} covered</span></div>
    {L.facts.map((f) => <div key={f.id} className="frow"><span className={`fdot ${f.covered ? "ok" : ""}`}>{f.covered ? "✓" : ""}</span><div className="grow small" title={f.source}>{f.text}</div></div>)}
  </div>;

  const r0 = p.research; const heads = blocks.filter((b) => b.kind === "h2");
  const briefTab = <div className="ctab">
    {p.outline?.angle && <><div className="ctab-h"><b>Angle</b></div><div className="small">{p.outline.angle}</div></>}
    {p.instructions && <><div className="ctab-h"><b>Your notes for your AI</b></div><div className="small">{p.instructions}</div></>}
    {heads.length > 0 && <><div className="ctab-h"><b>Outline</b><span className="tiny dim">{heads.length} sections · click to jump</span></div>
      {heads.map((h) => <button key={h.id} className="cline linkrow" onClick={() => jump(h.id)}><span className="tiny dim">H2</span><span className="grow small">{h.text}</span></button>)}</>}
    {questions.length > 0 && <><div className="ctab-h"><b>Questions</b><span className="tiny dim">searches/mo</span></div>
      {questions.map((q) => { const c = asked(q); return <div key={q} className="frow"><span className={`fdot ${c ? "ok" : ""}`}>{c ? "✓" : ""}</span><div className="grow small">{q}</div><span className="tiny dim fcol-n">{isLive() ? "–" : questionVolume(q)}</span><span className="fcol-a">{!c && review && <button className="btn ghost small" title="Adds a comment; Request changes sends it" onClick={() => act.addNote(p.id, `Answer this question in the FAQ: ${q}`)}>Ask your AI</button>}</span></div>; })}</>}
    {r0 && <><div className="ctab-h"><b>Top pages</b><span className="tiny dim">words</span></div>
      {r0.serp.filter((x) => !x.excluded).slice(0, 5).map((x) => <div key={x.url} className="frow"><span className="tiny dim" style={{ width: 18 }}>#{x.pos}</span><div className="grow small" style={{ minWidth: 0 }}><div style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{x.title}</div><div className="tiny dim">{x.url.replace(/^https?:\/\//, "").split("/")[0]}</div></div><span className="tiny">{x.readable ? fmt(x.words) : "–"}</span></div>)}</>}
    <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => onTab?.("brief")}>Open the full brief</button>
  </div>;

  const linksOut = p.outline?.linksOut ?? [];
  const fits = (anchor: string) => blocks.some((b) => !b.text.startsWith("Related: ") && b.text.toLowerCase().includes(anchor.toLowerCase()));
  const checksTab = <div className="ctab">
    {required > 0 && <div className="ctab-h"><b>Required</b><span className="tiny dim">before you approve</span></div>}
    {reds.map((f) => <Check key={f.id} p={p} f={f} n={checkNo.get(f.id)!} />)}
    {/* Blanks, leftover filler and a too-short draft count in "N to fix", so each is listed here with where it is. */}
    {review && left.map((l, i) => (
      <div key={`${l.blockId}-${i}`} className="card cleft">
        <div className="row" style={{ gap: 8 }}><span className="tag bad">Required</span><b className="small">{l.kind === "blank" ? "Fill in a blank" : l.kind === "filler" ? "Leftover text" : l.text === NO_TEXT ? "No text yet" : /sections? to write$/.test(l.text) ? "Sections still to write" : `Empty ${l.text}`}</b></div>
        <div className="small" style={{ marginTop: 4 }}>{leftoverLine(l)}</div>
        <button className="btn small" style={{ marginTop: 8 }} onClick={() => { if (mode !== "edit") setMode("edit"); jump(l.blockId); }}>{l.text === NO_TEXT ? "Add more" : "Show me"}</button>
      </div>
    ))}
    {named.length > 0 && (
      <div className="card cleft">
        <div className="row" style={{ gap: 8 }}><span className="tag bad">Required</span><b className="small">Names a competitor ({named.join(", ")})</b></div>
        <div className="small" style={{ marginTop: 4 }}>Naming a competitor in published copy needs your yes. Publishing waits until you say so.</div>
        <button className="btn small" style={{ marginTop: 8 }} onClick={() => act.okCompetitors(p.id, named)}>Yes, OK to name {named.join(" and ")}</button>
      </div>
    )}
    {checks.length > required - (review ? left.length : 0) - (named.length ? 1 : 0) && <div className="ctab-h"><b>Suggested</b></div>}
    {checks.filter((f) => f.level !== "red").map((f) => <Check key={f.id} p={p} f={f} n={checkNo.get(f.id)!} />)}
    {checks.length === 0 && !(review && left.length) && (p.imported && p.versions.length === 1 ? <div className="tiny dim">Your own text: the fact and source checks run on drafts your AI writes.</div>
      : <div className="cline"><span className="fdot ok">✓</span><span className="grow small">Facts and sources pass</span></div>)}
    {p.flags.some((f) => f.auto) && <details className="small"><summary style={{ cursor: "pointer" }}>Your AI fixed {p.flags.filter((f) => f.auto).length} before you saw it</summary>{p.flags.filter((f) => f.auto).map((f) => <div key={f.id} className="thread" style={{ marginTop: 8 }}><b>{f.kind}</b><span className="dim" style={{ textDecoration: "line-through" }}>{f.was}</span><span>{f.fix}</span></div>)}</details>}
    <div className="ctab-h"><b><Tip text="How human the draft reads: stock AI words and openers, “not just … but”, filler link words, very long sentences, the same sentence said twice.">AI detector</Tip></b><span className={`tag ${ai.human >= 80 ? "good" : "warn"}`}>{ai.human}% human</span></div>
    {review && ai.flagged.length > 0 ? <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => setModal("humanize")}>Humanize {plural(ai.flagged.length, "sentence")}</button> : !ai.repeated.length ? <div className="tiny dim">Nothing to fix</div> : null}
    {ai.repeated.length > 0 && <><div className="tiny" style={{ color: "var(--warn)" }}>{plural(ai.repeated.length, "sentence")} said twice</div>
      {ai.repeated.slice(0, 5).map((x, i) => <button key={i} className="btn ghost small" style={{ whiteSpace: "normal", textAlign: "left" }} onClick={() => jump(x.blockId)}>“{x.sentence.slice(0, 80)}{x.sentence.length > 80 ? "…" : ""}”</button>)}</>}
    {L && <><div className="ctab-h"><b><Tip text="Flesch reading ease: higher is easier. Most marketing pages aim for 60+.">Readability</Tip></b><span className={`tag ${L.reading.ease >= 60 ? "good" : L.reading.ease >= 40 ? "warn" : "bad"}`}>{L.reading.ease} · {L.reading.label}</span></div>
      <div className="tiny dim">{L.reading.avgSentence} words a sentence{L.reading.long.length ? ` · ${L.reading.long.length} over 30 words` : ""}</div>
      {L.reading.long.map((x, i) => <button key={i} className="btn ghost small" style={{ whiteSpace: "normal", textAlign: "left" }} onClick={() => jump(x.blockId)}>“{x.sentence.slice(0, 80)}…”</button>)}</>}
    {p.outline && <><div className="ctab-h"><b><Tip text="Only placed links go into the published page.">Internal links</Tip></b><span className="tiny dim">{linksOut.length ? `${linksOut.filter((l) => l.placed).length} of ${linksOut.length} placed` : "None planned"}</span></div>
      {linksOut.map((l) => { const found = fits(l.anchor); return (
        <div key={l.url} className="frow"><span className={`fdot ${l.placed ? "ok" : ""}`}>{l.placed ? "✓" : ""}</span><div className="grow small">“{l.anchor}” → {l.url}<div className="tiny dim">{l.placed ? "Placed" : found ? "Fits in the text" : "Only in the Related line"}</div></div>
          {review && (l.placed ? <button className="btn ghost small" onClick={() => act.unplaceLink(p.id, l.url)}>Remove</button> : found ? <button className="btn small" onClick={() => act.placeLinks(p.id, [l.url])}>Insert</button> : <button className="btn ghost small" title="Adds a comment; Request changes sends it" onClick={() => act.addNote(p.id, `Link “${l.anchor}” to ${l.url} in a natural sentence`)}>Ask your AI</button>)}</div>); })}
      {review && linksOut.some((l) => !l.placed && fits(l.anchor)) && <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => act.placeLinks(p.id, linksOut.map((l) => l.url))}>Insert all that fit</button>}
      {p.outline.linksIn.length > 0 && <><div className="ctab-h"><b><Tip text={s.connections.publish?.kind === "export" ? "You add these on your other pages; we give you each sentence after approval." : "Added on your other pages when it's published."}>Links to this page</Tip></b></div>
        {p.outline.linksIn.map((l, i) => <div key={i} className="frow"><div className="grow small"><b>{l.url}</b> · <span className="dim"><Sentence t={l.sentence} /></span></div>{l.accepted === null ? (review ? <span className="row" style={{ flexWrap: "nowrap" }}><button className="btn small" onClick={() => act.linkIn(p.id, i, true)}>Add link</button><button className="btn ghost small" onClick={() => act.linkIn(p.id, i, false)}>Skip</button></span> : null) : <span className={`tag ${l.accepted ? "good" : "mute"}`}>{l.accepted ? "Added" : "Skipped"}</span>}</div>)}</>}</>}
  </div>;

  const commentsTab = <div className="ctab">
    {review && <div className="row" style={{ flexWrap: "nowrap" }}><input aria-label="Comment on the whole page" className="input grow" placeholder="Comment on the whole page" title="Or select text in the page to comment on it" value={general} onChange={(e) => setGeneral(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && general.trim()) { act.addNote(p.id, general); setGeneral(""); } }} /><button className="btn small" disabled={!general.trim()} onClick={() => { act.addNote(p.id, general); setGeneral(""); }}>Add</button></div>}
    {[...unsent, ...open].map((n) => <Thread key={n.id} p={p} n={n} active={active === n.id} onFocus={() => { setActive(n.id); if (n.blockId) jump(n.blockId); }} />)}
    {unsent.length + open.length === 0 && <div className="tiny dim">{review ? "Select text in the page to comment" : "No open comments"}</div>}
    {resolved.length > 0 && <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => setShowResolved(!showResolved)}>{showResolved ? "Hide" : "Show"} {resolved.length} resolved</button>}
    {showResolved && resolved.map((n) => <div key={n.id} className="thread" style={{ opacity: 0.6 }}><span>{n.text}</span><span className="tiny dim">Resolved · {n.reply}</span></div>)}
  </div>;

  const historyTab = <div className="ctab">
    <div className="ctab-h"><b>Versions</b>{p.versions.length > 1 && <button className="btn small" onClick={() => setModal("versions")}>Compare versions</button>}</div>
    {p.versions.slice().reverse().map((x) => <div key={x.v} className="frow"><div className="grow small">Version {x.v} · {x.by === "you" ? "you" : "your AI"}<div className="tiny dim">{x.at.replace(/:\d\d$/, "")}</div></div>{x.v === v.v ? <span className="tag mute">Current</span> : review ? <button className="btn ghost small" onClick={() => act.restoreVersion(p.id, x.v)}>Restore</button> : null}</div>)}
    {p.log.length > 0 && <><div className="ctab-h"><b>Activity</b></div>{p.log.slice().reverse().map((l, i) => <div key={i} className="frow"><span className="grow small">{l.text.replace(/\b\d{4}-\d\d-\d\d\b/g, (d) => fmtDate(d))}</span><span className="tiny dim">{l.at.replace(/:\d\d$/, "")}</span></div>)}</>}
    {p.flags.filter((f) => f.state === "dismissed").map((f) => <div key={f.id} className="tiny dim">Ignored “{f.kind}”: {f.reason}</div>)}
  </div>;

  const nComments = open.length + unsent.length;
  const tabs = <div className="cetabs">{([["guide", "Guidelines", null], ["topics", "Topics", topics.some((t) => t.state === "missing") ? <i>{topics.filter((t) => t.state === "missing").length}</i> : null], ["facts", "Facts", L && L.facts.some((f) => !f.covered) ? <i>{L.facts.filter((f) => !f.covered).length}</i> : null], ["checks", "Checks", required ? <i className="r">{required}</i> : checks.length ? <i>{checks.length}</i> : null], ["comments", "Comments", nComments ? <i>{nComments}</i> : null]] as const).map(([k, l, badge]) => <button key={k} className={pv === k ? "on" : ""} onClick={() => { setPvPicked(true); setPv(k); }}>{l}{badge}</button>)}{pv === "history" && <button className="on" onClick={() => setPv("guide")} title="Back to Guidelines">History ×</button>}</div>;

  const tail = (<>
      {pop && (
        <div className="notepop" style={{ left: pop.x, top: pop.y }}>
          <div className="tiny dim" style={{ marginBottom: 8 }}>{pop.quote ? `“${pop.quote.slice(0, 60)}${pop.quote.length > 60 ? "…" : ""}”` : "This paragraph"}</div>
          {/* One click asks Claude for a common change to what you picked; it lands in Comments. */}
          <div className="row ceasks">{["Shorter", "Clearer", "Add an example", "Add a number", "Add a source"].map((k) => <button key={k} type="button" className="btn ghost small" onClick={() => { act.addNote(p.id, k === "Shorter" ? "Make this shorter" : k === "Clearer" ? "Make this clearer and plainer" : k === "Add an example" ? "Add a real example here" : k === "Add a number" ? "Add a specific number or result here" : "Back this up with a source", pop.blockId, pop.quote); setPop(null); }}>{k}</button>)}</div>
          <textarea aria-label="What should change? e.g. make this shorter" autoFocus className="input" placeholder="What should change?" value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); addComment(); } }} />
          <div className="row" style={{ marginTop: 8 }}>
            <button className="btn small primary" disabled={!text.trim()} onClick={addComment}>Comment</button>
            <button className="btn ghost small" onClick={() => setPop(null)}>Cancel</button>
            <button className="btn ghost small" style={{ marginLeft: "auto" }} onClick={() => { setMode("edit"); setFocus(pop.blockId); setPop(null); }}>Edit text myself</button>
          </div>
        </div>
      )}

      {modal === "optimize" && L && <OptimizeModal p={p} props={props} onClose={() => setModal(null)} />}
      {modal === "versions" && <VersionsModal p={p} onClose={() => setModal(null)} />}
      {modal === "humanize" && <HumanizeModal p={p} onClose={() => setModal(null)} />}
      {modal === "competitors" && <CompetitorsModal p={p} onClose={() => setModal(null)} />}
      {modal === "share" && <Modal onClose={() => setModal(null)}>
        <h2 style={{ margin: 0 }}>Share draft</h2>
        <div className="small sub">Anyone with the link can read and comment. They can't edit or approve.</div>
        <div className="row"><input className="input grow" aria-label="Share link" readOnly value={`${typeof location !== "undefined" ? location.origin : ""}/share/${p.shareId ?? ""}`} /><button className="btn primary" onClick={() => navigator.clipboard?.writeText(`${location.origin}/share/${p.shareId}`)}>Copy link</button></div>
        <div className="row" style={{ justifyContent: "flex-end" }}><Link className="btn" href={`/share/${p.shareId}`} target="_blank">Open it</Link><button className="btn" onClick={() => setModal(null)}>Done</button></div>
      </Modal>}
      {modal === "assign" && <Modal onClose={() => setModal(null)}><h2 style={{ margin: 0 }}>Ask a teammate to approve the draft</h2><div className="small sub">They get an email with a link to this draft. It isn&apos;t published until it&apos;s approved.</div><AskTeammate p={p} what="draft" onSent={() => setModal(null)} onCancel={() => setModal(null)} /></Modal>}
      {modal === "angle" && p.outline && <Modal onClose={() => setModal(null)}>
        <h2 style={{ margin: 0 }}>Change the angle</h2>
        <div className="small sub">Now: {p.outline.angle}</div>
        <div className="col" style={{ gap: 8 }}>{p.outline.angles.filter((a) => a !== p.outline!.angle).map((a) => <button key={a} className="btn" style={{ whiteSpace: "normal", textAlign: "left", justifyContent: "flex-start" }} onClick={() => { act.changeAngle(p.id, a); setModal(null); }}>{a}</button>)}</div>
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => setModal(null)}>Cancel</button></div>
      </Modal>}

      {confirm && (
        <Modal onClose={() => setConfirm(false)}>
          <h2 style={{ margin: 0 }}>Approve this page?</h2>
          {p.notes.some((n) => n.status === "needs") && <div style={{ color: "var(--wn)" }}>⚠ Your AI asked you a question in Comments that isn't answered yet. You can approve anyway; its change won't be made.</div>}
          <div className="col small" style={{ gap: 8 }}>
            {noPlace ? <div className="tag warn" style={{ display: "block", padding: "8px 10px", whiteSpace: "normal" }}>Before you approve: {missing}</div> : <div>✓ {target}</div>}
            {!noPlace && <WhatGetsAdded p={p} />}
            {p.action === "improve" && p.url && <label className="row small" style={{ flexWrap: "nowrap", alignItems: "flex-start", gap: 8, padding: "8px 10px", border: "1px solid var(--wn)", borderRadius: 6 }}><input type="checkbox" checked={!!p.replaceOk} onChange={(e) => act.confirmReplace(p.id, e.target.checked)} /><span><b>Replace my article at {p.url}</b><br /><span className="dim">This is a rewrite: the new version takes the place of your live article at the same address.</span></span></label>}
            {L && (L.total >= aim ? <div>✓ Content Score {L.total} (top pages average {L.topAvg}).</div>
              : <div style={{ color: "var(--warn)" }}>⚠ Content Score {L.total}, below target {aim} (top pages average {L.topAvg}).</div>)}
            {p.outline && p.outline.linksIn.length > 0 && <div className="col" style={{ gap: 4 }}><div>✓ {s.connections.publish?.kind === "export" ? "Links to add on your other pages (we'll give you each sentence to paste):" : "Links to it from your other pages (untick any you don't want):"}</div>{p.outline.linksIn.map((l, i) => <label key={l.url} className="row small" style={{ paddingLeft: 20, flexWrap: "nowrap", alignItems: "flex-start" }}><input type="checkbox" checked={l.accepted !== false} onChange={(e) => act.linkIn(p.id, i, e.target.checked)} /><span><b>{l.url}</b> · <span className="dim"><Sentence t={l.sentence} /></span></span></label>)}</div>}
            {p.outline && <div>✓ In Google it shows as <b>{p.outline.title}</b> with your description (edit both above the page).</div>}
            <div>✓ Once it's live, {s.connections.searchConsole ? "we ask Google to index it and " : ""}we track its ranking and AI citations every Monday.</div>
          </div>
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => setConfirm(false)}>Back</button>{noPlace ? <><button className="btn" disabled={!!blockReason} title={blockReason || "Approve it now and download it or copy it into your site"} onClick={() => { act.approveAsDownload(p.id, me); setConfirm(false); }}>Approve and download instead</button><Link className="btn primary" href={compact ? `/agent/search?open=setup` : "/search/settings?tab=publish"}>Pick where pages go</Link></> : <button className="btn primary" disabled={p.action === "improve" && !!p.url && !p.replaceOk} title={p.action === "improve" && p.url && !p.replaceOk ? `Tick “Replace my article at ${p.url}” first` : undefined} onClick={() => { act.approvePage(p.id, me); setConfirm(false); }}>{s.connections.publish?.kind === "github" ? "Approve and open the pull request" : s.connections.publish?.kind === "webflow" ? "Approve and publish" : s.connections.publish?.kind === "wordpress" ? "Approve and save a WordPress draft" : "Approve the draft"}</button>}</div>
        </Modal>
      )}
  </>);
  const menuEl = (
            <span className="cemenu-wrap">
              <button className="btn ghost small" title="More" aria-label="More" onClick={() => setMenu(!menu)}><Icon name="dots" size={16} /></button>
              {menu && <><div className="cemenu-scrim" onClick={() => setMenu(false)} /><div className="cemenu" onClick={() => setMenu(false)}>
                {p.outline && <button onClick={() => { const o = !seoOpen; setSeoOpen(o); setMenu(false); if (o) setTimeout(() => seoRef.current?.scrollIntoView({ behavior: "smooth", block: "start" }), 50); }}><Icon name="globe" size={14} />{seoOpen ? "Hide" : "Edit"} SEO title and description</button>}
                {compact && full && review && <button onClick={() => setMode(mode === "edit" ? "comment" : "edit")}><Icon name="chat" size={14} />{mode === "edit" ? "Comment on the draft" : "Edit the text"}</button>}
                {compact && full && <button className="gh-outline-item" onClick={() => setToc(true)}><Icon name="list" size={14} />Outline</button>}
                <button onClick={() => { setPvPicked(true); setPv("history"); }}><Icon name="history" size={14} />Version history</button>
                {changedN > 0 && compact && <button onClick={() => setShowChanges(!showChanges)}><Icon name="pen" size={14} />{showChanges ? "Hide" : "Show"} your AI&apos;s changes</button>}
                <button onClick={() => { act.share(p.id); setModal("share"); }}><Icon name="share" size={14} />Share draft</button>
                {review && <button onClick={() => setModal("assign")}><Icon name="user" size={14} />Ask a teammate</button>}
                {review && p.outline && p.outline.angles.length > 1 && <button onClick={() => setModal("angle")}><Icon name="wand" size={14} />Change the angle</button>}
                {p.research && <button onClick={() => setModal("competitors")}><Icon name="gear" size={14} />Top pages used</button>}
                {p.versions.length > 1 && <button onClick={() => setModal("versions")}><Icon name="history" size={14} />Compare versions</button>}
              </div></>}
            </span>
  );
  const seoFields = p.outline && (<div className="ceseo-edit" ref={seoRef} style={{ scrollMarginTop: 72 }}><div className="spread"><b className="small">How it shows in Google</b><button className="btn ghost small" onClick={() => setSeoOpen(false)}>Done</button></div>
            <div className="ceserp"><div className="tiny dim">{s.context?.site}{pagePath(p, s.connections)}</div><div className="ceserp-t">{p.outline.title}</div><div className="tiny ceserp-d">{p.outline.meta}</div></div>
            <label className="col small" style={{ gap: 4 }}><span className="spread"><b>SEO title</b><span className={`tiny ${titleLen > 60 ? "warnc" : "dim"}`} title="Google shows about 60 characters">{titleLen}/60{titleLen > 60 ? " · cut off in Google" : ""}</span></span>
              <input aria-label="SEO title" className="input" value={p.outline.title} disabled={!review} list={`seo-titles-${p.id}`} onChange={(e) => (p.outline!.titles.includes(e.target.value) ? act.pickTitle(p.id, e.target.value) : act.setTitle(p.id, e.target.value))} />
              {!p.imported && <datalist id={`seo-titles-${p.id}`}>{p.outline.titles.map((t) => <option key={t} value={t} />)}</datalist>}
              {!p.imported && p.outline.titles.some((t) => t !== p.outline!.title && t.length <= 60) && review && <span className="row wrap" style={{ gap: 6 }}><span className="tiny dim">Shorter options</span>{p.outline.titles.filter((t) => t !== p.outline!.title && t.length <= 60).slice(0, 3).map((t) => <button key={t} type="button" className="chip" onClick={() => act.pickTitle(p.id, t)}>{t}</button>)}</span>}</label>
            <label className="col small" style={{ gap: 4 }}><span className="spread"><b>Description</b><span className={`tiny ${lenNote(metaLen, 120, 160) ? "warnc" : "dim"}`}>{metaLen}/160</span></span><textarea aria-label="Meta description" className="input" rows={2} disabled={!review} value={p.outline.meta} onChange={(e) => act.setMeta(p.id, e.target.value)} /></label>
          </div>);

  // ---- Ghost-style editor: the agent frame's full view ----
  function ghostView() {
    const wordsNow = blocks.filter((b) => !["h1", "h2", "image"].includes(b.kind)).reduce((n, b) => n + b.text.split(/\s+/).filter(Boolean).length, 0);
    // The write-it-yourself skeleton's "Answer: …?" lines are hints, shown as grey placeholders, not content.
    const hintOf = (b: { text: string; hint?: string }) => b.hint ?? (/^Answer: .+/.test(b.text) ? b.text.slice(8) : undefined);
    const status = busy ? "Your AI is revising" : review ? "Draft · Needs your review" : p.state === "approved" ? "Approved · read only" : p.state === "pr" ? "Pull request open · read only" : p.state === "published" ? "Published · read only" : "Draft";
    const missingTopics = topics.filter((t) => t.state === "missing").length; const missingFacts = L ? L.facts.filter((f) => !f.covered).length : 0;
    const rows: [PTab, string, ReactNode][] = [
      ["checks", "Checks", required ? <span className="gh-n r">{required} to fix</span> : checks.length ? <span className="gh-n">{checks.length}</span> : <span className="gh-n ok">All clear</span>],
      ["guide", "Terms and structure", null],
      ["topics", "Topics", missingTopics ? <span className="gh-n">{missingTopics} missing</span> : null],
      ["facts", "Facts", missingFacts ? <span className="gh-n">{missingFacts} to cover</span> : null],
      ["comments", "Comments", nComments ? <span className="gh-n">{nComments}</span> : null],
      ...(p.outline ? [["seo", "SEO title and description", <span key="t" className={`gh-n${titleLen > 60 ? " r" : ""}`}>{titleLen}/60</span>] as [PTab, string, ReactNode]] : []),
      ["history", "Versions", <span key="v" className="gh-n">{p.versions.length}</span>],
      ...(!p.imported ? [["brief", "Brief and angle", null] as [PTab, string, ReactNode]] : []),
    ];
    const view = pv === "home" ? null : pv === "guide" ? (p.research ? guide : <div className="small dim">Targets, terms and topics appear here once it&apos;s checked against the top 10.</div>)
      : pv === "topics" ? topicsTab : pv === "facts" ? factsTab : pv === "brief" ? briefTab : pv === "checks" ? checksTab : pv === "comments" ? commentsTab : pv === "history" ? historyTab : pv === "seo" ? seoFields : null;
    const openSide = (t: PTab) => { setPvPicked(true); setPv(t); setSide(true); };
    const card = (k: "h2" | "p" | "list" | "image", label: string, icon: ReactNode) => <button key={k} type="button" role="menuitem" onMouseDown={(ev) => ev.preventDefault()} onClick={() => { setCards(false); addBlock(k, k === "image" ? `${p.keyword}: describe the image` : ""); }}><span className="gh-ci" aria-hidden>{icon}</span>{label}</button>;
    return (
      <div className={`ce gh${side ? " gh-side-on" : ""}`}>
        <div className="gh-top">
          <div className="gh-left">
            <button type="button" className="gh-back" onClick={() => onTab?.("draft" as Tab)} title="Back to the summary">‹ Search</button>
            <span className="gh-status">{status}{busy ? ` · ${plural(comments.filter((n) => n.status === "sent").length, "comment")}` : ""}<span className="gh-status-words"> · {wordsNow.toLocaleString("en-US")} words</span></span>
            {p.ask?.what === "draft" && <AskStatus p={p} what="draft" compact />}
          </div>
          <div className="gh-right">
            {review && mode === "comment" && <button type="button" className="gh-fix gh-commenting" onClick={() => setMode("edit")} title="Back to editing">Commenting · Done</button>}
            {toc && <span className="gh-toc-wrap"><div className="cemenu-scrim" onClick={() => setToc(false)} /><div className="gh-toc" role="menu">{sections.map((x) => <button key={x.id} type="button" className={atSec === x.id ? "on" : ""} onClick={() => { setToc(false); jump(x.id); }}><span>{x.text}</span><span className="dim">{x.words}</span></button>)}</div></span>}
            {review && required > 0 && <button type="button" className="gh-fix" title={blockReason} onClick={() => { openSide("checks"); if (left.length) { if (mode !== "edit") setMode("edit"); jump(left[0]!.blockId); } else if (reds[0]) jump(reds[0].blockId); }}>{required} to fix</button>}
            {review && unsent.length > 0 && <button type="button" className="btn" onClick={() => act.sendNotes(p.id)}>Request changes · {unsent.length}</button>}
            {review && !(p.ask?.what === "draft" && !p.ask.error) && <button type="button" className="btn gh-ask" onClick={() => setModal("assign")}>Ask a teammate</button>}
            {review && <span title={blockReason || "Approve the draft: next, where it goes"}><button type="button" className="btn primary" disabled={!!blockReason} onClick={() => setConfirm(true)}>Approve</button></span>}
            {menuEl}
            <button type="button" className={`gh-sidebtn${side ? " on" : ""}`} aria-label="Article settings" aria-expanded={side} title="Content Score, checks, terms, SEO and versions"
              onClick={() => { if (!side && !pvPicked) setPv(required ? "checks" : "home"); setSide(!side); }}>
              <RiLayoutRightLine className="size-4" aria-hidden />{L && <b className={L.total >= 70 ? "ok" : L.total >= 50 ? "wn" : "er"}>{L.total}</b>}
            </button>
          </div>
        </div>
        <div className="gh-body">
          <div className="gh-canvas cedoc" style={{ opacity: busy ? 0.6 : 1 }} onScroll={() => setBar(null)}>
            <div className="gh-col">
              {banner && <div className="gh-banner">{banner}</div>}
              <article className={`paper gh-paper${review ? "" : " ro"}${editing ? " editing" : ""}`}>
                {v.blocks.map((b) => {
                  const e = review || busy ? byBlock.get(b.id) : undefined;
                  const red = e?.flags.some((f) => f.level === "red"); const amber = !red && !!e?.flags.length;
                  const isLeft = left.some((x) => x.blockId === b.id);
                  const isChanged = showChanges && (review || busy) && b.changed;
                  const hint = hintOf(b as { text: string; hint?: string }); const asHint = !!hint && b.text.startsWith("Answer: ") && live[b.id] === undefined;
                  const cls = ["blk", (isLeft && !asHint) || red ? "gh-red" : amber ? "gh-amber" : isChanged ? "gh-changed" : "", e?.notes.length ? "c-on" : "", focus === b.id && editing ? "focus" : ""].join(" ");
                  const Tag = b.kind === "h1" ? "h1" : b.kind === "h2" ? "h2" : "div";
                  const editableText = editing && ["h1", "h2", "p", "list", "image"].includes(b.kind);
                  return (
                    <Tag key={b.id + (editing ? "-e" : "")} id={`b-${b.id}`} data-k={b.kind === "list" ? "ul" : b.kind === "image" ? "img" : b.kind === "table" ? "tbl" : b.kind} className={cls}
                      title={isChanged ? "Changed by your AI" : undefined}
                      onClick={() => editing && setFocus(b.id)}
                      onMouseUp={(ev: React.MouseEvent) => {
                        if (!review) return;
                        const sel = window.getSelection(); const q = sel?.toString().trim();
                        if (q && sel && sel.rangeCount) { const r = sel.getRangeAt(0).getBoundingClientRect(); setBar({ blockId: b.id, quote: q, x: Math.max(160, Math.min(r.left + r.width / 2, window.innerWidth - 160)), y: Math.max(56, r.top - 10) }); return; }
                        setBar(null);
                        if (mode === "comment") setPop({ blockId: b.id, x: Math.min(ev.clientX, window.innerWidth - 340), y: Math.min(ev.clientY + 12, window.innerHeight - 220) });
                      }}>
                      {editing && focus === b.id && b.kind !== "h1" && (
                        <span className="gh-plus-wrap" contentEditable={false}>
                          <button type="button" className={`gh-plus${cards ? " on" : ""}`} aria-label="Add a card" title="Add a heading, paragraph, list or image" onMouseDown={(ev) => ev.preventDefault()} onClick={(ev) => { ev.stopPropagation(); setCards(!cards); }}><RiAddLine className="size-4" aria-hidden /></button>
                          {cards && <span className="gh-cards" role="menu" onClick={(ev) => ev.stopPropagation()}>
                            <span className="gh-cards-h">Add</span>
                            {card("h2", "Heading", <RiHeading className="size-4" />)}{card("p", "Paragraph", <RiText className="size-4" />)}{card("list", "List", <RiListUnordered className="size-4" />)}{card("image", "Image", <RiImageLine className="size-4" />)}
                            <button type="button" role="menuitem" className="del" onClick={() => { setCards(false); act.deleteBlock(p.id, b.id); setFocus(null); }}><span className="gh-ci" aria-hidden><RiDeleteBinLine className="size-4" /></span>Delete this block</button>
                          </span>}
                        </span>
                      )}
                      {b.kind === "image" ? <ImageSlot p={p} b={b} editable={review} />
                        : editableText
                        ? <div contentEditable suppressContentEditableWarning data-ph={hint ?? (b.kind === "h2" ? "Heading" : b.kind === "list" ? "List items, one per line" : b.kind === "h1" ? "Title" : "Write here…")} className="ce-ph" style={{ outline: "none", whiteSpace: "pre-wrap" }} onFocus={() => setFocus(b.id)} onInput={(ev) => { const t = (ev.currentTarget as HTMLElement).innerText; setLive((x) => ({ ...x, [b.id]: t })); }} onBlur={() => commit(b.id)}>{asHint ? "" : b.text}</div>
                        : asHint ? <span className="gh-hint">{hint}</span>
                        : <BlockBody b={b} hl={hl} links={p.outline?.linksOut.filter((l) => l.placed) ?? []} />}
                      <SourceChip b={b} />
                      {e?.flags.map((f, k) => <button key={f.id} type="button" contentEditable={false} className={`gh-dot ${f.level}`} style={{ top: 6 + k * 22 }} title={`${f.level === "red" ? "Required" : "Suggested"}: ${f.kind}`} onClick={(ev) => { ev.stopPropagation(); openSide("checks"); }}>{checkNo.get(f.id)}</button>)}
                      {isLeft && !asHint && !e?.flags.length && <button type="button" contentEditable={false} className="gh-dot red" style={{ top: 6 }} title="Must be filled in before approving" onClick={(ev) => { ev.stopPropagation(); openSide("checks"); }}>!</button>}
                      {e?.notes.length ? <button type="button" contentEditable={false} className="gh-dot note" style={{ top: 6 + (e.flags.length) * 22 }} title="Your comment" onClick={(ev) => { ev.stopPropagation(); openSide("comments"); }}>✎</button> : null}
                    </Tag>
                  );
                })}
              </article>
              <div className="gh-facts"><UsedFacts ids={[...p.versions].reverse().find((x) => x.facts)?.facts} /></div>
            </div>
          </div>
          <div className="gh-count" title="Words in the body · Content Score">{wordsNow.toLocaleString("en-US")} words{L ? ` · Score ${L.total}` : ""}</div>
          {side && (
            <aside className="gh-side" aria-label="Article settings">
              <div className="gh-side-h">
                {pv !== "home" ? <button type="button" className="gh-sub" onClick={() => setPv("home")}>‹ {rows.find((r) => r[0] === pv)?.[1] ?? "Article settings"}</button> : <b>Article settings</b>}
                <button type="button" className="gh-icon" aria-label="Close" onClick={() => setSide(false)}><RiCloseLine className="size-4" aria-hidden /></button>
              </div>
              <div className="gh-side-b">
                {pv === "home" ? <>
                  {scoreCard}{top10}
                  <div className="gh-rows">{rows.map(([k, label, badge]) => <button key={k} type="button" className="gh-row" onClick={() => { setPvPicked(true); setPv(k); }}><span className="grow">{label}</span>{badge}<RiArrowRightSLine className="size-4 dim" aria-hidden /></button>)}</div>
                </> : view}
              </div>
            </aside>
          )}
        </div>
        {bar && (
          <div className="gh-bar" style={{ left: bar.x, top: bar.y }} role="toolbar" aria-label="Selected text" onMouseDown={(ev) => ev.preventDefault()}>
            {editing && (() => { const k = v.blocks.find((x) => x.id === bar.blockId)?.kind; return k && k !== "h1" ? <>
              <button type="button" title="Heading" className={k === "h2" ? "on" : ""} onClick={() => { act.setBlockKind(p.id, bar.blockId, k === "h2" ? "p" : "h2"); setBar(null); }}><RiHeading className="size-4" aria-hidden /></button>
              <button type="button" title="List" className={k === "list" ? "on" : ""} onClick={() => { act.setBlockKind(p.id, bar.blockId, k === "list" ? "p" : "list"); setBar(null); }}><RiListUnordered className="size-4" aria-hidden /></button>
              <i aria-hidden /></> : null; })()}
            <button type="button" title="Shorter" onClick={() => { act.addNote(p.id, "Make this shorter", bar.blockId, bar.quote); setBar(null); }}>Shorter</button>
            <button type="button" title="Clearer" onClick={() => { act.addNote(p.id, "Make this clearer and plainer", bar.blockId, bar.quote); setBar(null); }}>Clearer</button>
            <i aria-hidden />
            <button type="button" title="Comment for your AI" onClick={() => { setPop({ blockId: bar.blockId, quote: bar.quote, x: Math.min(bar.x - 160, window.innerWidth - 340), y: bar.y + 44 }); setBar(null); }}><RiChat3Line className="size-4" aria-hidden /></button>
          </div>
        )}
        {tail}
      </div>
    );
  }
  if (full && compact) return ghostView();
  return (
    <div className={full ? "ce" : "col"} style={full ? undefined : { gap: 12 }}>
      {full ? (
        <div className="cetop">
          <div className="row" style={{ gap: 12 }}>
            <Link href="/content" className="ceback" title="Back to Content"><Icon name="back" size={15} /></Link>
            <b className="cet-title" title={`${p.outline?.title ?? p.keyword} · ${p.keyword} · version ${v.v} by ${v.by === "you" ? "you" : "your AI"}`}>{p.outline?.title ?? p.keyword}</b>
            <span className="ce-status">{statusEl}</span>
            {p.ask?.what === "draft" && <AskStatus p={p} what="draft" compact />}
            {busy && <span className="spin" />}
            {compact && review && required > 0 && <button className="cereq cereq-chip" title={blockReason} onClick={() => { setPvPicked(true); setPv("checks"); setSheet(true); if (left.length) { if (mode !== "edit") setMode("edit"); jump(left[0]!.blockId); } else if (reds[0]) jump(reds[0].blockId); }}>{required} to fix</button>}
            {!compact && review && left.length > 0 && <button className="linkbtn small cereq" title={blockReason} onClick={() => { if (mode !== "edit") setMode("edit"); jump(left[0]!.blockId); }}>{required} to fix: {leftoverLine(left[0]!)}</button>}
            {!compact && review && !left.length && reds.length > 0 && <button className="linkbtn small cereq" title={blockReason} onClick={() => { setPvPicked(true); setPv("checks"); jump(reds[0]!.blockId); }}>{plural(reds.length, "required check")} to fix</button>}
          </div>
          <div className="row">
            {nav && nav.n > 1 && <span className="row" style={{ gap: 2 }} title="Drafts to review">{nav.prev ? <Link className="btn ghost small" href={`/content/${nav.prev}`}>‹</Link> : <span className="btn ghost small" aria-disabled style={{ opacity: .35 }}>‹</span>}<span className="tiny dim">{nav.i + 1}/{nav.n}</span>{nav.next ? <Link className="btn ghost small" href={`/content/${nav.next}`}>›</Link> : <span className="btn ghost small" aria-disabled style={{ opacity: .35 }}>›</span>}</span>}
            {busy ? <span className="small dim">Working on {plural(comments.filter((n) => n.status === "sent").length, "comment")}…</span> : review && <>
              {unsent.length > 0 && <button className="btn" onClick={() => act.sendNotes(p.id)}>Request changes · {unsent.length}</button>}
              {/* Why Approve is off, said beside it, with the way to fix it */}
              {!required && blockReason ? (compact ? <span className="cereq cereq-chip" title={blockReason}>{unsent.length ? `${unsent.length} to send` : "Working on comments"}</span> : <span className="small dim">{blockReason}</span>) : null}
              {!(p.ask?.what === "draft" && !p.ask.error) && <button className={`btn${compact ? " ce-ask" : ""}`} onClick={() => setModal("assign")}>Ask a teammate</button>}
              <span title={blockReason}><button className="btn primary" disabled={!!blockReason} onClick={() => setConfirm(true)}>{required ? <>Approve<span className="ce-fixn"> ({required} to fix)</span></> : "Approve"}</button></span>
            </>}
            {menuEl}
          </div>
        </div>
      ) : <div className="small dim">Version {v.v} · {p.state === "published" ? "published" : "approved"}. Read only.</div>}

      <div className={full ? "cebody cebody3" : "grid2"} style={full ? undefined : { gridTemplateColumns: "minmax(0,1fr) 380px", alignItems: "start" }}>
        {full && <nav className="ceoutline" aria-label="Outline">
          {!p.imported && !compact && (() => { const at = busy ? 1 : review ? 2 : 3; const names = ["Brief", "Write", "Check", "Publish"]; return <div className="cesteps" aria-label={`Step ${at + 1} of 4: ${names[at]}`}>
            <span className="cesteps-bar">{names.map((x, i) => <i key={x} className={i < at ? "done" : i === at ? "on" : ""} title={x} />)}</span>
            <span className="tiny"><b>{names[at]}</b><span className="dim"> · step {at + 1} of 4</span></span></div>; })()}
          <div className="tiny dim ceol-h">Outline</div>
          {sections.map((x) => { const thin = x.words < avgSec * 0.5; return (
            <button key={x.id} type="button" className={`ceol-row${atSec === x.id ? " on" : ""}`} onClick={() => jump(x.id)} title={`${x.text} · ${x.words} words${thin ? " · thin next to your other sections" : ""}`}>{thin && <i className="ceol-thin" aria-label="Thin" />}<span className="grow ceol-t">{x.text}</span><span className="tiny dim">{x.words}</span></button>); })}
          <div className="ceol-foot">
            {topics.length > 0 && <button type="button" className="ceol-link" onClick={() => { setPvPicked(true); setPv("topics"); }}><span className="grow">Topics</span><span className="covbar sm"><i className={topicScore >= 80 ? "ok" : topicScore >= 50 ? "wn" : "er"} style={{ width: `${Math.max(4, topicScore)}%` }} /></span><b className="tiny">{topics.filter((t) => t.state !== "missing").length}/{topics.length}</b></button>}
            {!p.imported && <button type="button" className="ceol-link" onClick={() => { setPvPicked(true); setPv("brief"); }}><span className="grow">Brief and angle</span><Icon name="chevron" size={12} /></button>}
          </div>
        </nav>}
        <div className={full ? "cedoc" : "ghost"} style={{ opacity: busy ? 0.6 : 1 }}>
          {/* : an editor toolbar. Edit or comment; add a block after the one you're in; Your AI's changes. */}
          {full && (review || busy) && <div className="cetool" role="toolbar" aria-label="Editor">
            {review && <span className="cetool-seg" role="group" aria-label="Mode"><button className={mode === "edit" ? "on" : ""} onClick={() => setMode("edit")}><Icon name="pen" size={13} />Edit</button><button className={mode === "comment" ? "on" : ""} title="Select text to leave a note for your AI" onClick={() => setMode("comment")}><Icon name="chat" size={13} />Comment</button></span>}
            {editing && <><span className="cetool-sep" /><span className="tiny dim">Add</span>
              {([["h2", "Heading", ""], ["p", "Paragraph", ""], ["list", "List", ""], ["image", "Image", `${p.keyword}: describe the image`]] as const).map(([k, l, t]) => <button key={k} className="cetool-b" title={`Add a ${l.toLowerCase()} ${focus ? "after the paragraph you're in" : "at the end of the section you're reading"}`} onClick={() => addBlock(k, t)}>{l}</button>)}
              {focus && v.blocks.find((b) => b.id === focus)?.kind !== "h1" && <button className="cetool-b del" onClick={() => { act.deleteBlock(p.id, focus); setFocus(null); }}>Delete</button>}</>}
            <span className="grow" />
            {changedN > 0 && <button className={`cetool-chg ${showChanges ? "on" : ""}`} title="Marks the paragraphs your AI changed in this version" onClick={() => setShowChanges(!showChanges)}><i />Your AI's changes · {changedN}</button>}
          </div>}
          {full && seoOpen && seoFields}
          <article className={`paper${review ? "" : " ro"}${editing ? " editing" : ""}${full ? " gutter" : ""}`}>
            {v.blocks.map((b) => {
              const e = review || busy ? byBlock.get(b.id) : undefined;
              const red = e?.flags.some((f) => f.level === "red"); const amber = !red && e?.flags.length;
              const isChanged = showChanges && (review || busy) && b.changed;
              const cls = ["blk", left.some((x) => x.blockId === b.id) ? "red" : isChanged ? "changed" : red ? "red" : amber ? "amber" : "", !isChanged && e?.notes.length ? "c-on" : "", focus === b.id && editing ? "focus" : ""].join(" ");
              const Tag = b.kind === "h1" ? "h1" : b.kind === "h2" ? "h2" : "div";
              const editableText = editing && ["h1", "h2", "p", "list", "image"].includes(b.kind);
              return (
                <Tag key={b.id + (editing ? "-e" : "")} id={`b-${b.id}`} data-k={b.kind === "list" ? "ul" : b.kind === "image" ? "img" : b.kind === "table" ? "tbl" : b.kind} className={cls}
                  title={isChanged ? "Changed by your AI" : undefined}
                  onClick={() => editing && setFocus(b.id)}
                  onMouseUp={(ev: React.MouseEvent) => { if (!review) return; const q = window.getSelection()?.toString().trim(); if (editing && !q) return; setPop({ blockId: b.id, quote: q || undefined, x: Math.min(ev.clientX, window.innerWidth - 340), y: Math.min(ev.clientY + 12, window.innerHeight - 220) }); }}>
                  {b.kind === "image" ? <ImageSlot p={p} b={b} editable={review} />
                    : editableText
                    ? <div contentEditable suppressContentEditableWarning data-ph={b.kind === "h2" ? "Type the heading" : b.kind === "list" ? "Type each item on its own line" : "Type here"} className="ce-ph" style={{ outline: "none", whiteSpace: "pre-wrap" }} onFocus={() => setFocus(b.id)} onInput={(ev) => { const t = (ev.currentTarget as HTMLElement).innerText; setLive((x) => ({ ...x, [b.id]: t })); }} onBlur={() => commit(b.id)}>{b.text}</div>
                    : <BlockBody b={b} hl={hl} links={p.outline?.linksOut.filter((l) => l.placed) ?? []} />}
                  <SourceChip b={b} />
                  {e?.flags.map((f, k) => <span key={f.id} className="pin" title={`${f.level === "red" ? "Required" : "Suggested"}: ${f.kind} · open in Checks`} style={{ top: 6 + k * 24 }} onClick={(ev) => { ev.stopPropagation(); setPvPicked(true); setPv("checks"); }}>{checkNo.get(f.id)}</span>)}{e?.notes.length ? <span className="pin" style={{ top: 2 + (e.flags.length) * 24 }} onClick={(ev) => { ev.stopPropagation(); setPv("comments"); }}>✎</span> : null}
                </Tag>
              );
            })}
          </article>
          {/* The company facts Claude's latest draft was written from */}
          <div style={{ padding: "10px 4px 0" }}><UsedFacts ids={[...p.versions].reverse().find((x) => x.facts)?.facts} /></div>
        </div>

        <aside className={full ? `ceside${compact && !sheet ? " ce-sheet-min" : ""}` : "col ceside-ro"} style={full ? undefined : { gap: 12, position: "sticky", top: 70 }}>
          {compact && full && <button type="button" className="ce-sheetbar" aria-expanded={sheet} onClick={() => setSheet(!sheet)}>
            <span className="ce-sheetgrip" aria-hidden /><span>{L ? <>Score <b>{L.total}</b></> : "Guidelines"}{review && required > 0 ? <em> · {required} to fix</em> : null}</span><span className="grow" /><span className="dim">{sheet ? "Close" : "Open"}</span>
          </button>}
          {scoreCard}{top10}
          {tabs}
          {pv === "guide" && (p.research ? guide : <div className="small dim" style={{ padding: "12px 16px" }}>Targets, terms and topics appear here once it&apos;s checked against the top 10.</div>)}
          {pv === "topics" && topicsTab}
          {pv === "facts" && factsTab}
          {pv === "brief" && briefTab}
          {pv === "checks" && checksTab}
          {pv === "comments" && commentsTab}
          {pv === "history" && historyTab}
        </aside>
      </div>

      {tail}
    </div>
  );
}
