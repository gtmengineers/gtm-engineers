"use client";
import { Suspense } from "react";
import { SignInPage } from "@/components/agent-frame/outside";

/** /agent/sign-in: the sign-in and join card in the new look (F0), every state from ?state=. Demo only. */
export default function Page() { return <Suspense><SignInPage /></Suspense>; }
