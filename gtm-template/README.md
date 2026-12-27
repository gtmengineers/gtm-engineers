# GTM Engineers ABM — Google Tag Manager template

Counts visits from your target accounts and shows their personalised headline, logos, case study and button on your own
page. One small script from your GTM Engineers app, one beacon per page view, no cookies. Waits for analytics consent in
the EU and UK.

## Install with Google Tag Manager

Until the template is in the Community Template Gallery:

1. Download the template from the app (ABM › Website tag), which has your app's address filled in, or take
   `template.tpl` from this folder and set **App address** and the **Injects Scripts** permission to your app's address.
2. In Tag Manager: **Templates › Tag Templates › New › ⋮ › Import**, pick `template.tpl`, **Save**.
3. **Tags › New › Tag configuration › GTM Engineers ABM**.
4. Paste your **Tag key** (GTM Engineers › ABM › Website tag › Copy key).
5. Leave **Require consent in the EU and UK** ticked.
6. **Triggering: All Pages**. **Save**, then **Submit › Publish**.
7. Back in GTM Engineers: **Check install**. "Installed" shows once the first visit arrives.

Once it's in the Gallery: **Templates › Search Gallery › GTM Engineers ABM › Add to workspace**, then steps 3–7.

### Consent

- With the box ticked the tag loads only after `analytics_storage` is granted. Your consent banner (CMP) should set
  Consent Mode defaults to **denied in the EEA and UK** and granted elsewhere, so other visitors aren't kept waiting.
- With no consent banner at all, Tag Manager treats consent as granted. Our server still checks where the visitor is
  and drops EU and UK visits that didn't come with a yes, but set up a banner if you have EU or UK visitors.
- Untick it only if you want the tag to load everywhere at once; EU and UK visits without consent are still dropped.

## Without Tag Manager

Paste `snippet.html` before `</head>`, with your key and your app's address. If your banner doesn't load first, call
`gtme('consent', true)` when the visitor says yes and `gtme('consent', false)` when they say no.

## Mark what can change

Add `data-gtme-slot` to the elements a personalised version may swap. Anything unmarked is never touched.

```html
<h1 data-gtme-slot="h1">Contract management for small teams</h1>
<p data-gtme-slot="sub">Every contract in one place.</p>
<div data-gtme-slot="logos">…your default logos…</div>
<div data-gtme-slot="case">…your default case study…</div>
<a data-gtme-slot="cta" href="/demo">Book a demo</a>
```

Marked slots are hidden for at most 400 ms while the version loads, then the default shows. Search engines and bots
always get the default page. Swaps are text only (logos come as `<span class="gtme-logo">`, the case study as
`<strong class="gtme-case-title">`, `<blockquote class="gtme-case-quote">` and `<a class="gtme-case-link">`), so style
those classes to match your page.

## Account links

Add `?a=<account link>` (from the account's page in GTM Engineers) to links in emails and ads. The visitor's session is
then matched to that account and sees its version on every page until they close the tab.

## What it collects

Path, referring site, UTM tags, the account link (if any), screen width, and a random id kept in
sessionStorage for the tab. The IP address is used once on our server for a salted hash (changed daily) and is never
stored. No cookies, no fingerprinting.
