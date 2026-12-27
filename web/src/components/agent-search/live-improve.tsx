"use client";
import { t } from "@/lib/i18n";

// Improve an existing page, for a real company. From its own Search Console: pages on page one's edge or page two (positions 4–20) with
// searches behind them, rising ones marked. Each opens the same rewrite as Refresh a page (refresh-view.tsx: scored
// against today's top 10, a brief you approve, your AI's draft you review, out as a draft or pull request, never
// straight live). Then a 28-day watch: its position when the rewrite started against now. The demo keeps its sample.
import { RiLineChartLine } from "@remixicon/react";
import { EmptyState, PanelSection, Status, useFrame } from "@/components/agent-ui/kit";
import { Skeleton } from "@/components/agent-frame/ui";
import { useStore } from "@/lib/store";
import { useSite } from "./site";
import { num } from "./model";
import { useSearchNumbers } from "./numbers";
import { PanelTitle, PosMove, Primary } from "./ui";

const DAY = 86_400_000;
const daysSince = (iso?: string | number) => (iso ? Math.floor((Date.now() - new Date(iso).getTime()) / DAY) : null);

export function LiveImprove() {
  const s = useStore(); const n = useSearchNumbers(s); const { openArtifact } = useFrame();
  const site = useSite();
  const rewrites = s.pages.filter((p) => p.action === "improve" && p.url && p.state !== "stopped");
  const inPlan = (url: string) => rewrites.find((p) => p.url === url);
  const watching = rewrites.filter((p) => p.state === "published" || p.publish?.publishedAt || p.publish?.merged);
  const started = (p: (typeof rewrites)[number]) => p.publish?.publishedAt ?? (p.publish?.merged ? new Date(p.publish.merged).toISOString() : undefined);
  if (!site) return <div className="flex flex-col gap-4"><PanelTitle title={t("Improve an existing page")} right={<Primary label={t("Set up Search")} href="/agent?settings=setup" />} /><EmptyState icon={RiLineChartLine} title={t("Add your website first")} hint={t("Search reads your pages from Search Console.")} /></div>;
  if (!n.ready) return <Skeleton rows={4} />;
  if (!n.connected) return <div className="flex flex-col gap-4"><PanelTitle title={t("Improve an existing page")} right={<Primary label={t("Connect Search Console")} onClick={() => openArtifact("setup")} />} /><EmptyState icon={RiLineChartLine} title={t("Connect Search Console")} hint={t("Pages that could do better come from your own clicks and positions.")} /></div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Improve an existing page")} sub={t("{site} · Search Console, {value2}", { site, value2: n.losingLabel.toLowerCase() })} />
      <PanelSection title={t("Could do better")} action={<span className="text-body-2-regular text-text-tertiary" title={t("Positions 4 to 20 with searches behind them: one rewrite can move them onto page one or up it")}>{t("Positions 4–20")}</span>}>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {n.improvable.map((p) => { const had = inPlan(p.url); return (
            <div key={p.url} className="flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate text-body-medium text-text-primary" title={p.url}>{p.url}</span>
                <span className="flex flex-wrap items-center gap-x-1.5 text-body-2-regular text-text-tertiary tabular-nums">#{p.pos}{p.dPos ? <PosMove places={-Math.round(p.dPos)} /> : null} · {num(p.impressions)} impressions · {num(p.clicks)} clicks{p.rising ? <Status size="sm" tone="good">{t("Rising")}</Status> : null}</span>
              </span>
              {had ? <Primary label={t("Open the rewrite")} variant="ghost" onClick={() => openArtifact(`page:${had.id}`)} />
                : <Primary label={t("Improve this page")} variant="secondary" onClick={() => openArtifact(`refresh:${p.url}`)} />}
            </div>); })}
          {!n.improvable.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{t("No page sits between positions 4 and 20 with searches behind it yet. Pages losing clicks are under Refresh a page.")}</p>}
        </div>
      </PanelSection>
      {watching.length > 0 && (
        <PanelSection title={t("Watching for 28 days")}>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
            {watching.map((p) => { const d = daysSince(started(p)); const now = n.pageNow[p.url!]; const was = p.position ?? null; return (
              <div key={p.id} className="flex flex-col gap-1 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="truncate text-body-medium text-text-primary">{p.url}</span>
                  <span className="flex flex-wrap items-center gap-x-1.5 text-body-2-regular text-text-tertiary tabular-nums">{was ? t("#{was} when it started", { was }) : t("Position when it started not known")}{now ? <> · #{now.pos} now{was ? <PosMove places={Math.round(was - now.pos)} /> : null}</> : t(" · not in Search Console's pages yet")}</span>
                </span>
                <Status size="sm" tone={d !== null && d >= 28 ? (now && was && now.pos <= was ? "good" : "neutral") : "neutral"}>{d === null ? t("Goes out first") : d >= 28 ? (now && was ? (now.pos <= was ? t("Held") : t("Slipped")) : t("28 days done")) : t("Day {d} of 28", { d })}</Status>
              </div>); })}
          </div>
        </PanelSection>
      )}
      <div className="flex flex-wrap gap-2">
        <Primary label={t("Check AI answers for your site")} variant="ghost" onClick={() => openArtifact("ai")} />
        <Primary label={t("Open site fixes")} variant="ghost" onClick={() => openArtifact("content-audit")} />
      </div>
    </div>
  );
}
