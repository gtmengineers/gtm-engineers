"use client";
import { t, tx, msg } from "@/lib/i18n";

// Publishing and setup states Phase A adds (flows.md F9, F12, F4, F2, F11): the page panel after publishing to
// WordPress / Webflow (live, with Unpublish: Q5 A) / GitHub (PR open, closed), a live check that keeps failing,
// a publish error in the tool's words, the download checklist with "Paste its live address"; Setup's GitHub repo
// picker, WordPress form, Webflow collection pick, the test page; Your AI inside the frame; Repurpose sent;
// Bring in from a link that failed; Upload a plan's rows and a private Google Sheet.
import { RiArrowRightUpLine, RiCheckLine, RiFileCopyLine, RiGitPullRequestLine, RiMoreLine, RiSearchLine } from "@remixicon/react";
import { useRef, useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { RunningDot, Status, useFrame } from "@/components/agent-ui/kit";
import { isLive } from "@/lib/mode";
import { act } from "../workspace";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Row } from "@/components/agent-frame/ui";
import { BrandMark } from "../logos";
import { PanelTitle, Primary, Quiet } from "../ui";
import { ARTICLE, COLLECTIONS, REPOS, UPLOAD_ROWS } from "./fixtures";

/** The demo article as a file (what the download state shows), saved by the browser. */
function downloadArticle(ext: "doc" | "html") {
  const body = `<h1>${ARTICLE.title}</h1>\n<p>${ARTICLE.intro}</p>\n${ARTICLE.sections.map((x) => `<h2>${x.h}</h2>\n<p>${x.p.replace(/\s*\[NEED:[^\]]*\]/, "")}</p>`).join("\n")}`;
  const html = `<!DOCTYPE html><html><head><meta charset="utf-8"><title>${ARTICLE.title}</title></head><body>${body}</body></html>`;
  const url = URL.createObjectURL(new Blob([html], { type: ext === "doc" ? "application/msword" : "text/html" }));
  const a = document.createElement("a"); a.href = url; a.download = `contract-renewal-checklist.${ext}`; a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

const field = "h-11 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-10";

/** The page panel's frame: title, keyword line, the step line with its slim bar, then the next-step section. */
export function PageShell({ title = ARTICLE.title, sub, step, of = 6, stage, children, extra }: { title?: string; sub?: string; step: number; of?: number; stage: string; children: ReactNode; extra?: ReactNode }) {
  return (
    <>
      <PanelTitle title={title} sub={<span className="tabular-nums">{sub ?? t("{value1} · 880 SV · KD 22", { value1: ARTICLE.kw })}</span>} right={<span className="flex size-9 items-center justify-center rounded-full text-foreground-icon-secondary max-lg:size-11" aria-hidden><RiMoreLine className="size-[18px]" /></span>} />
      <div className="flex flex-col gap-1.5 px-1" aria-label={t("Step {step} of {of}: {stage}", { step, of, stage })}>
        <span className="text-body-2-regular text-text-secondary"><span className="text-text-primary">{stage}</span> {t("· step {step} of {of}", { step, of })}</span>
        <span className="h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><i className="block h-full rounded-full bg-accent-500" style={{ width: `${(step / of) * 100}%` }} /></span>
      </div>
      <section className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">{children}</section>
      {extra}
    </>
  );
}
const Say = ({ children, tone }: { children: ReactNode; tone?: "amber" | "red" }) => <p className={cx("text-body-regular", tone === "amber" ? "text-text-secondary" : tone === "red" ? "text-text-secondary" : "text-text-primary")}>{children}</p>;
const Btns = ({ children }: { children: ReactNode }) => <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">{children}</div>;
const Where = ({ mark, rows }: { mark: string; rows: [string, ReactNode][] }) => (
  <Group title={<span className="inline-flex items-center gap-2"><BrandMark name={mark} size={18} />{t("Where it went")}</span>}>
    {rows.map(([l, v]) => <Row key={l} label={tx(l)} sub={v} />)}
  </Group>
);

/** After publishing: wordpress (G54), webflow (G55), pr (open, who merges), pr-closed (G56), live-failing (G57), error (G58), download (G59). */
export function PublishState({ variant }: { variant: string }) {
  const { openArtifact } = useFrame();
  const [unpub, setUnpub] = useState(false);
  const [addr, setAddr] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const [other, setOther] = useState(false);
  const download = <Primary label={t("Download instead")} variant="ghost" onClick={() => openArtifact("publish:download")} />;
  // What a button did (demo), with Undo; replaces the buttons it came from.
  const after = (node: ReactNode) => note ? <Done onUndo={() => setNote(null)}>{note}</Done> : node;
  switch (variant) {
    case "wordpress": return (
      <PageShell extra={<Where mark="WordPress" rows={[[t("Site"), "fernway.io (WordPress 6.7)"], [t("Post"), t("Draft #1842 · category Guides · author Sarah Kim")], [t("Address when live"), "fernway.io/guides/contract-renewal-checklist"]]} />} step={6} stage="Publish · saved as a draft in WordPress">
        <Say>{t("Saved as a draft in WordPress. Publish it there, then check it's live.")}</Say>
        <Btns><Primary label={t("Open the draft in WordPress")} href="https://fernway.io/wp-admin/post.php?post=1842" /><Primary label={t("Check it's live")} variant="secondary" onClick={() => openArtifact("publish:live-failing")} /></Btns>
      </PageShell>
    );
    case "webflow": return (
      <PageShell extra={<Where mark="Webflow" rows={[[t("Collection"), t("Guides · fernway.io")], [t("Fields filled"), t("Name, Slug, Body, Summary, SEO title, SEO description, Main image")], [t("Approved by"), t("Sarah Kim · Dec 6, 10:42")]]} />} step={6} stage={unpub ? t("Unpublished from Webflow") : t("Published live on fernway.io")}>
        {unpub ? <><Say>{t("Taken down from Webflow. The item is kept as a draft there.")}</Say><Btns><Primary label={t("Publish it again")} onClick={() => setUnpub(false)} /></Btns></> : <>
          <Say>{t("Published to Webflow. Check it's live on your site.")}</Say>
          <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RunningDot />{t("Checking fernway.io/guides/contract-renewal-checklist · first check in a minute")}</p>
          <Btns><Primary label={t("View the live page")} href="https://fernway.io/guides/contract-renewal-checklist" /><Primary label={t("Unpublish")} variant="secondary" onClick={() => setUnpub(true)} /></Btns>
        </>}
      </PageShell>
    );
    case "pr": return (
      <PageShell extra={<Where mark="GitHub" rows={[[t("Repository"), t("fernway/website · content/guides")], [t("Pull request"), <span key="pr" className="inline-flex items-center gap-1.5"><RiGitPullRequestLine className="size-3.5" aria-hidden />{t("#214 · Add guide: contract renewal checklist · open")}</span>], [t("Who merges"), t("Dev Patel · reminded daily, at most 3 times")]]} />} step={6} stage="Publish · waiting for your developer to merge">
        <Say>{t("Pull request opened. Waiting for Dev to merge · since Tue · emailed Tue, reminded today 9:00.")}</Say>
        {after(<Btns><Primary label={t("Open pull request")} href="https://github.com/fernway/website/pull/214" /><Primary label={t("Remind Dev")} variant="secondary" onClick={() => setNote(t("Reminded Dev · that was the last of 3 reminders"))} />{download}</Btns>)}
      </PageShell>
    );
    case "pr-closed": return (
      <PageShell extra={<Where mark="GitHub" rows={[[t("Repository"), t("fernway/website · content/guides")], [t("Pull request"), t("#214 · closed Dec 5")]]} />} step={6} stage="Publish · the pull request was closed">
        <Say tone="amber">{t("The pull request was closed without merging. Dev closed #214 on Dec 5: “Folder should be content/resources.”")}</Say>
        <Btns><Primary label={t("Open a new pull request")} onClick={() => openArtifact("publish:pr")} /><Primary label={t("Change the folder")} variant="secondary" onClick={() => openArtifact("setup:github")} />{download}</Btns>
      </PageShell>
    );
    case "live-failing": return (
      <PageShell step={6} stage="Publish · not live yet">
        <Say tone="amber">{t("Not live yet at fernway.io/guides/contract-renewal-checklist · checked 3 times · next check in 1 hour.")}</Say>
        <p className="text-body-2-regular text-text-secondary">{t("The page answers “404 Not found”. In WordPress it's still a draft: publish it there. After 24 hours of checks this becomes a Needs-you item; checks stop after 7 days.")}</p>
        {after(<Btns><Primary label={t("Check it now")} onClick={() => setNote(t("Checked just now · still “404 Not found” · next check in 1 hour"))} /><Primary label={t("Open the draft in WordPress")} variant="secondary" href="https://fernway.io/wp-admin/post.php?post=1842" />{!other && <Primary label={t("It's at another address")} variant="ghost" onClick={() => setOther(true)} />}</Btns>)}
        {other && <span className="flex flex-col gap-2 sm:flex-row"><input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Live address")} autoFocus value={addr} onChange={(e) => setAddr(e.target.value)} placeholder="https://fernway.io/…" className={field} /><Primary label={t("Check this address")} disabled={!/^https?:\/\/\S+\.\S+/.test(addr)} onClick={() => { setOther(false); setNote(t("Checking {value1} instead · first check in a minute", { value1: addr.replace(/^https?:\/\//, "") })); }} /></span>}
      </PageShell>
    );
    case "error": return (
      <PageShell step={6} stage="Publish · Webflow said no">
        <Say tone="amber">{t("Webflow said the collection needs a ‘Summary’ field. Add it in Webflow, then publish again.")}</Say>
        <p className="text-body-2-regular text-text-tertiary">{t("Webflow's words: “Validation failure: field ‘summary’ is required.” Nothing went live.")}</p>
        <Btns><Primary label={t("Publish again")} onClick={() => openArtifact("publish:webflow")} /><Primary label={t("Open Webflow")} variant="secondary" href="https://webflow.com/dashboard" />{download}</Btns>
      </PageShell>
    );
    default: return (
      <PageShell step={6} stage="Publish · download and paste it in">
        <Say>{t("Download it and paste it into your site. Then paste its live address here so the checks start.")}</Say>
        <Group title={t("Checklist")}>
          {[[t("Title"), ARTICLE.title], [t("Address"), "/guides/contract-renewal-checklist"], [t("SEO title"), t("Contract renewal checklist: 11 steps (2026)")], [t("Meta description"), t("Keep, renegotiate or leave: the 11 checks before any contract renews.")]].map(([l, v]) => <Row key={l} label={tx(l)} sub={v}>{copied === l ? <span className="text-body-2-regular text-text-tertiary">{t("Copied")}</span> : <Quiet title={t("Copy the {value1}", { value1: l.toLowerCase() })} onClick={() => { void navigator.clipboard?.writeText(v!); setCopied(l!); }}><RiFileCopyLine className="size-4" aria-hidden /></Quiet>}</Row>)}
        </Group>
        <Btns><Primary label={t("Download for Word")} onClick={() => downloadArticle("doc")} /><Primary label={t("Download HTML")} variant="secondary" onClick={() => downloadArticle("html")} /></Btns>
        <label className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{t("Paste its live address")}</span>
          <span className="flex flex-col gap-2 sm:flex-row"><input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Live address")} value={addr} onChange={(e) => setAddr(e.target.value)} placeholder="https://fernway.io/guides/…" className={field} /><Primary label={t("Start the checks")} disabled={!/^https?:\/\/\S+\.\S+/.test(addr)} onClick={() => setNote(t("Checking {value1} · first check in a minute", { value1: addr.replace(/^https?:\/\//, "") }))} /></span>
        </label>
        {note && <Done onUndo={() => setNote(null)}>{note}</Done>}
      </PageShell>
    );
  }
}

/** Setup sub-states: GitHub repo picker (G42), WordPress form + wrong password (G43), Webflow collection (G44), test page sent (G45), no repos. */
export function SetupState({ variant }: { variant: string }) {
  const [repo, setRepo] = useState("fernway/website");
  const [col, setCol] = useState(msg<string>("Guides"));
  const [q, setQ] = useState("");
  const { openArtifact } = useFrame();
  const [note, setNote] = useState<string | null>(null);
  const after = (node: ReactNode) => note ? <Done onUndo={() => setNote(null)}>{note}</Done> : node;
  const test = <Primary label={t("Send a test page")} variant="secondary" onClick={() => openArtifact("setup:test-sent")} />;
  if (variant === "github" || variant === "github-none") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={<span className="inline-flex items-center gap-2"><BrandMark name="GitHub" size={22} />{t("Pick the repository")}</span>} sub={t("Signed in to GitHub as fernway-dev · approved pages go in as pull requests")} />
      {variant === "github-none" ? (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3"><p className="text-body-regular text-text-secondary">{t("No repositories found on this GitHub account. Sign in with another one.")}</p><Btns><Primary label={t("Sign in with another account")} onClick={() => openArtifact("setup:github")} /><Primary label={t("Download instead")} variant="ghost" onClick={() => openArtifact("publish:download")} /></Btns></div>
      ) : <>
        <label className="focus-within:ring-2 focus-within:ring-border-focus-ring flex h-11 items-center gap-2 rounded-xl bg-background-secondary-default px-3"><RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden /><input aria-label={t("Search repositories")} value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Search 4 repositories")} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" /></label>
        <div role="radiogroup" aria-label={t("Repository")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
          {REPOS.filter((r) => !q || r.name.includes(q)).map((r) => (
            <button key={r.name} type="button" role="radio" aria-checked={repo === r.name} onClick={() => setRepo(r.name)} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
              <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", repo === r.name ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{repo === r.name && <span className="size-2 rounded-full bg-white" />}</span>
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{r.name}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} · updated {value2}", { value1: r.desc, value2: r.updated })}</span></span>
              {r.risky && <Status size="sm" tone="amber">{t("Product code")}</Status>}
            </button>
          ))}
        </div>
        {repo === "fernway/app" && <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{t("fernway/app looks like your product's code, not your website. Pick the site's repository.")}</p>}
        <label className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{t("Folder (optional)")}</span><input aria-label={t("Folder")} defaultValue="content/guides" className={field} /></label>
        {after(<Btns><Primary label={t("Use {repo}", { repo })} disabled={repo === "fernway/app"} onClick={() => setNote(t("Approved pages go to {repo} as pull requests", { repo }))} />{test}</Btns>)}
      </>}
    </div>
  );
  if (variant === "wordpress" || variant === "wordpress-error") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={<span className="inline-flex items-center gap-2"><BrandMark name="WordPress" size={22} />{t("Connect WordPress")}</span>} sub={t("Approved pages are saved as draft posts; you publish them in WordPress")} />
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        {([[t("Site address"), "https://fernway.io"], [t("Username"), "sarah"], [t("Application password"), "•••• •••• •••• ••••"]] as const).map(([l, v]) => <label key={l} className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{tx(l)}</span><input aria-label={tx(l)} defaultValue={v} type={l.includes("password") ? "password" : "text"} className={field} /></label>)}
        {variant === "wordpress-error" ? <p role="alert" className="text-body-2-regular text-text-secondary">{t("WordPress said the password is wrong. Use an application password: Users › Profile › Application passwords.")}</p>
          : <p className="text-body-2-regular text-text-tertiary">{t("Make one in WordPress: Users › Profile › Application passwords. Your normal password won't work.")}</p>}
        {after(<Btns><Primary label={t("Connect WordPress")} onClick={() => setNote(t("Connected to fernway.io as sarah · approved pages are saved as drafts"))} />{test}</Btns>)}
      </div>
    </div>
  );
  if (variant === "webflow") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={<span className="inline-flex items-center gap-2"><BrandMark name="Webflow" size={22} />{t("Pick the collection")}</span>} sub={t("Signed in to Webflow · fernway.io · approved pages go live on your site")} />
      <div role="radiogroup" aria-label={t("Collection")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {COLLECTIONS.map((c) => (
          <button key={c.name} type="button" role="radio" aria-checked={col === c.name} onClick={() => setCol(c.name)} className="flex min-h-14 cursor-pointer items-start gap-3 border-b border-separator-border py-2.5 pe-3 text-start last:border-b-0">
            <span className={cx("mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", col === c.name ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{col === c.name && <span className="size-2 rounded-full bg-white" />}</span>
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{t("{value1} · {value2} items", { value1: c.name, value2: c.items })}</span><span className="text-body-2-regular text-text-tertiary">{c.fields}</span></span>
            {c.ok ? <Status size="sm" tone="good">{t("Fits")}</Status> : <Status size="sm" tone="amber">{t("Asks 2")}</Status>}
          </button>
        ))}
      </div>
      {col === "Blog posts" && (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-regular text-text-secondary">{t("Blog posts need 2 more fields. Set them once; every page uses them.")}</p>
          {([[t("Author"), "Sarah Kim"], [t("Category"), t("Guides")]] as const).map(([l, v]) => <label key={l} className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{tx(l)}</span><input aria-label={tx(l)} defaultValue={v} className={field} /></label>)}
        </div>
      )}
      <p className="text-body-2-regular text-text-tertiary">{t("Filled for you: name, slug, body, summary, SEO title and description, main image.")}</p>
      {after(<Btns><Primary label={t("Use {col}", { col })} onClick={() => setNote(t("Approved pages go live in {col} on fernway.io", { col }))} />{test}</Btns>)}
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Where pages go")} sub={t("GitHub · fernway/website · content/guides")} />
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        <p className="flex items-center gap-2 text-body-medium text-text-primary"><RiCheckLine className="size-5 text-text-secondary" aria-hidden />{t("Test page sent as a pull request")}</p>
        <p className="text-body-regular text-text-secondary">{t("#213 “Test page from GTM Engineers” in fernway/website, folder content/guides. Close it without merging; nothing goes on your site.")}</p>
        {after(<Btns><Primary label={t("Open it")} href="https://github.com/fernway/website/pull/213" /><Primary label={t("Looks right")} variant="secondary" onClick={() => setNote(t("Set · approved pages go to fernway/website as pull requests"))} /></Btns>)}
      </div>
    </div>
  );
}

/** Your AI inside the frame: sign in with Claude / ChatGPT or paste a key; "stopped working" variant (G46). */
export function AiConnect({ variant }: { variant?: string }) {
  const [st, setSt] = useState<"pick" | "setting" | "done">("pick");
  const { openSettings } = useFrame();
  // Demo: connecting marks your AI connected in the store (waiting drafts start). Live: Settings › Your AI, in the frame.
  const finish = () => { if (isLive()) { openSettings("ai"); return; } act.connect("claude", true); setSt("done"); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Connect your AI")} sub={t("Your own Claude or ChatGPT writes the drafts, on your plan. We never write with ours.")} />
      {variant === "broken" && <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{t("Your AI key stopped working on Dec 5. Paste a new key or sign in again. 1 draft is waiting.")}</p>}
      {st === "done" ? <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3"><p className="flex items-center gap-2 text-body-medium text-text-primary"><RiCheckLine className="size-5 text-text-secondary" aria-hidden />{t("Claude connected as sarah@fernway.io")}</p><p className="text-body-regular text-text-secondary">{t("The waiting draft started: “Clause library guide”.")}</p></div>
        : st === "setting" ? <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">{[t("Start a private computer"), t("Install Claude"), t("Open the sign-in page")].map((x, i) => <p key={x} className="flex items-center gap-2 text-body-regular text-text-secondary">{i < 2 ? <RiCheckLine className="size-4 text-text-secondary" aria-hidden /> : <span className="size-4 shrink-0 rounded-full ring-2 ring-inset ring-separator-border" aria-hidden />}{x}</p>)}<Btns><Primary label={t("I've signed in")} onClick={finish} /></Btns></div>
        : <>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
            {([["Claude", t("Pro, Max or Team plan · about 15 seconds")], ["ChatGPT", t("Plus, Pro or Team plan · about 15 seconds")]] as const).map(([n, s]) => (
              <div key={n} className="flex min-h-[60px] flex-wrap items-center gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
                <BrandMark name={n} size={28} /><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("Sign in with {n}", { n })}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>
                <Primary label={t("Sign in with {n}", { n })} variant={n === "Claude" ? "primary" : "secondary"} onClick={() => (isLive() ? openSettings("ai") : setSt("setting"))} />
              </div>
            ))}
          </div>
          <details className="rounded-2xl bg-background-secondary-default px-3 py-2">
            <summary className="min-h-11 cursor-pointer content-center text-body-medium text-text-secondary">{t("Paste an API key instead")}</summary>
            <div className="flex flex-col gap-2 pb-2 sm:flex-row"><input aria-label={t("API key")} type="password" placeholder={t("sk-ant-… or sk-…")} className={field} /><Primary label={t("Connect")} onClick={finish} /></div>
          </details>
        </>}
    </div>
  );
}

/** Repurpose: sent to LinkedIn drafts + jump (G23) · AI not connected (G24). */
export function RepurposeState({ variant }: { variant: string }) {
  const { openArtifact } = useFrame();
  if (variant === "no-ai") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Repurpose: Contract approval workflow")} sub={t("Published Dec 2 · fernway.io/guides/contract-approval-workflow")} />
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        <p className="text-body-regular text-text-secondary">{t("Your own Claude or ChatGPT drafts the pieces from your article, on your plan. Connect it first; it's free and takes a minute.")}</p>
        <Btns><Primary label={t("Connect your AI")} onClick={() => openArtifact("ai-connect")} /></Btns>
      </div>
      <Group title={t("Pieces it can make")}>{[t("LinkedIn post"), t("LinkedIn carousel"), t("X thread"), t("Newsletter section"), t("White paper (PDF + sign-up page)")].map((x) => <Row key={x} label={x} sub={t("Waits for your AI")} />)}</Group>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Repurpose: Contract approval workflow")} sub={t("3 pieces · drafted by your AI · Dec 6")} />
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {([[t("LinkedIn post"), t("Sent to LinkedIn drafts · Dec 6 10:51"), "LinkedIn"], [t("LinkedIn carousel · 8 slides"), t("Sent to LinkedIn drafts · Dec 6 10:51"), "LinkedIn"], [t("Newsletter section"), t("Sent to the January issue"), t("Newsletter")]] as const).map(([textValue, s, to]) => (
          <div key={textValue} className="flex min-h-[60px] flex-wrap items-center gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{textValue}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>
            <Status size="sm" tone="good">{t("Sent")}</Status>
            <a href={to === "LinkedIn" ? "/agent/linkedin" : "/agent/newsletter"} className="inline-flex min-h-11 items-center gap-1 rounded-lg px-2 text-body-2-medium text-accent-600 hover:underline lg:min-h-8">{t("Open in {to}", { to })}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a>
          </div>
        ))}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Ironclad is named with your OK on the article; the pieces keep that yes. LinkedIn reviews each post before it goes out.")}</p>
    </div>
  );
}

/** Bring in an article from a link that couldn't be read (G20) · it's live already. */
export function ImportState({ variant }: { variant: string }) {
  const [note, setNote] = useState<string | null>(null);
  const [pasting, setPasting] = useState(false);
  const [text, setText] = useState("");
  const file = useRef<HTMLInputElement>(null);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Bring in an article")} sub={t("Paste, upload or link your article first")} />
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        <label className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{t("Link")}</span><input aria-label={t("Link")} defaultValue={variant === "live" ? "https://fernway.io/blog/saas-contracts" : "https://docs.google.com/document/d/1x…"} className={field} /></label>
        {variant === "live" ? <p className="text-body-2-regular text-text-secondary">{t("This is live at fernway.io/blog/saas-contracts. Publishing will update that page.")}</p>
          : <p role="alert" className="text-body-2-regular text-text-secondary">{t("Couldn't read that page: it needs a sign-in. Paste the text instead, or upload a .docx, .md or .html file.")}</p>}
        <label className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{t("Keyword")}</span><input aria-label={t("Keyword")} defaultValue="saas contract" className={field} /></label>
        {pasting && !note && <textarea aria-label={t("Article text")} autoFocus rows={6} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("Paste the article here")} className="rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />}
        <input ref={file} type="file" accept=".docx,.md,.html,.htm,.txt" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) setNote(t("Brought in {value1} · scoring it against the top 10", { value1: f.name })); }} />
        {note ? <Done onUndo={() => { setNote(null); setText(""); setPasting(false); }}>{note}</Done>
          : <Btns>{variant === "live" ? <><Primary label={t("Update that page")} onClick={() => setNote(t("Brought in · approving it updates fernway.io/blog/saas-contracts"))} /><Primary label={t("Publish at a new address")} variant="secondary" onClick={() => setNote(t("Brought in · approving it publishes at a new address"))} /></>
            : pasting ? <><Primary label={t("Bring it in")} disabled={!text.trim()} onClick={() => setNote(t("Brought in · scoring it against the top 10"))} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setPasting(false)} /></>
            : <><Primary label={t("Paste the text")} onClick={() => setPasting(true)} /><Primary label={t("Upload a file")} variant="secondary" onClick={() => file.current?.click()} /></>}</Btns>}
      </div>
    </div>
  );
}

/** Upload a plan: the rows to tick (G51) · a private Google Sheet (G53). */
export function UploadState({ variant }: { variant: string }) {
  const [on, setOn] = useState(UPLOAD_ROWS.map((r) => r.on));
  const { openArtifact } = useFrame();
  const [added, setAdded] = useState<string | null>(null);
  if (variant === "private") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Upload a plan")} sub={t("A file, a Google Sheet link, or paste the rows")} />
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        <label className="flex flex-col gap-1.5"><span className="text-body-medium text-text-secondary">{t("Google Sheet link")}</span><input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Google Sheet link")} defaultValue="https://docs.google.com/spreadsheets/d/1Qp…/edit" className={field} /></label>
        <p role="alert" className="text-body-2-regular text-text-secondary">{t("That Google Sheet is private. Share it with anyone with the link, or upload the file.")}</p>
        <Btns><Primary label={t("Try the link again")} onClick={() => openArtifact("upload:rows")} /><Primary label={t("Upload the file")} variant="secondary" onClick={() => openArtifact("upload")} /></Btns>
      </div>
    </div>
  );
  const pages = UPLOAD_ROWS.filter((r, i) => !r.to && on[i]).length;
  const other = UPLOAD_ROWS.filter((r, i) => r.to && on[i]).length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Q1 content plan.xlsx")} sub={t("6 rows read · titles cleaned into keywords · check them")}
        right={added ? undefined : <Primary label={t("Add {pages} to the plan", { pages })} disabled={!pages} onClick={() => setAdded(t("Added {pages} to the plan{value2}", { pages, value2: other ? ` · ${other} sent to their agents` : "" }))} />} />
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {UPLOAD_ROWS.map((r, i) => (
          <label key={r.id} className="flex min-h-[60px] cursor-pointer items-start gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <Checkbox isSelected={on[i]} onChange={(v) => setOn(on.map((x, j) => (j === i ? v : x)))} aria-label={r.raw} className="mt-0.5" />
            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="text-body-medium text-text-primary">{r.keyword || r.raw}</span>
              <span className="text-body-2-regular text-text-tertiary">{t("From “{value1}”", { value1: r.raw })}</span>
            </span>
            <span className="flex shrink-0 flex-col items-end gap-1"><Status size="sm" tone={r.to ? "neutral" : "neutral"}>{r.to ? t("To {value1}", { value1: r.to }) : r.type}</Status><span className="text-body-2-regular tabular-nums text-text-tertiary">{r.date}</span></span>
          </label>
        ))}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("LinkedIn and newsletter rows go to those agents as ideas; nothing posts or sends.")}</p>
      {added ? <Done onUndo={() => setAdded(null)}>{added}</Done> : (other > 0 ? <span className="px-1 text-body-2-regular text-text-tertiary">{t("+ {other} sent to their agents", { other })}</span> : null)}
    </div>
  );
}
