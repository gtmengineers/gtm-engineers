"use client";
import { t, tx } from "@/lib/i18n";


import { Logo as RealLogo } from "./logo";
import "./kit.css";

import { RiArrowDownLine, RiArrowUpLine, RiExternalLinkLine } from "@remixicon/react";
import { createContext, useContext, useState, type ReactNode } from "react";

import { Avatar } from "@/components/agent-ui/base/avatar/avatar";
import { Chip } from "@/components/agent-ui/base/badges/chip";
import { Drawer, DrawerBody, DrawerHeader } from "@/components/agent-ui/base/drawer/drawer";
import { cx } from "@/components/agent-ui/utils/cx";

/** The five status tones. No lime: good is a calm green, waiting is amber. */
export type Tone = "neutral" | "blue" | "good" | "amber" | "red";

const TONE_CLASS: Record<Tone, string> = { neutral: "", blue: "", good: "gtm-good", amber: "gtm-amber", red: "" };
const TONE_CHIP = { neutral: "neutral", blue: "blue", good: "neutral", amber: "neutral", red: "rose" } as const;

export function Status({ tone = "neutral", size = "md", children, className }: { tone?: Tone; size?: "sm" | "md"; children: ReactNode; className?: string }) {
  return (
    <Chip variant={size === "sm" ? "caption" : "subtle"} color={TONE_CHIP[tone]} className={cx(TONE_CLASS[tone], "tabular-nums", className)}>
      {children}
    </Chip>
  );
}

/** A change: calm green up, red down, grey flat. `invert` when down is good (days to close). */
export function Delta({ value, suffix = "%", invert = false, size = "sm" }: { value: number; suffix?: string; invert?: boolean; size?: "sm" | "md" }) {
  if (value === 0) return <Status size={size} className="min-w-11 justify-center">0{suffix}</Status>;
  const good = invert ? value < 0 : value > 0;
  const Icon = value > 0 ? RiArrowUpLine : RiArrowDownLine;
  return (
    <Status tone={good ? "good" : "red"} size={size} className="min-w-11 justify-center gap-0.5">
      <Icon className="size-3 shrink-0" aria-hidden />
      {Math.abs(value)}
      {suffix}
    </Status>
  );
}

/** Where a fact came from, or what level it's known at. */
export function SourceTag({ children, href }: { children: ReactNode; href?: string }) {
  const body = (
    <>
      {children}
      {href && <RiExternalLinkLine className="size-3 shrink-0" aria-hidden />}
    </>
  );
  const cls = "inline-flex items-center gap-1 rounded-md bg-background-tertiary-default px-1.5 py-0.5 text-caption-1-medium whitespace-nowrap text-text-tertiary";
  return href ? (
    <a href={href} onClick={(e) => href === "#" && e.preventDefault()} className={cx(cls, "hover:text-text-secondary")}>
      {body}
    </a>
  ) : (
    <span className={cls}>{body}</span>
  );
}

export function Money({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={cx("text-body-2-regular whitespace-nowrap text-text-tertiary tabular-nums", className)}>{children}</span>;
}

const initials = (name: string) =>
  name
    .split(/\s+/)
    .filter((w) => /^[A-Z]/.test(w))
    .slice(0, 2)
    .map((w) => w[0])
    .join("");

/** Companies are blue, people neutral. */
/** A company or tool next to its name: the real logo when we have one, else initials (kit/logo.tsx). */
export function Logo({ name, domain, size = "sm" }: { name: string; domain?: string; size?: "xs" | "sm" | "md" | "lg" }) {
  return <RealLogo name={name} domain={domain} size={{ xs: 16, sm: 24, md: 32, lg: 40 }[size]} />;
}
export function PersonAvatar({ name, size = "sm" }: { name: string; size?: "xs" | "sm" | "md" | "lg" }) {
  return <Avatar size={size} color="neutral" initials={initials(name)} />;
}

/* ------------------------------------------------- numbers that show what's behind */

export type BehindRow = { name: string; detail?: string; value?: string; href?: string };
type Behind = { title: string; description?: string; rows: BehindRow[] } | null;
const BehindContext = createContext<(b: NonNullable<Behind>) => void>(() => {});

/** One drawer per page listing the accounts, deals or people behind a number. */
export function BehindProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState<Behind>(null);
  return (
    <BehindContext.Provider value={setOpen}>
      {children}
      <Drawer isOpen={!!open} onOpenChange={(o) => !o && setOpen(null)} aria-label={open?.title ?? t("Behind this number")}>
        {open && (
          <>
            <DrawerHeader title={open.title} description={open.description ?? t("{value1} behind this number", { value1: open.rows.length }) /* not-a-count: the rows shown in this drawer */} />
            <DrawerBody>
              <div className="flex flex-col gap-1.5 pb-2">
                {open.rows.map((r) => (
                  <div key={r.name + (r.detail ?? "")} className="flex items-center gap-2.5 rounded-2lg bg-background-inner-default p-2.5 shadow-card">
                    <Logo name={r.name} />
                    <div className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-body-medium text-text-primary">{r.name}</span>
                      {r.detail && <span className="truncate text-body-2-regular text-text-tertiary">{tx(r.detail)}</span>}
                    </div>
                    {r.value && <span className="shrink-0 text-body-medium text-text-primary tabular-nums">{r.value}</span>}
                  </div>
                ))}
              </div>
            </DrawerBody>
          </>
        )}
      </Drawer>
    </BehindContext.Provider>
  );
}

/** A number you press to see what's behind it (dotted underline). */
export function Num({ children, title, description, rows, className }: { children: ReactNode; title: string; description?: string; rows: BehindRow[]; className?: string }) {
  const open = useContext(BehindContext);
  return (
    <button
      type="button"
      onClick={() => open({ title, description, rows })}
      className={cx(
        "cursor-pointer rounded-sm tabular-nums underline-offset-[5px] outline-none transition-colors hover:text-accent-600 hover:underline focus-visible:ring-2 focus-visible:ring-border-focus-ring",
        className,
      )}
    >
      {children}
    </button>
  );
}
