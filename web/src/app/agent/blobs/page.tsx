"use client";
import { Suspense } from "react";
import { BlobSheet } from "@/components/agent-frame/blob-sheet";

/** /agent/blobs: every agent face × state × size (phase-a/frame/blobs.md §8), for judging side by side with BoardUI. */
export default function BlobsPage() {
  return <Suspense><BlobSheet /></Suspense>;
}
