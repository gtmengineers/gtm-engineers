// The Chrome Web Store reviewer's account: Swipe files only, landing straight there with no onboarding.
// - Only these emails may sign in with a password (everyone else uses the email link).
// - proxy.ts lets them reach only REVIEW_PATHS: other pages go to /swipe, other APIs answer 403.
// - The shell shows them Swipe files only. Their company is made by pipeline/reviewer-account.ts.
export const REVIEW_EMAILS = new Set(["chrome-review@example.com"]);
export const isReviewer = (email?: string | null) => !!email && REVIEW_EMAILS.has(email.trim().toLowerCase());
export const REVIEW_HOME = "/swipe";
export const REVIEW_PATHS = [/^\/swipe(\/|$)/, /^\/api\/swipe\//, /^\/api\/extension\//, /^\/signout(\/|$)/, /^\/auth\//, /^\/api\/state$/, /^\/api\/credits\/me$/];
