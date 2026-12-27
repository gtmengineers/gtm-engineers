"use client";
// Phase A review aid (not product): every ABM state in scenes.ts with its address, grouped by flow.
import { ABM_SCENES, abmSceneHref } from "./scenes";

export function AbmStatesIndex() {
  const flows = [...new Set(ABM_SCENES.map((s) => s.flow))];
  return (
    <div className="gtm-agent min-h-dvh bg-background-full p-4 lg:p-8">
      <div className="mx-auto flex max-w-[960px] flex-col gap-6">
        <header><h1 className="text-title-3-semibold text-text-primary">ABM screens and states · {ABM_SCENES.length}</h1><p className="text-body-regular text-text-secondary">Phase A review list (not product). Each opens the state on demo data (Fernway). Add &amp;theme=dark for dark; open at phone width for phone.</p></header>
        {flows.map((f) => (
          <section key={f} className="flex flex-col gap-1.5">
            <h2 className="px-1 text-body-medium text-text-secondary">{f} · {ABM_SCENES.filter((s) => s.flow === f).length}</h2>
            <ul className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
              {ABM_SCENES.filter((s) => s.flow === f).map((s) => (
                <li key={s.id} className="flex min-h-11 flex-wrap items-center gap-x-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
                  <a data-scene={s.id} href={abmSceneHref(s)} className="min-w-0 flex-1 text-body-regular text-text-primary hover:underline">{s.title}</a>
                  <code className="text-body-2-regular break-all text-text-tertiary">?state={s.id}</code>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </div>
  );
}
