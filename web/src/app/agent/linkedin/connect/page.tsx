"use client";
import { t } from "@/lib/i18n";
// Marcus's connect page (L2): a public link, no app sign-in, phone-first. ?state=done|expired (demo).
import { useSearchParams } from "next/navigation";
import { Suspense, useState } from "react";
import { useThemeParam } from "@/components/agent-frame/url";
import { Primary } from "../_shared/cards";
import { Status } from "@/components/agent-ui/kit";

function Inner() {
  useThemeParam();
  const st = useSearchParams()?.get("state");
  const [done, setDone] = useState(st === "done");
  return (
    <main className="gtm-agent flex min-h-dvh items-center justify-center bg-background-secondary-default p-4">
      <div className="flex w-full max-w-[420px] flex-col items-center gap-4 rounded-3xl bg-background-primary-default px-6 py-8 text-center shadow-xs">
        <span className="flex size-12 items-center justify-center rounded-xl bg-[#1e2a5a] text-title-3-semibold text-white">{t("F")}</span>
        {st === "expired" ? <>
          <p className="text-headline-medium text-text-primary">{t("This link ran out.")}</p>
          <p className="text-body-regular text-text-secondary">{t("Ask Sarah for a new one.")}</p>
        </> : done ? <>
          <Status>{t("LinkedIn connected")}</Status>
          <p className="text-headline-medium text-text-primary">{t("Done. You can close this tab.")}</p>
          <p className="text-body-regular text-text-secondary">{t("Your posts are planned with Fernway's. Each one waits for your yes before it goes out as you.")}</p>
        </> : <>
          <p className="text-headline-medium text-text-primary">{t("Sarah invited you to post on LinkedIn with Fernway")}</p>
          <p className="text-body-regular text-text-secondary">{t("Connect your own LinkedIn. Posts go out as you, only after you approve each one. You can disconnect any time.")}</p>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <span className="w-full max-sm:[&>span]:w-full"><Primary label={t("Connect LinkedIn")} onClick={() => setDone(true)} /></span>
          <p className="text-body-2-regular text-text-tertiary">{t("Works until Sun Dec 13 · no GTM Engineers account needed")}</p>
        </>}
      </div>
    </main>
  );
}

export default function ConnectPage() {
  return <Suspense><Inner /></Suspense>;
}
