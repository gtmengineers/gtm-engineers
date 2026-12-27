"use client";
import { t } from "@/lib/i18n";
// Pages outside the frame: sign-in / join (F0, BoardUI auth card), the share pages (F7 dashboard link, F23 draft
// review link). Demo only: buttons move between the states; nothing is sent.
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { AuthDivider, AuthShell, EmailForm, GoogleButton, QuietLink, QuietLinks, Resend, TermsLine, CompanyList } from "@/components/agent-ui/kit/auth";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { LinkButton } from "@/components/agent-ui/base/buttons/link-button";
import { Input } from "@/components/agent-ui/base/input/input";
import { useSession } from "./frame-api";
import { Primary } from "./ui";
import { useThemeParam } from "./url";
import { Dashboard, ShareGate } from "./views-results";

export function SignInPage() {
  useThemeParam();
  const { me: ME, company: COMPANY } = useSession();
  const sp = useSearchParams();
  const [st, setSt] = useState(sp?.get("state") ?? "signin");
  const [email, setEmail] = useState("");
  const terms = <TermsLine />;
  const signIn = (error?: string) => (
    <>
      <GoogleButton href="#" />
      <AuthDivider />
      <EmailForm email={email || (error ? ME.email : "")} onEmail={setEmail} onSubmit={() => setSt("signin-code")} error={error} />
    </>
  );
  // Demo states of the same card (planning F0). The live screens are /auth/local and /auth/local/link.
  switch (st) {
    case "signin-wrong-password": return <AuthShell title={t("Sign in to GTM Engineers")} line={t("Use your work email. We'll send you a sign-in link.")} footnote={terms}>{signIn(t("That email isn't on a company yet. Check it, or ask your admin to invite you."))}</AuthShell>;
    case "signin-code": return (
      <AuthShell title={t("Check your email")} line={<>{t("We sent a sign-in link to")} <span className="text-body-medium text-text-primary">{email || ME.email}</span>{t(". It works for 15 minutes.")}</>} footnote={terms}>
        <QuietLinks><QuietLink href="https://mail.google.com/">{t("Open Gmail")}</QuietLink><QuietLink href="https://outlook.office.com/mail/">{t("Open Outlook")}</QuietLink></QuietLinks>
        <Resend onResend={() => undefined} />
        <QuietLink onClick={() => setSt("signin")}>{t("Use another email")}</QuietLink>
      </AuthShell>
    );
    case "signin-code-expired": return <AuthShell title={t("That link has expired")} line={t("Sign-in links work once, for 15 minutes. Ask for a new one.")} footnote={terms}><Button className="w-full" onClick={() => setSt("signin-code")}>{t("Email me a new link")}</Button><QuietLink onClick={() => setSt("signin")}>{t("Use another email")}</QuietLink></AuthShell>;
    case "link-used": return <AuthShell title={t("That link was already used")} line={t("Each link signs in once. Ask for a new one.")} footnote={terms}><Button className="w-full" onClick={() => setSt("signin-code")}>{t("Email me a new link")}</Button></AuthShell>;
    case "choose-company": return (
      <AuthShell title={t("Choose a company")} line={<>{t("You can open these as")} <span className="text-body-medium text-text-primary">{ME.email}</span>.</>} footnote={terms}>
        <CompanyList companies={[{ id: "fernway", name: COMPANY.name, group: "Fernway group", role: "Owner", domain: "fernway.io" }, { id: "fernway-eu", name: `${COMPANY.name} EU`, group: "Fernway group", role: "Editor" }, { id: "northwind", name: "Northwind Legal", group: null, role: "Viewer" }]} onPick={() => setSt("signin")} />
      </AuthShell>
    );
    case "signed-out": return <AuthShell title={t("You're signed out")} line={t("Sign in again to pick up where you left off.")} footnote={terms}>{signIn()}</AuthShell>;
    case "no-access": return <AuthShell title={t("You don't have access to this company")} line={t("Ask someone there to invite you, or sign in with the email they invited.")} footnote={terms}>{signIn()}</AuthShell>;
    case "desktop": return (
      <AuthShell title={t("Sign in to GTM Engineers")} line={t("Use your work email. We'll send you a sign-in link.")} footnote={terms}>
        {signIn()}
        <div className="flex flex-col gap-3 border-t border-separator-border pt-4">
          <Input name="link" label={t("Open a sign-in link")} placeholder={t("Paste the link from the email")} />
          <Button variant="secondary" className="w-full">{t("Open the link")}</Button>
        </div>
      </AuthShell>
    );
    case "signin-not-approved": return <AuthShell title={t("This email isn't on a company yet")} line={t("dana@northwind.io")} footnote={terms}><Button className="w-full" onClick={() => setSt("signin-request-sent")}>{t("Request access")}</Button><QuietLink onClick={() => setSt("signin")}>{t("Try another email")}</QuietLink></AuthShell>;
    case "signin-request-sent": return <AuthShell title={t("Thanks")} line={t("We review every company and email you within a working day.")} footnote={terms} />;
    case "join": return <AuthShell title={t("Join {value1} on GTM Engineers", { value1: COMPANY.name })} line={"Sarah Kim invited you."} footnote={terms}><Input name="name" label={t("Your name")} placeholder={t("Alex Kim")} /><EmailForm email={email || "alex@fernway.io"} onEmail={setEmail} onSubmit={() => setSt("signin-code")} /></AuthShell>;
    case "join-expired": return <AuthShell title={t("This invite link has expired")} line={"Ask Sarah for a new one."} footnote={terms} />;
    case "join-used": return <AuthShell title={t("This invite link was already used")} line={"Ask Sarah for a new one, or sign in."} footnote={terms}><QuietLink onClick={() => setSt("signin")}>{t("Sign in")}</QuietLink></AuthShell>;
    case "join-off": return <AuthShell title={t("This invite link was turned off")} line={"Ask Sarah for a new one."} footnote={terms} />;
    default: return (
      <AuthShell title={t("Sign in to GTM Engineers")} line={t("Use your work email. We'll send you a sign-in link.")} footnote={<>{t("New here?")} <LinkButton onClick={() => setSt("signin-not-approved")}>{t("Request access")}</LinkButton> · <TermsLine /></>}>
        {signIn()}
      </AuthShell>
    );
  }
}

/** /agent/r/<token>: the dashboard share view (read-only) and the draft review link (F23). */
export function SharePage() {
  useThemeParam();
  const sp = useSearchParams();
  const kind = sp?.get("state") ?? "view";
  if (kind === "off" || kind === "domain" || kind === "missing") return <ShareGate kind={kind} />;
  if (kind === "draft") return <DraftLink />;
  return <div className="min-h-dvh bg-background-full px-4 py-6 lg:px-8"><Dashboard share variant={kind === "empty" ? "empty" : undefined} /></div>;
}

function DraftLink() {
  const [sent, setSent] = useState(false);
  return (
    <div className="min-h-dvh bg-background-primary-default">
      <header className="sticky top-0 z-10 flex items-center gap-3 border-b border-separator-border bg-background-primary-default/90 px-4 py-3 backdrop-blur lg:px-8">
        <span className="flex size-8 items-center justify-center rounded-lg bg-accent-500 text-body-medium text-white">{t("F")}</span>
        <span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{"Draft for review · Fernway"}</span>
        <span className="text-body-2-regular text-text-tertiary">{"Read-only · shared by Sarah Kim"}</span>
      </header>
      <article className="mx-auto flex max-w-[720px] flex-col gap-5 px-4 py-10">
        <h1 className="text-[34px] leading-[42px] font-semibold tracking-tight text-text-primary">{t("The clause library: how small legal teams stop rewriting the same contract")}</h1>
        <p className="text-[16px] leading-7 text-text-primary">{t("Most small legal teams rewrite the same five clauses every month. A clause library keeps the approved wording in one place, so anyone drafting a contract starts from language legal already signed off.")}</p>
        <h2 className="text-[22px] leading-8 font-semibold text-text-primary">{t("What goes in a clause library")}</h2>
        <p className="text-[16px] leading-7 text-text-primary">{t("Start with the clauses you negotiate most: limitation of liability, auto-renewal, termination, data protection and payment terms. For each, keep the standard wording, one fallback, and a note on when to use it.")}</p>
        <section className="mt-6 flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-4">
          <p className="text-body-medium text-text-primary">{t("Leave a comment")}</p>
          {sent ? <p className="text-body-regular text-text-secondary">{"Thanks. Sarah sees it with the draft."}</p> : <>
            <input aria-label={t("Your name")} placeholder={t("Your name")} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
            <textarea aria-label={t("Comment")} placeholder={t("Your comment")} rows={3} className="rounded-xl bg-background-primary-default p-3 text-body-regular outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
            <div><Primary label={t("Send comment")} onClick={() => setSent(true)} /></div>
          </>}
        </section>
      </article>
    </div>
  );
}

