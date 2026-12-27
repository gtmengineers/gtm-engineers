import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmSettingsTabs } from "@/components/abm-flow/more";

export default function Page() { return <Shell><Suspense><AbmSettingsTabs /></Suspense></Shell>; }
