"use client";
import { t } from "@/lib/i18n";
// Review aid (not product): every Outbound state with its address, grouped by flow.
import { OB_SCENES, obSceneHref } from "./scenes";

export function ObStatesIndex() {
  const groups = [...new Set(OB_SCENES.map((s) => s.flow))];
  return (
    <main className="gtm-agent min-h-dvh bg-background-full px-4 py-6 text-text-primary">
      <div className="mx-auto flex max-w-[960px] flex-col gap-6">
        <header className="flex flex-col gap-1">
          <h1 className="text-headline-medium">{t("Outbound · every screen and state ({value1})", { value1: OB_SCENES.length })}</h1>
          <p className="text-body-2-regular text-text-tertiary">{t("Review aid for Phase A, not part of the product. Each link opens the state on demo data ({company}). Add &theme=dark for dark.", { company: "Fernway" })}</p>
        </header>
        {groups.map((g) => (
          <section key={g} className="flex flex-col gap-2">
            <h2 className="px-1 text-body-medium text-text-secondary">{g}</h2>
            <ul className="flex flex-col overflow-hidden rounded-2xl bg-background-primary-default">
              {OB_SCENES.filter((s) => s.flow === g).map((s) => (
                <li key={s.id} className="border-b border-separator-border last:border-b-0">
                  <a href={obSceneHref(s)} className="flex min-h-12 flex-col justify-center gap-0.5 px-4 py-2 hover:bg-background-secondary-hover/50">
                    <span className="text-body-regular text-text-primary">{s.title}</span>
                    <span className="text-body-2-regular break-all text-text-tertiary">{obSceneHref(s)}</span>
                  </a>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </main>
  );
}
