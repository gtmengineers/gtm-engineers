"use client";
import { t } from "@/lib/i18n";
// Phase A review aid (not product): every state of one media agent with its address, grouped by flow. The gallery script
// (scripts/gallery-media.ts) reads the JSON list in #media-scenes.
import { agentOf } from "@/components/agent-frame/registry";
import { mediaHref } from "./app";
import type { MediaSpec } from "./types";

export function MediaStates({ spec }: { spec: MediaSpec }) {
  const flows = [...new Set(spec.scenes.map((s) => s.flow))];
  const name = agentOf(spec.key)?.name ?? spec.key;
  const list = [{ id: "home", flow: "Frame", title: t("{name}: greeting, waiting on you, picture cards", { name }), href: `/agent/${spec.key}`, dark: true }, { id: "attach-menu", flow: "Frame", title: t("“+” attachments: a file, a spreadsheet, a picture, and this agent's own"), href: `/agent/${spec.key}?attach=menu`, dark: false }, ...spec.scenes.map((s) => ({ id: s.id, flow: s.flow, title: s.title, href: mediaHref(spec.key, s), dark: !!s.dark }))];
  return (
    <div className="min-h-dvh bg-background-full p-4 lg:p-8">
      <script id="media-scenes" type="application/json" dangerouslySetInnerHTML={{ __html: JSON.stringify(list).replace(/</g, "\\u003c") }} /> {/* security-ok: our own list, "<" escaped so it can't close the script */}
      <div className="mx-auto flex max-w-[960px] flex-col gap-6">
        <header><h1 className="text-title-3-semibold text-text-primary">{t("{name} · {value1} screens and states", { name, value1: list.length })}</h1><p className="text-body-regular text-text-secondary">{t("Phase A review list. Each opens the state on demo data (Fernway). Add &theme=dark for dark.")}</p></header>
        {flows.map((f) => (
          <section key={f} className="flex flex-col gap-1.5">
            <h2 className="px-1 text-body-medium text-text-secondary">{f}</h2>
            <ul className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
              {list.filter((s) => s.flow === f).map((s) => (
                <li key={s.id} className="flex min-h-11 flex-wrap items-center gap-x-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
                  <a href={s.href} className="min-w-0 flex-1 text-body-regular text-text-primary hover:underline">{s.title}</a>
                  <code className="text-body-2-regular text-text-tertiary">{s.href}</code>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </div>
  );
}
