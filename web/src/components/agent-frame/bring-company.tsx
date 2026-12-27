"use client";
import { t, tn, tx } from "@/lib/i18n";
// Settings › Always on › Bring your company over: from a hosted copy's database into this one. Paste its address, pick
// the company, copy (pipeline/ops/import-company.ts). The address stays in this box only (a password field, never saved).
// An untouched first company here is replaced by it; otherwise it goes alongside.
import { useEffect, useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { Group, Primary, Row, Status } from "./ui";

type View = { state: string; step: string; tables: number; done: number; rows: number; company?: { id: string; name: string }; replaced?: string | null; reconnect?: string[]; error?: string };
type Company = { id: string; name: string; people: number };
const inputCls = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
const call = async (path: string, body: object) => {
  const r = await fetch(`/api/b/import-company/${path}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  return r.json().catch(() => ({}));
};

export function BringCompany() {
  const [addr, setAddr] = useState(""); const [say, setSay] = useState(""); const [busy, setBusy] = useState("");
  const [list, setList] = useState<Company[] | null>(null); const [pick, setPick] = useState("");
  const [keys, setKeys] = useState(false); const [abm, setAbm] = useState(""); const [gen, setGen] = useState("");
  const [st, setSt] = useState<View | null>(null);
  const load = () => call("status", {}).then((j) => j?.import && setSt(j.import)).catch(() => {});
  useEffect(() => { void load(); }, []);
  useEffect(() => { if (st?.state !== "running") return; const t = setTimeout(() => void load(), 1500); return () => clearTimeout(t); }, [st]);

  const show = async () => {
    setBusy("list"); setSay(""); setList(null); setPick("");
    const j = await call("list", { url: addr.trim() }); setBusy("");
    if (!j.companies) return setSay(j.error ?? t("Couldn't open it"));
    setList(j.companies); setPick(j.companies.length === 1 ? j.companies[0].id : "");
    if (!j.companies.length) setSay(t("No companies in that database"));
  };
  const copy = async () => {
    setBusy("copy"); setSay("");
    const j = await call("start", { url: addr.trim(), sourceCompanyId: pick, abmSecret: abm, genSecret: gen }); setBusy("");
    if (j.import) setSt(j.import); else setSay(j.error ?? t("Couldn't start"));
  };
  const openIt = async (id: string) => {
    await fetch("/api/auth/companies", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ companyId: id }) }).catch(() => {});
    window.location.reload();
  };

  const name = list?.find((c) => c.id === pick)?.name ?? "";
  const running = st?.state === "running";
  const done = st?.state === "done" && st.company ? st.company : null;
  const pct = st?.tables ? Math.min(99, Math.round((st.done / st.tables) * 100)) : 0;
  return (
    <Group title={t("Bring your company over")}>
      <p className="px-3 pt-3 text-body-small text-text-tertiary">{t("Your old server's database address: DATABASE_URL in its settings.")}</p>
      <div className="flex flex-wrap items-center gap-2 py-3 ps-3 pe-3">
        <input type="password" aria-label={t("Hosted database address")} title={t("Your hosted copy's DATABASE_URL")} autoComplete="off" value={addr} disabled={running}
          onChange={(e) => { setAddr(e.target.value); setList(null); setPick(""); setSay(""); }}
          placeholder={"postgresql://…:password@…:5432/postgres"} className={cx(inputCls, "flex-1 basis-72")} />
        <Primary label={t("Show companies")} busy={busy === "list"} variant="secondary" disabled={!addr.trim() || !!busy || running} onClick={() => void show()} />
      </div>
      {list && list.length > 0 && !running && !done && (
        <div role="radiogroup" aria-label={t("Company to copy")} className="flex flex-col">
          {list.map((c) => (
            <button key={c.id} type="button" role="radio" aria-checked={pick === c.id} onClick={() => setPick(c.id)}
              className="flex min-h-12 w-full cursor-pointer items-center gap-3 border-b border-separator-border py-2.5 ps-3 pe-3 text-start outline-none last:border-b-0 hover:bg-background-secondary-hover/50 focus-visible:ring-2 focus-visible:ring-border-focus-ring">
              <span aria-hidden className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-2", pick === c.id ? "ring-accent-500" : "ring-border-button-default")}>{pick === c.id && <span className="size-2.5 rounded-full bg-accent-500" />}</span>
              <span className="flex-1 text-body-medium text-text-primary">{c.name}</span>
              <span className="text-body-2-regular text-text-tertiary">{tn(c.people, "{count} person", "{count} people")}</span>
            </button>
          ))}
        </div>
      )}
      {pick && !running && !done && (
        <>
          <Row label={t("Keep saved keys")} sub={t("Your hosted copy's ABM_SECRET_KEY and GEN_KEYS_SECRET. Skip to reconnect instead.")}>
            <Primary label={keys ? t("Hide secrets") : t("Add secrets")} variant="ghost" onClick={() => setKeys(!keys)} />
          </Row>
          {keys && (
            <div className="flex flex-wrap items-center gap-2 pb-3 ps-3 pe-3">
              <input type="password" aria-label={"ABM_SECRET_KEY"} autoComplete="off" value={abm} onChange={(e) => setAbm(e.target.value)} placeholder={"ABM_SECRET_KEY"} className={cx(inputCls, "flex-1 basis-56")} />
              <input type="password" aria-label={"GEN_KEYS_SECRET"} autoComplete="off" value={gen} onChange={(e) => setGen(e.target.value)} placeholder={"GEN_KEYS_SECRET"} className={cx(inputCls, "flex-1 basis-56")} />
            </div>
          )}
          <div className="flex pb-3 ps-3 pe-3"><Primary label={t("Copy {name} to this computer", { name })} busy={busy === "copy"} disabled={!!busy} onClick={() => void copy()} /></div>
        </>
      )}
      <Status className="ps-3 pb-3 text-body-2-regular text-text-secondary">
        {running && st ? t("{value1}{value2} · {pct}% · {value3} rows", { value1: st.company ? `${st.company.name} · ` : "", value2: st.step, pct, value3: st.rows.toLocaleString() }) : !running && (say || st?.state === "failed") ? (say || st?.error) : ""}
      </Status>
      {done && st && (
        <>
          <Row label={t("{value1} is on this computer", { value1: done.name })} sub={st.replaced ? t("Replaced the empty {value1}", { value1: st.replaced }) : undefined}>
            <Primary label={t("Open {value1}", { value1: done.name })} onClick={() => void openIt(done.id)} />
          </Row>
          {!!st.reconnect?.length && <Row label={t("Reconnect")} sub={tx(st.reconnect.join(" · "))} />}
        </>
      )}
    </Group>
  );
}
