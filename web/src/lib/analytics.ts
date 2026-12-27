"use client";
// Named steps for PostHog. No-ops when PostHog isn't built in. Never pass typed text, prompts or drafts.
import posthog from "posthog-js";

const on = () => !!process.env.NEXT_PUBLIC_POSTHOG_KEY && typeof window !== "undefined";
export function track(event: string, props?: Record<string, string | number | boolean | null | undefined>) {
  if (on()) try { posthog.capture(event, props); } catch { /* analytics never breaks the app */ }
}
export function identify(id: string, email?: string | null, name?: string | null) {
  if (on()) try { posthog.identify(id, { ...(email ? { email } : {}), ...(name ? { name } : {}) }); } catch { /* ignore */ }
}
/** PostHog has a signed-in person on this browser (so sign-out can forget them). */
export function identified(): boolean { if (!on()) return false; try { return posthog.get_property("$user_state") === "identified"; } catch { return false; } }
export function forget() { if (on()) try { posthog.reset(); } catch { /* ignore */ } }
