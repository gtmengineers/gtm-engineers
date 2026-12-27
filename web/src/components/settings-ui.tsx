"use client";
// Settings building blocks: the same parts as Brand: .pgnarrow width (880px, left-aligned), PageHeader, Section, and
// .formbox cards of .sxrow rows (label left, control right; extra explanation in the label's hover). No Settings-only spacing.
import type { ReactNode } from "react";
import { PageHeader, Section } from "@/components/ui";

export function SPage({ title, sub, action, children }: { title: string; sub?: ReactNode; action?: ReactNode; children: ReactNode }) {
  return <div className="pgnarrow"><PageHeader title={title} sub={sub} actions={action} />{children}</div>;
}

export function SSection({ title, sub, action, children, bare }: { title?: string; sub?: string; action?: ReactNode; children: ReactNode; bare?: boolean }) {
  return <Section title={title ? <span title={sub}>{title}</span> : undefined} action={action}>{bare ? children : <div className="formbox">{children}</div>}</Section>;
}

export function SRow({ label, hint, children }: { label: ReactNode; hint?: string; children?: ReactNode; stack?: boolean }) {
  return <div className="sxrow strow"><span title={hint}>{label}</span><div className="strowctl">{children}</div></div>;
}
