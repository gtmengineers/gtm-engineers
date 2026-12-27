"use client";
import { t } from "@/lib/i18n";
// Phase A review aid (not product): every scene in scenes.ts with its address, grouped by flow.
import { SCENES, sceneHref } from "./scenes";

export function StatesIndex() {
  const flows = [...new Set(SCENES.map((s) => s.flow))];
  return (
    <div className="min-h-dvh bg-background-full p-4 lg:p-8">
      <div className="mx-auto flex max-w-[960px] flex-col gap-6">
        <header><h1 className="text-title-3-semibold text-text-primary">{t("Frame screens and states · {value1}", { value1: SCENES.length })}</h1><p className="text-body-regular text-text-secondary">{"Phase A review list. Each opens the state on demo data (Fernway). Add &theme=dark for dark. Blob sheet: /agent/blobs."}</p></header>
        {flows.map((f) => (
          <section key={f} className="flex flex-col gap-1.5">
            <h2 className="px-1 text-body-medium text-text-secondary">{f}</h2>
            <ul className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
              {SCENES.filter((s) => s.flow === f).map((s) => (
                <li key={s.id} className="flex min-h-11 flex-wrap items-center gap-x-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
                  <a data-scene={s.id} href={sceneHref(s)} className="min-w-0 flex-1 text-body-regular text-text-primary hover:underline">{s.title}</a>
                  <code className="text-body-2-regular text-text-tertiary">{sceneHref(s)}</code>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </div>
  );
}
