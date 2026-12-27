"use client";
import { usePathname } from "next/navigation";
import type { ReactNode } from "react";
import { t } from "@/lib/i18n";
import { DataProvider } from "@/lib/data/hooks";
import { SearchWorkspace, WorkspaceWhenNeeded } from "@/components/agent-search/workspace";
import { Skeleton, SkeletonText } from "@/components/agent-ui/base/skeleton/skeleton";

/** One data provider for every agent page: the frame's data plus the open agent's. */
export function AgentData({ children }: { children: ReactNode }) {
  const found = /^\/agent\/([a-z]+)/.exec(usePathname() ?? "")?.[1];
  // Setup (/agent/start) is Search's first run: it reads the Search workspace too.
  // Playbooks (/agent/playbooks) need only the frame's data.
  const agent = found === "start" ? "search" : found === "playbooks" ? undefined : found;
  return <DataProvider areas={["frame", ...(agent ? [agent] : [])]} fallback={<FirstLoad />}>{agent === "search" ? <SearchWorkspace>{children}</SearchWorkspace> : <WorkspaceWhenNeeded>{children}</WorkspaceWhenNeeded>}</DataProvider>;
}

/** The first frame while an agent's data module loads: BoardUI's skeleton in the frame's shape, never a blank page. */
function FirstLoad() {
  return (
    <div className="flex h-dvh w-full bg-background-full lg:gap-4 lg:p-3" role="status" aria-busy="true" aria-label={t("Loading")}>
      <div className="hidden w-[260px] shrink-0 flex-col gap-3 rounded-3xl bg-background-secondary-default p-3 lg:flex">
        <Skeleton className="h-11 rounded-full" />
        {Array.from({ length: 7 }, (_, i) => <div key={i} className="flex items-center gap-3"><Skeleton shape="circle" className="size-10" /><SkeletonText lines={2} className="flex-1" lineClassName="h-3" /></div>)}
      </div>
      <div className="flex min-w-0 flex-1 flex-col gap-4 rounded-3xl bg-background-primary-default p-4">
        <Skeleton className="h-8 w-56 rounded-full" />
        <SkeletonText lines={4} lineClassName="h-4" className="max-w-[680px]" />
        <div className="mt-auto"><Skeleton className="h-24 rounded-3xl" /></div>
      </div>
    </div>
  );
}
