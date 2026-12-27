"use client";
import { t, msg, tx } from "@/lib/i18n";

// Where approved pages go, in the kit for demo and live alike (replaces the old PublishPanel). One place, one
// wording. What each destination really does: GitHub = a pull request you merge, WordPress = a draft
// post you publish there, Webflow = the CMS item published live, Download = the files. Live GitHub and Webflow sign-ins
// are the workspace's connections, opened inside the frame (the Chief of staff's Connections panel); WordPress is the
// site, username and application password, checked by the server as before.
import { useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { ConfirmButton, Status } from "@/components/agent-ui/kit";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { cx } from "@/components/agent-ui/utils/cx";
import { isLive } from "@/lib/mode";
import { DEFAULT_ARTICLE_FOLDER } from "@/lib/article";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import type { State } from "@/lib/types";
import { Quiet } from "./ui";
import { BrandMark, publishMarkOf } from "./logos";

import { live as callLive } from "./live";
export const DEMO_REPO = "fernway/site";

/** "GitHub · fernway/site · pull requests", or "Download for now". */
export function publishWord(s: Pick<State, "connections">): { on: boolean; text: string } {
  const p = s.connections.publish;
  if (!p || p.kind === "export") return { on: false, text: t("Download for now") };
  if (p.kind === "github") return { on: !!p.repo, text: t("GitHub{value1} · pull requests", { value1: p.repo ? ` · ${p.repo}` : "" }) };
  if (p.kind === "wordpress") return { on: !!p.wpSite, text: t("WordPress{value1} · draft posts", { value1: p.wpSite ? ` · ${p.wpSite.replace(/^https?:\/\//, "")}` : "" }) };
  return { on: true, text: t("Webflow{value1} · published live", { value1: p.site ? ` · ${p.site}` : "" }) };
}

type K = "github" | "webflow" | "wordpress" | "export";
const OPTIONS: { k: K; name: string; how: string }[] = [ // data-ok: the publishing choices (UI options, not data)
  { k: "github", name: "GitHub", how: msg("A pull request for each approved page; it goes live when merged") },
  { k: "wordpress", name: "WordPress", how: msg("A draft post you publish in WordPress") },
  { k: "webflow", name: "Webflow", how: msg("A CMS item published live on your site") },
  { k: "export", name: msg("Download"), how: msg("HTML or Markdown to put on your site yourself") },
];
const field = "h-11 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10";

export function PublishSetup() {
  const s = useStore(); const live = isLive();
  const cur = publishWord(s);
  const [pick, setPick] = useState<K | null>(null);
  const inUse = (s.connections.publish?.kind ?? null) as K | null;
  const [repo, setRepo] = useState(s.connections.publish?.repo ?? (live ? "" : DEMO_REPO));
  const [folder, setFolder] = useState(s.connections.publish?.folder ?? DEFAULT_ARTICLE_FOLDER);
  const [merger, setMerger] = useState(s.connections.publish?.merger ?? "");
  const connections = () => window.location.assign("/agent?open=connections");
  return (
    <div className="flex flex-col gap-3">
      <div className="flex min-h-11 items-center gap-2 rounded-2xl bg-background-secondary-default px-3">
        <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Now")}</span>
        <span className="flex min-w-0 items-center gap-1.5">{publishMarkOf(s.connections.publish?.kind) && <BrandMark name={publishMarkOf(s.connections.publish?.kind)} size={16} />}<span className="truncate text-body-medium text-text-primary">{cur.text}</span></span>
      </div>
      <div role="radiogroup" aria-label={t("Where approved pages go")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {OPTIONS.map((o) => (
          <button key={o.k} type="button" role="radio" aria-checked={(pick ?? inUse) === o.k} onClick={() => setPick(o.k)} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
            {o.k !== "export" ? <BrandMark name={o.name} size={20} /> : <span className="size-5" aria-hidden />}
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{o.name}</span><span className="text-body-2-regular text-text-tertiary">{o.how}</span></span>
            {inUse === o.k ? <Status size="sm">{t("In use")}</Status> : <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", pick === o.k ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{pick === o.k && <span className="size-2 rounded-full bg-white" />}</span>}
          </button>
        ))}
      </div>
      {pick === "github" && (live && !s.connections.publish?.detected?.found && inUse !== "github" ? (
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3"><p className="text-body-regular text-text-secondary">{t("Sign in to GitHub once in Connections; we find your site's repository and blog folder.")}</p><div className="flex gap-2"><Button size="small" onClick={connections}>{t("Connect GitHub")}</Button><Quiet onClick={() => setPick(null)}>{t("Cancel")}</Quiet></div></div>
      ) : (
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <div className="flex flex-col gap-2 sm:flex-row"><input aria-label={t("Repository")} className={field} value={repo} onChange={(e) => setRepo(e.target.value)} placeholder={"owner/repo"} /><input aria-label={t("Folder")} className={field} value={folder} onChange={(e) => setFolder(e.target.value)} placeholder={"content/guides"} /></div>
          <input aria-label={t("Who merges the pull requests")} className={field} value={merger} onChange={(e) => setMerger(e.target.value)} placeholder={t("Who merges them (optional)")} />
          <div className="flex items-center gap-2"><Button size="small" disabled={!/^[\w.-]+\/[\w.-]+$/.test(repo)} onClick={() => { act.setPublish({ ...(s.connections.publish?.kind === "github" ? s.connections.publish : {}), kind: "github", repo, folder, branch: "main", merger: merger || undefined }); setPick(null); }}>{live ? t("Use this repository") : t("Connect GitHub (demo)")}</Button><Quiet onClick={() => setPick(null)}>{t("Cancel")}</Quiet></div>
        </div>
      ))}
      {pick === "wordpress" && <WordPressForm onDone={() => setPick(null)} />}
      {pick === "webflow" && (
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-regular text-text-secondary">{t("Each approved page becomes a CMS item, published live. You can unpublish it after.")}</p>
          <div className="flex gap-2">{live && inUse !== "webflow" ? <Button size="small" onClick={connections}>{t("Connect Webflow")}</Button> : <Button size="small" onClick={() => { act.setPublish({ kind: "webflow", site: s.context?.site ?? "yoursite.com", collection: t("Blog") }); setPick(null); }}>{live ? t("Use Webflow") : t("Connect Webflow (demo)")}</Button>}<Quiet onClick={() => setPick(null)}>{t("Cancel")}</Quiet></div>
        </div>
      )}
      {pick === "export" && <div className="flex items-center gap-2"><Button size="small" onClick={() => { act.setPublish({ kind: "export" }); setPick(null); }}>{t("Use download")}</Button><Quiet onClick={() => setPick(null)}>{t("Cancel")}</Quiet></div>}
    </div>
  );
}

/** WordPress: site, username and an application password; the server checks them (live), the demo keeps them. */
function WordPressForm({ onDone }: { onDone: () => void }) {
  const s = useStore(); const pub = s.connections.publish; const live = isLive();
  const [st, setSt] = useState<{ site: string; user: string; last4: string } | null | undefined>(live ? undefined : pub?.wpSite ? { site: pub.wpSite, user: pub.wpUser ?? "", last4: "" } : null);
  const [site, setSite] = useState(pub?.wpSite ?? (live ? "" : `https://${s.context?.site ?? "yoursite.com"}`)); const [user, setUser] = useState(pub?.wpUser ?? ""); const [pass, setPass] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [failed, setFailed] = useState(false);
  const [tries, setTries] = useState(0);
  useEffect(() => { if (!live) return; let on = true; setFailed(false); callLive("search.live.wordpress", {}).then(({ ok, body: j }) => { if (!on) return; if (ok) setSt(j?.wordpress ?? null); else setFailed(true); }).catch(() => on && setFailed(true)); return () => { on = false; }; }, [live, tries]);
  const keep = (w: { site: string; user: string } | null) => act.setPublish({ ...(pub ?? {}), kind: "wordpress", wpSite: w?.site, wpUser: w?.user });
  const connect = async () => {
    setErr("");
    if (!live) { const w = { site: site.trim(), user: user.trim() || "you", last4: pass.slice(-4) }; setSt(w); keep(w); setPass(""); onDone(); return; }
    setBusy(true);
    try {
      const r = await callLive("search.live.wordpressSave", { site, user, password: pass });
      const j = r.body ?? {};
      if (!r.ok || !j?.wordpress) { setErr(String(j?.error ?? t("Couldn't check WordPress right now"))); return; }
      setSt(j.wordpress); keep(j.wordpress); setPass(""); onDone();
    } finally { setBusy(false); }
  };
  const remove = async () => { if (live) await callLive("search.live.wordpressRemove", {}).catch(() => null); setSt(null); keep(null); };
  if (st === undefined) return failed ? <LoadFailed what={t("your WordPress connection")} onRetry={() => setTries((n) => n + 1)} /> : <Skeleton rows={1} />;
  if (st) return (
    <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default p-3">
      <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Drafts go to")} <b className="font-medium text-text-primary">{st.site.replace(/^https?:\/\//, "").replace(/\/$/, "")}</b> {"as"} <b className="font-medium text-text-primary">{st.user}</b>{st.last4 ? t(" · password ending {value1}", { value1: st.last4 }) : ""}</span>
      <ConfirmButton label={t("Disconnect WordPress")} question={t("Disconnect WordPress?")} yes={t("Disconnect")} onConfirm={() => void remove()} />
    </div>
  );
  return (
    <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
      <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("WordPress site")} className={field} placeholder="https://yoursite.com" value={site} onChange={(e) => setSite(e.target.value)} />
      <div className="flex flex-col gap-2 sm:flex-row"><input aria-label={t("Username")} className={field} autoComplete="off" placeholder={t("Username")} value={user} onChange={(e) => setUser(e.target.value)} /><input aria-label={t("Application password")} className={field} type="password" autoComplete="new-password" placeholder={t("Application password")} value={pass} onChange={(e) => setPass(e.target.value)} /></div>
      <p className="text-body-2-regular text-text-tertiary">{t("Make one in WordPress: Users › Profile › Application passwords. Your normal password won't work.")}</p>
      {err && <p role="alert" className="text-body-2-regular text-text-secondary">{tx(err)}</p>}
      <div className="flex items-center gap-2"><Button size="small" disabled={busy || !site.trim() || (live && (!user.trim() || pass.replace(/\s+/g, "").length < 16))} onClick={() => void connect()}>{busy ? t("Checking…") : live ? t("Connect WordPress") : t("Connect WordPress (demo)")}</Button><Quiet onClick={onDone}>{t("Cancel")}</Quiet></div>
    </div>
  );
}
