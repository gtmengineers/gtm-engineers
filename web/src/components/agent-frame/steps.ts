// What an answer is doing, in plain words: an answer that starts with a tool shows
// the step at once as a small grey first line ("Searching your tracked keywords…"), and it stays above the answer.
// One line per tool the agent calls; never a tool's own name, a supplier or a cost. A tool not listed here (one the
// team added) says only that it's using one of their tools.
import { msg, tx } from "@/lib/i18n";

const STEPS: Record<string, string> = {
  company: msg("Reading your company profile…"),
  work: msg("Checking Work…"),
  needs: msg("Checking what's waiting for you…"),
  connections: msg("Checking your connections…"),
  app_help: msg("Looking up how the app works…"),
  skills: msg("Reading your team's skills…"),
  blog_posts: msg("Reading your blog…"),
  site_pages: msg("Going through your website…"),
  site_page: msg("Reading a page of your website…"),
  search_site: msg("Searching your website…"),
  watch_change: msg("Keeping an eye on this change…"),
  ads_block_searches: msg("Checking those searches in Google Ads…"),
  ads_unblock_searches: msg("Getting the blocked searches ready to put back…"),
  company_data: msg("Looking at the numbers I have…"),
  ask_data: msg("Working out the numbers…"),
  spend: msg("Checking what's been spent…"),
  schedules: msg("Checking your schedules…"),
  search_data: msg("Searching your tracked keywords…"),
  search_console: msg("Reading your search traffic…"),
  outbound_data: msg("Reading your outbound lists and results…"),
  abm_data: msg("Reading your target accounts…"),
  linkedin_data: msg("Reading your LinkedIn posts…"),
  newsletter_data: msg("Reading your newsletter…"),
  post_results: msg("Reading how your posts did…"),
  save_post_results: msg("Saving your posts' numbers…"),
  pr_data: msg("Reading your PR work…"),
  ads_data: msg("Reading your ads…"),
  crm_data: msg("Reading your CRM…"),
  drafts: msg("Checking your drafts…"),
  plays: msg("Looking up what I can start for you…"),
  attachment: msg("Reading the file you attached…"),
  search_chat: msg("Looking through your past chats…"),
  remember: msg("Saving a note…"),
  forget: msg("Dropping a note…"),
  linkedin_write_post: msg("Writing a LinkedIn post…"),
  linkedin_plan_week: msg("Planning your LinkedIn week…"),
  linkedin_publish_due: msg("Getting due posts ready…"),
  outbound_find_people: msg("Setting up a people search…"),
  outbound_send: msg("Getting emails ready to send…"),
  outbound_check_replies: msg("Checking replies…"),
  edit_competitors: msg("Updating your competitors…"),
  search_track: msg("Adding keywords to track…"),
  search_untrack: msg("Removing tracked keywords…"),
  search_write: msg("Starting a brief…"),
  search_keyword_research: msg("Setting up keyword research…"),
  search_rank_check: msg("Setting up a rank check…"),
  search_ai_answers: msg("Setting up an AI answers check…"),
  abm_add_accounts: msg("Adding accounts…"),
  newsletter_draft: msg("Starting the newsletter draft…"),
  newsletter_send: msg("Getting the newsletter ready to send…"),
  pr_find_ideas: msg("Looking for story ideas…"),
  pr_find_journalists: msg("Looking for journalists…"),
  ads_brand_check: msg("Setting up a brand search check…"),
  save_draft: msg("Saving the draft…"),
  steer: msg("Changing what I tell you about…"),
  run_schedule: msg("Getting a scheduled job ready…"),
  approve: msg("Asking for your yes…"),
  // The Chief running a goal and Creatives making from chat. Every app tool has a line here:
  // chat_tools.rs `every_tool_has_a_step_line` fails on one that doesn't.
  ask_choices: msg("Asking you a question…"),
  plan_goal: msg("Writing the plan…"),
  goal_number: msg("Keeping your number…"),
  update_plan: msg("Changing the plan…"),
  start_plan: msg("Getting the plan ready to start…"),
  hand_to_agent: msg("Handing it to an agent…"),
  create_schedule: msg("Setting up a schedule…"),
  edit_schedule: msg("Changing a schedule…"),
  goal_status: msg("Checking how your plans are going…"),
  make_image: msg("Getting the picture ready…"),
  make_video: msg("Getting the video ready…"),
  open_maker: msg("Filling in the maker…"),
  // The AI's own web reading (Claude Code's WebSearch / WebFetch, Codex's web search).
  WebSearch: msg("Searching the web…"),
  web_search: msg("Searching the web…"),
  WebFetch: msg("Reading a web page…"),
};

/** The plain words for a tool step ("search_data" → "Searching your tracked keywords…"). */
export function stepLine(tool: string): string {
  const name = tool.replace(/^mcp__\w+?__/, "");
  return tx(STEPS[name] ?? msg("Using one of your tools…"));
}

/** The steps an answer took, by its job, kept for the rest of the visit so the line stays above the finished answer. */
const seen = new Map<string, string[]>();
export function keepSteps(id: string, steps: string[]) { if (steps.length) seen.set(id, steps); }
export function keptSteps(id: string): string[] { return seen.get(id) ?? []; }
