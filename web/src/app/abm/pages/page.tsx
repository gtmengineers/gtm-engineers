import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmPages } from "@/components/abm-flow/ads";

export default function Page() { return <Shell><Suspense><AbmPages /></Suspense></Shell>; }
