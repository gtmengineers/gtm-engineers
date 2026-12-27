// @demo-data
// LinkedIn, Newsletter, Creatives, PR & Media and Ads profiles: one kit ProfileCard, filled from here.
import type { ProfileSpec } from "@/components/agent-ui/kit";

const VOICE = "Short, plain, no hype · from Company › Voice";
const MIT = "marketingskills · Corey Haines (MIT)";

export const MEDIA_PROFILES: Record<string, ProfileSpec> = {
  linkedin: {
    job: "Plans and writes LinkedIn posts and carousels for Sarah and Marcus, and posts them after your yes.",
    budget: { approved: 15, used: 4.2, by: "Sarah Kim", atLimit: "stops and asks you" },
    onOwn: ["Find post ideas from your wins and news", "Draft posts a week ahead", "Check each post's results after a day"],
    asks: [{ what: "Post on LinkedIn", who: "The person it posts as" }, { what: "Use a customer's name", who: "Sarah" }],
    never: ["Post without the poster's yes", "Name a competitor without your yes", "Reply to comments as you"],
    skills: [{ name: "Social content", source: MIT }, { name: "Carousels", source: "GTM Engineers" }],
    tools: [{ name: "LinkedIn", state: "signedout", for: "Posts for Sarah and Marcus" }, { name: "Canva", state: "later", for: "your brand templates" }],
    schedules: [{ what: "Plan next week", when: "Fridays 8:00" }, { what: "Trending posts", when: "Every morning 7:00", price: "$0.003 a topic", paused: true }],
    settings: { notifications: "Posts waiting for your yes · in the app", voice: VOICE },
  },
  newsletter: {
    job: "Writes The Clause every other Tuesday from what you shipped and learned, and puts it in Mailchimp.",
    budget: { approved: 10, used: 2.8, by: "Sarah Kim", atLimit: "stops and asks you" },
    onOwn: ["Collect this fortnight's wins and posts", "Draft the issue plan", "Check links and images"],
    asks: [{ what: "Send the issue", who: "Sarah" }, { what: "Change the send day", who: "Sarah" }],
    never: ["Send without your yes", "Add people to the list"],
    skills: [{ name: "Email newsletter", source: MIT }],
    tools: [{ name: "Mailchimp", state: "connected", for: "The Clause · 4,212 readers" }, { name: "HubSpot", state: "connected", for: "New subscribers" }],
    schedules: [{ what: "Plan the next issue", when: "Tuesdays 9:00", price: "$0.015 a run" }, { what: "Results from Mailchimp", when: "Wednesdays 9:00" }],
    settings: { notifications: "Issue ready for your yes · email", voice: VOICE },
  },
  creatives: {
    job: "Makes ad pictures and short videos in your style for every channel.",
    budget: { approved: 25, used: 11.5, by: "Sarah Kim", atLimit: "stops and asks you" },
    onOwn: ["Resize approved creatives for each channel", "Check text fits and contrast", "Tag creatives by campaign"],
    asks: [{ what: "Make a new picture or video", who: "Sarah" }, { what: "Use a customer's logo", who: "Sarah" }],
    never: ["Use a real person's face without a yes", "Copy another brand's ad"],
    skills: [{ name: "Ad creative", source: MIT }, { name: "Brand style", source: "GTM Engineers" }],
    tools: [{ name: "Canva", state: "later", for: "your templates" }, { name: "Google Drive", state: "connected", for: "Saves finished files" }],
    schedules: [],
    settings: { notifications: "Proofs ready · in the app", voice: VOICE },
  },
  pr: {
    job: "Finds stories and journalists, writes pitches, and tracks who covered you.",
    budget: { approved: 15, used: 3.9, by: "Sarah Kim", atLimit: "stops and asks you" },
    onOwn: ["Watch news on contract software", "Keep the journalist list fresh", "Log coverage when it appears"],
    asks: [{ what: "Send a pitch", who: "Sarah" }, { what: "Quote a customer", who: "Sarah" }],
    never: ["Pitch a journalist twice in a month", "Promise an exclusive without your yes"],
    skills: [{ name: "PR pitch", source: "GTM Engineers" }],
    tools: [{ name: "Gmail", state: "connected", for: "Sends pitches from Sarah" }, { name: "LinkedIn", state: "signedout", for: "Checks journalists' beats" }],
    schedules: [{ what: "Today's story ideas", when: "Every morning 6:40", price: "$0.01 a run" }, { what: "Coverage check", when: "Mondays 8:00", price: "$0.02 a run" }, { what: "Guest-post link check", when: "Fridays 9:00", price: "$0.003 a link" }],
    settings: { notifications: "Replies from journalists · email", voice: VOICE },
  },
  ads: {
    job: "Plans and runs search and social ads inside the budget you set.",
    budget: { approved: 300, used: 141, by: "Sarah Kim", atLimit: "pauses the ads and asks you" },
    onOwn: ["Pause ads that waste money", "Move budget to ads that work, within the cap", "Report results every Monday"],
    asks: [{ what: "Launch a campaign", who: "Sarah" }, { what: "Raise a budget", who: "Sarah" }],
    never: ["Spend past the cap", "Bid on a competitor's name without your yes"],
    skills: [{ name: "Paid ads", source: MIT }],
    tools: [{ name: "Google Ads", state: "connected", for: "Search campaigns" }, { name: "LinkedIn Ads", state: "connected", for: "Account ads" }, { name: "Meta Ads", state: "later", for: "retargeting" }],
    schedules: [{ what: "Campaigns report", when: "Mondays 7:30" }, { what: "Media buyer check", when: "Every day 9:00", paused: true }],
    settings: { notifications: "Spend alerts · email and in the app", voice: VOICE },
  },
};
