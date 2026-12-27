import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmAds } from "@/components/abm-flow/ads";

export default function Page() { return <Shell><Suspense><AbmAds view="creatives" /></Suspense></Shell>; }
