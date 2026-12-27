// Find leads › People: filters on the left, the matches as a table.
import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { LeadSearch } from "@/components/outbound-search";
import "@/app/find.css";

export default function Page() { return <Shell><Suspense><LeadSearch kind="people" /></Suspense></Shell>; }
