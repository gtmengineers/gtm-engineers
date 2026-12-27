"use client";
// Tools › AI readiness: can AI search and agents find and read the site? Pass / fix / check per item, why in the hover,
// and "Draft …" for the fixes we can write (robots.txt lines, JSON-LD from facts; llms.txt by the person's own AI).
// Live reads the real site (/api/search/readiness, a day's cache); the demo grades a made-up site with the same grader.
import Link from "next/link";
import { useEffect, useMemo, useState } from "react";
import { Empty, PageHeader, Section, Skel, SkelTable, Status } from "@/components/ui";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { grade, GROUP_ORDER, jsonLdDraft, llmsSkeleton, robotsDraft, type FixKind, type Item, type Raw, type Readiness } from "@/lib/readiness";

type Draft = { kind: FixKind; text: string; by: "facts" | "your-ai" | "template"; note?: string; where: string };
const FIX_LABEL: Record<FixKind, string> = { robots: "Draft robots.txt lines", llms: "Draft llms.txt", jsonld: "Draft markup" };
const TONE: Record<Item["status"], "good" | "bad" | "warn" | "mute"> = { pass: "good", fix: "bad", warn: "warn", info: "mute", unknown: "mute" };
const WORD: Record<Item["status"], string> = { pass: "Pass", fix: "Fix", warn: "Check", info: "Info", unknown: "Couldn't check" };
const when = (iso: string) => new Date(iso).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });

/** The demo site: Fernway, with a few real-world problems so every state shows. */
export function demoRaw(site = "fernway.io"): Raw {
  const host = site.replace(/^www\./, ""); const home = `https://www.${host}/`;
  const page = (path: string, words: number, types: string[], extra: Partial<Raw["pages"][number]> = {}) => ({ url: `https://www.${host}${path}`, status: 200, words, title: `${path === "/" ? "Fernway · Contract software for lean legal teams" : path}`, description: "Draft, review and sign contracts in one place.", types, canonical: `https://www.${host}${path}`, ...extra });
  return {
    site: host, home,
    hosts: [{ from: `https://${host}/`, to: home, status: 200, hops: 1 }, { from: `https://www.${host}/`, to: home, status: 200, hops: 0 }, { from: `http://${host}/`, to: home, status: 200, hops: 2 }],
    robots: { status: 200, text: "User-agent: *\nAllow: /\n\nUser-agent: GPTBot\nDisallow: /\n\nUser-agent: CCBot\nDisallow: /\n\nUser-agent: PerplexityBot\nDisallow: /\n\nSitemap: https://www.fernway.io/sitemap.xml\n" },
    llms: { status: 404, text: "" }, llmsFull: { status: 404, bytes: 0 },
    sitemap: { pages: 48, files: 2, inRobots: true, list: ["/", "/pricing", "/product/contract-review", "/product/e-signature", "/about", "/blog/contract-review-checklist", "/blog/nda-template", "/customers"].map((p) => `https://www.${host}${p}`) },
    pages: [page("/", 640, ["Organization", "WebSite"], { ms: 820, ttfb: 310, kb: 96 }), page("/pricing", 410, []), page("/product/contract-review", 38, []), page("/about", 520, []), page("/blog/contract-review-checklist", 1850, ["BlogPosting"])],
    homeHtml: { ogTitle: "Fernway", ogImage: `https://www.${host}/og.png`, ogDescription: "Contract software", twitterCard: "summary_large_image", lang: "en", sameAs: ["https://www.linkedin.com/company/fernway"], profiles: ["https://www.linkedin.com/company/fernway", "https://x.com/fernway"] },
    firewall: [{ bot: "OAI-SearchBot", status: 200 }, { bot: "Claude-SearchBot", status: 200 }, { bot: "PerplexityBot", status: 403 }],
  };
}

function Copy({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  return <button className="btn small" onClick={() => { void navigator.clipboard.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1600); }); }}>{done ? "Copied" : "Copy"}</button>;
}

/** Plain words on screen; the technical detail stays in the hover. */
const BOT_NAMES: [RegExp, string][] = [[/OAI-SearchBot|ChatGPT-User/g, "ChatGPT"], [/PerplexityBot|Perplexity-User/g, "Perplexity"], [/Claude-SearchBot|Claude-User/g, "Claude"], [/GPTBot/g, "OpenAI training"], [/CCBot/g, "Common Crawl"], [/Google-Extended/g, "Google AI training"], [/ClaudeBot/g, "Anthropic training"], [/Applebot-Extended/g, "Apple AI training"]];
function plainDetail(d: string): string {
  let t = d; for (const [re, n] of BOT_NAMES) t = t.replace(re, n);
  return t.replace(/ \((401|403|429|503)\)/g, "").replace(/check your CDN's AI bot setting/, "ask whoever runs your website to let AI assistants in").replace(/No robots\.txt file/g, "No bot rules").replace(/Couldn't load robots\.txt/g, "Couldn't load your bot rules").replace(/robots\.txt/g, "your bot rules").replace(/\bnoindex\b/g, "hidden from search").replace(/ without scripts/, " to AI");
}

export function AiReadiness({ tabs }: { tabs?: React.ReactNode } = {}) {
  const s = useStore(); const site = s.context?.site ?? ""; const live = isLive();
  const [r, setR] = useState<Readiness | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<string | null>(null); const [bots, setBots] = useState(false);
  const [drafts, setDrafts] = useState<Partial<Record<FixKind, Draft | "busy" | { error: string }>>>({});
  const demo = useMemo(() => (live ? null : grade(demoRaw(site || "fernway.io"), new Date(Date.now() - 2 * 3600_000).toISOString())), [live, site]);

  const load = (force = false) => {
    if (!live) { setBusy(true); setTimeout(() => { setR(grade(demoRaw(site || "fernway.io"))); setBusy(false); }, 1200); return; }
    if (!site) return; setBusy(true); setErr("");
    fetch(`/api/search/readiness?domain=${encodeURIComponent(site)}${force ? "&force=1" : ""}`, { cache: "no-store" })
      .then(async (x) => { const j = await x.json().catch(() => ({})); if (x.ok && j.data) setR(j.data); else setErr(j.error ?? "Couldn't read your site · try again"); })
      .catch(() => setErr("You're offline")).finally(() => setBusy(false));
  };
  useEffect(() => { if (live) load(); else setR(demo); }, [live, site]); // eslint-disable-line react-hooks/exhaustive-deps

  const makeDraft = async (kind: FixKind, id: string) => {
    setOpen(id);
    if (drafts[kind] && drafts[kind] !== "busy" && !("error" in (drafts[kind] as object))) return;
    setDrafts((d) => ({ ...d, [kind]: "busy" }));
    if (!live && r) {
      const brand = { company: s.context?.company || "Fernway", site: r.site, pitch: s.context?.pitch, offerings: s.context?.offerings ?? [] };
      await new Promise((x) => setTimeout(x, kind === "llms" ? 1600 : 500));
      const text = kind === "robots" ? robotsDraft(r) : kind === "jsonld" ? jsonLdDraft(r, brand) : llmsSkeleton(brand, (r.raw.sitemap.list ?? []).map((url) => ({ url })));
      setDrafts((d) => ({ ...d, [kind]: { kind, text, by: kind === "llms" ? "your-ai" : "facts", where: kind === "robots" ? "Add these lines to the top of robots.txt at your site's root" : kind === "jsonld" ? "Paste into the <head> of your home page" : "Save as llms.txt at your site's root, next to robots.txt" } }));
      return;
    }
    const x = await fetch("/api/search/readiness", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ domain: site, fix: kind }) }).catch(() => null);
    const j = x ? await x.json().catch(() => ({})) : {};
    setDrafts((d) => ({ ...d, [kind]: x?.ok ? j.draft : { error: j.error ?? "Couldn't make that draft · try again" } }));
  };

  if (live && !site) return <><PageHeader title="AI visibility" />{tabs}<Empty icon="sparkles" title="Add your website first" action={<Link className="btn" href="/search/settings">Open settings</Link>} /></>;
  const actions = <button className="btn" disabled={busy} onClick={() => load(true)}>{busy ? <><span className="spin" />Checking…</> : "Check again"}</button>;
  if (!r) return <><PageHeader title="AI visibility" sub={err || `Reading ${site}`} actions={actions} />{tabs}{err ? <Empty icon="sparkles" title="Couldn't read your site" text={err} /> : <div className="col" style={{ gap: 16 }}><Skel w={260} h={20} /><SkelTable rows={6} cols={3} /></div>}</>;

  const fixes = r.items.filter((i) => i.status === "fix").length;
  return (
    <>
      <PageHeader title="AI visibility" sub={<span title="Read like an AI crawler would: robots.txt, llms.txt, your sitemap, and a few key pages without JavaScript">{r.site} · checked {when(r.at)}</span>} actions={actions} />{tabs}
      <div className="rd-score card">
        <div><span className="rd-n">{r.pass}</span><span className="dim"> of {r.total} pass</span></div>
        <div className="obar grow" style={{ height: 8, margin: 0 }}><i style={{ width: `${Math.round((r.pass / Math.max(1, r.total)) * 100)}%`, background: "var(--ok)" }} /></div>
        <span className="small dim">{fixes ? `${fixes} to fix` : "Nothing to fix"}</span>
      </div>
      {GROUP_ORDER.map((g) => {
        const items = r.items.filter((i) => i.group === g); if (!items.length) return null;
        return (
          <Section key={g} title={g} action={g === "AI crawlers" ? <button className="linkbtn small" onClick={() => setBots(!bots)}>{bots ? "Hide bots" : "See each bot"}</button> : undefined}>
            <div className="lst">
              {items.map((i) => {
                const d = i.fix ? drafts[i.fix] : undefined;
                return (
                  <div key={i.id}>
                    <div className="lrow rd-row">
                      <span className={`rd-dot ${i.status}`} aria-hidden>{i.status === "pass" ? "✓" : i.status === "info" ? "i" : i.status === "unknown" ? "?" : "!"}</span>
                      <span className="grow col" style={{ gap: 2, minWidth: 0 }}>
                        <span className="rd-label" title={i.why}>{i.label}</span>
                        <span className="small dim rd-detail" title={i.detail}>{plainDetail(i.detail)}</span>
                      </span>
                      <Status tone={TONE[i.status]}>{WORD[i.status]}</Status>
                      {i.fix && <button className="btn small" onClick={() => (open === i.id ? setOpen(null) : void makeDraft(i.fix!, i.id))}>{open === i.id ? "Hide" : FIX_LABEL[i.fix]}</button>}
                    </div>
                    {open === i.id && i.fix && (
                      <div className="rd-draft">
                        {d === "busy" || !d ? <div className="small dim row" style={{ gap: 8 }}><span className="spin" />{i.fix === "llms" ? "Your AI is writing it…" : "Making it…"}</div>
                          : "error" in d ? <div className="small rd-bad">{d.error}</div>
                          : <>
                            <div className="spread small"><span className="dim">{d.where}{d.by === "your-ai" ? " · written by your AI" : ""}</span><Copy text={d.text} /></div>
                            {d.note && <div className="small" style={{ color: "var(--wn)" }}>{d.note}{/Connect your AI/.test(d.note) && <> · <Link href="/settings/your-ai">Connect your AI</Link></>}</div>}
                            <pre>{d.text}</pre>
                          </>}
                      </div>
                    )}
                    {g === "AI crawlers" && i.id === "bots-search" && bots && (
                      <div className="rd-bots"><table className="dt"><thead><tr><th>Bot</th><th>Who</th><th>What it's for</th><th>Your robots.txt</th></tr></thead>
                        <tbody>{r.bots.map((b) => <tr key={b.token}><td><code>{b.token}</code></td><td>{b.owner}</td><td className="dim">{b.what}</td><td>{b.allowed ? <span className="rd-ok">Allowed</span> : <span className={b.kind === "training" ? "dim" : "rd-bad"}>Blocked</span>}</td></tr>)}</tbody></table></div>
                    )}
                  </div>
                );
              })}
            </div>
          </Section>
        );
      })}
      <p className="tiny dim" style={{ marginTop: 8 }}>Free: we read your public files only. Checked again daily when you open this page.</p>
    </>
  );
}

/** One line for Search home: the score and the first thing to fix (live: only a saved check, never a new read). */
export function ReadinessLine() {
  const s = useStore(); const site = s.context?.site ?? ""; const live = isLive();
  const [r, setR] = useState<Readiness | null | "none">(null);
  useEffect(() => {
    if (!live) { setR(grade(demoRaw(site || "fernway.io"))); return; }
    if (!site) return; let on = true;
    fetch(`/api/search/readiness?domain=${encodeURIComponent(site)}&cached=1`, { cache: "no-store" }).then((x) => x.json()).then((j) => on && setR(j.data ?? "none")).catch(() => on && setR("none"));
    return () => { on = false; };
  }, [live, site]);
  if (!r) return null;
  if (r === "none") return <div className="connline small"><span className="dim">Can AI search read your site?</span><Link className="btn small" href="/tools/ai-readiness">Check AI readiness</Link></div>;
  const first = r.items.find((i) => i.status === "fix");
  return (
    <div className="connline small">
      <span title={first ? `First to fix: ${first.label}` : undefined}><b>AI readiness</b> <span className="dim">· {r.pass} of {r.total} pass{first ? ` · ${r.items.filter((i) => i.status === "fix").length} to fix` : ""}</span></span>
      <Link className="btn small" href="/tools/ai-readiness">{first ? "See fixes" : "Open checklist"}</Link>
    </div>
  );
}
