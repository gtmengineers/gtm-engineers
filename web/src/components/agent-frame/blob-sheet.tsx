"use client";
import { t, tx } from "@/lib/i18n";
// The blob sheet (blobs.md §8): 9 agents × 7 states at sm, md and lg, every size for idle, and a row as it sits in the
// agents list. `?theme=dark` shows the dark set. Words beside every face (never the face alone).
import { Blob, BLOB_SIZES, BLOB_STATES, STATE_WORDS } from "@/components/agent-ui/kit";
import { AGENTS } from "./registry";
import { useThemeParam } from "./url";

export function BlobSheet() {
  useThemeParam();
  return (
    <div className="min-h-dvh bg-background-full p-4 lg:p-8">
      <div className="mx-auto flex max-w-[1200px] flex-col gap-6">
        <header className="flex flex-col gap-1">
          <h1 className="text-title-3-semibold text-text-primary">{t("Agent faces")}</h1>
          <p className="text-body-regular text-text-secondary">{t("Our own soft 3D characters: one silhouette and one tint per agent; the face follows the state.")}</p>
        </header>
        <section className="flex flex-col gap-3 rounded-3xl bg-background-primary-default p-5 shadow-xs">
          <p className="text-body-medium text-text-secondary">{t("Sizes · xs 20 · sm 32 · md 40 · nav 52 · lg 96 · xl 160")}</p>
          <div className="flex flex-col gap-4">
            {AGENTS.map((a) => (
              <div key={a.key} className="flex flex-wrap items-end gap-6">
                <span className="w-40 text-body-medium text-text-primary">{tx(a.name)}</span>
                {BLOB_SIZES.map((s) => <Blob key={s} agent={a.key} size={s} />)}
              </div>
            ))}
          </div>
        </section>
        {(["sm", "md", "lg"] as const).map((size) => (
          <section key={size} className="flex flex-col gap-3 rounded-3xl bg-background-primary-default p-5 shadow-xs">
            <p className="text-body-medium text-text-secondary">{t("States at {size}", { size })}</p>
            <div className="overflow-x-auto">
              <table className="border-separate border-spacing-x-4 border-spacing-y-3">
                <thead><tr><th />{BLOB_STATES.map((st) => <th key={st} className="text-start text-body-2-medium text-text-secondary">{tx(STATE_WORDS[st])}</th>)}</tr></thead>
                <tbody>
                  {AGENTS.map((a) => (
                    <tr key={a.key}>
                      <td className="pe-2 text-body-2-regular whitespace-nowrap text-text-primary">{tx(a.short ?? a.name)}</td>
                      {BLOB_STATES.map((st) => <td key={st}><Blob agent={a.key} state={st} size={size} count={st === "needs" ? 3 : undefined} /></td>)}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
