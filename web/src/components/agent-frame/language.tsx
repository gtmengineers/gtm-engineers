// The app's language (Settings › Account › Language), kept per person on the server and in this browser, and the
// sync that applies the saved one when the session loads and tells the Mac app's menus.
import { useEffect, useState } from "react";
import { runAction, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { getLang, isLang, LANG_CODES, LANGS, savedLang, setLang, systemLang, t, useLang, type AnyLang } from "@/lib/i18n";

type DeskLang = { setLang?: (l: string) => Promise<unknown> };
const desk = () => (typeof window !== "undefined" ? (window as unknown as { gtmDesktop?: DeskLang }).gtmDesktop : undefined);

/** Mounted once (app/agent/layout): the person's saved language wins over this browser's; the Mac menus follow. */
export function LangSync() {
  const lang = useLang();
  const ses = useView("frame.session");
  const saved = (ses.data?.summary as { me?: { lang?: string | null } } | undefined)?.me?.lang;
  useEffect(() => {
    if (isLang(saved) && saved !== getLang() && savedLang() !== "xx") void setLang(saved, { save: true });
  }, [saved]);
  useEffect(() => { void desk()?.setLang?.(lang === "xx" ? "en" : lang).catch(() => undefined); }, [lang]);
  // Another window of the app (the menu bar panel) picked a language: follow it.
  useEffect(() => {
    const f = (e: StorageEvent) => { if (e.key === "gtm-lang") void setLang(isLang(e.newValue) ? e.newValue : systemLang()); };
    window.addEventListener("storage", f);
    return () => window.removeEventListener("storage", f);
  }, []);
  return null;
}

/** The picker: each language in its own name; "Automatic" follows this Mac's (the browser's) language. */
export function LanguagePicker({ className }: { className?: string }) {
  const lang = useLang();
  const [say, setSay] = useState("");
  const pinned = savedLang();
  const value = pinned ?? "";
  const pick = async (code: string) => {
    setSay("");
    const next: AnyLang = isLang(code) ? code : systemLang();
    try { localStorage.removeItem("gtm-lang"); } catch { /* private mode */ }
    if (code !== "xx") await runAction("frame.saveMe", { lang: code }).catch((e: unknown) => setSay(e instanceof Error ? e.message : t("Couldn't save · try again")));
    await setLang(next, { save: !!code });
  };
  const sys = LANGS[systemLang()].name;
  return (
    <span className="flex flex-col items-end gap-1">
      <select aria-label={t("Language")} value={value} onChange={(e) => void pick(e.target.value)}
        className={cx("h-9 w-52 max-w-full rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500", className)}>
        <option value="" title={t("Follows this Mac's language")}>{t("Automatic ({lang})", { lang: sys })}</option>
        {LANG_CODES.map((c) => <option key={c} value={c} lang={c}>{LANGS[c].name}</option>)}
        {import.meta.env.DEV && <option value="xx">{t("[Pseudo] {value1}", { value1: lang === "xx" ? "✓" : "" })}</option>}
      </select>
      {say && <span className="text-caption-regular text-text-secondary">{say}</span>}
    </span>
  );
}
