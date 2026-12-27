import { msg } from "@/lib/i18n";
// Search & AI answers' hover words. Loaded on every agent page.
import { addHints } from "@/components/agent-ui/kit";

addHints({
  "SV": msg("Search volume: how many searches a month for this keyword."),
  "KD": msg("Keyword difficulty, 0–100: how hard it is to reach page one."),
  "SERP": msg("The search results page for this keyword."),
  "CTR": msg("Click-through rate: clicks divided by times shown."),
  "Content Score": msg("How well the page covers what the top results cover, 0–100. Aim for 70+."),
  "Refreshing": msg("The page is being rewritten against today's top results. You review before it goes live."),
  "Ranking": msg("Where the page shows in Google for its keyword."),
  "AI answers": msg("Whether ChatGPT, Perplexity and Google's AI mention you for this question."),
});
