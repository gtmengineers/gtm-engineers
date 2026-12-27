// Every table, folder, agent and recipe.
import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { PageHeader } from "@/components/ui";
import { Tables } from "@/components/outbound-landing";

export default function TablesPage() { return <Shell><Suspense><PageHeader title="Tables" sub="Every list you built or brought" /><Tables /></Suspense></Shell>; }
