// Wraps the whole app once (main.tsx): a language change re-draws every screen. Text from t() is read during render,
// so the tree is drawn again under a new key (the URL, the data cache and saved drafts live outside it and stay).
// react-aria's own words (Dismiss, date fields, …) and its number/date formatting follow the same language.
import { Fragment, type ReactNode } from "react";
import { I18nProvider } from "react-aria";
import { localeTag, useLang } from "./index";

export function I18nRoot({ children }: { children: ReactNode }) {
  const lang = useLang();
  return <I18nProvider locale={localeTag(lang)}><Fragment key={lang}>{children}</Fragment></I18nProvider>;
}
