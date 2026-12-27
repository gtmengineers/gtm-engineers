// Contracts for the PR & Media area: the response types its screens read (augmenting contracts/shape.ts) and the
// runtime list used by check:contracts, check:data and -endpoint-list.md.
import type { MediaHomeView, MediaProfileView } from "./linkedin";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

export type PrIdea = { id: string; headline: string; why: string; angle: string; fresh: string; source: string; outlet: string };
export type PrJournalist = { id: string; name: string; outlet: string; beat: string; latest: string; latestDate: string; email: "found" | "none" | "not looked"; cool?: string; photo: string; lists: string[]; dont?: boolean };
export type PrOpening = { jid: string; text: string; words: number; usesLatest: boolean; approved: boolean; flag?: string };
export type PrPitch = { id: string; title: string; list: string; sent: string; n: number; opened: number; replied: number; next: string };
export type PrCoverage = { t: string; outlet: string; date: string; pitch: string; kind: string };
export type PrSpoke = { id: string; name: string; title: string; for: string; photo: string; email: string };
export type PrPodcast = { id: string; show: string; host: string; eps: number; fit: string; note: string; email: string };
export type PrBestOf = { t: string; site: string; author: string; missing: boolean };
export type PrGuest = { id: string; site: string; da: number; editor: string; status: string; topics: string[] };

/** A journalist's card: the record plus what we track as label · text lines. */
export type PrJournalistCard = PrJournalist & { facts: { label: string; text: string }[] };

export type PrIdeasView = Page<{ total: number; shown: number; freshest: string | null; outlets: number; topics: string; findPrice: string }, PrIdea & { dismissed: boolean }>;
export type PrJournalistsView = Page<{ total: number; emails: number; inPitch: number; following: number; findPrice: string; emailPrice: string }, PrJournalistCard>;
export type PrPitchesView = Page<{ total: number; sent: number; to: number; opened: number; replied: number; waiting: number; draftTitle: string | null }, PrPitch>;
export type PrCoverageView = Page<{ total: number; articles: number; podcasts: number; latestOutlet: string; latestDate: string; checkPrice: string }, PrCoverage>;
export type PrJournalistThing = Page<{
  journalist: PrJournalist; email: string; opening: PrOpening | null;
  articles: { id: string; t: string; date: string }[];
  pitches: { id: string; title: string; sent: string; status: string }[];
  coverage: PrCoverage[];
}>;
/** The find panel (Story ideas, Journalists, Podcasts, Best-of lists, Coverage). */
export type PrFindView = Page<{ ideas: PrIdea[]; journalists: PrJournalist[]; more: PrJournalist[]; podcasts: PrPodcast[]; lists: PrBestOf[]; coverage: PrCoverage[] }>;
/** The pitch panel (the open pitch, sent pitches, guest posts) and who speaks. */
export type PrPitchView = Page<{ subject: string; body: string; openings: PrOpening[]; journalists: PrJournalist[]; pitches: PrPitch[]; guest: PrGuest[]; spokes: PrSpoke[] }>;
export type PrSpokesView = Page<{ count: number }, PrSpoke>;

declare module "./shape" {
  interface ViewContracts {
    "pr.home": MediaHomeView;
    "pr.profile": MediaProfileView;
    "pr.ideas": PrIdeasView;
    "pr.journalists": PrJournalistsView;
    "pr.pitches": PrPitchesView;
    "pr.coverage": PrCoverageView;
    "pr.find": PrFindView;
    "pr.pitch": PrPitchView;
    "pr.spokes": PrSpokesView;
  }
  interface ThingContracts {
    "pr.journalist": PrJournalistThing;
  }
  interface ListContracts {
    "pr.legalPress": TablePage;
  }
  interface ActionContracts {
    "pr.findIdeas": Action<Record<string, never>, { jobId: string | null }>;
    "pr.findJournalists": Action<Record<string, never>, { jobId: string | null }>;
    "pr.findPodcasts": Action<Record<string, never>, { jobId: string | null }>;
    "pr.dismissIdea": Action<{ id: string }, { dismissed: string }>;
    "pr.restoreIdea": Action<{ id: string }, { restored: string }>;
    "pr.checkCoverage": Action<Record<string, never>, { checking: true; readyIn: string }>;
    "pr.tool.news": Action<Record<string, string>, TablePage>;
  }
}

export const prContracts: AreaContracts = {
  area: "pr",
  views: {
    "pr.home": { summary: ["needs", "running", "waiting", "scheduled", "done", "total"], note: "PR & Media's Work rows and counts (agents list, Waiting on you, Work panel)" },
    "pr.profile": { summary: ["profile"], note: "PR & Media's profile card" },
    "pr.ideas": { summary: ["total", "shown", "freshest", "outlets", "topics", "findPrice"], note: "PR › Ideas: today's story ideas" },
    "pr.journalists": { summary: ["total", "emails", "inPitch", "following", "findPrice", "emailPrice"], note: "PR › Journalists: cards, table one click away" },
    "pr.pitches": { summary: ["total", "sent", "to", "opened", "replied", "waiting", "draftTitle"], note: "PR › Pitches" },
    "pr.coverage": { summary: ["total", "articles", "podcasts", "latestOutlet", "latestDate", "checkPrice"], note: "PR › Coverage" },
    "pr.find": { summary: ["ideas", "journalists", "more", "podcasts", "lists", "coverage"], note: "Find panel: ideas, journalists, podcasts, best-of lists, coverage" },
    "pr.pitch": { summary: ["subject", "body", "openings", "journalists", "pitches", "guest", "spokes"], note: "Pitch panel and guest posts" },
    "pr.spokes": { summary: ["count"], note: "Spokespeople (profile, setup card)" },
  },
  things: {
    "pr.journalist": { summary: ["journalist", "email", "opening", "articles", "pitches", "coverage"], note: "A journalist's page (id j1…)", sample: "j1" },
  },
  lists: {
    "pr.legalPress": { summary: ["name", "noun", "total", "columns"], note: "Library › Lists: Legal tech press" },
  },
  actions: { "pr.findIdeas": { note: "Story ideas from the company AI: a job" }, "pr.findJournalists": { note: "Journalists who write about the company's topics: a job", price: "$0.002 a search" }, "pr.findPodcasts": { note: "Podcasts about the company's topics: a job", price: "$0.007 a search" },
    "pr.dismissIdea": { note: "Dismiss a story idea" },
    "pr.restoreIdea": { note: "Undo a dismissed idea" },
    "pr.checkCoverage": { price: "$0.02", note: "Check for new mentions now" },
    "pr.tool.news": { price: "$0.01 a search", note: "Tool: news search", sample: { q: "contract AI" } },
  },
};
