// Contracts for Newsletter ("The Clause"): types augment contracts/shape.ts; the runtime list feeds check:contracts,
// check:data and -endpoint-list.md. Home and profile use the shared media types (contracts/linkedin.ts).
import type { MediaHomeView, MediaProfileView } from "./linkedin";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

export type NewsletterInfo = { name: string; list: string; size: number; from: string; fromEmail: string; tool: string; next: string; cadence: string };
export type NewsletterPlanItem = { id: string; t: string; src: string; on: boolean; lead?: boolean };
export type NewsletterSentIssue = { n: number; t: string; d: string; to: number; clicks: number; rate: string };
export type NewsletterNext = { n: number; t: string; d: string };

/** The next issue: its plan items, subject ideas and preview text. */
export type NewsletterIssueView = Page<{
  nl: NewsletterInfo; next: NewsletterNext;
  subjects: { s: string; n: number }[]; previewText: string;
  itemsIn: number; itemsTotal: number; lead: string | null;
}, NewsletterPlanItem>;
/** Sent issues (Issues view, the issues panel). */
export type NewsletterIssuesView = Page<{ sent: number; total: number; avgRate: string; next: NewsletterNext }, NewsletterSentIssue>;
export type NewsletterSubscribersView = Page<{ total: number; added: number; segments: number; tool: string; months: [string, number][] }, { seg: string; n: number; rule: string }>;
export type NewsletterResultsView = Page<{
  subscribers: number; subscribersChange: number; months: [string, number][];
  last: NewsletterSentIssue; prev: NewsletterSentIssue; clicksChange: number; rateChange: number;
  links: { t: string; url: string; clicks: number }[]; tool: string;
}, NewsletterSentIssue>;

declare module "./shape" {
  interface ViewContracts {
    "newsletter.home": MediaHomeView;
    "newsletter.profile": MediaProfileView;
    "newsletter.issue": NewsletterIssueView;
    "newsletter.issues": NewsletterIssuesView;
    "newsletter.subscribers": NewsletterSubscribersView;
    "newsletter.results": NewsletterResultsView;
  }
  interface ListContracts {
    "newsletter.libraryIssues": TablePage;
  }
  interface ActionContracts {
    "newsletter.plan": Action<Record<string, never>, { jobId: string | null }>;
    /** Send the next issue through the company's email tool (Mailchimp or Kit). */
    "newsletter.send": Action<Record<string, never>, { jobId: string | null }>;
  }
}

export const newsletterContracts: AreaContracts = {
  area: "newsletter",
  views: {
    "newsletter.home": { summary: ["needs", "running", "waiting", "scheduled", "done", "total"], note: "Work rows and counts" },
    "newsletter.profile": { summary: ["profile"], note: "Profile in the right panel" },
    "newsletter.issue": { summary: ["nl", "next", "subjects", "previewText", "itemsIn", "itemsTotal", "lead"], note: "Plan view, the issue and plan panels" },
    "newsletter.issues": { summary: ["sent", "total", "avgRate", "next"], note: "Issues view" },
    "newsletter.subscribers": { summary: ["total", "added", "segments", "tool", "months"], note: "Subscribers view and panel" },
    "newsletter.results": { summary: ["subscribers", "subscribersChange", "months", "last", "prev", "clicksChange", "rateChange", "links", "tool"], note: "Results view and report panel" },
  },
  lists: { "newsletter.libraryIssues": { summary: ["name", "noun", "total", "columns"], note: "Library › Issues" } },
  actions: { "newsletter.plan": { note: "Plan the next issue with the company AI: a job" }, "newsletter.send": { note: "Send the next issue through your email tool" } },
};
