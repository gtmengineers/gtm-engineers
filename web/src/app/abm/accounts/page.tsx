import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmTable } from "@/components/abm-table";

export default function Page() { return <Shell><Suspense><AbmTable kind="accounts" /></Suspense></Shell>; }
