"use client";
import { t, tx } from "@/lib/i18n";

// First load shows BoardUI's Skeleton, never a spinner; cached data shows at once on return.
// An error shows plain words and a retry. `<Loaded q={useView("search.competitors")}>{(d) => …}</Loaded>`
import type { ReactNode } from "react";
import { Skeleton, SkeletonText } from "@/components/agent-ui/base/skeleton/skeleton";
import type { DataResult } from "@/lib/data/hooks";

export function ViewSkeleton({ rows = 4 }: { rows?: number }) {
  return (
    <div role="status" className="flex flex-col gap-3" aria-busy="true" aria-label={t("Loading")}>
      <Skeleton shape="text" className="h-4 w-2/3" />
      <div className="flex gap-2"><Skeleton className="h-9 w-36 rounded-full" /><Skeleton className="h-9 w-28 rounded-full" /></div>
      <div className="flex flex-col gap-2 rounded-2xl p-3 ring-1 ring-inset ring-black/5"><SkeletonText lines={rows} lineClassName="h-4" /></div>
    </div>
  );
}

export function Loaded<T>({ q, children, skeleton }: { q: DataResult<T>; children: (data: T) => ReactNode; skeleton?: ReactNode }) {
  if (q.data !== undefined) return <>{children(q.data)}</>;
  if (q.error) return (
    <div role="alert" className="flex flex-col items-start gap-2 rounded-2xl p-4 text-[14px] leading-5 text-text-secondary ring-1 ring-inset ring-black/5">
      <p>{t("We couldn't load this.")} {tx(q.error.message)}</p>
      <button type="button" onClick={q.refetch} className="h-9 cursor-pointer rounded-full px-3 text-body-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover">{t("Try again")}</button>
    </div>
  );
  return <>{skeleton ?? <ViewSkeleton />}</>;
}
