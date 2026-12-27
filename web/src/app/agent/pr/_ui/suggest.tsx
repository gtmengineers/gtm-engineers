"use client";
// PR's known answers: topics and category from the company profile, saved through /api/pr/settings with one click.
import { useState } from "react";
import { t } from "@/lib/i18n";
import { fromSource, knownTopics, Suggested, useCompanyProfile, type CompanyProfile } from "@/components/agent-frame/suggest";
import { Warn } from "../../linkedin/_shared/cards";

async function saveSettings(patch: Record<string, unknown>) {
  const r = await fetch("/api/pr/settings", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(patch) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? t("That didn't work. Try again."));
  return j;
}

/** Topics I'd pitch: the profile's topics, else its keywords, else what it sells. */
export const prTopics = knownTopics;
/** The category for "best X software" lists: the first keyword or topic. */
export const prCategory = (p: CompanyProfile) => p.keywords[0] ?? p.topics[0] ?? "";

/** The card that replaces "Add your PR topics": Use these saves them; Change opens PR settings. */
export function SuggestedTopics({ onSaved, onEdit }: { onSaved: () => void; onEdit?: () => void }) {
  const p = useCompanyProfile();
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const items = prTopics(p);
  if (!items.length) return null;
  const use = async () => {
    setBusy(true); setErr("");
    try { await saveSettings({ topics: items, ...(prCategory(p) ? { category: prCategory(p) } : {}) }); onSaved(); }
    catch (e) { setErr((e as Error).message); }
    setBusy(false);
  };
  return <>
    <Suggested title={t("Topics I'd pitch")} items={items} source={fromSource(p, "topics")} busy={busy} onUse={() => void use()} onEdit={onEdit} />
    {err && <Warn>{err}</Warn>}
  </>;
}

/** Reviews and lists without a category: the known one, saved in one click. */
export function SuggestedCategory({ onSaved, onEdit }: { onSaved: () => void; onEdit?: () => void }) {
  const p = useCompanyProfile();
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const cat = prCategory(p);
  if (!cat) return null;
  const use = async () => {
    setBusy(true); setErr("");
    try { await saveSettings({ category: cat }); onSaved(); } catch (e) { setErr((e as Error).message); }
    setBusy(false);
  };
  return <div className="flex flex-col gap-2 py-3 pe-3">
    <Suggested title={t("Your category")} items={[cat]} source={fromSource(p, "keywords")} busy={busy} useLabel={t("Use this")} onUse={() => void use()} onEdit={onEdit} />
    {err && <Warn>{err}</Warn>}
  </div>;
}
