//! Email (the app's `pipeline/b/mail.ts`): sign-in links, invites, a Chief mention, alerts. The work is in
//! `gtm_areas::b::mail`:
//!   MAIL_MODE=live + RESEND_API_KEY   Resend's API, from MAIL_FROM
//!   MAIL_MODE=live + SMTP_URL         any SMTP server (smtp://user:pass@host:587 with STARTTLS, smtps://…:465)
//!   anything else                     off: nothing is sent; the link is printed to the server's log
//! A failed send never breaks the caller: it answers `sent: false` with the reason.
pub use gtm_areas::b::mail::{mode, send_invite, send_login_link};

/// Send one plain-text email. Err is the reason.
pub async fn send(to: &str, subject: &str, text: &str) -> Result<(), String> {
    let r = gtm_areas::b::mail::send_mail(&gtm_areas::b::mail::Mail {
        to: vec![to.to_owned()],
        subject: subject.into(),
        text: text.into(),
        reply_to: None,
    })
    .await;
    if r.sent {
        Ok(())
    } else {
        Err(r.error.unwrap_or_else(|| "Couldn't send".into()))
    }
}
