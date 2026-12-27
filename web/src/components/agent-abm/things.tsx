"use client";
import { t, tn, tx } from "@/lib/i18n";

// ABM's thing pages: a play (its own accounts,
// steps, spend and results) and a buying group (roles, people, engagement, touches, emails). Overview sections are
// the kit's ThingSection (BoardUI section header + View all ›); the other tabs are the shared table.
import { ClayTable, Loaded, Logo, ThingLine, ThingPage, ThingSection, ToolLogoMark, useFrame, useThing, type TableSpec, type TCol, type TRow } from "@/components/agent-ui/kit";
import type { ThingContracts } from "@/contracts/shape";
import { ROLES, money } from "./model";

const textValue = (id: string, label: string, kind: TCol["kind"] = "text", width = 160, num = false, extra: Partial<TCol> = {}): TCol => ({ id, label, kind, width, num, ...extra });
function table(name: string, noun: [string, string], cols: TCol[], rows: Record<string, string | number>[], extra: Partial<TableSpec> = {}): TableSpec {
  const r: TRow[] = rows.map((x, i) => ({ id: String(x.id ?? `r${i + 1}`), cells: Object.fromEntries(Object.entries(x).filter(([k]) => k !== "id").map(([k, v]) => [k, String(v)])) }));
  return { name, noun, total: r.length, columns: cols, rows: r, views: [{ id: "all", label: t("All {value}", { value: noun[1] }) }], title: (row) => ({ title: String(row.cells[cols[0]!.id] ?? "") }), fit: true, ...extra };
}
const plural = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;
const grid = (children: React.ReactNode) => <div className="@container"><div className="grid grid-cols-1 gap-x-3 gap-y-4 @2xl:grid-cols-2">{children}</div></div>;

/* ------------------------------------------------------------------ a play */

export function PlayThing({ id }: { id: string }) {
  return <Loaded q={useThing("abm.play", id)}>{(d) => <PlayBody d={d} />}</Loaded>;
}
function PlayBody({ d }: { d: ThingContracts["abm.play"] }) {
  const { openArtifact } = useFrame();
  const { play: p, steps, movedShare, perReached } = d.summary;
  const accts = d.rows;
  const moved = accts.filter((x) => x.moved);
  const accountsSpec = table(t("{play} · accounts", { play: p.play }), ["account", "accounts"], [textValue("name", t("Account"), "text", 220, false, { logo: true, panel: true }), textValue("tier", t("Tier"), "pick", 80, false, { panel: true }), textValue("stage", t("Stage now"), "pick", 120, false, { panel: true }), textValue("moved", t("Moved a stage"), "pick", 120, false, { panel: true }), textValue("spend", t("Spend"), "number", 90, true)],
    accts.map((a) => ({ id: a.id, name: a.name, tier: t("Tier {tier}", { tier: a.tier }), stage: tx(a.stage), moved: a.moved ? t("Yes") : t("Not yet"), spend: money(a.spend) })), { onRecord: (r) => openArtifact(`account:${r.id}`) });
  const stepsSpec = table(t("{play} · steps", { play: p.play }), ["step", "steps"], [textValue("n", t("Step"), "number", 70, true, { panel: true }), textValue("what", t("What happens"), "text", 420, false, { panel: true })], steps.map((s, i) => ({ n: i + 1, what: s })));
  const resultsSpec = table(t("{play} · results", { play: p.play }), ["number", "numbers"], [textValue("what", t("What"), "text", 220, false, { panel: true }), textValue("v", t("This play"), "text", 140, false, { panel: true })],
    [[t("Accounts reached"), String(p.reached)], [t("Moved a stage"), String(p.moved)], [t("Moved share"), `${movedShare}%`], [t("Spend"), money(p.spend)], [t("Per moved account"), p.per ? money(p.per) : t("no spend")]].map(([what, v]) => ({ what, v })));
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("Accounts")} count={t("{reached} reached · {moved} moved a stage", { reached: p.reached, moved: p.moved })} onAll={() => to("accounts")}>
      {moved.slice(0, 3).map((a) => <ThingLine key={a.id} value={tx(a.stage)}>{a.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Steps")} count={tn(steps.length, "{count} step", "{count} steps")} onAll={() => to("steps")}>
      {steps.slice(0, 3).map((s, i) => <ThingLine key={s} value={String(i + 1)}>{s}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Spend")} count={p.spend ? money(p.spend) : t("no spend")} onAll={() => to("results")}>
      {p.spend ? <><ThingLine value={money(p.per)}>{t("Per moved account")}</ThingLine><ThingLine value={money(perReached)}>{t("Per account reached")}</ThingLine></> : []}
    </ThingSection>
    <ThingSection title={t("Results")} count={t("{movedShare}% moved", { movedShare: movedShare })} onAll={() => to("results")}>
      <ThingLine value={String(p.moved)}>{t("Moved a stage")}</ThingLine>
      <ThingLine value={String(p.reached - p.moved)}>{t("Reached, not moved yet")}</ThingLine>
    </ThingSection>
  </>);
  return (
    <ThingPage title={p.play} sub={t("{channel} · play · running", { channel: p.channel })} mark={<ToolLogoMark name={p.channel === "LinkedIn Ads" ? "LinkedIn" : p.channel} size={36} />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "accounts", label: t("Accounts"), content: <ClayTable spec={accountsSpec} /> },
        { id: "steps", label: t("Steps"), content: <ClayTable spec={stepsSpec} /> },
        { id: "results", label: t("Results"), content: <ClayTable spec={resultsSpec} /> },
      ]} />
  );
}

/* ------------------------------------------------------------------ a buying group */

export function GroupThing({ id }: { id: string }) {
  return <Loaded q={useThing("abm.group", id)}>{(d) => <GroupBody d={d} />}</Loaded>;
}
function GroupBody({ d }: { d: ThingContracts["abm.group"] }) {
  const { openArtifact } = useFrame();
  const { account: a, rolesFound, rolesTotal, missing, engaged: engagedCount, verified, touched, findPrice } = d.summary;
  const ppl = d.rows;
  const roles = new Set(ppl.map((p) => p.role));
  const engaged = ppl.filter((p) => p.engaged);
  const touches = ppl.filter((p) => p.touch !== "—");
  const peopleSpec = table(t("{name} · people", { name: a.name }), ["person", "people"], [textValue("name", t("Person"), "person", 170, false, { panel: true }), textValue("title", t("Title"), "text", 220), textValue("role", t("Role"), "pick", 150, false, { panel: true }), textValue("engaged", t("Engaged"), "text", 240, false, { panel: true }), textValue("email", t("Email"), "pick", 110)],
    ppl.map((p) => ({ id: p.id, name: p.name, title: p.title, role: tx(p.role), engaged: p.engaged ? tx(p.engaged) : t("not yet"), email: p.email === "verified" ? t("Verified") : p.email === "catch-all" ? t("Catch-all") : t("None") })), { onRecord: () => openArtifact("person") });
  const rolesSpec = table(t("{name} · roles", { name: a.name }), ["role", "roles"], [textValue("role", t("Role"), "text", 200, false, { panel: true }), textValue("who", t("Who"), "text", 260, false, { panel: true }), textValue("state", t("Status"), "pick", 120, false, { panel: true })],
    ROLES.map((r) => { const who = ppl.filter((p) => p.role === r); return { role: tx(r), who: who.map((p) => p.name).join(", ") || "—", state: who.length ? (who.some((p) => p.engaged) ? t("Engaged") : t("Found")) : t("Missing") }; }));
  const touchSpec = table(t("{name} · touches", { name: a.name }), ["touch", "touches"], [textValue("who", t("Person"), "person", 170, false, { panel: true }), textValue("touch", t("Latest touch"), "text", 200, false, { panel: true }), textValue("source", t("Found by"), "text", 180, false, { panel: true })],
    touches.map((p) => ({ id: p.id, who: p.name, touch: p.touch, source: p.source })));
  const overview = (to: (tab: string) => void) => grid(<>
    <ThingSection title={t("Roles")} count={t("{rolesFound} of {rolesTotal} found", { rolesFound: rolesFound, rolesTotal: rolesTotal })} onAll={() => to("roles")}
      note={missing.length ? t("Missing: {value} · find them {findPrice}", { value: missing.map((role) => tx(role)).join(", ").toLowerCase(), findPrice: findPrice }) : undefined}>
      {ROLES.filter((r) => roles.has(r)).slice(0, 3).map((r) => <ThingLine key={r} value={ppl.filter((p) => p.role === r).map((p) => p.name.split(" ")[0]).join(", ")}>{tx(r)}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("People")} count={t("{value} · {engagedCount} engaged", { value: tn(d.summary.people, "{count} person", "{count} people"), engagedCount: engagedCount })} onAll={() => to("people")}>
      {engaged.slice(0, 3).map((p) => <ThingLine key={p.id} value={tx(p.role)}>{p.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Latest touches")} count={touched ? t("{value} touched", { value: tn(touched, "{count} person", "{count} people") }) : t("none yet")} onAll={() => to("touches")}>
      {touches.slice(0, 2).map((p) => <ThingLine key={p.id} value={p.touch}>{p.name}</ThingLine>)}
    </ThingSection>
    <ThingSection title={t("Emails")} count={t("{verified} of {people} verified", { verified: verified, people: d.summary.people })} onAll={() => to("people")}>
      {ppl.filter((p) => p.email !== "verified").slice(0, 2).map((p) => <ThingLine key={p.id} value={t("no email yet")}>{p.name}</ThingLine>)}
    </ThingSection>
  </>);
  return (
    <ThingPage title={t("{name} buying group", { name: a.name })} sub={t("{domain} · {stage} · Tier {tier}", { domain: a.domain, stage: tx(a.stage), tier: a.tier })} mark={<Logo name={a.name} size="lg" />}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "people", label: t("People"), content: <ClayTable spec={peopleSpec} /> },
        { id: "roles", label: t("Roles"), content: <ClayTable spec={rolesSpec} /> },
        { id: "touches", label: t("Touches"), content: <ClayTable spec={touchSpec} /> },
      ]} />
  );
}
