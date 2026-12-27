"use client";
import { t, tx } from "@/lib/i18n";

// Sign-in screens in BoardUI's free Auth Card look (components/agent-ui/application/auth/auth-card.tsx, MIT, vendored):
// the same card (400px, rounded-3xl, hairline border, p-6/8), title and one quiet line, the white social button, the
// "or" divider, BoardUI's Input and Button, small print under the card. Our order puts Google first.
// Every state (sign in, check your email, link expired, choose a company, signed out, no access, the desktop app's
// "Open a sign-in link") is this one card with different contents. Screens own their logic; this is only the look.
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { LinkButton } from "@/components/agent-ui/base/buttons/link-button";
import { Divider } from "@/components/agent-ui/base/divider/divider";
import { Input } from "@/components/agent-ui/base/input/input";
import { SocialButton } from "@/components/agent-ui/base/social-button/social-button";
import { cx } from "@/components/agent-ui/utils/cx";
import { Logo } from "./logo";
import { Mark } from "@/components/tool-logo";

/** The GTM Engineers mark and name above the title. */

export function BrandMark() {
  return (
    <span className="flex items-center gap-2">
      <Mark size={32} />
      <span className="text-body-medium text-text-primary">GTM Engineers</span>
    </span>
  );
}

/** The page: the card centred on the grey page, small print under it. */
export function AuthShell({ title, line, children, footnote, mark = <BrandMark /> }: { title: ReactNode; line?: ReactNode; children?: ReactNode; footnote?: ReactNode; mark?: ReactNode }) {
  return (
    <main className="flex min-h-dvh w-full flex-col items-center justify-center gap-4 bg-background-secondary-default px-4 py-10">
      <div className="flex w-full max-w-[400px] flex-col rounded-3xl border border-border-button-default bg-background-primary-default p-6 shadow-xs sm:p-8 dark:bg-background-secondary-default" data-auth-card>
        {mark ? <div className="mb-5 flex justify-start">{mark}</div> : null}
        <div className="flex flex-col gap-1.5">
          <h1 className="text-title-2-medium text-text-primary">{title}</h1>
          {line ? <p className="text-body-regular text-text-secondary">{line}</p> : null}
        </div>
        {children ? <div className="mt-6 flex flex-col gap-4">{children}</div> : null}
      </div>
      {footnote ? <p className="max-w-[400px] text-center text-body-2-regular text-text-tertiary">{footnote}</p> : null}
    </main>
  );
}

/** "Continue with Google": BoardUI's white social button with Google's logo, full width. A link, so the server does the rest. */
export function GoogleButton({ href }: { href: string }) {
  return <SocialButton brand="google" appearance="white" fullWidth href={href}>{t("Continue with Google")}</SocialButton>;
}

export const AuthDivider = ({ label = t("or") }: { label?: string }) => <div className="my-1"><Divider>{typeof label === "string" ? tx(label) : label}</Divider></div>;

/** Work email and "Email me a sign-in link" (BoardUI Input and Button). */
export function EmailForm({ email, onEmail, onSubmit, busy, error, cta = t("Email me a sign-in link") }: { email: string; onEmail: (v: string) => void; onSubmit: () => void; busy?: boolean; error?: string; cta?: string }) {
  return (
    <form className="flex flex-col gap-4" onSubmit={(e) => { e.preventDefault(); onSubmit(); }}>
      <Input name="email" type="email" label={t("Work email")} placeholder={t("you@company.com")} autoComplete="email" value={email} onChange={onEmail} isRequired isInvalid={!!error} errorMessage={error} />
      {error ? <p role="alert" className="-mt-2 text-body-2-regular text-text-secondary">{tx(error)}</p> : null}
      <Button type="submit" className="w-full" disabled={busy || !email}>{busy ? t("Sending…") : cta}</Button>
    </form>
  );
}

/** Quiet text actions in one row (Open Gmail · Open Outlook · Use another email). */
export function QuietLinks({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-x-4 gap-y-2">{children}</div>;
}
export const QuietLink = ({ href, onClick, children }: { href?: string; onClick?: () => void; children: ReactNode }) =>
  <span className="flex self-start">{href ? <LinkButton href={href} {...(/^https?:/.test(href) ? { target: "_blank", rel: "noreferrer" } : {})}>{children}</LinkButton> : <LinkButton onClick={onClick}>{children}</LinkButton>}</span>;

/** Resend with a countdown ("Send it again in 0:24"), then a quiet button. */
export function Resend({ onResend, seconds = 30 }: { onResend: () => void; seconds?: number }) {
  const [left, setLeft] = useState(seconds);
  useEffect(() => { if (left <= 0) return; const t = window.setTimeout(() => setLeft((x) => x - 1), 1000); return () => window.clearTimeout(t); }, [left]); // ui-timer: the countdown on the resend button
  return left > 0
    ? <p className="text-body-regular text-text-tertiary tabular-nums">{t("Send it again in 0:")}{String(left).padStart(2, "0")}</p>
    : <LinkButton onClick={() => { onResend(); setLeft(seconds); }}>{t("Send it again")}</LinkButton>;
}

/** A company to open, grouped (the group switcher's list): logo, name, role; the row opens it. */
export type AuthCompany = { id: string; name: string; group?: string | null; role?: string; domain?: string };
export function CompanyList({ companies, onPick }: { companies: AuthCompany[]; onPick: (c: AuthCompany) => void }) {
  const groups = [...new Set(companies.map((c) => c.group ?? ""))];
  return (
    <div className="flex flex-col gap-3">
      {groups.map((g) => (
        <div key={g || "none"} className="flex flex-col gap-1">
          {g ? <span className="px-1 text-body-2-medium text-text-tertiary">{g}</span> : null}
          <ul className="flex flex-col overflow-hidden rounded-2xl ring-1 ring-inset ring-border-button-default">
            {companies.filter((c) => (c.group ?? "") === g).map((c) => (
              <li key={c.id} className="border-b border-separator-border last:border-b-0">
                <button type="button" onClick={() => onPick(c)} className={cx("flex min-h-12 w-full cursor-pointer items-center gap-3 px-3 py-2 text-start hover:bg-background-secondary-hover max-lg:min-h-14")}>
                  <Logo name={c.name} domain={c.domain} size={28} />
                  <span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{c.name}</span>
                  {c.role ? <span className="text-body-2-regular text-text-tertiary">{c.role}</span> : null}
                </button>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </div>
  );
}

/** The terms line under the card. */
export const TermsLine = () => <>{t("By continuing you agree to the Terms and the Privacy Policy.")}</>;
