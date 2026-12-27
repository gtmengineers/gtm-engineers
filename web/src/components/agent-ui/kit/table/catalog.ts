
import { msg } from "@/lib/i18n";
// The Add column catalog (Clay-style): every kind of column a list can grow, grouped in tabs. Prices are the usual
// cost per row; the setup panel puts them inside the paying button only.
import type { ColKind } from "./types";

export type CatalogItem = {
  id: string; label: string; line: string; kind: ColKind; tab: CatalogTab;
  price?: string;
  /** Waterfall tools in the automatic order (coverage learned from US results). */
  tools?: { tool: string; price: string; hit: number }[];
  /** A send column's destination state. */
  dest?: "connected" | "soon" | "key";
  sources?: boolean;
};
export type CatalogTab = "Suggested" | "Find data" | "AI" | "Formula & clean-up" | "Other tables" | "Typed" | "Send to" | "Saved";
export const CATALOG_TABS: CatalogTab[] = [msg("Suggested"), msg("Find data"), msg("AI"), msg("Formula & clean-up"), msg("Other tables"), msg("Typed"), msg("Send to"), msg("Saved")];

const EMAIL = [{ tool: "Blitz", price: "$0.0005", hit: 38 }, { tool: "Kitt", price: "$0.005", hit: 22 }, { tool: "Findymail", price: "$0.02", hit: 18 }, { tool: "Prospeo", price: "$0.025", hit: 12 }, { tool: "LeadMagic", price: "$0.03", hit: 7 }];
const PHONE = [{ tool: "Kitt", price: "$0.04", hit: 31 }, { tool: "LeadMagic", price: "$0.08", hit: 24 }, { tool: "Prospeo", price: "$0.10", hit: 18 }];
const PERSONAL = [{ tool: "Findymail", price: "$0.03", hit: 27 }, { tool: "Icypeas", price: "$0.03", hit: 19 }];
const LINKEDIN = [{ tool: "Blitz", price: "$0.001", hit: 61 }, { tool: "Prospeo", price: "$0.01", hit: 22 }];
const DOMAIN = [{ tool: msg("Our company index"), price: "$0.001", hit: 72 }, { tool: msg("Google results"), price: "$0.002", hit: 18 }];
const COMPANY = [{ tool: msg("Our company index"), price: "$0.002", hit: 64 }, { tool: "BuiltWith", price: "$0.04", hit: 21 }];

export const CATALOG: CatalogItem[] = [
  // Find data (waterfalls)
  { id: "work-email", tab: msg("Find data"), kind: "email", label: msg("Work email"), line: msg("Tries several sources until one finds it, then checks it"), price: "$0.03", tools: EMAIL },
  { id: "phone", tab: msg("Find data"), kind: "phone", label: msg("Mobile phone"), line: msg("Waterfall of phone tools"), price: "$0.08", tools: PHONE },
  { id: "personal-email", tab: msg("Find data"), kind: "email", label: msg("Personal email"), line: msg("For people who left or have no work email"), price: "$0.03", tools: PERSONAL },
  { id: "linkedin", tab: msg("Find data"), kind: "url", label: msg("LinkedIn profile"), line: msg("From name + company"), price: "$0.001", tools: LINKEDIN },
  { id: "domain", tab: msg("Find data"), kind: "url", label: msg("Company website"), line: msg("From the company name"), price: "$0.001", tools: DOMAIN },
  { id: "company", tab: msg("Find data"), kind: "data", label: msg("Company details"), line: msg("Size, industry, location, funding"), price: "$0.002", tools: COMPANY },
  { id: "tech", tab: msg("Find data"), kind: "data", label: msg("Tech stack"), line: msg("Tools the company runs, from its site"), price: "$0.04", tools: [{ tool: "BuiltWith", price: "$0.04", hit: 90 }] },
  { id: "hiring", tab: msg("Find data"), kind: "signal", label: msg("Hiring for a role"), line: msg("Open jobs that match the words you give"), price: "$0.04" },
  { id: "custom-waterfall", tab: msg("Find data"), kind: "data", label: msg("Pick your own sources"), line: msg("Pick tools, order and a stop rule"), price: "$0.01" },
  // AI
  { id: "ai", tab: msg("AI"), kind: "ai", label: msg("AI column"), line: msg("Your AI writes or judges from / tags; named outputs"), },
  { id: "research", tab: msg("AI"), kind: "research", label: msg("Web research"), line: msg("Answers a question from the web, with sources and confidence"), price: "$0.006" },
  { id: "score", tab: msg("AI"), kind: "score", label: msg("Score against your ICP"), line: msg("Tier A / B / C with the reason"), price: "$0.0005" },
  { id: "first-line", tab: msg("AI"), kind: "ai", label: msg("First line"), line: msg("One opening line per person, your AI") },
  // Formula & clean-up
  { id: "formula", tab: msg("Formula & clean-up"), kind: "formula", label: msg("Formula from words"), line: msg("\"Employees over 500 and in the US\" → yes / no") },
  { id: "first-value", tab: msg("Formula & clean-up"), kind: "formula", label: msg("First with a value"), line: msg("First of Work email, Personal email") },
  { id: "clean-name", tab: msg("Formula & clean-up"), kind: "clean", label: msg("Clean company names"), line: msg("Drops Inc., LLC, extra spaces") },
  { id: "clean-domain", tab: msg("Formula & clean-up"), kind: "clean", label: msg("Clean websites"), line: msg("Domain only, no www or paths") },
  { id: "clean-title", tab: msg("Formula & clean-up"), kind: "clean", label: msg("Normalise job titles"), line: msg("\"Dir. Legal Ops\" → Director, Legal Operations") },
  { id: "split-name", tab: msg("Formula & clean-up"), kind: "clean", label: msg("Split full name"), line: msg("First name and last name") },
  // Other tables
  { id: "lookup", tab: msg("Other tables"), kind: "lookup", label: msg("Look up in another table"), line: msg("Bring a value from a matching row") },
  { id: "write", tab: msg("Other tables"), kind: "write", label: msg("Write to another table"), line: msg("Add or update a row there") },
  { id: "people", tab: msg("Other tables"), kind: "people", label: msg("Find people at these companies"), line: msg("Linked People table, roles you pick"), price: "$0.02" },
  // Typed (you fill)
  ...([msg("Text"), msg("Number"), msg("Date"), msg("URL"), msg("Checkbox"), msg("Pick-list"), msg("Person"), msg("File")] as const).map((t) => ({ id: `typed-${t.toLowerCase()}`, tab: "Typed" as const, kind: ({ Text: "text", Number: "number", Date: "date", URL: "url", Checkbox: "checkbox", "Pick-list": "pick", Person: "person", File: "file" } as const)[t], label: t, line: msg("A column you fill by hand") })),
  // Send to
  { id: "send-hubspot", tab: msg("Send to"), kind: "send", label: "HubSpot", line: msg("Create or update the contact and company"), dest: "soon" },
  { id: "send-salesforce", tab: msg("Send to"), kind: "send", label: "Salesforce", line: msg("Create or update the lead"), dest: "soon" },
  { id: "send-attio", tab: msg("Send to"), kind: "send", label: "Attio", line: msg("Add to a list"), dest: "soon" },
  { id: "send-slack", tab: msg("Send to"), kind: "send", label: "Slack", line: msg("Post the row to a channel"), dest: "soon" },
  { id: "send-webhook", tab: msg("Send to"), kind: "send", label: msg("Webhook"), line: msg("Send each row to another app"), dest: "connected" },
  { id: "send-instantly", tab: msg("Send to"), kind: "send", label: "Instantly", line: msg("Add to a campaign, paused"), dest: "key" },
  { id: "send-smartlead", tab: msg("Send to"), kind: "send", label: "Smartlead", line: msg("Add to a campaign, paused"), dest: "soon" },
  { id: "send-heyreach", tab: msg("Send to"), kind: "send", label: "HeyReach", line: msg("Add to a LinkedIn campaign"), dest: "key" },
  { id: "send-lemlist", tab: msg("Send to"), kind: "send", label: "lemlist", line: msg("Add to a campaign"), dest: "key" },
  { id: "send-linkedin-ads", tab: msg("Send to"), kind: "send", label: msg("LinkedIn ad audience"), line: msg("Matched audience of these companies"), dest: "connected" },
  { id: "send-google-ads", tab: msg("Send to"), kind: "send", label: msg("Google ad audience"), line: msg("Customer match list"), dest: "soon" },
  // Saved
  { id: "saved-first-line", tab: msg("Saved"), kind: "ai", label: msg("First line from recent news"), line: msg("Saved AI column · used in 3 lists") },
  { id: "saved-gc", tab: msg("Saved"), kind: "ai", label: msg("Has an in-house GC"), line: msg("Saved AI column · yes / no"), price: "$0.003" },
  { id: "saved-steps", tab: msg("Saved"), kind: "data", label: msg("Carrier research pack"), line: msg("Saved steps · 3 columns at once"), price: "$0.06" },
];
export const SUGGESTED = ["work-email", "research", "score", "formula", "people", "send-instantly"];
export const catalogItem = (id: string) => CATALOG.find((c) => c.id === id);
