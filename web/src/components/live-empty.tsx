"use client";
// The empty state for a live page whose data isn't connected yet: the title, what will show here and the one action.
import Link from "next/link";
import type { ReactNode } from "react";
import { Empty, PageHeader } from "./ui";

export function LiveEmpty({ title, sub, icon = "plug", heading, text, href, cta, extra }: { title: string; sub?: string; icon?: string; heading: string; text: string; href?: string; cta?: string; extra?: ReactNode }) {
  return (
    <>
      <PageHeader title={title} sub={sub} />
      <Empty icon={icon} title={heading} text={text} action={href && cta ? <Link className="btn primary" href={href}>{cta}</Link> : extra} />
    </>
  );
}
