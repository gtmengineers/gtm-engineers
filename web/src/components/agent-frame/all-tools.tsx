"use client";
// Connections › All tools: search every tool that can be signed in to (1,500+), and connect it. One the app reads by
// itself uses its own row's sign-in; any other becomes a tool the agents can look things up in and, after a yes, change.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { RiSearchLine } from "@remixicon/react";
import { runAction, useView } from "@/lib/data/hooks";
import type { DirectoryTool } from "@/contracts/frame";
import { t, tx } from "@/lib/i18n";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { OPEN_SIGNINS } from "./live-jobs";
import { InGallery, ToolTile } from "./tool-tile";
import { Primary, Skeleton, Warn } from "./ui";

const errOf = (e: unknown) => (e instanceof Error && e.message ? tx(e.message) : t("That didn't work. Try again."));

/** Start a tool's sign-in: its page opens in the browser. True when it's on at once (nothing to sign in to). */
export async function connectTool(x: Pick<DirectoryTool, "slug" | "name" | "row">): Promise<boolean> {
  const r = x.row ? await runAction("frame.connectTool", { id: x.row }) : await runAction("tools.connectApp", { slug: x.slug });
  if (r.state === "link" && r.url) { window.open(r.url, "_blank", "noopener"); toast(t("Sign in to {name} in the page that opened, then come back", { name: x.name })); return false; }
  if (r.state === "on") { toast(t("{name} is connected", { name: x.name }), { status: "success" }); return true; }
  window.dispatchEvent(new Event(OPEN_SIGNINS));
  return false;
}

/** `own`: the app's own tools (HubSpot, Clarity…), `first` of them before Show more; then every other one. */
export function AllTools({ own, first, onChange, action }: { own: { id: string; name: string; node: ReactNode }[]; first: number; onChange?: () => void; action?: ReactNode }) {
  const signIns = (useView("frame.keys").data?.rows ?? []).some((k) => String(k.tool).toLowerCase() === "composio");
  const [q, setQ] = useState("");
  const [d, setD] = useState<{ rows: DirectoryTool[]; next?: string | null; total: number; for?: string } | null>(null);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(""); const [more, setMore] = useState(false);
  // The first few, then every one of them with Show more; finding one is just typing.
  const [browse, setBrowse] = useState(false);
  const find = q.trim().toLowerCase();
  const mine = own.filter((o) => o.name.toLowerCase().includes(find));
  // A tool with a card of its own here shows once, as that card. While a search is on its way, only what already matches
  // stays: never a tool that wasn't asked for.
  const looking = !!d && (d.for ?? "") !== q;
  const rows = (find || browse ? (d?.rows ?? []) : []).filter((x) => !mine.some((o) => o.id === x.row) && (!looking || x.name.toLowerCase().includes(find)));
  const [again, setAgain] = useState(0); const seq = useRef(0);
  // Typing waits a moment; an older answer never replaces a newer one.
  useEffect(() => {
    const n = ++seq.current;
    const id = setTimeout(() => { // ui-timer: search as you type
      runAction("tools.directory", { q }).then((r) => { if (n === seq.current) { setD({ ...r, for: q }); setErr(""); } }).catch((e) => { if (n === seq.current) setErr(errOf(e)); });
    }, q ? 250 : 0);
    return () => clearTimeout(id);
  }, [q, signIns, again]);
  // Back from a sign-in page: what's on now.
  useEffect(() => { const f = () => { setAgain((x) => x + 1); onChange?.(); }; window.addEventListener("focus", f); return () => window.removeEventListener("focus", f); }, [onChange]);
  // Picked before sign-ins are on: that one step opens, and the tool's own page follows by itself once the key is in.
  const want = useRef<DirectoryTool | null>(null);
  const go = async (x: DirectoryTool) => {
    if (!signIns) { want.current = x; toast(t("Connect Composio first, then {name} opens by itself", { name: x.name })); window.dispatchEvent(new Event(OPEN_SIGNINS)); return; }
    setBusy(x.slug); try { if (await connectTool(x)) { setAgain((n) => n + 1); onChange?.(); } } catch (e) { toast(t("Couldn't connect {name}", { name: x.name }), { description: errOf(e), status: "error" }); } setBusy(""); };
  const goRef = useRef(go); goRef.current = go;
  useEffect(() => { const x = want.current; if (!signIns || !x) return; want.current = null; void goRef.current(x); }, [signIns]);
  const load = async () => { if (!d?.next) return; const n = seq.current; setMore(true); try { const r = await runAction("tools.directory", { q, cursor: d.next }); if (n === seq.current) setD({ ...r, for: q, rows: [...d.rows, ...r.rows.filter((x) => !d.rows.some((y) => y.slug === x.slug))] }); } catch (e) { setErr(errOf(e)); } setMore(false); };
  const none = !!find && !mine.length && !rows.length;
  return (
    <div data-all-tools="" className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
      <label className="flex h-11 min-w-0 flex-1 basis-56 items-center gap-2 rounded-full bg-background-primary-default px-3.5 ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring">
        <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
        <input type="search" aria-label={t("Find a tool")} placeholder={d && !q ? t("Search {count} tools", { count: d.total.toLocaleString("en-US") }) : t("Search tools")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
      </label>
      {action}
      </div>
      {err && <Warn>{err}</Warn>}
      <div className="grid grid-flow-row-dense grid-cols-[repeat(auto-fill,minmax(min(100%,230px),1fr))] gap-2.5">
        {own.map((o, i) => mine.includes(o) && <InGallery key={o.id} late={!find && !browse && i >= first}>{o.node}</InGallery>)}
        <InGallery>{rows.map((x) => (
          <ToolTile key={x.slug} name={x.name} src={x.logo} line={x.on ? undefined : x.how === "own-app" ? t("Needs your own developer app") : x.about} on={x.on}>
            {x.on || x.how === "own-app" ? null : <Primary compact label={t("Connect")} variant="secondary" busy={busy === x.slug} disabled={!!busy} onClick={() => void go(x)} />}
          </ToolTile>
        ))}</InGallery>
      </div>
      {none && !err && (!d || looking ? <Skeleton rows={2} /> : <p className="px-1 text-body-regular text-text-secondary">{t("No tool matches.")} {t("If it speaks MCP, add it by address with Add a tool.")}</p>)}
      {!find && !browse ? <span className="self-center"><Primary compact label={t("Show more")} variant="secondary" onClick={() => setBrowse(true)} /></span>
        : d?.next && !looking && rows.length > 0 && <span className="self-center"><Primary compact label={t("Show more")} variant="secondary" busy={more} disabled={more} onClick={() => void load()} /></span>}
    </div>
  );
}
