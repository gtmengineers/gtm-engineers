import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { Review } from "@/components/outbound-pages";

export default function ReviewPage() {
  return <Shell><Suspense><Review /></Suspense></Shell>;
}
