"use client";
// Outbound › ABM: Outbound's compact header and full-bleed
// table: what's waiting (one line, then clickable rows), what moved this week, the 1:1
// programs in flight, and the tiered target accounts (tier, stage, score with trend, committee coverage, program, owner).
// One quick action: Add accounts (from Outbound's accounts). Demo reads lib/abm.tsx; live reads /api/abm.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { Favicon, Spark, Delta } from "./datatable";
import { Empty, List, Row, Status, WaitingBar } from "./ui";
import { STAGE_LABEL, STAGE_TONE } from "./abm-account";
import { AbmDemoControls } from "./abm-ui";
import { isLive } from "@/lib/mode";
import { abmLoaded, abmOffline, abmTodos, activePrograms, accOf, moved, useAbm } from "@/lib/abm";
import { programChip } from "@/lib/abm-program";
import { useAbmRows, type AbmRow } from "@/lib/abm-rows";

type Item = { id: string; href: string; title: string; meta: string; right?: string; domain?: string; name?: string };

export function AbmSection() {
  const p = useAbm(); const router = useRouter(); const qs = useSearchParams();
  const { rows, ready } = useAbmRows();
  const [tier, setTier] = useState<string>(qs.get("tier") ?? "all");
  const [live, setLive] = useState<{ moved: Item[]; programs: Item[]; todos: Item[] } | null>(null);
  useEffect(() => {
    if (!isLive()) return;
    Promise.all([
      fetch("/api/abm/overview", { cache: "no-store" }).then((r) => r.json()).catch(() => null),
      fetch("/api/abm/programs", { cache: "no-store" }).then((r) => r.json()).catch(() => ({ programs: [] })),
    ]).then(([o, pr]) => {
      const w = o?.waiting ?? {};
      setLive({
        moved: (o?.monday?.moved ?? []).map((m: any) => ({ id: m.id, href: `/outbound/accounts/${rows.find((r) => r.accountId === m.id)?.entityId ?? ""}`, title: m.name, meta: m.why || `Score ${m.score}`, right: m.from === m.stage ? `Score +${m.delta}` : `${STAGE_LABEL[m.from as keyof typeof STAGE_LABEL]} → ${STAGE_LABEL[m.stage as keyof typeof STAGE_LABEL]}` })),
        programs: (pr.programs ?? []).filter((x: any) => x.state !== "ended").map((x: any) => ({ id: x.id, href: `/outbound/accounts/${rows.find((r) => r.accountId === x.accountId)?.entityId ?? ""}?tab=plan`, title: rows.find((r) => r.accountId === x.accountId)?.name ?? "Account", meta: x.goal, right: x.chip })),
        todos: [w.email ? { id: "e", href: "/outbound/review", title: `${w.email} email${w.email > 1 ? "s" : ""} to review`, meta: "Drafts from plays and programs" } : null, w.task ? { id: "t", href: "/outbound/review", title: `${w.task} task${w.task > 1 ? "s" : ""}`, meta: "LinkedIn connects, gifts, calls" } : null].filter(Boolean) as Item[],
      });
    });
  }, [rows]);

  const demo = !isLive();
  const todos: Item[] = demo ? abmTodos(p).map((t) => ({ id: t.id, href: t.href, title: t.title, meta: t.meta, right: t.button })) : live?.todos ?? [];
  const moves: Item[] = demo ? moved(p).slice(0, 6).map((m) => ({ id: m.a.id, href: `/outbound/accounts/${m.a.id}`, title: m.a.name, domain: m.a.domain, name: m.a.name, meta: m.why.map((s) => s.text).join(" · ") || "Score rose", right: m.from === m.to ? `Score ${m.delta >= 0 ? "+" : ""}${m.delta}` : `${STAGE_LABEL[m.from]} → ${STAGE_LABEL[m.to]}` })) : live?.moved ?? [];
  const progs: Item[] = demo ? activePrograms(p).map((x) => { const a = accOf(p, x.accountId); return { id: x.id, href: `/outbound/accounts/${x.accountId}?tab=plan`, title: a?.name ?? "Account", domain: a?.domain, name: a?.name, meta: x.state === "writing" ? "The agent is filling the plan" : x.goal, right: programChip(x) }; }) : live?.programs ?? [];
  const shown = useMemo(() => rows.filter((r) => tier === "all" || String(r.tier) === tier).sort((a, b) => a.tier - b.tier || b.score - a.score), [rows, tier]);
  const parts = [["Plans", todos.filter((t) => t.id.startsWith("apl:")).length], ["Drafts", todos.filter((t) => t.id.startsWith("ad:")).length], ["Tasks", todos.filter((t) => t.id.startsWith("at:")).length], ["Engaged", todos.filter((t) => t.id.startsWith("ah:")).length]].filter(([, n]) => n) as [string, number][];

  if (demo && !abmLoaded()) return <div className="small dim">Loading…</div>;
  if (demo && abmOffline()) return <Empty icon="info" title="Outbound is offline" text="Try again in a minute" />;
  return (
    <div className="pl-full abmsec">
      <section className="pl-main">
        <div className="pl-top">
          <h1>ABM</h1><span className="small dim">{rows.length} target accounts</span>
          <span className="grow" />
          {demo && <AbmDemoControls />}
          <Link className="btn small" href="/outbound/accounts" title="Pick accounts in Outbound's list, then Add to ABM">Add accounts</Link>
        </div>
        <div style={{ padding: "12px 16px 0" }}><WaitingBar total={todos.length} parts={parts.map(([label, n]) => ({ label, n }))} href="/outbound/review" go="Open Review" /></div>
        <div className="abmsec-strip">
          <div>
            <h2>Waiting on you <span className="dim" style={{ fontWeight: 400 }}>{todos.length || ""}</span></h2>
            {todos.length ? <List>{todos.slice(0, 6).map((t) => <Row key={t.id} href={t.href} title={t.title} meta={t.meta} />)}</List> : <div className="small dim">Nothing waiting</div>}
          </div>
          <div>
            <h2>What moved this week <span className="dim" style={{ fontWeight: 400 }}>{moves.length || ""}</span></h2>
            {moves.length ? <List>{moves.map((m) => <Row key={m.id} href={m.href} icon={m.domain ? <Favicon domain={m.domain} name={m.name} size={20} /> : undefined} title={m.title} meta={m.meta} right={<span className="small dim">{m.right}</span>} />)}</List> : <div className="small dim">Accounts that change stage or rise 15+ show here.</div>}
          </div>
          <div>
            <h2>1:1 programs <span className="dim" style={{ fontWeight: 400 }}>{progs.length || ""}</span></h2>
            {progs.length ? <List>{progs.map((x) => <Row key={x.id} href={x.href} icon={x.domain ? <Favicon domain={x.domain} name={x.name} size={20} /> : undefined} title={x.title} meta={x.meta} right={<span className="tag acc">{x.right}</span>} />)}</List> : <div className="small dim">Start one from an account: Start 1:1 program.</div>}
          </div>
        </div>
        <div className="pl-segchips" role="tablist" aria-label="Tier">
          {[["all", "All targets"], ["1", "Tier 1"], ["2", "Tier 2"], ["3", "Tier 3"]].map(([k, l]) => <button key={k} role="tab" aria-selected={tier === k} className={tier === k ? "on" : ""} onClick={() => setTier(k)}>{l}<span className="dim">{k === "all" ? rows.length : rows.filter((r) => String(r.tier) === k).length}</span></button>)}
        </div>
        <div className="pl-gridwrap">
          {!ready ? <div className="small dim" style={{ padding: 16 }}>Loading…</div> : !shown.length ? <div className="pl-empty"><Empty icon="target" title="No target accounts yet" text="Tick accounts in Outbound's list and choose Add to ABM." action={<Link className="btn" href="/outbound/accounts">Open accounts</Link>} /></div> : (
            <table className="pl-list">
              <thead><tr><th>Company</th><th title="Tier 1: 1:1 · Tier 2: 1:few · Tier 3: on signals">Tier</th><th title="Unknown → Aware → Engaged → Opportunity, and days in it">Stage</th><th className="num" title="0–100 from signals, with decay; the line is 14 days">Score</th><th title="Buying roles with someone you can reach, of 5">Buying group</th><th>Program</th><th>Owner</th></tr></thead>
              <tbody>{shown.map((r) => <TargetRow key={r.accountId} r={r} onOpen={() => router.push(`/outbound/accounts/${r.entityId}`)} />)}</tbody>
            </table>
          )}
        </div>
      </section>
    </div>
  );
}

function TargetRow({ r, onOpen }: { r: AbmRow; onOpen: () => void }) {
  const n = r.coverage.filled.length;
  return (
    <tr className="click" onClick={onOpen}>
      <td style={{ fontWeight: 500 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={r.domain} name={r.name} size={16} /><Link href={`/outbound/accounts/${r.entityId}`} onClick={(e) => e.stopPropagation()}>{r.name}</Link></span></td>
      <td><span className={`tag ${r.tier === 1 ? "acc" : "mute"}`}>T{r.tier}</span></td>
      <td><Status tone={STAGE_TONE[r.stage]}>{STAGE_LABEL[r.stage]}</Status><span className="dim small"> · {r.daysInStage >= 119 ? "120+" : r.daysInStage} d</span></td>
      <td className="num"><span className="row" style={{ gap: 6, flexWrap: "nowrap", justifyContent: "flex-end" }}><b>{r.score}</b>{r.line && <Spark data={r.line} w={40} h={14} tone="var(--ag-outbound)" />}<Delta n={r.delta} /></span></td>
      <td title={r.coverage.missing.length ? `Missing: ${r.coverage.missing.join(", ")}` : "Every role covered"}><span className="covbar">{[0, 1, 2, 3, 4].map((i) => <i key={i} className={i < n ? "on" : ""} />)}</span> <span className={n < 3 ? "warnt small" : "dim small"}>{n}/5</span></td>
      <td>{r.program ? <span className="tag acc">{r.program.chip}</span> : <span className="dim">–</span>}</td>
      <td className="dim">{r.owner || "–"}</td>
    </tr>
  );
}
