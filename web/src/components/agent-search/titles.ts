"use client";
import { t } from "@/lib/i18n";

// A page's short name for its panel tab, read from the store outside React (the tab label is built in the resolver).
import { helpers } from "@/lib/store";
import { keywordTitle } from "@/lib/keyword-title";

export function titleFor(id: string): string {
  const p = helpers.state().pages.find((x) => x.id === id);
  const textValue = p ? (p.outline?.title ?? p.planTitle ?? keywordTitle(p.keyword)) : t("Page");
  return textValue.length > 28 ? `${textValue.slice(0, 26).trimEnd()}…` : textValue;
}
