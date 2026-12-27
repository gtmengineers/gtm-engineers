// @demo-data — the demo carousel and ads the media agents show (served as view "frame.samples").
import type { AdSpec, SlideSpec } from "./visuals";

/** The demo carousel: "5 clauses to check before a contract renews" (10 slides, a layout per slide). */
export const RENEWAL_DECK: SlideSpec[] = [
  { kind: "cover", kicker: "Renewal checklist", title: "5 clauses to check before a contract renews", sub: "A 20-minute review for legal and ops teams" },
  { kind: "number", big: "0", text: "missed renewals in 3 months at Brightwell Legal after they checked these five first.", source: "fernway.io/customers/brightwell" },
  { kind: "point", n: 1, title: "The notice window", text: "Most auto-renewals need notice 30 to 90 days out. Put the date in a calendar, not the PDF." },
  { kind: "point", n: 2, title: "The price-rise cap", text: "Look for a cap on yearly increases. No cap means the vendor sets the number." },
  { kind: "check", title: "Before you sign the renewal", items: ["Notice date is in the calendar", "Price cap is written down", "Owner named on both sides", "Exit terms read in full"] },
  { kind: "table", title: "What to look for", head: ["Clause", "Red flag"], rows: [["Auto-renewal", "Notice over 60 days"], ["Price", "No yearly cap"], ["Term", "Renews for 3 years"], ["Exit", "Fee for leaving early"]] },
  { kind: "steps", title: "Review it in 20 minutes", steps: ["Pull every contract renewing in 90 days", "Read the five clauses only", "Flag anything over your limits", "Send one note to the owner"] },
  { kind: "icons", title: "Who should be in the loop", items: [{ icon: "⚖️", label: "Legal reads the clause" }, { icon: "💳", label: "Finance checks the price" }, { icon: "🧭", label: "Ops owns the date" }, { icon: "🤝", label: "Sales keeps the vendor" }] },
  { kind: "quote", quote: "We stopped finding renewals after they happened.", by: "Ops lead, Brightwell Legal" },
  { kind: "close", title: "Keep this for your next renewal", sub: "The full checklist with the clause wording is free." },
];

export const DEMO_ADS: AdSpec[] = [
  { layout: "product", headline: "SOC 2 in a day, not a quarter", sub: "Every contract and clause your auditor asks for, in one place.", cta: "Book a demo", look: "navy" },
  { layout: "stat", big: "0", headline: "missed renewals in 3 months", sub: "Brightwell Legal, after moving renewals to Fernway.", cta: "Read the story", look: "paper" },
  { layout: "check", headline: "Renewals you can see coming", cta: "See how it works", look: "paper" },
  { layout: "quote", headline: "We stopped finding renewals after they happened.", sub: "Ops lead, Brightwell Legal", cta: "Read the story", look: "navy" },
  { layout: "bold", headline: "Your clause library is lying to you.", sub: "Fernway checks every clause against what you signed.", cta: "Try it free", look: "coral" },
  { layout: "product", headline: "Find any clause in 3 seconds", sub: "Search 4,000 contracts by what they say, not their file name.", cta: "Book a demo", look: "paper" },
];
