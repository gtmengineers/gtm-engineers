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
import { Group, Primary, Row, Warn } from "./ui";

const errOf = (e: unknown) => (e instanceof Error && e.message ? tx(e.message) : t("That didn't work. Try again."));

/** Start a tool's sign-in: its page opens in the browser. True when it's on at once (nothing to sign in to). */
export async function connectTool(x: Pick<DirectoryTool, "slug" | "name" | "row">): Promise<boolean> {
  const r = x.row ? await runAction("frame.connectTool", { id: x.row }) : await runAction("tools.connectApp", { slug: x.slug });
  if (r.state === "link" && r.url) { window.open(r.url, "_blank", "noopener"); toast(t("Sign in to {name} in the page that opened, then come back", { name: x.name })); return false; }
  if (r.state === "on") { toast(t("{name} is connected", { name: x.name }), { status: "success" }); return true; }
  window.dispatchEvent(new Event(OPEN_SIGNINS));
  return false;
}

function Mark({ x }: { x: DirectoryTool }) {
  const [bad, setBad] = useState(false);
  return x.logo && !bad ? <img src={x.logo} alt="" width={24} height={24} loading="lazy" referrerPolicy="no-referrer" onError={() => setBad(true)} className="size-6 shrink-0 rounded-md bg-white object-contain p-0.5 ring-1 ring-border-button-default" />
    : <span aria-hidden className="flex size-6 shrink-0 items-center justify-center rounded-md bg-background-tertiary-default text-body-2-medium text-text-secondary">{x.name.slice(0, 1)}</span>;
}

/** `mine`: the app's own rows (HubSpot, Clarity…) that match what's typed; `onFind` tells the screen, so its list steps aside. */
export function AllTools({ onChange, mine, onFind }: { onChange?: () => void; mine?: ReactNode[]; onFind?: (q: string) => void }) {
  const signIns = (useView("frame.keys").data?.rows ?? []).some((k) => String(k.tool).toLowerCase() === "composio");
  const [q, setQ] = useState("");
  const [d, setD] = useState<{ rows: DirectoryTool[]; next?: string | null; total: number; for?: string } | null>(null);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(""); const [more, setMore] = useState(false);
  // Browsing all of them is a click; finding one is just typing.
  const [browse, setBrowse] = useState(false);
  // A tool with a row of its own on this screen shows once, as that row.
  // While a search is on its way, only what already matches stays: never a tool that wasn't asked for.
  const looking = !!d && (d.for ?? "") !== q;
  const rows = (q || browse ? (d?.rows ?? []) : []).filter((x) => !(q && mine?.length && x.row) && (!looking || x.name.toLowerCase().includes(q.trim().toLowerCase())));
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
  return (
    <div data-all-tools="">
      <Group title={d && !q ? t("All tools · {count}", { count: d.total.toLocaleString("en-US") }) : t("All tools")}>
        <div className="py-2 pe-3">
          <label className="flex h-11 items-center gap-2 rounded-full bg-background-primary-default px-3 ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring">
            <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
            <input type="search" aria-label={t("Find a tool")} placeholder={t("Find a tool, like Gmail or Notion")} value={q} onChange={(e) => { setQ(e.target.value); onFind?.(e.target.value.trim()); }} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
          </label>
        </div>
        {err && <div className="pb-2 pe-3"><Warn>{err}</Warn></div>}
        {q.trim() && mine}
        {(!d || (looking && !rows.length)) && !err && q && <Row label={t("Loading…")} />}
        {d && !q && <div className="pb-2"><Primary label={browse ? t("Hide the list") : t("Browse all")} variant="ghost" onClick={() => setBrowse(!browse)} /></div>}
        {rows.map((x) => (
          <Row key={x.slug} label={<span className="flex items-center gap-2"><Mark x={x} /><span>{x.name}</span></span>} sub={x.about}>
            {x.on ? <span className="text-body-2-regular text-text-tertiary">{t("Connected")}</span>
              : x.how === "own-app" ? <span className="text-body-2-regular text-text-tertiary">{t("Needs your own developer app")}</span>
              : <Primary label={t("Connect")} variant="ghost" busy={busy === x.slug} disabled={!!busy} onClick={() => void go(x)} />}
          </Row>
        ))}
        {d && !looking && !d.rows.length && !err && !(q && mine?.length) && <Row label={t("No tool matches.")} sub={t("If it speaks MCP, add it by address with Add a tool.")} />}
        {d?.next && !looking && rows.length > 0 && <div className="py-2"><Primary label={t("Show more")} variant="ghost" busy={more} disabled={more} onClick={() => void load()} /></div>}
      </Group>
    </div>
  );
}
