// Types for the LinkedIn (Social), Newsletter and Creatives store; lib/gtm.tsx re-exports the public ones.
import type { Infographic } from "../infographic";
import type { BrandLook } from "../ig-looks";
import type { Watched } from "../gtm-kit";

// ---- types -------------------------------------------------------------------------------------------------------
export type Flag = { id: string; level: "red" | "amber"; text: string; fix: string; done?: boolean };
export type Post = {
  id: string; title: string; angle: string; from: string; pillar: string; kind: "text" | "image" | "carousel" | "poll";
  /** "page" (the company page), "profile" (the founder) or a teammate's id: any number of people can post. */
  account: string; text: string; firstComment?: string; creativeId?: string; /** The infographic this post carries; igOff = "not for this post". */ infographicId?: string; igOff?: boolean; slot?: string; postedAt?: string;
  /** "ready": a company page post, approved and waiting for him to post it himself. */
  state: "planned" | "writing" | "waiting_claude" | "review" | "scheduled" | "ready" | "posted" | "skipped";
  flags: Flag[]; log: { at: string; text: string }[]; t?: number;
  /** The infographic's slides as they were when it was approved: exactly these go out. */ picture?: { ig: string; keys: string[] };
  stats?: { impressions: number; reactions: number; comments: number; reposts: number; clicks: number; saves?: number };
  /** Live LinkedIn posting (pipeline/social/publish.ts): the post on LinkedIn, and who it went out as. */
  postUrl?: string; postUrn?: string; postedAs?: string;
  /** Who it was approved to go out as; Post as in Connections only decides this for new posts. */ postAs?: { urn: string; name: string };
  /** It couldn't post: back in review (so it's in the waiting list) with the reason, until "Post again". */
  /** reconnect: held until LinkedIn accepts the connection again, then it goes out by itself. */
  failed?: { reason: string; at: string; reconnect?: boolean };
  /** Ids of the Company › Knowledge facts this draft used ("Used N facts" under it). */ facts?: string[];
  /** What it's written from (a page, a post on X, pasted text), so the customer's AI gets the real words. */
  source?: { kind: "page" | "post" | "x" | "idea" | "text"; title?: string; text: string; url?: string; author?: string; ageHours?: number };
  /** Checks the writer couldn't meet, shown on the draft. */ unmet?: string[];
  /** Live AI edit: the instruction while the customer's AI works on it, and the text before the last edit (Undo). */
  editing?: string; prev?: string; /** when the AI edit started (time so far) */ editingAt?: number; /** why your AI's last try at writing it stopped */ writeFailed?: string;
};
export type Viral = { id: string; author: string; role: string; followers: number; days: number; ago: string; reactions: number; comments: number; reposts: number; kind: Post["kind"]; tags: string[]; text: string; why: string; url: string };
export type Brand = { site: string; logoText: string; /** From the site read; http(s) only, shown with no referrer. */ logoUrl?: string; /** An uploaded logo (storage key); shown through /api/brand/logo, wins over logoUrl. */ logoFile?: string; /** The logo for dark backgrounds, read from the site or uploaded; without one, dark backgrounds use the light logo. */ logoDarkUrl?: string; logoDarkFile?: string; colors: string[]; fonts: { head: string; body: string }; /** The fonts the site read found, for "From your site". */ siteFonts?: { head: string; body: string }; /** The site's own font when it isn't on Google Fonts: "Closest match to …". */ siteFontsFrom?: { head?: string; body?: string }; /** When fonts and logos were last read from the home page. */ styleReadAt?: string; tone: string; values: string[]; style: string; dos: string[]; donts: string[]; images: number[]; confirmed: boolean };
/** A product or service. `image` is its page's own preview picture (http(s) only, shown with no referrer); `photo` the stand-in scene. */
export type Product = { id: string; name: string; line: string; url: string; photo: number; image?: string };
export type SizeId = "meta-4x5" | "meta-1x1" | "meta-9x16" | "li-1.91" | "li-1x1" | "google-1.91" | "google-4x5" | "nl-header" | "carousel";
export type Creative = {
  id: string; title: string; productId?: string; campaignId?: string; headline: string; sub: string; cta: string; legal?: string;
  picture: number; pictures: number[]; layout: "left" | "center" | "bottom"; dark?: boolean; sizes: SizeId[]; slides?: string[];
  state: "draft" | "approved"; forKind?: "post" | "issue"; forId?: string; versions: { at: string; headline: string }[]; edits?: string[];
  /** Ids of the Company › Knowledge facts this draft used ("Used N facts" under it). */ facts?: string[];
};
export type Campaign = { id: string; title: string; brief: string; productId?: string; where: string[]; creativeIds: string[]; making?: boolean; variants?: number; angles?: string[];
  /** Live: the Make an ad jobs still making, one picture per variant × size; finished ones become MadeAds. */
  jobs?: { job: string; size: SizeId; variant: number }[];
  /** Live: pictures that failed, and the last reason. */ failed?: number; error?: string };
/** The customer's own image generator, connected by MCP or API so we don't spend our own tokens. */
export type ImageGen = { tool: "Higgsfield" | "fal" | "OpenAI images" | "Google Gemini images"; via: "mcp" | "api"; at: string };
/** An ad made in Creatives › Make an ad (a picture or a short video, by a paid model), kept on R2. */
export type MadeAd = {
  id: string; kind: "image" | "video"; headline: string; brief: string; size: SizeId; key: string; video?: string;
  /** the Ad library ad it was made like */ refId?: string; refCompany?: string; state: "draft" | "approved"; at: string;
  /** made for a creative set: the set and its variant (0 = A) */ campaignId?: string; variant?: number;
};
export type Shoot = { id: string; productId: string; scenes: { scene: string; picture: number; kept?: boolean }[]; making?: boolean };
/** A teammate who posts on LinkedIn. "profile" is the founder; the company page is separate (accounts.page). */
export type Person = { id: string; name: string; role: string; connected: boolean; invited?: boolean; days: number[]; time: string; voice: string; since?: string };
/** A second (third…) newsletter beside the main one, e.g. a customer newsletter on another list. */
export type NlList = { id: string; name: string; audience: string; count: number; cadence: "twice a week" | "weekly" | "every 2 weeks" | "monthly"; day: number; time: string; sections: string };
export type Issue = {
  id: string; nl?: string; no: number; subject: string; preview: string; subjectOptions: { subject: string; preview: string }[];
  to: { segment: string; count: number }; from: { name: string; email: string };
  /** The day it goes out ("YYYY-MM-DD"), and its own hour ("HH:MM") when one was given (else the newsletter's). */ sendAt: string; sendTime?: string;
  state: "plan" | "writing" | "waiting_claude" | "review" | "scheduled" | "sent";
  /** `about`: what the person asked for in a chat, in their words. */ plan: { lead: string; items: string[]; cta: string; about?: string }; blocks: { id: string; kind: "heading" | "text" | "image" | "button" | "divider"; text: string; href?: string; creativeId?: string }[];
  flags: Flag[]; log: { at: string; text: string }[]; tested?: string[]; t?: number;
  stats?: { delivered: number; opens: number; clicks: number; unsubs: number; links: { url: string; clicks: number }[]; first24: number[] };
  /** Ids of the Company › Knowledge facts this draft used ("Used N facts" under it). */ facts?: string[];
  /** Live: the segment in their tool (none = the whole list), and the campaign (Mailchimp) or broadcast (Kit) made from
   *  it, with what the tool really did: a draft, or scheduled for a time. */
  segmentId?: string; campaignId?: string; pushed?: { state: "draft" | "scheduled"; at: string; sendAt: string | null };
  /** Live: an AI fix under way (the ask). */ fixing?: string;
};
/** A background job the tick runs when it's due (lib/gtm/jobs.ts). */
export type Job = { kind: "socialRead" | "writePost" | "nlRead" | "writeIssue" | "brandRead" | "makeCampaign" | "shoot" | "rewritePost" | "firstRunStep" | "writeInfographic"; due: number; id?: string; data?: Record<string, string> };

export type Gtm = {
  lastAgent: "social" | "newsletter";
  social: {
    setup: "connect" | "reading" | "voice" | "done";
    accounts: { profile: { name: string; connected: boolean }; page: { name: string; connected: boolean } };
    voice: { about: string; audience: string; tone: string; pillars: string[] };
    slots: { day: number; time: string; account: string }[];
    weekApproved: boolean; posts: Post[]; viral: Viral[]; saved: string[]; commentsDone: number;
    /** Viral posts follow these; empty until the customer picks them. */
    topics: string[];
    /** Engage › Replies: what happened to each comment on their posts, and their edits to the suggested reply. */
    replies: Record<string, { state?: "replied" | "skipped"; text?: string }>;
    /** Engage › Profiles to watch: checked for new posts daily or every 2 days; we never post comments. */
    watch: { every: "daily" | "2days"; profiles: Watched[]; seen: Record<string, "commented" | "skipped">; drafts: Record<string, string>; checkedAt?: string };
    /** Everyone who posts: the founder ("profile") plus teammates, each with their own days. */
    people: Person[];
    /** LinkedIn › Infographics: picture first, post after. */
    infographics: Infographic[];
    /** The brand's own infographic looks, shown before ours. */
    igLooks?: BrandLook[];
  };
  creatives: { brand: Brand | null; brandReading: boolean; products: Product[]; /** Edited by hand: a later site read leaves them alone. */ productsEdited?: boolean; items: Creative[]; campaigns: Campaign[]; shoots: Shoot[]; imageGen?: ImageGen | null; made?: MadeAd[] };
  newsletter: {
    /** Live: `key` says how issues go out: through Mailchimp or Kit, or "copy" (copy and paste into another tool);
     *  `listId` is the list in their tool. A count of 0 in live means "not known". */
    setup: "connect" | "reading" | "confirm" | "done"; tool: { name: string; audience: string; count: number; key?: "mailchimp" | "kit" | "copy"; listId?: string } | null;
    cadence: "twice a week" | "weekly" | "every 2 weeks" | "monthly"; day: number; time: string; sections: string; fromName: string; fromEmail: string;
    draftOnly: boolean; issues: Issue[]; ideas: { id: string; text: string; from: string; on: boolean }[];
    /** More newsletters beside the main one ("main"), and which one the overview shows. */
    lists: NlList[]; active: string;
  };
  /** First run: the website becomes a brand, a first post, a first issue and 4 creatives before any setup. */
  firstRun: { stage: "idle" | "making" | "shown" | "done"; step: number; postId?: string; creativeIds: string[]; issue?: { subject: string; preview: string; blocks: Issue["blocks"] } };
  jobs: Job[]; toast?: { text: string; href?: string; at: number }; dayOffset: number;
  /** First visit vs return: the browser session in which each overview was first opened. */
  seen?: Partial<Record<"social" | "newsletter" | "creatives", string>>;
};
