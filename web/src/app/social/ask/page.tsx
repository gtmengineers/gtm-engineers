"use client";
// Redirects old LinkedIn › Ask AI links to Ask AI CMO, which answers LinkedIn questions too.
import { useEffect } from "react";
import { useRouter } from "next/navigation";

export default function SocialAsk() {
  const router = useRouter();
  useEffect(() => { router.replace("/cmo"); }, [router]);
  return null;
}
