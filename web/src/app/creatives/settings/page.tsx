"use client";
// Redirects old Creatives › Settings links to the "who pays" part of Creatives › Connections.
import { useEffect } from "react";
import { useRouter } from "next/navigation";

export default function CreativesSettings() {
  const router = useRouter();
  useEffect(() => { router.replace("/creatives/connections#who-pays"); }, [router]);
  return null;
}
