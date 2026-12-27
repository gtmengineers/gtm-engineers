"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// Review 2, the draft, rebuilt in the kit (replaces the old content-page/draft inside the frame; Q14 A). One calm Ghost column in plain Inter, a quiet top bar (back · where it is · Draft n of m · Ask a teammate ·
// Approve), and the article settings beside it: Content Score, the next step, Checks, Terms, Comments, Versions, SEO.
// Every control is the store's own action (editBlock, addNote, sendNotes, fixFlag, dismissFlag, answerExampleFlag,
// removePlaceholder, okCompetitors, confirmReplace, restoreVersion, setTitle, setMeta, approvePage, approveAsDownload),
// so both human reviews behave exactly as before. Read only once approved, with the next step in a slim bar.
import { RiArrowLeftLine, RiArrowLeftSLine, RiArrowRightSLine, RiChat3Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { PersonAvatar, RunningDot, Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { helpers, useStore } from "@/lib/store";
import { act } from "./workspace";
import { demoFacts, demoSitePages } from "@/lib/demo-lazy";
import { pageKind } from "@/lib/search-kit";
import { liveScore } from "@/lib/score";
import { isLive } from "@/lib/mode";
import { NO_TEXT, leftoverLine, leftovers } from "@/lib/article";
import { namedCompetitors } from "@/lib/page-review";
import { linker, tableRows } from "@/lib/markdown";
import type { Block, Note, Page } from "@/lib/types";
import { AskStatus, AskTeammate } from "./reviews";
import { byOrder, soFar } from "./page-model";
import { useMyEmail } from "./support";
import { CalmTabs, Quiet } from "./ui";

type Tab = "checks" | "terms" | "comments" | "versions" | "seo";

export function DraftEditor({ p, banner }: { p: Page; banner?: ReactNode }) {
  const s = useStore(); const me = useMyEmail() || undefined;
  const { setExpanded, openArtifact } = useFrame();
  const v = helpers.current(p);
  const review = p.state === "review"; const busy = p.state === "changes";
  const kind = pageKind(p.keyword, p.action, p.url);
  const facts = isLive() ? [] : demoFacts(p.keyword, kind);
  const L = liveScore(p, v.blocks, facts, p.basisTop ?? 5, isLive() ? undefined : demoSitePages().find((x) => x.keyword === p.keyword)?.topAvg);
  const checks = p.flags.filter((f) => f.state === "open").sort((a, b) => (a.level === "red" ? 0 : 1) - (b.level === "red" ? 0 : 1));
  const reds = checks.filter((f) => f.level === "red");
  const left = leftovers(v.blocks).filter((l) => l.text === NO_TEXT || !p.flags.some((f) => f.level === "red" && f.state === "open" && f.blockId === l.blockId));
  const named = namedCompetitors(p, s.competitors.map((c) => c.domain));
  const replaceNeeded = p.action === "improve" && !!p.url && !p.replaceOk;
  const required = reds.length + (review || busy ? left.length : 0) + (named.length ? 1 : 0);
  const [tab, setTab] = useState<Tab>(required ? "checks" : "comments");
  const [asking, setAsking] = useState(false);
  const [noteFor, setNoteFor] = useState<string | null>(null); const [noteText, setNoteText] = useState("");
  const [general, setGeneral] = useState("");
  const unsent = p.notes.filter((n) => n.status === "draft");
  const queue = byOrder(s.pages.filter((x) => x.state === "review")); const qi = queue.findIndex((x) => x.id === p.id);
  const pub = s.connections.publish;
  const noPlace = !pub || pub.kind === "export" || (pub.kind === "github" && !pub.repo) || (pub.kind === "wordpress" && !pub.wpSite);
  const where = noPlace ? msg("Approving keeps it ready to download; pick where pages go any time.") : pub!.kind === "github" ? t("Approve opens a pull request on {value1}.", { value1: pub!.repo }) : pub!.kind === "wordpress" ? msg("Approve saves it as a draft in WordPress.") : msg("Approve publishes it live to Webflow.");
  const blockReason = named.length ? t("Say yes to naming {value1} first", { value1: named.join(" and ") }) : left.length && review ? t("{value1} to fix: {value2}", { value1: left.length, value2: leftoverLine(left[0]!) }) : reds.length ? tn(reds.length, "Fix {count} required check first", "Fix {count} required checks first") : replaceNeeded ? t("Confirm it replaces {value1} first", { value1: p.url }) : "";
  const approve = () => (noPlace ? act.approveAsDownload(p.id, me) : act.approvePage(p.id, me));
  const status = !review && !busy ? t("Approved · read only") : busy ? t("Your AI is working through your comments{value1}", { value1: soFar(p.t) }) : required ? t("Draft · {required} to fix", { required }) : t("Draft · ready to approve");
  const go = (id?: string) => id && openArtifact(`page:${id}`, { expand: true });
  return (
    <div className="flex min-h-full flex-col">
      <div className="sticky top-0 z-10 flex flex-wrap items-center gap-2 border-b border-separator-border bg-background-primary-default/95 px-3 py-2 backdrop-blur lg:px-5">
        <button type="button" aria-label={t("Back to the chat")} onClick={() => setExpanded(false)} className="flex size-11 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover lg:size-9"><RiArrowLeftLine className="size-5" aria-hidden /></button>
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-body-medium text-text-primary">{tx(status)}</span>
          <span className="truncate text-body-2-regular text-text-tertiary">{t("Version {value1} · {value2}{value3}", { value1: v.v, value2: v.by === "you" ? "you" : t("your AI"), value3: p.versions.length > 1 ? tn(p.versions.length, " · {count} version", " · {count} versions") : "" })}</span>
        </span>
        {review && qi >= 0 && queue.length > 1 && <span className="hidden items-center text-body-2-regular text-text-tertiary lg:flex"><Quiet disabled={!queue[qi - 1]} title={t("Previous draft waiting")} onClick={() => go(queue[qi - 1]?.id)}><RiArrowLeftSLine className="size-4" aria-hidden /></Quiet>{t("Draft {value1} of {value2}", { value1: qi + 1, value2: queue.length })}<Quiet disabled={!queue[qi + 1]} title={t("Next draft waiting")} onClick={() => go(queue[qi + 1]?.id)}><RiArrowRightSLine className="size-4" aria-hidden /></Quiet></span>}
        {review && !(p.ask?.what === "draft" && !p.ask.error) && <span className="max-lg:hidden"><Quiet onClick={() => setAsking(!asking)}>{t("Ask a teammate")}</Quiet></span>}
        {/* Share for comments (old /share/[id]): a link anyone can comment on, no account needed. */}
        <span className="max-lg:hidden"><ShareForComments id={p.id} /></span>
        {review && <span title={blockReason || where}><Button size="small" disabled={!!blockReason} onClick={approve}>{t("Approve")}</Button></span>}
      </div>
      {banner && <div className="border-b border-separator-border bg-background-secondary-default px-4 py-3 lg:px-6">{banner}</div>}
      {(asking || p.ask?.what === "draft") && <div className="flex flex-col gap-2 border-b border-separator-border px-4 py-3 lg:px-6">{asking && review && <AskTeammate p={p} what="draft" onSent={() => setAsking(false)} onCancel={() => setAsking(false)} />}<AskStatus p={p} what="draft" /></div>}
      {review && required > 0 && <div className="flex flex-wrap items-center gap-2 border-b border-separator-border px-4 py-2 lg:hidden"><span className="flex-1 text-body-2-regular text-text-secondary">{t("{required} to fix before approving", { required })}</span><a href="#draft-checks" onClick={() => setTab("checks")} className="inline-flex min-h-11 items-center rounded-lg px-2 text-body-2-medium text-accent-600">{t("Fix them")}</a><Quiet onClick={() => setAsking(true)}>{t("Ask a teammate")}</Quiet></div>}
      <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
        <article className="min-w-0 flex-1 px-5 py-8 lg:px-10 lg:py-12">
          <div className="mx-auto flex max-w-[720px] flex-col gap-5 font-sans">
            {busy && <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RunningDot />{t("Your AI is changing what you asked for. Version {value1} replaces this when it's done.", { value1: v.v + 1 })}</p>}
            <h1 className="text-[34px] leading-[1.15] font-semibold tracking-[-0.01em] text-text-primary max-lg:text-[28px]">{p.outline?.title ?? p.keyword}</h1>
            {v.blocks.filter((b) => b.kind !== "h1").map((b) => (
              <BlockView key={b.id} p={p} b={b} editable={review} commenting={noteFor === b.id} onComment={() => { setNoteFor(noteFor === b.id ? null : b.id); setNoteText(""); }}
                note={noteFor === b.id ? <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (noteText.trim()) { act.addNote(p.id, noteText.trim(), b.id); setNoteText(""); setNoteFor(null); setTab("comments"); } }}>
                  <input autoFocus aria-label={t("Comment")} value={noteText} onChange={(e) => setNoteText(e.target.value)} placeholder={t("What should change here?")} className="h-10 min-w-0 flex-1 rounded-lg bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />
                  <Button size="small" type="submit" disabled={!noteText.trim()}>{t("Comment")}</Button>
                </form> : null} />
            ))}
          </div>
        </article>
        <aside id="draft-checks" className="flex w-full shrink-0 flex-col gap-3 border-t border-separator-border bg-background-secondary-default p-3 lg:w-[340px] lg:border-t-0 lg:border-s">
          {L && (
            <div className="flex items-center gap-3 rounded-2xl bg-background-primary-default px-3 py-3">
              <span className={cx("flex size-14 shrink-0 items-center justify-center rounded-full text-headline-medium tabular-nums text-text-primary ring-4 ring-inset", L.topAvg && L.total >= L.topAvg ? "ring-[color:var(--gtm-good-text)]" : "ring-accent-500")}>{L.total}</span>
              <span className="flex min-w-0 flex-col gap-0.5"><span className="text-body-medium text-text-primary">{t("Content Score{value1}", { value1: L.topAvg ? t(" · top pages {value1}", { value1: L.topAvg }) : "" })}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} words · aim {value2}–{value3}", { value1: L.words.toLocaleString("en-US"), value2: L.ranges.words[0].toLocaleString("en-US"), value3: L.ranges.words[1].toLocaleString("en-US") })}</span></span>
            </div>
          )}
          {review && <div className="flex flex-col gap-1 rounded-2xl bg-background-primary-default p-3"><span className="text-body-2-medium text-text-tertiary">{t("Next step")}</span><span className="text-body-regular text-text-primary">{blockReason ? t("{blockReason}, then approve. ", { blockReason }) : ""}{where}</span></div>}
          {replaceNeeded && review && (
            <label className="flex cursor-pointer items-start gap-2 rounded-2xl bg-background-primary-default p-3 text-body-regular text-text-primary">
              <input type="checkbox" className="mt-1" checked={!!p.replaceOk} onChange={(e) => act.confirmReplace(p.id, e.target.checked)} />{p.rewriteOk ? t("Replace my page at {value1}", { value1: p.url }) : t("Replace my article at {value1}", { value1: p.url })}</label>
          )}
          <CalmTabs label={t("Article settings")} max={3} items={[["checks", t("Checks{value1}", { value1: required ? ` · ${required}` : "" })], ["comments", t("Comments{value1}", { value1: p.notes.length ? ` · ${p.notes.length}` : "" })], ["terms", t("Terms")], ["versions", t("Versions")], ["seo", "SEO"]] as const} value={tab} onChange={(k) => setTab(k as typeof tab)} />
          {tab === "checks" && (
            <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">
              {named.length > 0 && <li className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3"><span className="flex items-start gap-2"><Status size="sm" tone="amber" className="w-16 shrink-0 justify-center">{t("Must fix")}</Status><span className="text-body-2-regular text-text-primary">{t("Names a competitor ({value1}) · needs your yes", { value1: named.join(", ") })}</span></span>{review && <span className="ps-[72px]"><Quiet className="!px-0 text-accent-600" onClick={() => act.okCompetitors(p.id, named)}>{t("Yes, OK to name {value1}", { value1: named.join(" and ") })}</Quiet></span>}</li>}
              {review && left.map((l) => <li key={l.blockId + l.text} className="flex items-start gap-2 border-b border-separator-border py-2.5 pe-3"><Status size="sm" tone="amber" className="w-16 shrink-0 justify-center">{t("Must fix")}</Status><span className="text-body-2-regular text-text-primary">{leftoverLine(l)}</span></li>)}
              {checks.map((f) => <CheckRow key={f.id} p={p} f={f} editable={review} />)}
              {!named.length && !checks.length && !(review && left.length) && <li className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("Nothing to fix.")}</li>}
            </ul>
          )}
          {tab === "terms" && (
            <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">
              {(L?.terms ?? []).map((textValue) => <li key={textValue.term} className="flex min-h-10 items-center gap-2 border-b border-separator-border pe-3 last:border-b-0"><span className="flex-1 text-body-2-regular text-text-primary">{textValue.term}</span><span className={cx("text-body-2-regular tabular-nums", textValue.state === "ok" ? "text-text-secondary" : "text-text-tertiary")}>{t("{value1} of {value2}–{value3}", { value1: textValue.count, value2: textValue.min, value3: textValue.max })}</span></li>)}
              {!L?.terms.length && <li className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("Terms come with the research.")}</li>}
            </ul>
          )}
          {tab === "comments" && (
            <div className="flex flex-col gap-2">
              {p.notes.map((n) => <NoteRow key={n.id} p={p} n={n} />)}
              {review && <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (general.trim()) { act.addNote(p.id, general.trim()); setGeneral(""); } }}><input aria-label={t("A comment on the whole page")} value={general} onChange={(e) => setGeneral(e.target.value)} placeholder={t("A comment on the whole page")} className="h-10 min-w-0 flex-1 rounded-lg bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" /><Button size="small" variant="secondary" type="submit" disabled={!general.trim()}>{t("Add")}</Button></form>}
              {review && unsent.length > 0 && <Button size="small" onClick={() => act.sendNotes(p.id)}>{tn(unsent.length, "Send {count} comment to your AI", "Send {count} comments to your AI")}</Button>}
              {!p.notes.length && !review && <p className="text-body-2-regular text-text-tertiary">{t("No comments.")}</p>}
            </div>
          )}
          {tab === "versions" && (
            <ul className="flex flex-col rounded-2xl bg-background-primary-default ps-3">
              {[...p.versions].reverse().map((x) => <li key={x.v} className="flex min-h-12 items-center gap-2 border-b border-separator-border py-2 pe-3 last:border-b-0"><span className="flex flex-1 flex-col"><span className="text-body-2-medium text-text-primary">{t("Version {value1}", { value1: x.v })}</span><span className="text-body-2-regular text-text-tertiary">{x.by === "you" ? t("You") : t("Your AI")} · {x.at}</span></span>{x.v === v.v ? <Status size="sm">{t("Showing")}</Status> : review && <Quiet onClick={() => act.restoreVersion(p.id, x.v)}>{t("Restore")}</Quiet>}</li>)}
            </ul>
          )}
          {tab === "seo" && (
            <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3">
              <label className="flex flex-col gap-1"><span className="flex justify-between text-body-2-medium text-text-tertiary">{t("SEO title")}<span className="font-normal tabular-nums">{t("{value1} of 60", { value1: (p.outline?.title ?? "").length })}</span></span><input aria-label={t("SEO title")} disabled={!review} defaultValue={p.outline?.title ?? ""} onBlur={(e) => act.setTitle(p.id, e.target.value)} className="h-10 rounded-lg bg-background-secondary-default px-2.5 text-body-2-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" /></label>
              <label className="flex flex-col gap-1"><span className="flex justify-between text-body-2-medium text-text-tertiary">{t("Meta description")}<span className="font-normal tabular-nums">{t("{value1} of 155", { value1: (p.outline?.meta ?? "").length })}</span></span><textarea aria-label={t("Meta description")} rows={3} disabled={!review} defaultValue={p.outline?.meta ?? ""} onBlur={(e) => act.setMeta(p.id, e.target.value)} className="rounded-lg bg-background-secondary-default px-2.5 py-2 text-body-2-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" /></label>
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}

/** One block of the article: edit in place (saved on leaving it), comment on it. */
function BlockView({ p, b, editable, commenting, onComment, note }: { p: Page; b: Block; editable: boolean; commenting: boolean; onComment: () => void; note: ReactNode }) {
  // Numbered steps show their own numbers, and keep them when edited.
  const steps = b.kind === "list" && b.text.split("\n").filter(Boolean).every((x) => /^\s*\d+[.)]\s/.test(x)); const List = steps ? "ol" : "ul";
  const save = (el: HTMLElement) => { const said = el.innerText.trim(); const t = steps ? said.split("\n").filter((x) => x.trim()).map((x, i) => `${i + 1}. ${x.trim()}`).join("\n") : said; if (t && t !== b.text) act.editBlock(p.id, b.id, t); };
  const cls = cx("rounded-md outline-none", editable && "focus:bg-background-secondary-default/70", b.changed && "bg-accent-500/[0.06]", /\[NEED:/.test(b.text) && "bg-[color:var(--gtm-amber-bg)]");
  const edit = editable ? { contentEditable: true as const, suppressContentEditableWarning: true, onBlur: (e: React.FocusEvent<HTMLElement>) => save(e.currentTarget) } : {};
  // The page's links, on the words publishing puts them on.
  const linked = (text: string): ReactNode => {
    const places: [string, string][] = [];
    const all = helpers.current(p).blocks; const before = all.slice(0, all.findIndex((x) => x.id === b.id)).filter((x) => x.kind === "p" || x.kind === "list");
    const parts = linker((p.outline?.linksOut ?? []).filter((l) => !before.some((x) => x.text.includes(l.anchor))), (a, u) => { places.push([a, u]); return `\u0000${places.length - 1}\u0000`; })(text, b).split("\u0000");
    return places.length ? parts.map((x, i) => (i % 2 ? <a key={i} href={places[Number(x)]![1]} title={places[Number(x)]![1]} onClick={(e) => e.preventDefault()} className="text-accent-600 underline">{places[Number(x)]![0]}</a> : x)) : text;
  };
  // Typing in it changes the page under React: once saved, the block is drawn afresh.
  const fresh = `${b.text}|${(p.outline?.linksOut ?? []).filter((l) => l.placed && b.text.includes(l.anchor)).map((l) => l.url).join()}`;
  const rows = b.kind === "table" ? tableRows(b.text) : [];
  const body = b.kind === "h2" ? <h2 id={`b-${b.id}`} {...edit} className={cx("pt-2 text-[22px] leading-snug font-semibold text-text-primary", cls)}>{b.text}</h2>
    : b.kind === "list" ? <List key={fresh} {...edit} className={cx(steps ? "list-decimal" : "list-disc", "ps-6 text-[17px] leading-[1.7] text-text-primary", cls)}>{b.text.split("\n").filter(Boolean).map((x, i) => <li key={i}>{linked(x.replace(steps ? /^\s*\d+[.)]\s*/ : /^\s*(?:[-•]\s*|\*\s+)/, ""))}</li>)}</List>
    : b.kind === "image" ? <figure className="flex flex-col gap-1"><div className="flex aspect-[16/9] items-center justify-center rounded-xl bg-background-secondary-default text-body-2-regular text-text-tertiary">{b.img?.alt ?? t("Picture")}</div>{b.img?.caption && <figcaption className="text-body-2-regular text-text-tertiary">{b.img.caption}</figcaption>}</figure>
    : rows.length ? <div className="overflow-x-auto"><table className="w-full border-collapse text-body-regular text-text-primary"><thead><tr>{rows[0]!.map((c, i) => <th key={i} className="border-b border-separator-border px-3 py-2 text-start font-medium">{c}</th>)}</tr></thead><tbody>{rows.slice(1).map((r, i) => <tr key={i}>{r.map((c, j) => <td key={j} className="border-b border-separator-border px-3 py-2">{c}</td>)}</tr>)}</tbody></table></div>
    : b.kind === "table" ? <pre className="overflow-x-auto rounded-xl bg-background-secondary-default p-3 text-body-2-regular text-text-primary">{b.text}</pre>
    : <p key={fresh} {...edit} className={cx("text-[17px] leading-[1.7] whitespace-pre-line text-text-primary", cls)}>{linked(b.text)}</p>;
  return (
    <div className="group relative">
      {body}
      {editable && <button type="button" aria-label={t("Comment on this")} title={t("Comment on this")} onClick={onComment} className={cx("absolute -end-10 top-0 hidden size-8 cursor-pointer items-center justify-center rounded-full text-foreground-icon-tertiary hover:bg-background-secondary-hover lg:flex", commenting ? "opacity-100" : "opacity-0 group-hover:opacity-100")}><RiChat3Line className="size-4" aria-hidden /></button>}
      {editable && <button type="button" onClick={onComment} className="mt-1 text-body-2-medium text-text-tertiary lg:hidden">{t("Comment")}</button>}
      {note && <div className="mt-2">{note}</div>}
    </div>
  );
}

function CheckRow({ p, f, editable }: { p: Page; f: Page["flags"][number]; editable: boolean }) {
  const s = useStore();
  const [why, setWhy] = useState(""); const [ignore, setIgnore] = useState(false); const [fact, setFact] = useState("");
  const tone = f.level === "red" ? "amber" : "neutral";
  const head = <span className="flex items-start gap-2"><Status size="sm" tone={tone} className="w-16 shrink-0 justify-center">{f.level === "red" ? t("Must fix") : t("Better")}</Status><span className="text-body-2-regular text-text-primary">{f.kind === "Customer result needed" ? t("This section needs a real result from one of your customers. We never make one up.") : f.text}</span></span>;
  if (!editable) return <li className="border-b border-separator-border py-2.5 pe-3 last:border-b-0">{head}</li>;
  if (f.kind === "Customer result needed") return (
    <li className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
      {head}
      {s.proof.filter((x) => x.type === "case study" || x.type === "number").slice(0, 3).map((x) => <button key={x.id} type="button" onClick={() => act.answerExampleFlag(p.id, f.id, x.fact)} className="ms-[72px] rounded-lg bg-background-secondary-default px-2.5 py-1.5 text-start text-body-2-regular text-text-primary hover:bg-background-secondary-hover">{x.fact}</button>)}
      <div className="ms-[72px] flex flex-col gap-2"><input aria-label={t("Your customer's result")} value={fact} onChange={(e) => setFact(e.target.value)} placeholder={t("[Customer] went from [before] to [after]")} className="h-10 rounded-lg bg-background-secondary-default px-2.5 text-body-2-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />
        <span className="flex flex-wrap gap-1"><Button size="small" disabled={!fact.trim() || /\[/.test(fact)} onClick={() => act.answerExampleFlag(p.id, f.id, fact)}>{t("Add your result")}</Button><Quiet onClick={() => act.removePlaceholder(p.id, f.id)}>{t("No result yet: remove the section")}</Quiet></span></div>
    </li>
  );
  return (
    <li className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
      {head}
      {!ignore ? <span className="ms-[72px] flex gap-1"><Quiet className="!px-0 text-accent-600" onClick={() => act.fixFlag(p.id, f.id)}>{t("Fix it")}</Quiet><Quiet onClick={() => setIgnore(true)}>{t("Ignore")}</Quiet></span>
        : <span className="ms-[72px] flex flex-col gap-2"><input autoFocus aria-label={t("Why it's fine")} value={why} onChange={(e) => setWhy(e.target.value)} placeholder={t("Why it's fine (kept in the history)")} className="h-10 rounded-lg bg-background-secondary-default px-2.5 text-body-2-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" /><span className="flex gap-1"><Button size="small" variant="secondary" disabled={!why.trim()} onClick={() => act.dismissFlag(p.id, f.id, why)}>{t("Ignore it")}</Button><Quiet onClick={() => setIgnore(false)}>{t("Cancel")}</Quiet></span></span>}
    </li>
  );
}

function NoteRow({ p, n }: { p: Page; n: Note }) {
  const [reply, setReply] = useState("");
  return (
    <div className="flex gap-2 rounded-2xl bg-background-primary-default p-3">
      <PersonAvatar name={t("You")} size="xs" />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        {n.quote && <span className="text-body-2-regular text-text-tertiary">“{n.quote.slice(0, 60)}{n.quote.length > 60 ? "…" : ""}”</span>}
        <span className="text-body-2-regular text-text-primary">{n.text.split(" → ")[0]}{!n.blockId ? <span className="text-text-tertiary"> {t("· whole page")}</span> : null}</span>
        {n.status === "draft" && <span className="flex items-center gap-2 text-body-2-regular text-text-tertiary">{t("Not sent yet")}<Quiet onClick={() => act.removeNote(p.id, n.id)}>{t("Delete")}</Quiet></span>}
        {n.status === "sent" && <span className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RunningDot />{t("Your AI is on it")}</span>}
        {["changed", "differently", "declined", "needs", "nochange"].includes(n.status) && <span className="text-body-2-regular text-text-secondary">{t("Your AI: {value1}", { value1: n.reply })}</span>}
        {["changed", "differently", "nochange", "declined"].includes(n.status) && <span className="flex flex-wrap gap-1">{n.status === "declined" && <Quiet onClick={() => act.forceNote(p.id, n.id)}>{t("Change it anyway")}</Quiet>}<Quiet onClick={() => act.noteOk(n.id)}>{n.status === "declined" ? t("Keep as is") : t("Resolve")}</Quiet></span>}
        {n.status === "needs" && <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (reply.trim()) { act.answerNeeds(p.id, n.id, reply); setReply(""); } }}><input aria-label={t("Your answer")} value={reply} onChange={(e) => setReply(e.target.value)} placeholder={t("Your answer")} className="h-9 min-w-0 flex-1 rounded-lg bg-background-secondary-default px-2.5 text-body-2-regular outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring" /><Button size="small" variant="secondary" type="submit">{t("Send")}</Button></form>}
        {n.status === "ok" && <Status size="sm" tone="good" className="self-start">{t("Resolved")}</Status>}
      </div>
    </div>
  );
}

/** Copies the draft's comment link (anyone with it can read and comment; no account). */
function ShareForComments({ id }: { id: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => { const url = `${window.location.origin}/agent/search/share/${id}`; void navigator.clipboard?.writeText(url).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 2000); }; // ui-timer: "Link copied" for 2 s
  return <Quiet onClick={copy} title={t("Anyone with the link can read the draft and leave comments; no account needed")}>{copied ? t("Link copied") : t("Share for comments")}</Quiet>;
}
