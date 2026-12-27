"use client";
// /settings → the right section. Old links (?tab=members, #your-ai, ?tab=connections…) still land in the right place.
import { useEffect } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { SETTINGS_ALIAS, SETTINGS_MOVED, SETTINGS_TABS } from "@/lib/settings-nav";

export default function SettingsIndex() {
  const router = useRouter(); const asked = useSearchParams().get("tab") ?? "";
  useEffect(() => {
    const hash = location.hash.slice(1);
    if (SETTINGS_MOVED[asked]) { router.replace(SETTINGS_MOVED[asked]); return; }
    const want = SETTINGS_ALIAS[asked] ?? asked ?? "";
    const tab = (SETTINGS_TABS as string[]).includes(want) ? want : hash === "your-ai" ? "your-ai" : "team";
    router.replace(`/settings/${tab}`);
  }, [asked, router]);
  return null;
}
