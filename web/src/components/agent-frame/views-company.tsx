"use client";
import { t, tx, msg } from "@/lib/i18n";
// Company: what every agent knows (flows.md F9–F11). Brain (basics), Brand, Style, Knowledge, ICPs. An artifact of the
// Chief of staff (frame Q8); each agent profile links to the parts it reads.
import { useCompanyData, useSession } from "./frame-api";
import type { Icp } from "@/contracts/frame";
import { runAction } from "@/lib/data/hooks";
import { RiPushpinLine, RiUploadCloud2Line } from "@remixicon/react";
import { useRef, useState } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AgentTag, Card, DemoAct, Done, Empty, Group, Line, Primary, Row, Tabs, Warn } from "./ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { MemoryPanel } from "./memory";

const SECTIONS: [string, string][] = [["brain", msg("Brain")], ["brand", msg("Brand")], ["knowledge", msg("Knowledge")], ["style", msg("Style")], ["icps", "ICPs"], ["memory", msg("Memory")]];

export function CompanyView({ section = "brain", variant }: { section?: string; variant?: string }) {
  const { openArtifact } = useFrame();
  const [tab, setTab] = useState(section);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Company")} sub={"What every agent knows about Fernway"} />
      <Tabs items={SECTIONS} value={tab} onChange={(t) => { setTab(t); openArtifact(`company:${t}`); }} />
      {tab === "brain" && <Brain variant={variant} />}
      {tab === "brand" && <Brand variant={variant} />}
      {tab === "knowledge" && <Knowledge variant={variant} />}
      {tab === "style" && <Style variant={variant} />}
      {tab === "icps" && <Icps variant={variant} />}
      {tab === "memory" && <MemoryPanel />}
    </div>
  );
}

const INPUT = "h-11 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-10";

/** Demo: picks a file and says it was added (nothing is uploaded). */
function FilePick({ label = t("Add a file"), variant = "ghost" }: { label?: string; variant?: "secondary" | "ghost" }) {
  const ref = useRef<HTMLInputElement>(null);
  const [name, setName] = useState("");
  return (
    <>
      <input ref={ref} type="file" accept=".pdf,.doc,.docx,.txt,.md" className="hidden" onChange={(e) => setName(e.target.files?.[0]?.name ?? "")} />
      {name ? <Done onUndo={() => setName("")}>{t("Added {name}. Its facts show up in Needs a look.", { name })}</Done> : <Primary label={tx(label)} variant={variant} onClick={() => ref.current?.click()} />}
    </>
  );
}

function Brain({ variant }: { variant?: string }) {
  const { company: COMPANY } = useSession();
  const [read, setRead] = useState(false);
  if (variant === "notread" && !read) return <Card title={t("We haven't read your site yet.")} footer={<Primary label={t("Read my site")} price="$0.03" onClick={() => setRead(true)} />}><Line>{t("Agents use your site for what you sell, who you sell to, your brand and your competitors.")}</Line></Card>;
  return (
    <>
      <Group title={t("Basics")}>
        <Row label={t("Company")} value={COMPANY.name} />
        <Row label={t("Website")} value={COMPANY.site} />
        <Row label={t("What we do")} sub={COMPANY.pitch} />
        <Row label={t("Main market")} value={COMPANY.market} />
        <Row label={t("Write in")} value="English" sub={t("Your market's language")} />
        <Row label={t("Fiscal year starts in")} value="January" sub={t("Quarters on the dashboard follow this")} />
        <Row label={t("Time zone")} value="New York" sub={t("People can change it for their own emails")} />
      </Group>
      <Group title={t("Site reads")}>
        <Row label={t("Last read")} value="Dec 4" sub={t("24 pages · 2 facts changed")} />
        <Row label={t("Re-read weekly")} sub={t("$0.03 a run · $0.13 a month")} value="Off"><DemoAct label={t("Re-read now")} price="$0.03" done={t("Reading your site now")} /></Row>
      </Group>
    </>
  );
}

function Brand({ variant }: { variant?: string }) {
  const { BRAND } = useCompanyData();
  const [err, setErr] = useState(variant === "logo-error");
  const [pasting, setPasting] = useState(false);
  const [pasted, setPasted] = useState("");
  const [extra, setExtra] = useState<string[]>([]);
  return (
    <>
      <Group title={t("Logo")}>
        <div className="flex flex-wrap items-center gap-3 py-3 pe-3">
          <span className="flex size-16 items-center justify-center rounded-2xl bg-white text-title-3-semibold text-[#155dfc] shadow-xs ring-1 ring-inset ring-black/5">{t("F")}</span>
          <span className="flex size-16 items-center justify-center rounded-2xl bg-[#0f172a] text-title-3-semibold text-white">{t("F")}</span>
          <span className="flex flex-col gap-1"><Primary label={t("Upload a logo")} variant="secondary" onClick={() => setErr(true)} />{err && <span className="text-body-2-regular text-text-secondary">{t("Use a PNG, JPEG or WebP under 2 MB.")}</span>}</span>
        </div>
      </Group>
      <Group title={t("Colors")} action={!pasting && <Primary label={t("Paste colors")} variant="ghost" onClick={() => setPasting(true)} />}>
        {pasting && (
          <div className="flex flex-wrap items-center gap-2 py-3 pe-3">
            <input aria-label={t("Colors")} value={pasted} onChange={(e) => setPasted(e.target.value)} placeholder={"#155dfc #0f172a"} className={cx(INPUT, "min-w-0 flex-1")} />
            <Primary label={t("Add colors")} disabled={!/#[0-9a-f]{3,8}\b/i.test(pasted)} onClick={() => { setExtra([...extra, ...(pasted.match(/#[0-9a-f]{3,8}\b/gi) ?? [])]); setPasted(""); setPasting(false); }} />
            <Primary label={t("Cancel")} variant="ghost" onClick={() => setPasting(false)} />
          </div>
        )}
        <div className="flex flex-wrap gap-3 py-3 pe-3">
          {[...BRAND.colours, ...extra].map((c, i) => <span key={c} className="flex flex-col items-center gap-1"><span className="size-11 rounded-xl ring-1 ring-inset ring-black/10" style={{ background: c }} /><span className="text-caption-1-regular text-text-tertiary uppercase">{i === 0 ? t("Main") : c}</span></span>)}
        </div>
      </Group>
      <Group title={t("Fonts")}>
        <Row label={t("Headings")} value={BRAND.heading} />
        <Row label={t("Body")} value={BRAND.body}><DemoAct label={t("Use our site's font")} done={t("Using your site's font")} /></Row>
      </Group>
      <Group title={t("Voice and look")}>
        <Row label={t("Tone")} sub={BRAND.voice} />
        <Row label={t("Look")} sub={BRAND.look} />
      </Group>
      <Group title={t("What we sell")}>
        {BRAND.products.map((p) => <Row key={p} label={p} sub={`fernway.io/${p.toLowerCase().replace(/\s+/g, "-")}`} />)}
      </Group>
    </>
  );
}

function Knowledge({ variant }: { variant?: string }) {
  const { FACTS } = useCompanyData();
  const { openArtifact } = useFrame();
  const [section, setSection] = useState("Needs a look");
  const [kept, setKept] = useState<Set<string>>(new Set());
  const [dropped, setDropped] = useState<Set<string>>(new Set());
  const [adding, setAdding] = useState(false);
  const [draft, setDraft] = useState("");
  const [mine, setMine] = useState<string[]>([]);
  if (variant === "empty") return <Empty title={t("Nothing here yet.")} line={t("Facts appear as your agents read your site and your files.")} action={<FilePick variant="secondary" />} />;
  const groups = [msg("Needs a look"), msg("What we sell"), msg("Who we sell to"), msg("Proof"), msg("Competitors"), msg("Voice"), msg("Rules"), msg("What works"), msg("History")];
  const list = (section === "Needs a look" ? FACTS.filter((f) => f.look && !kept.has(f.id)) : FACTS.filter((f) => f.section === section)).filter((f) => !dropped.has(f.id));
  return (
    <>
      {variant === "unreadable" && <Warn>{t("We couldn't read pricing.pdf (it's a scanned image). Upload a text PDF or paste the text.")}</Warn>}
      <div className="flex flex-col gap-3 @2xl:flex-row">
        <nav aria-label={t("Knowledge sections")} className="flex shrink-0 gap-1 overflow-x-auto [scrollbar-width:none] @2xl:w-44 @2xl:flex-col">
          {groups.map((g) => { const n = g === "Needs a look" ? FACTS.filter((f) => f.look && !kept.has(f.id)).length : FACTS.filter((f) => f.section === g).length; return (
            <button key={g} type="button" onClick={() => setSection(g)} className={cx("flex h-9 shrink-0 cursor-pointer items-center justify-between gap-2 rounded-xl px-3 text-start text-body-medium whitespace-nowrap max-lg:h-11", section === g ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover/60")}>
              {tx(g)}<span className={cx("tabular-nums", g === "Needs a look" && n ? "text-accent-600" : "text-text-tertiary")}>{n}</span>
            </button>
          ); })}
        </nav>
        <div className="flex min-w-0 flex-1 flex-col gap-2">
          {section === "Proof" && <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default p-3"><span className="min-w-0 flex-1"><span className="block text-body-medium text-text-primary">{t("Case studies, ebooks and white papers")}</span><span className="block text-body-2-regular text-text-tertiary">{t("Each ebook has an edition per audience, handed out by your landing pages")}</span></span><Primary label={t("Open proof library")} variant="secondary" onClick={() => openArtifact("proof", { expand: true })} /></div>}
          {list.length === 0 && <p className="px-1 py-6 text-body-regular text-text-secondary">{t("Nothing needs a look.")}</p>}
          {list.map((f) => (
            <div key={f.id} className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
              <div className="flex items-start gap-2">
                <span className="min-w-0 flex-1 text-body-regular text-text-primary">{f.text}</span>
                {f.pinned && <RiPushpinLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-label={t("Pinned")} />}
              </div>
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span className="text-body-2-regular text-text-tertiary">{f.source}</span>
                <span className="flex items-center gap-1" title={t("Agents that read this")}>{f.readBy.map((a) => <AgentTag key={a} agent={a} name={false} />)}</span>
              </div>
              {f.look === "clash" && !kept.has(f.id) && <><Warn>{t("Your site now says “from $49/month”. You wrote “from $39”.")}</Warn><div className="flex flex-wrap gap-2"><Primary label={t("Keep mine")} variant="secondary" onClick={() => setKept(new Set([...kept, f.id]))} /><Primary label={t("Use the site's")} onClick={() => setKept(new Set([...kept, f.id]))} /></div></>}
              {f.look === "new" && !kept.has(f.id) && <div className="flex flex-wrap gap-2"><Primary label={t("Keep")} onClick={() => setKept(new Set([...kept, f.id]))} /><Primary label={t("Not right")} variant="ghost" onClick={() => setDropped(new Set([...dropped, f.id]))} /></div>}
              {f.look === "replaced" && !kept.has(f.id) && <div className="flex flex-wrap gap-2"><Primary label={t("Keep new")} onClick={() => setKept(new Set([...kept, f.id]))} /><Primary label={t("Put old back")} variant="secondary" onClick={() => setKept(new Set([...kept, f.id]))} /></div>}
            </div>
          ))}
          {mine.map((translationValue) => <div key={translationValue} className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default p-3"><span className="text-body-regular text-text-primary">{tx(translationValue)}</span><span className="text-body-2-regular text-text-tertiary">{t("Added by you just now")}</span></div>)}
          {adding && (
            <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
              <textarea aria-label={t("New fact")} value={draft} onChange={(e) => setDraft(e.target.value)} rows={2} placeholder={t("e.g. We integrate with Salesforce and HubSpot")} className="rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
              <div className="flex gap-2"><Primary label={t("Save fact")} disabled={!draft.trim()} onClick={() => { setMine([...mine, draft.trim()]); setDraft(""); setAdding(false); }} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setAdding(false)} /></div>
            </div>
          )}
          <div className="flex flex-wrap gap-2 pt-1">{!adding && <Primary label={t("Add a fact")} variant="secondary" onClick={() => setAdding(true)} />}<span className="inline-flex items-center gap-1.5"><RiUploadCloud2Line className="size-4 text-foreground-icon-tertiary" aria-hidden /><FilePick /></span></div>
        </div>
      </div>
    </>
  );
}

function Style({ variant }: { variant?: string }) {
  const { STYLES } = useCompanyData();
  const [main, setMain] = useState<string | undefined>(STYLES.find((x) => x.main)?.id);
  if (variant === "nostyle") return <Empty title={t("No saved style yet.")} line={t("Save one from a finished infographic or carousel.")} action={<Primary label={t("Make one")} variant="secondary" href="/agent/creatives?open=make" />} />;
  return (
    <div className="grid grid-cols-2 gap-3 @xl:grid-cols-3">
      {STYLES.map((s, i) => (
        <div key={s.id} className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-2">
          <div className={cx("flex aspect-[4/5] flex-col justify-end gap-1 rounded-xl p-3", i === 0 ? "bg-[#155dfc] text-white" : i === 1 ? "bg-white text-[#0f172a] ring-1 ring-inset ring-black/5" : "bg-[#0f172a] text-white")}>
            <span className="text-title-3-semibold">{i === 1 ? "3×" : t("5 clauses")}</span><span className="text-caption-1-regular opacity-80">{tx(s.kind)}</span>
          </div>
          <div className="flex items-center gap-2 px-1"><span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{s.name}</span>{s.id === main ? <span className="text-body-2-regular text-accent-600">{t("Main")}</span> : <Primary label={t("Make main")} variant="ghost" onClick={() => setMain(s.id)} />}</div>
        </div>
      ))}
    </div>
  );
}

/** The ICP's tier, set with the customer: accounts that fit it get this tier at the next team review. */
function TierPick({ icp, all }: { icp: Icp; all: Icp[] }) {
  const [translationValue, setT] = useState<string>(String(icp.tier ?? ""));
  const save = (v: string) => { setT(v); void runAction("frame.saveCompany", { icps: all.map((x) => (x.id === icp.id ? { ...x, tier: v ? (Number(v) as 1 | 2 | 3) : undefined } : x)) }); };
  return (
    <select aria-label={t("Tier for {value1}", { value1: icp.name })} title={t("Accounts that fit this ICP get this tier")} value={translationValue} onChange={(e) => save(e.target.value)}
      className="h-9 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
      <option value="">{t("Not set")}</option><option value="1">{t("Tier 1 · 1:1")}</option><option value="2">{t("Tier 2 · 1:few")}</option><option value="3">{t("Tier 3 · 1:many")}</option>
    </select>
  );
}

/** Demo: an ICP's fields as inputs (local only). */
function IcpForm({ icp, onDone, onCancel }: { icp?: Icp; onDone: (name: string) => void; onCancel: () => void }) {
  const [name, setName] = useState(icp?.name ?? "");
  const fields: [string, string | undefined, string][] = [["Titles", icp?.titles, "Head of Legal, Legal Ops Manager"], ["Size", icp?.size, "50–500 people"], ["Where", icp?.where, "United States"], ["Industry", icp?.industry, "Healthcare, banking"]];
  return (
    <Card title={icp ? t("Edit {value1}", { value1: icp.name }) : t("New ICP")} footer={<><Primary label={icp ? t("Save ICP") : t("Add ICP")} disabled={!name.trim()} onClick={() => onDone(name.trim())} /><Primary label={t("Cancel")} variant="ghost" onClick={onCancel} /></>}>
      <div className="flex flex-col gap-3">
        <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Name")}</span><input value={name} onChange={(e) => setName(e.target.value)} placeholder={t("e.g. Mid-market legal teams")} className={INPUT} /></label>
        {fields.map(([l, v, ph]) => <label key={l} className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{tx(l)}</span><input defaultValue={v} placeholder={ph} className={INPUT} /></label>)}
      </div>
    </Card>
  );
}

function Icps({ variant }: { variant?: string }) {
  const { ICPS } = useCompanyData();
  const [editing, setEditing] = useState<string | null>(null);
  const [added, setAdded] = useState<string[]>([]);
  const [saved, setSaved] = useState("");
  const form = editing !== null && <IcpForm icp={ICPS.find((x) => x.id === editing)} onCancel={() => setEditing(null)} onDone={(n) => { if (!editing) setAdded([...added, n]); setSaved(n); setEditing(null); }} />;
  if (variant === "noicp" && !added.length) return editing !== null ? <>{form}</> : <Empty title={t("No ICP yet.")} line={t("Describe who you sell to.")} action={<Primary label={t("Add an ICP")} onClick={() => setEditing("")} />} />;
  return (
    <>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Outbound and ABM use these. Changes apply to new lists only.")}</p>
      {saved && editing === null && <Done>{t("Saved {saved}", { saved })}</Done>}
      {editing && form}
      {(variant === "noicp" ? [] : ICPS).map((i) => (
        <Group key={i.id} title={i.name} action={<Primary label={t("Edit")} variant="ghost" onClick={() => { setSaved(""); setEditing(i.id); }} />}>
          <Row label={t("Tier")} value={<TierPick icp={i} all={ICPS} />} />
          <Row label={t("Titles")} sub={i.titles} />
          <Row label={t("Size")} value={i.size} />
          <Row label={t("Where")} value={i.where} />
          <Row label={t("Industry")} value={i.industry} />
          <Row label={t("Used by")} value={i.usedBy} />
        </Group>
      ))}
      {added.map((n) => <Group key={n} title={n}><Row label={t("Added just now")} /></Group>)}
      {editing === "" ? form : <div className="px-1"><Primary label={t("Add an ICP")} variant="secondary" onClick={() => { setSaved(""); setEditing(""); }} /></div>}
    </>
  );
}
