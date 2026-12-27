// This install's own address, for links in emails, Slack and scheduled messages. Set APP_URL in production; without it
// links point at this computer (fine for a desktop or local copy).
export function appUrl(): string {
  return (process.env.APP_URL || process.env.NEXT_PUBLIC_APP_URL || `http://localhost:${process.env.PORT || 3000}`).replace(/\/$/, "");
}

// The address the outside world uses: the website tag, landing pages, webhooks, Slack's requests and links other people
// click. On a server it's APP_URL. On the desktop app the server runs on localhost, so PUBLIC_URL (the Mac's public
// address, through its tunnel) is used when set. The app's own pages, cookies and sign-ins started in the app window
// stay on appUrl().
export function publicUrl(): string {
  const p = (process.env.PUBLIC_URL ?? "").trim().replace(/\/+$/, "");
  return /^https?:\/\/[^/\s]+$/i.test(p) ? p : appUrl();
}

/** The public host name when PUBLIC_URL is set and differs from the app's own address, else "". */
export function publicHost(): string {
  const p = (process.env.PUBLIC_URL ?? "").trim();
  if (!p) return "";
  try {
    const h = new URL(p).hostname.toLowerCase();
    let own = ""; try { own = new URL(appUrl()).hostname.toLowerCase(); } catch { /* no app address */ }
    return h && h !== own ? h : "";
  } catch { return ""; }
}
